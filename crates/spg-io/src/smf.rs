//! Standard MIDI File load/save with SpG semantics (manual pp. 136–140).
//!
//! * Load (type 0/1/2) **merges** into the song: each channel of each chunk becomes a
//!   track in the next empty slot; tempo/time-sig data goes to the highest empty track.
//! * Save: Type 0/1, scope All/Group/Single/Tempo, Use/Ignore playback variables,
//!   Verbose/Terse/MIDI-only.

use anyhow::{bail, Result};
use midly::{num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use spg_core::model::{Event, EventKind, Measure, Song, Track};
use spg_core::render::{render_track, Msg};
use spg_core::{Tick, TimeSig};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct LoadOpts {
    pub accept_tempo: bool,
    pub accept_timesig: bool,
}

impl Default for LoadOpts {
    fn default() -> Self {
        LoadOpts { accept_tempo: true, accept_timesig: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveScope {
    All,
    Group(char),
    Single(usize),
    Tempo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verbosity {
    Verbose,
    Terse,
    MidiOnly,
}

#[derive(Clone, Copy, Debug)]
pub struct SaveOpts {
    pub smf_type: u8,
    pub scope: SaveScope,
    pub use_playback_vars: bool,
    pub verbosity: Verbosity,
}

impl Default for SaveOpts {
    fn default() -> Self {
        SaveOpts { smf_type: 1, scope: SaveScope::All, use_playback_vars: false, verbosity: Verbosity::Verbose }
    }
}

pub struct LoadReport {
    pub tracks_loaded: Vec<usize>,
    pub tempo_track: Option<usize>,
    pub skipped_channels: usize,
}

/// Build a bar list (one TimeSig per bar) covering `len` ticks from time-sig changes.
fn bars_from_ts(changes: &[(Tick, TimeSig)], len: Tick, ppq: u16, default: TimeSig) -> Vec<TimeSig> {
    let mut bars = Vec::new();
    let mut t = 0;
    let mut ts = changes.iter().find(|(ct, _)| *ct == 0).map(|c| c.1).unwrap_or(default);
    let mut ci = 0;
    while t < len.max(1) {
        while ci < changes.len() && changes[ci].0 <= t {
            ts = changes[ci].1;
            ci += 1;
        }
        bars.push(ts);
        t += ts.bar_len(ppq);
    }
    bars
}

fn track_from_abs(name: String, ch: u8, evs: Vec<(Tick, Event)>, bars: &[TimeSig], ppq: u16) -> Track {
    let mut tr = Track { name, channel: ch, ..Default::default() };
    let end = evs
        .iter()
        .map(|(t, e)| match &e.kind {
            EventKind::Note { dur, .. } => t + dur,
            _ => *t,
        })
        .max()
        .unwrap_or(0);
    let mut t = 0;
    for ts in bars {
        if t > end && !tr.measures.is_empty() {
            break;
        }
        tr.measures.push(Measure::empty(*ts));
        t += ts.bar_len(ppq);
    }
    tr.set_abs_events(evs, ppq, *bars.last().unwrap_or(&TimeSig::default()));
    tr
}

pub fn load(song: &mut Song, data: &[u8], opts: LoadOpts) -> Result<LoadReport> {
    let smf = Smf::parse(data)?;
    let src_ppq = match smf.header.timing {
        Timing::Metrical(t) => t.as_int() as i64,
        Timing::Timecode(..) => bail!("SMPTE-timed MIDI files are not supported"),
    };
    let ppq = song.ppq;
    let scale = |t: u64| -> Tick { ((t as i64) * ppq as i64 + src_ppq / 2) / src_ppq };
    let mut tempos: Vec<(Tick, u16)> = Vec::new();
    let mut tsigs: Vec<(Tick, TimeSig)> = Vec::new();
    // channel tracks: (chunk, channel) -> (name, events)
    let mut chans: BTreeMap<(usize, u8), Vec<(Tick, Event)>> = BTreeMap::new();
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    let mut max_t: Tick = 0;
    let mut sysex: BTreeMap<usize, Vec<(Tick, Event)>> = BTreeMap::new();
    for (ci, chunk) in smf.tracks.iter().enumerate() {
        let mut abs: u64 = 0;
        // open notes: (ch,pitch) -> (start, vel)
        let mut open: BTreeMap<(u8, u8), Vec<(Tick, u8)>> = BTreeMap::new();
        for ev in chunk {
            abs += ev.delta.as_int() as u64;
            let t = scale(abs);
            max_t = max_t.max(t);
            match ev.kind {
                TrackEventKind::Meta(MetaMessage::Tempo(us)) => {
                    let bpm = (60_000_000.0 / us.as_int() as f64).round().clamp(16.0, 255.0) as u16;
                    tempos.push((t, bpm));
                }
                TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => {
                    let den = 1u8.checked_shl(d as u32).unwrap_or(4);
                    let ts = TimeSig::new(n.max(1), den);
                    if ts.is_valid(ppq) {
                        tsigs.push((t, ts));
                    }
                }
                TrackEventKind::Meta(MetaMessage::TrackName(n)) => {
                    let s: String = String::from_utf8_lossy(n).chars().take(spg_core::NAME_LEN).collect();
                    names.entry(ci).or_insert(s.trim().to_string());
                }
                TrackEventKind::SysEx(d) => {
                    let mut v = vec![0xF0];
                    v.extend_from_slice(d);
                    sysex.entry(ci).or_default().push((t, Event { start: 0, kind: EventKind::Raw(v) }));
                }
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int() + 1;
                    let list = chans.entry((ci, ch)).or_default();
                    let kind = match message {
                        MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                            open.entry((ch, key.as_int())).or_default().push((t, vel.as_int()));
                            continue;
                        }
                        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                            let off_vel = match message {
                                MidiMessage::NoteOff { vel, .. } => vel.as_int(),
                                _ => 64,
                            };
                            if let Some(v) = open.get_mut(&(ch, key.as_int())) {
                                if !v.is_empty() {
                                    let (s, vel) = v.remove(0);
                                    list.push((s, Event { start: 0, kind: EventKind::Note { pitch: key.as_int(), vel, off_vel, dur: (t - s).max(1) } }));
                                }
                            }
                            continue;
                        }
                        MidiMessage::Aftertouch { key, vel } => EventKind::KeyAftertouch { pitch: key.as_int(), value: vel.as_int() },
                        MidiMessage::Controller { controller, value } => EventKind::Controller { num: controller.as_int(), value: value.as_int() },
                        MidiMessage::ProgramChange { program } => EventKind::Program(program.as_int()),
                        MidiMessage::ChannelAftertouch { vel } => EventKind::Aftertouch(vel.as_int()),
                        MidiMessage::PitchBend { bend } => EventKind::Bender(bend.as_int()),
                    };
                    list.push((t, Event { start: 0, kind }));
                }
                _ => {}
            }
        }
        for ((ch, pitch), v) in open {
            for (s, vel) in v {
                chans.entry((ci, ch)).or_default().push((s, Event { start: 0, kind: EventKind::Note { pitch, vel, off_vel: 64, dur: (max_t - s).max(1) } }));
            }
        }
    }
    tsigs.sort_by_key(|x| x.0);
    tempos.sort_by_key(|x| x.0);
    let ts_changes: Vec<(Tick, TimeSig)> = if opts.accept_timesig { tsigs.clone() } else { vec![] };
    let bars = bars_from_ts(&ts_changes, max_t + 1, ppq, song.default_ts);
    let mut report = LoadReport { tracks_loaded: vec![], tempo_track: None, skipped_channels: 0 };

    // Tempo/time-sig track goes to the highest empty track (manual p.84/137).
    if (opts.accept_tempo && !tempos.is_empty()) || (opts.accept_timesig && !tsigs.is_empty()) {
        if let Some(slot) = song.highest_empty_track() {
            let evs: Vec<(Tick, Event)> = if opts.accept_tempo {
                tempos.iter().map(|(t, b)| (*t, Event { start: 0, kind: EventKind::Tempo(*b) })).collect()
            } else {
                vec![]
            };
            let mut tr = track_from_abs("Tempo/Meter".into(), 1, evs, &bars, ppq);
            while tr.measures.len() < bars.len() {
                tr.measures.push(Measure::empty(bars[tr.measures.len()]));
            }
            song.tracks[slot] = tr;
            if opts.accept_tempo && !tempos.is_empty() {
                song.tempo_track = Some(slot);
                if let Some((0, b)) = tempos.first() {
                    song.tempo = *b;
                }
            }
            report.tempo_track = Some(slot);
        }
    }
    let multi_ch: BTreeMap<usize, usize> = chans.keys().fold(BTreeMap::new(), |mut m, (ci, _)| {
        *m.entry(*ci).or_insert(0) += 1;
        m
    });
    for ((ci, ch), mut evs) in chans {
        if evs.is_empty() {
            continue;
        }
        if let Some(sx) = sysex.remove(&ci) {
            evs.extend(sx);
        }
        let Some(slot) = song.first_empty_track() else {
            report.skipped_channels += 1;
            continue;
        };
        let base = names.get(&ci).cloned().unwrap_or_default();
        let name = if base.is_empty() {
            format!("Track {} Ch{}", ci + 1, ch)
        } else if multi_ch.get(&ci).copied().unwrap_or(0) > 1 {
            format!("{} Ch{}", base, ch).chars().take(spg_core::NAME_LEN).collect()
        } else {
            base
        };
        song.tracks[slot] = track_from_abs(name, ch, evs, &bars, ppq);
        report.tracks_loaded.push(slot);
    }
    Ok(report)
}

fn included(song: &Song, i: usize, opts: &SaveOpts) -> bool {
    let t = &song.tracks[i];
    if !t.is_recorded() {
        return false;
    }
    if opts.use_playback_vars && !song.is_audible(i) {
        return false;
    }
    match opts.scope {
        SaveScope::All => true,
        SaveScope::Group(g) => t.group == Some(g),
        SaveScope::Single(s) => s == i,
        SaveScope::Tempo => song.tempo_track == Some(i),
    }
}

fn to_live(b: &[u8]) -> Option<TrackEventKind<'static>> {
    let st = *b.first()?;
    if st == 0xF0 {
        return None; // handled separately (needs owned data)
    }
    let ch = u4::new(st & 0x0F);
    let d1 = u7::new(*b.get(1).unwrap_or(&0) & 0x7F);
    let d2 = u7::new(*b.get(2).unwrap_or(&0) & 0x7F);
    let message = match st & 0xF0 {
        0x80 => MidiMessage::NoteOff { key: d1, vel: d2 },
        0x90 => MidiMessage::NoteOn { key: d1, vel: d2 },
        0xA0 => MidiMessage::Aftertouch { key: d1, vel: d2 },
        0xB0 => MidiMessage::Controller { controller: d1, value: d2 },
        0xC0 => MidiMessage::ProgramChange { program: d1 },
        0xD0 => MidiMessage::ChannelAftertouch { vel: d1 },
        0xE0 => MidiMessage::PitchBend { bend: midly::PitchBend(u14::new((d2.as_int() as u16) << 7 | d1.as_int() as u16)) },
        _ => return None,
    };
    Some(TrackEventKind::Midi { channel: ch, message })
}

/// Terse = notes, program changes, controllers 7/10/64 and bender only.
fn terse_ok(b: &[u8]) -> bool {
    match b[0] & 0xF0 {
        0x80 | 0x90 | 0xC0 | 0xE0 => true,
        0xB0 => matches!(b.get(1), Some(7) | Some(10) | Some(64)),
        _ => false,
    }
}

fn finish<'a>(mut evs: Vec<(Tick, TrackEventKind<'a>)>) -> Vec<TrackEvent<'a>> {
    evs.sort_by_key(|(t, _)| *t);
    let mut last = 0;
    let mut out: Vec<TrackEvent<'a>> = evs
        .into_iter()
        .map(|(t, k)| {
            let d = (t - last).max(0) as u32;
            last = t;
            TrackEvent { delta: u28::new(d), kind: k }
        })
        .collect();
    out.push(TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) });
    out
}

pub fn save(song: &Song, opts: SaveOpts) -> Result<Vec<u8>> {
    let ppq = song.ppq;
    // Owned buffers for names/sysex must outlive the Smf.
    let mut owned: Vec<Vec<u8>> = Vec::new();
    struct Pending {
        name: Option<usize>,
        evs: Vec<(Tick, Option<TrackEventKind<'static>>, Option<usize>)>,
    }
    let mut chunks: Vec<Pending> = Vec::new();

    // Conductor: tempo + time signatures.
    let mut cond = Pending { name: None, evs: vec![] };
    if opts.verbosity != Verbosity::MidiOnly {
        let map = spg_core::render::tempo_map(song);
        let us = |bpm: f64| u24::new((60_000_000.0 / bpm).round() as u32);
        cond.evs.push((0, Some(TrackEventKind::Meta(MetaMessage::Tempo(us(map.initial)))), None));
        for (t, b) in &map.changes {
            if *t > 0 {
                cond.evs.push((*t, Some(TrackEventKind::Meta(MetaMessage::Tempo(us(*b)))), None));
            }
        }
        // Time signatures from the ruler track.
        // Meters come from the bar-ruler track, else the longest track (tracks carry their own meters).
        let ruler = song.ruler_track(0).or_else(|| song.longest_track());
        let mut last: Option<TimeSig> = None;
        let mut t = 0;
        let bars: Vec<TimeSig> = match ruler {
            Some(r) => song.tracks[r].measures.iter().map(|m| m.ts).collect(),
            None => vec![song.default_ts],
        };
        for ts in bars {
            if last != Some(ts) {
                let d = ts.den.trailing_zeros() as u8;
                cond.evs.push((t, Some(TrackEventKind::Meta(MetaMessage::TimeSignature(ts.num, d, 24, 8))), None));
                last = Some(ts);
            }
            t += ts.bar_len(ppq);
        }
    }

    for i in 0..song.tracks.len() {
        if !included(song, i, &opts) {
            continue;
        }
        let src = &song.tracks[i];
        let neutral;
        let (render_song_ref, idx) = if opts.use_playback_vars {
            (song, i)
        } else {
            let mut s2 = song.clone();
            let t = &mut s2.tracks[i];
            t.transpose = 0;
            t.quant = None;
            t.offset = 0;
            t.vol_mode = spg_core::VolMode::Volume;
            neutral = s2;
            (&neutral, i)
        };
        let tl = render_track(render_song_ref, idx, true);
        let mut p = Pending { name: None, evs: vec![] };
        if opts.verbosity == Verbosity::Verbose && !src.name.is_empty() {
            owned.push(src.name.clone().into_bytes());
            p.name = Some(owned.len() - 1);
        }
        if opts.use_playback_vars {
            for m in &tl.init {
                p.evs.push((0, to_live(m.bytes()), None));
            }
        } else if let Some(pr) = src.program {
            p.evs.push((0, to_live(&[0xC0 | (src.channel - 1), pr]), None));
        }
        for e in &tl.events {
            let b = e.msg.bytes();
            if opts.verbosity == Verbosity::Terse && !terse_ok(b) {
                continue;
            }
            match &e.msg {
                Msg::Long(d) if d.first() == Some(&0xF0) => {
                    if opts.verbosity == Verbosity::Verbose {
                        owned.push(d[1..].to_vec());
                        p.evs.push((e.tick.max(0), None, Some(owned.len() - 1)));
                    }
                }
                _ => p.evs.push((e.tick.max(0), to_live(b), None)),
            }
        }
        chunks.push(p);
    }

    // Assemble.
    let mut tracks: Vec<Vec<TrackEvent>> = Vec::new();
    let resolve = |p: &Pending| -> Vec<(Tick, TrackEventKind<'_>)> {
        let mut v = Vec::new();
        if let Some(n) = p.name {
            v.push((0, TrackEventKind::Meta(MetaMessage::TrackName(&owned[n]))));
        }
        for (t, k, sx) in &p.evs {
            if let Some(k) = k {
                v.push((*t, *k));
            } else if let Some(i) = sx {
                v.push((*t, TrackEventKind::SysEx(&owned[*i])));
            }
        }
        v
    };
    if opts.smf_type == 0 {
        let mut all = resolve(&cond);
        for c in &chunks {
            all.extend(resolve(c));
        }
        tracks.push(finish(all));
    } else {
        tracks.push(finish(resolve(&cond)));
        for c in &chunks {
            tracks.push(finish(resolve(c)));
        }
    }
    let format = if opts.smf_type == 0 { Format::SingleTrack } else { Format::Parallel };
    let smf = Smf { header: Header::new(format, Timing::Metrical(u15::new(ppq))), tracks };
    let mut out = Vec::new();
    smf.write_std(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Song {
        let mut s = Song::new(16);
        s.tempo = 100;
        let t = &mut s.tracks[0];
        t.name = "Piano".into();
        t.channel = 3;
        t.program = Some(5);
        t.measures = vec![
            Measure { ts: TimeSig::new(3, 4), events: vec![Event::note(0, 60, 100, 96), Event::note(192, 64, 90, 192)] },
            Measure { ts: TimeSig::new(3, 4), events: vec![Event { start: 10, kind: EventKind::Controller { num: 7, value: 99 } }] },
        ];
        s
    }

    #[test]
    fn roundtrip_type1() {
        let s = demo();
        let bytes = save(&s, SaveOpts::default()).unwrap();
        let mut s2 = Song::new(16);
        let rep = load(&mut s2, &bytes, LoadOpts::default()).unwrap();
        assert_eq!(rep.tracks_loaded, vec![0]);
        let t = &s2.tracks[0];
        assert_eq!(t.name, "Piano");
        assert_eq!(t.channel, 3);
        assert_eq!(t.measures[0].ts, TimeSig::new(3, 4));
        let notes: Vec<_> = t.abs_events(192).into_iter().filter(|(_, e)| e.kind.is_note()).map(|(t, e)| (t, e.kind.clone())).collect();
        assert_eq!(notes[0], (0, EventKind::Note { pitch: 60, vel: 100, off_vel: 64, dur: 96 }));
        assert_eq!(notes[1].0, 192);
        assert_eq!(s2.tempo, 100);
        assert_eq!(s2.tempo_track, Some(15));
    }

    #[test]
    fn type0_splits_channels() {
        let mut s = demo();
        s.tracks[1] = s.tracks[0].clone();
        s.tracks[1].channel = 9;
        let bytes = save(&s, SaveOpts { smf_type: 0, ..Default::default() }).unwrap();
        let mut s2 = Song::new(16);
        let rep = load(&mut s2, &bytes, LoadOpts::default()).unwrap();
        assert_eq!(rep.tracks_loaded.len(), 2);
        assert_eq!(s2.tracks[1].channel, 9);
    }

    #[test]
    fn ppq_rescale() {
        let s = demo();
        let bytes = save(&s, SaveOpts::default()).unwrap();
        let mut s2 = Song::new(16);
        s2.ppq = 96;
        load(&mut s2, &bytes, LoadOpts::default()).unwrap();
        let e = s2.tracks[0].measures[0].events.iter().find(|e| matches!(e.kind, EventKind::Note { pitch: 64, .. })).unwrap();
        assert_eq!(e.start, 96);
    }
}
