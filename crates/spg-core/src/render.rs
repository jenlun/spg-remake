//! Flatten a song into per-track MIDI timelines for playback.
//!
//! Playback-time variables (Trans, Quant, Offset, Vol-as-velocity) are applied here,
//! non-destructively, exactly like SpG's Main-screen columns (manual pp. 43–49).

use crate::model::{EventKind, Song, Track, VolMode};
use crate::time::Tick;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    Short { len: u8, data: [u8; 3] },
    Long(Arc<Vec<u8>>),
}

impl Msg {
    pub fn short2(a: u8, b: u8) -> Self {
        Msg::Short { len: 2, data: [a, b, 0] }
    }
    pub fn short3(a: u8, b: u8, c: u8) -> Self {
        Msg::Short { len: 3, data: [a, b, c] }
    }
    pub fn bytes(&self) -> &[u8] {
        match self {
            Msg::Short { len, data } => &data[..*len as usize],
            Msg::Long(v) => v,
        }
    }
    pub fn status(&self) -> u8 {
        self.bytes().first().copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedMsg {
    pub tick: Tick,
    pub msg: Msg,
}

#[derive(Clone, Debug)]
pub struct TrackTimeline {
    pub track: usize,
    /// 1-based port.
    pub port: u8,
    /// Sorted by tick. Note-offs are included. Ticks are relative to track start (0 = bar 1),
    /// after offset has been applied (may be negative).
    pub events: Vec<TimedMsg>,
    /// Loop length (track length) in ticks.
    pub length: Tick,
    pub looped: bool,
    /// Messages sent when playback starts (program, volume, pan).
    pub init: Vec<Msg>,
}

/// Tempo map: piecewise-constant BPM over ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    pub ppq: u16,
    pub initial: f64,
    /// (tick, bpm) sorted by tick.
    pub changes: Vec<(Tick, f64)>,
    pub loop_len: Option<Tick>,
}

impl TempoMap {
    pub fn constant(ppq: u16, bpm: f64) -> Self {
        TempoMap { ppq, initial: bpm, changes: Vec::new(), loop_len: None }
    }

    pub fn bpm_at(&self, t: Tick) -> f64 {
        let t = match self.loop_len {
            Some(l) if l > 0 && t >= 0 => t % l,
            _ => t,
        };
        let mut bpm = self.initial;
        for &(ct, b) in &self.changes {
            if ct > t {
                break;
            }
            bpm = b;
        }
        bpm
    }

    /// Next tempo change strictly after `t` (accounts for looping).
    pub fn next_change_after(&self, t: Tick) -> Option<Tick> {
        match self.loop_len {
            Some(l) if l > 0 && t >= 0 => {
                let base = t - t % l;
                let local = t % l;
                self.changes
                    .iter()
                    .find(|(ct, _)| *ct > local)
                    .map(|(ct, _)| base + ct)
                    .or_else(|| self.changes.first().map(|(ct, _)| base + l + ct))
            }
            _ => self.changes.iter().find(|(ct, _)| *ct > t).map(|(ct, _)| *ct),
        }
    }

    pub fn secs_per_tick(&self, bpm: f64) -> f64 {
        60.0 / (bpm * self.ppq as f64)
    }

    /// Seconds elapsed between tick 0 and `t` (t >= 0; negative ticks use initial tempo).
    pub fn tick_to_secs(&self, t: Tick) -> f64 {
        if t <= 0 {
            return t as f64 * self.secs_per_tick(self.initial);
        }
        let mut secs = 0.0;
        let mut cur = 0;
        let mut bpm = self.bpm_at(0);
        while cur < t {
            let next = self.next_change_after(cur).unwrap_or(Tick::MAX).min(t);
            secs += (next - cur) as f64 * self.secs_per_tick(bpm);
            cur = next;
            bpm = self.bpm_at(cur);
        }
        secs
    }

    pub fn secs_to_tick(&self, s: f64) -> f64 {
        if s <= 0.0 {
            return s / self.secs_per_tick(self.initial);
        }
        let mut secs = 0.0;
        let mut cur: Tick = 0;
        loop {
            let bpm = self.bpm_at(cur);
            let spt = self.secs_per_tick(bpm);
            let next = self.next_change_after(cur);
            match next {
                Some(n) if secs + (n - cur) as f64 * spt < s => {
                    secs += (n - cur) as f64 * spt;
                    cur = n;
                }
                _ => return cur as f64 + (s - secs) / spt,
            }
        }
    }
}

pub fn tempo_map(song: &Song) -> TempoMap {
    let mut map = TempoMap::constant(song.ppq, song.tempo as f64);
    if let Some(ti) = song.tempo_track.filter(|_| song.tempo_track_on) {
        if let Some(tr) = song.tracks.get(ti) {
            for (t, e) in tr.abs_events(song.ppq) {
                if let EventKind::Tempo(b) = e.kind {
                    if t == 0 {
                        map.initial = b as f64;
                    }
                    map.changes.push((t, b as f64));
                }
            }
            if tr.looped && tr.is_recorded() {
                map.loop_len = Some(tr.length(song.ppq));
            }
        }
    }
    map
}

fn quantize(t: Tick, q: Tick) -> Tick {
    if q <= 1 {
        return t;
    }
    ((t + q / 2).div_euclid(q)) * q
}

fn clamp7(v: i32) -> u8 {
    v.clamp(0, 127) as u8
}

/// Initial messages for a track (Prg, Vol, Pan) — manual p.47–49.
pub fn init_msgs(tr: &Track) -> Vec<Msg> {
    let ch = (tr.channel.clamp(1, 16) - 1) as u8;
    let mut v = Vec::new();
    if let Some(p) = tr.program {
        v.push(Msg::short2(0xC0 | ch, p & 0x7F));
    }
    if tr.vol_mode == VolMode::Volume {
        if let Some(vol) = tr.vol {
            v.push(Msg::short3(0xB0 | ch, 7, clamp7(vol as i32)));
        }
    }
    if let Some(p) = tr.pan {
        v.push(Msg::short3(0xB0 | ch, 10, clamp7(p as i32 + 64)));
    }
    v
}

/// Render one track. `include_programs`: embedded program changes (Options "Prgrms").
pub fn render_track(song: &Song, idx: usize, include_programs: bool) -> TrackTimeline {
    let tr = &song.tracks[idx];
    let ppq = song.ppq;
    let ch = (tr.channel.clamp(1, 16) - 1) as u8;
    let q = tr.quant.map(|u| u.clicks(ppq)).unwrap_or(0);
    let vel_off = if tr.vol_mode == VolMode::Velocity { tr.vol.unwrap_or(0) as i32 } else { 0 };
    let is_tempo_track = song.tempo_track == Some(idx);
    let mut out = Vec::new();
    for (t, e) in tr.abs_events(ppq) {
        let t = t + tr.offset;
        match &e.kind {
            EventKind::Note { pitch, vel, off_vel, dur } => {
                if is_tempo_track {
                    continue; // "The notes in the Tempo Track will not play."
                }
                let p = *pitch as i32 + tr.transpose as i32;
                if !(0..128).contains(&p) {
                    continue;
                }
                let start = quantize(t, q);
                let v = (*vel as i32 + vel_off).clamp(1, 127) as u8;
                out.push(TimedMsg { tick: start, msg: Msg::short3(0x90 | ch, p as u8, v) });
                out.push(TimedMsg {
                    tick: start + (*dur).max(1),
                    msg: Msg::short3(0x80 | ch, p as u8, *off_vel & 0x7F),
                });
            }
            EventKind::Program(p) => {
                if include_programs {
                    out.push(TimedMsg { tick: t, msg: Msg::short2(0xC0 | ch, *p) })
                }
            }
            EventKind::Aftertouch(v) => out.push(TimedMsg { tick: t, msg: Msg::short2(0xD0 | ch, *v) }),
            EventKind::Bender(b) => {
                let v = (*b as i32 + 8192).clamp(0, 16383) as u16;
                out.push(TimedMsg { tick: t, msg: Msg::short3(0xE0 | ch, (v & 0x7F) as u8, (v >> 7) as u8) })
            }
            EventKind::KeyAftertouch { pitch, value } => {
                let p = *pitch as i32 + tr.transpose as i32;
                if (0..128).contains(&p) {
                    out.push(TimedMsg { tick: t, msg: Msg::short3(0xA0 | ch, p as u8, *value) })
                }
            }
            EventKind::Controller { num, value } => {
                out.push(TimedMsg { tick: t, msg: Msg::short3(0xB0 | ch, *num, *value) })
            }
            EventKind::Tempo(_) => {}
            EventKind::Raw(d) => out.push(TimedMsg { tick: t, msg: Msg::Long(Arc::new(d.clone())) }),
        }
    }
    // Stable sort; note-offs before note-ons at equal ticks to avoid cutting retriggers.
    out.sort_by_key(|m| (m.tick, if m.msg.status() & 0xF0 == 0x80 { 0 } else { 1 }));
    TrackTimeline {
        track: idx,
        port: tr.port,
        events: out,
        length: tr.length(ppq),
        looped: tr.looped,
        init: init_msgs(tr),
    }
}

/// Render all recorded tracks (audibility is decided at play time by the engine).
pub fn render_song(song: &Song, include_programs: bool) -> Vec<TrackTimeline> {
    (0..song.tracks.len())
        .filter(|&i| song.tracks[i].is_recorded())
        .map(|i| render_track(song, i, include_programs))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Event, Measure};
    use crate::time::{TimeSig, Unit};

    fn song_with_note(start: Tick) -> Song {
        let mut s = Song::new(2);
        s.tracks[0].measures.push(Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(start, 60, 100, 96)] });
        s
    }

    #[test]
    fn transpose_quant_offset() {
        let mut s = song_with_note(50);
        s.tracks[0].transpose = 12;
        s.tracks[0].quant = Some(Unit::N4);
        s.tracks[0].offset = 10;
        let tl = render_track(&s, 0, true);
        // 50 + 10 = 60 -> quantized to nearest quarter (0).
        assert_eq!(tl.events[0], TimedMsg { tick: 0, msg: Msg::short3(0x90, 72, 100) });
        assert_eq!(tl.events[1].tick, 96);
    }

    #[test]
    fn velocity_scale() {
        let mut s = song_with_note(0);
        s.tracks[0].vol_mode = VolMode::Velocity;
        s.tracks[0].vol = Some(40);
        let tl = render_track(&s, 0, true);
        assert_eq!(tl.events[0].msg, Msg::short3(0x90, 60, 127));
        assert!(tl.init.is_empty());
    }

    #[test]
    fn tempo_map_conversion() {
        let mut m = TempoMap::constant(192, 120.0);
        // 120 bpm: one quarter = 0.5s.
        assert!((m.tick_to_secs(192) - 0.5).abs() < 1e-9);
        m.changes.push((192, 60.0));
        assert!((m.tick_to_secs(384) - 1.5).abs() < 1e-9);
        assert!((m.secs_to_tick(1.5) - 384.0).abs() < 1e-6);
        assert!((m.secs_to_tick(0.25) - 96.0).abs() < 1e-6);
    }
}
