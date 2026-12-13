//! Measure-level editing: View-screen buffer commands, Ins/Del/Backspace, Block Moves,
//! Tempo Track window, punch-in (manual pp. 61–84, 175–176).

use crate::model::{Event, EventKind, Measure, Song, Track};
use crate::ops::{pair_recording, RecordFilter, RecordedMsg};
use crate::time::{Tick, TimeSig};

/// Time signature to use for new bars at `bar` on a track: that bar's (or the last one's) meter.
pub fn ts_at(song: &Song, track: usize, bar: usize) -> TimeSig {
    let t = &song.tracks[track];
    t.measures.get(bar).or(t.measures.last()).map(|m| m.ts).unwrap_or(song.default_ts)
}

fn pad_to(tr: &mut Track, len: usize, ts: TimeSig) {
    while tr.measures.len() < len {
        tr.measures.push(Measure::empty(ts));
    }
}

/// Copy bars a..=b (clamped to the track).
pub fn copy_bars(tr: &Track, a: usize, b: usize) -> Vec<Measure> {
    if a >= tr.measures.len() {
        return Vec::new();
    }
    tr.measures[a..=b.min(tr.measures.len() - 1)].to_vec()
}

/// Delete bars a..=b; later bars shift left. Returns the removed bars.
pub fn delete_bars(tr: &mut Track, a: usize, b: usize) -> Vec<Measure> {
    if a >= tr.measures.len() {
        return Vec::new();
    }
    let b = b.min(tr.measures.len() - 1);
    tr.measures.drain(a..=b).collect()
}

/// Zap: copy bars a..=b and leave empty bars (same meters) behind.
pub fn zap_bars(tr: &mut Track, a: usize, b: usize) -> Vec<Measure> {
    let out = copy_bars(tr, a, b);
    for m in tr.measures.iter_mut().skip(a).take(out.len()) {
        m.events.clear();
    }
    out
}

/// Insert `bars` × `times` at `at`, shifting later bars right. Pads with empty bars if
/// `at` is past the end.
pub fn insert_bars(tr: &mut Track, at: usize, bars: &[Measure], times: usize, pad_ts: TimeSig) {
    pad_to(tr, at, pad_ts);
    let mut ins = Vec::with_capacity(bars.len() * times);
    for _ in 0..times {
        ins.extend_from_slice(bars);
    }
    tr.measures.splice(at..at, ins);
}

/// Replace bars starting at `at` with `bars` (extends the track if needed).
pub fn replace_bars(tr: &mut Track, at: usize, bars: &[Measure], pad_ts: TimeSig) {
    pad_to(tr, at + bars.len(), pad_ts);
    for (i, m) in bars.iter().enumerate() {
        tr.measures[at + i] = m.clone();
    }
}

/// Add `n` blank bars of meter `ts` at `at`.
pub fn add_blank(tr: &mut Track, at: usize, n: usize, ts: TimeSig, pad_ts: TimeSig) {
    insert_bars(tr, at, &vec![Measure::empty(ts); n], 1, pad_ts);
}

/// [Ins] in View: insert one empty bar at the cursor; past the end, fill up to the cursor.
pub fn ins_key(song: &mut Song, track: usize, bar: usize) {
    let ts = ts_at(song, track, bar);
    let dts = song.default_ts;
    let tr = &mut song.tracks[track];
    if bar >= tr.measures.len() {
        pad_to(tr, bar + 1, if tr.measures.is_empty() { dts } else { ts });
    } else {
        tr.measures.insert(bar, Measure::empty(ts));
    }
}

/// [Del]: remove the bar at the cursor.
pub fn del_key(tr: &mut Track, bar: usize) {
    if bar < tr.measures.len() {
        tr.measures.remove(bar);
    }
}

/// A rectangle of tracks × bars (inclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub t0: usize,
    pub t1: usize,
    pub b0: usize,
    pub b1: usize,
}

impl Rect {
    pub fn from_corners(a: (usize, usize), b: (usize, usize)) -> Self {
        Rect { t0: a.0.min(b.0), t1: a.0.max(b.0), b0: a.1.min(b.1), b1: a.1.max(b.1) }
    }
    pub fn tracks(&self) -> std::ops::RangeInclusive<usize> {
        self.t0..=self.t1
    }
    pub fn nbars(&self) -> usize {
        self.b1 - self.b0 + 1
    }
    pub fn contains(&self, t: usize, b: usize) -> bool {
        (self.t0..=self.t1).contains(&t) && (self.b0..=self.b1).contains(&b)
    }
}

fn block_source(song: &Song, r: Rect) -> Vec<Vec<Measure>> {
    r.tracks()
        .map(|t| {
            let tr = &song.tracks[t];
            // Pad short tracks so block shapes stay rectangular.
            let mut v = copy_bars(tr, r.b0, r.b1);
            let ts = ts_at(song, t, r.b0);
            while v.len() < r.nbars() {
                v.push(Measure::empty(ts));
            }
            v
        })
        .collect()
}

/// Block Copy: insert the source rectangle `times` times at (dst_track, dst_bar); data moves right.
pub fn block_copy(song: &mut Song, r: Rect, dst_track: usize, dst_bar: usize, times: usize) {
    let src = block_source(song, r);
    for (i, bars) in src.iter().enumerate() {
        let t = dst_track + i;
        if t >= song.tracks.len() {
            break;
        }
        let pts = ts_at(song, t, dst_bar);
        insert_bars(&mut song.tracks[t], dst_bar, bars, times, pts);
    }
}

/// Block Replace: the source rectangle overwrites the target.
pub fn block_replace(song: &mut Song, r: Rect, dst_track: usize, dst_bar: usize) {
    let src = block_source(song, r);
    for (i, bars) in src.iter().enumerate() {
        let t = dst_track + i;
        if t >= song.tracks.len() {
            break;
        }
        let pts = ts_at(song, t, dst_bar);
        replace_bars(&mut song.tracks[t], dst_bar, bars, pts);
    }
}

pub fn block_delete(song: &mut Song, r: Rect) {
    for t in r.tracks() {
        delete_bars(&mut song.tracks[t], r.b0, r.b1);
    }
}

pub fn block_zap(song: &mut Song, r: Rect) {
    for t in r.tracks() {
        zap_bars(&mut song.tracks[t], r.b0, r.b1);
    }
}

/// Block Insert: empty bars (meter `ts`) in a range of tracks.
pub fn block_insert(song: &mut Song, r: Rect, ts: TimeSig) {
    for t in r.tracks() {
        let pts = ts_at(song, t, r.b0);
        add_blank(&mut song.tracks[t], r.b0, r.nbars(), ts, pts);
    }
}

// ---------------- Tempo track window ----------------

/// Tempo change at the start of a bar (if any).
pub fn tempo_at_bar(tr: &Track, bar: usize) -> Option<u16> {
    tr.measures.get(bar)?.events.iter().find_map(|e| match e.kind {
        EventKind::Tempo(b) if e.start == 0 => Some(b),
        _ => None,
    })
}

/// Effective tempo at a bar on the tempo track (last change at or before it).
pub fn tempo_in_effect(song: &Song, tr: &Track, bar: usize) -> u16 {
    let mut cur = song.tempo;
    for m in tr.measures.iter().take(bar + 1) {
        for e in &m.events {
            if let EventKind::Tempo(b) = e.kind {
                cur = b;
            }
        }
    }
    cur
}

/// Insert or replace a tempo change at the start of `bar` (does not lengthen the track).
pub fn set_tempo_at_bar(song: &mut Song, track: usize, bar: usize, bpm: u16) {
    let ts = ts_at(song, track, bar);
    let tr = &mut song.tracks[track];
    pad_to(tr, bar + 1, ts);
    let m = &mut tr.measures[bar];
    m.events.retain(|e| !(matches!(e.kind, EventKind::Tempo(_)) && e.start == 0));
    m.events.insert(0, Event { start: 0, kind: EventKind::Tempo(bpm) });
}

pub fn delete_tempo_at_bar(tr: &mut Track, bar: usize) -> bool {
    let Some(m) = tr.measures.get_mut(bar) else { return false };
    let n = m.events.len();
    m.events.retain(|e| !(matches!(e.kind, EventKind::Tempo(_)) && e.start == 0));
    n != m.events.len()
}

pub fn remove_all_tempos(tr: &mut Track) {
    for m in &mut tr.measures {
        m.events.retain(|e| !matches!(e.kind, EventKind::Tempo(_)));
    }
}

// ---------------- Punch-in ----------------

/// Build the NEW take: `track` with notes/events starting in [in_bar, out_bar) replaced by
/// the recorded data that falls in that range (manual p.176).
pub fn punch_take(song: &Song, track: usize, in_bar: usize, out_bar: usize, msgs: &[RecordedMsg], filter: &RecordFilter) -> Track {
    let ppq = song.ppq;
    let mut tr = song.tracks[track].clone();
    let a = tr.measure_start(in_bar, ppq);
    let b = tr.measure_start(out_bar.min(tr.measures.len()), ppq);
    let (evs, _) = pair_recording(msgs, filter, b);
    let mut abs: Vec<(Tick, Event)> = tr
        .abs_events(ppq)
        .into_iter()
        .filter(|(t, _)| *t < a || *t >= b)
        .map(|(t, e)| (t, e.clone()))
        .collect();
    for (t, mut e) in evs.into_iter().filter(|(t, _)| *t >= a && *t < b) {
        if let EventKind::Note { dur, .. } = &mut e.kind {
            *dur = (*dur).min(b - t).max(1);
        }
        abs.push((t, e));
    }
    let ts = ts_at(song, track, in_bar);
    tr.set_abs_events(abs, ppq, ts);
    tr
}

// ---------------- Check Bar Sync ----------------

/// First bar (0-based) where recorded tracks disagree in meter (Shift-F7).
pub fn check_bar_sync(song: &Song) -> Option<usize> {
    let tracks: Vec<&Track> = song.tracks.iter().filter(|t| t.is_recorded()).collect();
    let max = tracks.iter().map(|t| t.measures.len()).max().unwrap_or(0);
    (0..max).find(|&b| {
        let mut ts = tracks.iter().filter_map(|t| t.measures.get(b).map(|m| m.ts));
        let first = ts.next();
        ts.any(|x| Some(x) != first)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(n: usize) -> Track {
        let mut t = Track::default();
        for i in 0..n {
            t.measures.push(Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(0, 60 + i as u8, 100, 96)] });
        }
        t
    }

    fn pitches(t: &Track) -> Vec<u8> {
        t.measures
            .iter()
            .map(|m| match m.events.first().map(|e| &e.kind) {
                Some(EventKind::Note { pitch, .. }) => *pitch,
                _ => 0,
            })
            .collect()
    }

    #[test]
    fn buffer_ops() {
        let mut t = track(5);
        let buf = delete_bars(&mut t, 1, 2);
        assert_eq!(pitches(&t), vec![60, 63, 64]);
        insert_bars(&mut t, 3, &buf, 2, TimeSig::new(4, 4));
        assert_eq!(pitches(&t), vec![60, 63, 64, 61, 62, 61, 62]);
        let z = zap_bars(&mut t, 0, 0);
        assert_eq!(z.len(), 1);
        assert_eq!(pitches(&t)[0], 0);
        assert_eq!(t.measures.len(), 7);
        replace_bars(&mut t, 6, &buf, TimeSig::new(4, 4));
        assert_eq!(pitches(&t), vec![0, 63, 64, 61, 62, 61, 61, 62]);
    }

    #[test]
    fn ins_past_end_fills() {
        let mut s = Song::new(1);
        s.tracks[0] = track(2);
        ins_key(&mut s, 0, 5);
        assert_eq!(s.tracks[0].measures.len(), 6);
        ins_key(&mut s, 0, 0);
        assert_eq!(pitches(&s.tracks[0])[..3], [0, 60, 61]);
    }

    #[test]
    fn block_copy_inserts() {
        let mut s = Song::new(4);
        s.tracks[0] = track(3);
        s.tracks[1] = track(1);
        block_copy(&mut s, Rect::from_corners((0, 0), (1, 1)), 2, 0, 2);
        assert_eq!(pitches(&s.tracks[2]), vec![60, 61, 60, 61]);
        assert_eq!(s.tracks[3].measures.len(), 4); // padded source
        block_delete(&mut s, Rect::from_corners((0, 0), (0, 0)));
        assert_eq!(pitches(&s.tracks[0]), vec![61, 62]);
    }

    #[test]
    fn tempo_track_ops() {
        let mut s = Song::new(2);
        s.tempo = 100;
        set_tempo_at_bar(&mut s, 1, 3, 140);
        assert_eq!(s.tracks[1].measures.len(), 4);
        assert_eq!(tempo_at_bar(&s.tracks[1], 3), Some(140));
        assert_eq!(tempo_in_effect(&s, &s.tracks[1], 2), 100);
        assert_eq!(tempo_in_effect(&s, &s.tracks[1], 5), 140);
        assert!(delete_tempo_at_bar(&mut s.tracks[1], 3));
    }

    #[test]
    fn punch_replaces_only_range() {
        let mut s = Song::new(1);
        s.tracks[0] = track(4);
        let msgs = vec![
            RecordedMsg { tick: 800.0, bytes: vec![0x90, 70, 100], port: 1 },
            RecordedMsg { tick: 900.0, bytes: vec![0x80, 70, 0], port: 1 },
            RecordedMsg { tick: 1700.0, bytes: vec![0x90, 72, 100], port: 1 }, // outside (bar 3)
        ];
        let t = punch_take(&s, 0, 1, 2, &msgs, &RecordFilter::default());
        assert_eq!(pitches(&t), vec![60, 70, 62, 63]);
    }

    #[test]
    fn bar_sync() {
        let mut s = Song::new(2);
        s.tracks[0] = track(3);
        s.tracks[1] = track(3);
        assert_eq!(check_bar_sync(&s), None);
        s.tracks[1].measures[2].ts = TimeSig::new(3, 4);
        assert_eq!(check_bar_sync(&s), Some(2));
    }
}
