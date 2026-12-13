//! Track-level operations (Main screen, Group/Arrange) and record commit.

use crate::model::{Event, EventKind, Measure, Song, Track};
use crate::time::{Tick, TimeSig};

/// A raw MIDI message captured during recording, with its song tick.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedMsg {
    pub tick: f64,
    pub bytes: Vec<u8>,
    /// 1-based input port it arrived on.
    pub port: u8,
}

/// Options that affect how recorded data is committed (Options window).
#[derive(Clone, Copy, Debug)]
pub struct RecordFilter {
    /// None = ALL.
    pub in_channel: Option<u8>,
    /// Bender filter: 0 = Ignored, 1 = No Press (everything but aftertouch), 2 = Recorded.
    pub bender: u8,
    pub velocity_offset: Option<i16>,
    pub auto_channel: bool,
}

impl Default for RecordFilter {
    fn default() -> Self {
        RecordFilter { in_channel: None, bender: 2, velocity_offset: None, auto_channel: true }
    }
}

/// Convert raw recorded messages into SpG events at absolute ticks.
/// Returns the events and the first channel seen (1-based).
pub fn pair_recording(msgs: &[RecordedMsg], filter: &RecordFilter, end_tick: Tick) -> (Vec<(Tick, Event)>, Option<u8>) {
    let mut out = Vec::new();
    // Open notes keyed by (channel, pitch): (start, vel)
    let mut open: std::collections::HashMap<(u8, u8), (Tick, u8)> = Default::default();
    let mut first_ch = None;
    for m in msgs {
        let b = &m.bytes;
        if b.is_empty() {
            continue;
        }
        let t = m.tick.round() as Tick;
        let st = b[0];
        if st >= 0xF0 {
            if st == 0xF0 {
                out.push((t, Event { start: 0, kind: EventKind::Raw(b.clone()) }));
            }
            continue;
        }
        let ch = (st & 0x0F) + 1;
        if let Some(c) = filter.in_channel {
            if c != ch {
                continue;
            }
        }
        first_ch.get_or_insert(ch);
        let d1 = b.get(1).copied().unwrap_or(0);
        let d2 = b.get(2).copied().unwrap_or(0);
        let kind = match st & 0xF0 {
            0x90 if d2 > 0 => {
                let mut v = d2 as i16;
                if let Some(o) = filter.velocity_offset {
                    v += o;
                }
                // Same pitch re-struck while held: close the old one.
                if let Some((s, vel)) = open.remove(&(ch, d1)) {
                    out.push((s, Event { start: 0, kind: EventKind::Note { pitch: d1, vel, off_vel: 64, dur: (t - s).max(1) } }));
                }
                open.insert((ch, d1), (t, v.clamp(1, 127) as u8));
                continue;
            }
            0x80 | 0x90 => {
                if let Some((s, vel)) = open.remove(&(ch, d1)) {
                    let off_vel = if st & 0xF0 == 0x80 { d2 } else { 64 };
                    out.push((s, Event { start: 0, kind: EventKind::Note { pitch: d1, vel, off_vel, dur: (t - s).max(1) } }));
                }
                continue;
            }
            0xA0 => {
                if filter.bender < 2 {
                    continue;
                }
                EventKind::KeyAftertouch { pitch: d1, value: d2 }
            }
            0xB0 => EventKind::Controller { num: d1, value: d2 },
            0xC0 => EventKind::Program(d1),
            0xD0 => {
                if filter.bender < 2 {
                    continue;
                }
                EventKind::Aftertouch(d1)
            }
            0xE0 => {
                if filter.bender == 0 {
                    continue;
                }
                EventKind::Bender((((d2 as i32) << 7 | d1 as i32) - 8192) as i16)
            }
            _ => continue,
        };
        out.push((t, Event { start: 0, kind }));
    }
    // Close hanging notes at the stop point.
    for ((_, pitch), (s, vel)) in open {
        out.push((s, Event { start: 0, kind: EventKind::Note { pitch, vel, off_vel: 64, dur: (end_tick - s).max(1) } }));
    }
    out.sort_by_key(|(t, _)| *t);
    (out, first_ch)
}

/// Commit a recording into a track (manual pp. 50, 62):
/// keeps measures before `from_bar`, erases everything from there on, and lays the
/// recorded events in new measures. The track is extended to at least `end_tick`.
pub fn commit_recording(
    song: &mut Song,
    track: usize,
    from_bar: usize,
    msgs: &[RecordedMsg],
    end_tick: Tick,
    filter: &RecordFilter,
    ts_for_new: TimeSig,
) {
    let ppq = song.ppq;
    let base = song.bar_start_on_track(track, from_bar);
    let (evs, ch) = pair_recording(msgs, filter, end_tick);
    let tr = &mut song.tracks[track];
    // Fill gap before the record point with empty measures.
    while tr.measures.len() < from_bar {
        tr.measures.push(Measure::empty(ts_for_new));
    }
    tr.measures.truncate(from_bar);
    let mut abs: Vec<(Tick, Event)> = tr.abs_events(ppq).into_iter().map(|(t, e)| (t, e.clone())).collect();
    // Lead-in data: notes up to a 16th early snap to the record point, earlier ones are dropped.
    let grace = ppq as Tick / 4;
    abs.extend(evs.into_iter().filter(|(t, _)| *t >= base - grace).map(|(t, e)| (t.max(base), e)));
    // Extend to cover the recorded time (whole measures).
    while tr.length(ppq) < end_tick.max(base + 1) {
        tr.measures.push(Measure::empty(ts_for_new));
    }
    tr.set_abs_events(abs, ppq, ts_for_new);
    if tr.name.is_empty() {
        tr.name = "New Track".into();
    }
    if filter.auto_channel {
        if let Some(c) = ch {
            tr.channel = c;
        }
    }
}

/// H_Multi commit (manual pp. 52–53).
/// * Fixed: data on port 1 goes to the block track whose channel matches.
/// * Float: each new (port, channel) gets the next block track, first come first served
///   (max 16); data from port 2 gets " (p2)" appended to the track name.
/// Returns the tracks that received data.
#[allow(clippy::too_many_arguments)]
pub fn commit_multi(
    song: &mut Song,
    block: &[usize],
    fixed: bool,
    from_bar: usize,
    msgs: &[RecordedMsg],
    end_tick: Tick,
    filter: &RecordFilter,
    ts_for_new: TimeSig,
) -> Vec<usize> {
    let mut routes: Vec<((u8, u8), usize)> = Vec::new();
    let chan_of = |m: &RecordedMsg| m.bytes.first().filter(|b| **b < 0xF0).map(|b| (b & 0x0F) + 1);
    if fixed {
        for &t in block {
            routes.push(((1, song.tracks[t].channel), t));
        }
    } else {
        let mut free = block.iter().copied();
        for m in msgs {
            let Some(ch) = chan_of(m) else { continue };
            let key = (m.port, ch);
            if routes.iter().any(|(k, _)| *k == key) {
                continue;
            }
            if routes.len() >= 16 {
                continue;
            }
            if let Some(t) = free.next() {
                routes.push((key, t));
            }
        }
    }
    let mut used = Vec::new();
    for ((port, ch), t) in routes {
        let sub: Vec<RecordedMsg> = msgs.iter().filter(|m| m.port == port && chan_of(m) == Some(ch)).cloned().collect();
        if sub.is_empty() {
            continue;
        }
        let f = RecordFilter { auto_channel: false, in_channel: None, ..*filter };
        commit_recording(song, t, from_bar, &sub, end_tick, &f, ts_for_new);
        let tr = &mut song.tracks[t];
        tr.channel = ch;
        if !fixed && port == 2 && !tr.name.ends_with("(p2)") {
            let base: String = tr.name.chars().take(crate::model::NAME_LEN - 5).collect();
            tr.name = format!("{base} (p2)");
        }
        used.push(t);
    }
    used
}

/// Main "Delete" (manual p.41). `keep` = /KEEP option (keep Main settings).
pub fn delete_track(song: &mut Song, idx: usize, keep: bool) {
    if keep {
        song.tracks[idx].clear_data();
        song.tracks[idx].name.clear();
    } else {
        song.tracks[idx] = Track::default();
    }
    if song.solo == Some(idx) {
        song.solo = None;
    }
}

pub fn delete_all(song: &mut Song) {
    for t in &mut song.tracks {
        *t = Track::default();
    }
    song.solo = None;
    song.saved_mutes = None;
}

fn is_empty_slot(t: &Track) -> bool {
    !t.is_recorded() && t.name.is_empty()
}

/// Backup: copy to an empty track. Errors if the destination is used.
pub fn backup_track(song: &mut Song, src: usize, dst: usize) -> Result<(), &'static str> {
    if dst >= song.tracks.len() {
        return Err("Invalid track");
    }
    if !is_empty_slot(&song.tracks[dst]) {
        return Err("Destination track is not empty");
    }
    song.tracks[dst] = song.tracks[src].clone();
    Ok(())
}

/// Jump: move a track to an empty slot.
pub fn jump_track(song: &mut Song, src: usize, dst: usize) -> Result<(), &'static str> {
    if src == dst {
        return Ok(());
    }
    backup_track(song, src, dst)?;
    song.tracks[src] = Track::default();
    remap_track_refs(song, |i| if i == src { Some(dst) } else { Some(i) });
    Ok(())
}

fn remap_track_refs(song: &mut Song, f: impl Fn(usize) -> Option<usize>) {
    song.tempo_track = song.tempo_track.and_then(&f);
    song.solo = song.solo.and_then(&f);
}

/// Open: insert a blank track at idx; tracks below move down (last slot must be empty).
pub fn open_track(song: &mut Song, idx: usize) -> Result<(), &'static str> {
    let n = song.tracks.len();
    if !is_empty_slot(&song.tracks[n - 1]) {
        return Err("Last track is in use");
    }
    song.tracks.pop();
    song.tracks.insert(idx, Track::default());
    remap_track_refs(song, |i| Some(if i >= idx { i + 1 } else { i }));
    Ok(())
}

/// Close: remove a blank track; tracks below move up.
pub fn close_track(song: &mut Song, idx: usize) -> Result<(), &'static str> {
    if !is_empty_slot(&song.tracks[idx]) {
        return Err("Track is not empty");
    }
    song.tracks.remove(idx);
    song.tracks.push(Track::default());
    remap_track_refs(song, |i| Some(if i > idx { i - 1 } else { i }));
    Ok(())
}

/// Hide: move to the highest empty track, mute it and clear its group.
pub fn hide_track(song: &mut Song, idx: usize) -> Result<usize, &'static str> {
    let dst = song.highest_empty_track().filter(|&d| d > idx).ok_or("No empty track")?;
    jump_track(song, idx, dst)?;
    song.tracks[dst].muted = true;
    song.tracks[dst].group = None;
    Ok(dst)
}

/// GSort: sort tracks by group letter (unassigned last), optionally inserting a blank between groups.
pub fn gsort(song: &mut Song, blanks: bool) {
    let n = song.tracks.len();
    let mut used: Vec<Track> = song.tracks.drain(..).filter(|t| !is_empty_slot(t)).collect();
    used.sort_by_key(|t| t.group.map(|c| c as u32).unwrap_or(u32::MAX));
    let mut out = Vec::new();
    let mut last: Option<Option<char>> = None;
    for t in used {
        if blanks {
            if let Some(g) = last {
                if g != t.group {
                    out.push(Track::default());
                }
            }
        }
        last = Some(t.group);
        out.push(t);
    }
    out.resize(n.max(out.len()), Track::default());
    song.tracks = out;
    song.solo = None;
    song.tempo_track = None;
}

fn group_matches(t: &Track, g: char) -> bool {
    if g == '*' {
        t.group.is_some()
    } else {
        t.group == Some(g)
    }
}

pub fn group_mute(song: &mut Song, g: char, mute: bool) {
    for t in &mut song.tracks {
        if group_matches(t, g) {
            t.muted = mute;
        }
    }
}

pub fn group_solo(song: &mut Song, g: char) {
    if song.saved_mutes.is_none() {
        song.saved_mutes = Some(song.tracks.iter().map(|t| t.muted).collect());
    }
    for t in &mut song.tracks {
        t.muted = !group_matches(t, g);
    }
}

pub fn group_end_solo(song: &mut Song) {
    if let Some(saved) = song.saved_mutes.take() {
        for (t, m) in song.tracks.iter_mut().zip(saved) {
            t.muted = m;
        }
    }
}

pub fn group_rename(song: &mut Song, from: char, to: char) {
    for t in &mut song.tracks {
        if t.group == Some(from) {
            t.group = Some(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rm(t: f64, b: &[u8]) -> RecordedMsg {
        RecordedMsg { tick: t, bytes: b.to_vec(), port: 1 }
    }

    #[test]
    fn pairs_notes() {
        let msgs = vec![rm(0.0, &[0x92, 60, 100]), rm(10.4, &[0x92, 64, 90]), rm(96.0, &[0x82, 60, 30]), rm(100.0, &[0x92, 64, 0])];
        let (ev, ch) = pair_recording(&msgs, &RecordFilter::default(), 200);
        assert_eq!(ch, Some(3));
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].1.kind, EventKind::Note { pitch: 60, vel: 100, off_vel: 30, dur: 96 });
        assert_eq!(ev[1].0, 10);
        assert_eq!(ev[1].1.kind, EventKind::Note { pitch: 64, vel: 90, off_vel: 64, dur: 90 });
    }

    #[test]
    fn commit_main_record() {
        let mut s = Song::new(4);
        let msgs = vec![rm(800.0, &[0x90, 60, 100]), rm(900.0, &[0x80, 60, 0])];
        commit_recording(&mut s, 0, 0, &msgs, 1000, &RecordFilter::default(), TimeSig::new(4, 4));
        let t = &s.tracks[0];
        assert_eq!(t.measures.len(), 2);
        assert_eq!(t.measures[1].events[0].start, 32);
        assert_eq!(t.name, "New Track");
    }

    #[test]
    fn multi_float_and_fixed() {
        let mut s = Song::new(4);
        let msgs = vec![
            RecordedMsg { tick: 0.0, bytes: vec![0x93, 60, 100], port: 1 },
            RecordedMsg { tick: 0.0, bytes: vec![0x90, 40, 100], port: 2 },
            RecordedMsg { tick: 10.0, bytes: vec![0x83, 60, 0], port: 1 },
            RecordedMsg { tick: 10.0, bytes: vec![0x80, 40, 0], port: 2 },
        ];
        let used = commit_multi(&mut s, &[1, 2, 3], false, 0, &msgs, 100, &RecordFilter::default(), TimeSig::new(4, 4));
        assert_eq!(used, vec![1, 2]);
        assert_eq!(s.tracks[1].channel, 4);
        assert!(s.tracks[2].name.ends_with("(p2)"));
        let mut s = Song::new(4);
        s.tracks[2].channel = 4;
        let used = commit_multi(&mut s, &[1, 2], true, 0, &msgs, 100, &RecordFilter::default(), TimeSig::new(4, 4));
        assert_eq!(used, vec![2]);
    }

    #[test]
    fn jump_and_close() {
        let mut s = Song::new(4);
        s.tracks[0].name = "A".into();
        s.tracks[0].measures.push(Measure::default());
        jump_track(&mut s, 0, 2).unwrap();
        assert_eq!(s.tracks[2].name, "A");
        close_track(&mut s, 0).unwrap();
        assert_eq!(s.tracks[1].name, "A");
        assert!(backup_track(&mut s, 1, 1).is_err());
    }
}
