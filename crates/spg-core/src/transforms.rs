//! Transforms (manual pp. 95–127). All transforms work on an [`XRange`]: a rectangle of
//! tracks × bars, optionally narrowed by start/end offsets (quarters:clicks) inside the
//! first and last bar. Split, Merge and ReBar use only the first track of the range.

use crate::edit::fix_overlaps;
use crate::model::{Event, EventClass, EventKind, KeySig, Measure, Song, Track};
use crate::time::{Tick, TimeSig, Unit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XRange {
    pub t0: usize,
    pub t1: usize,
    pub b0: usize,
    pub b1: usize,
    /// Offset into bar b0 (None = bar start).
    pub start: Option<Tick>,
    /// Offset into bar b1 where the range ends (None = end of bar).
    pub end: Option<Tick>,
}

impl XRange {
    pub fn tracks(&self) -> std::ops::RangeInclusive<usize> {
        self.t0..=self.t1
    }
    /// Absolute [a, b) on a track.
    pub fn ticks(&self, song: &Song, t: usize) -> (Tick, Tick) {
        let a = song.bar_start_on_track(t, self.b0) + self.start.unwrap_or(0);
        let b = match self.end {
            Some(e) => song.bar_start_on_track(t, self.b1) + e,
            None => song.bar_start_on_track(t, self.b1 + 1),
        };
        (a, b.max(a))
    }
}

/// Deterministic xorshift RNG (no external dependency).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn from_time() -> Self {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Rng::new(n ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform in [-1, 1].
    pub fn sym(&mut self) -> f64 {
        (self.next() % 2_000_001) as f64 / 1_000_000.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuperQuant {
    pub interval: Unit,
    /// 1..99, 50 = none.
    pub swing: u8,
    pub offset: Tick,
    pub strength: u8,
    pub preserve_dur: bool,
    pub sensitivity: u8,
    pub outside: bool,
    pub tuple_n: u16,
    pub tuple_m: u16,
}

impl Default for SuperQuant {
    fn default() -> Self {
        SuperQuant { interval: Unit::N16, swing: 50, offset: 0, strength: 100, preserve_dur: true, sensitivity: 100, outside: false, tuple_n: 1, tuple_m: 1 }
    }
}

/// Which non-note events a MIDI transform acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvSel {
    pub class: EventClass,
    /// Controller number (controllers only).
    pub ctl: u8,
    /// The original's "M-All": every MIDI class (not tempo).
    pub all: bool,
}

impl EvSel {
    pub fn new(class: EventClass, ctl: u8) -> Self {
        EvSel { class, ctl, all: false }
    }
    pub fn matches(&self, k: &EventKind) -> bool {
        if self.all {
            return k.class().is_some_and(|c| c != EventClass::Tempo);
        }
        k.class() == Some(self.class) && (self.class != EventClass::Controller || k.type_key() == self.ctl)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Xf {
    // Time
    Quantize { unit: Tick, pct: u8 },
    SuperQuantize(SuperQuant),
    QuantDur { unit: Tick, pct: u8 },
    SetDur(Tick),
    AdjustDur(Tick),
    Retrograde { start_only: bool },
    Offset { amount: Tick, midi_too: bool },
    CompEx { n: u32, o: u32, durs: bool, midi: bool },
    // Pitch
    Transpose(i32),
    HarmXsp(i32),
    Inversion(u8),
    HarmInv(u8),
    MapPitch { from: u8, to: u8 },
    // Velocity
    VelSet(u8),
    VelAdjust(i32),
    Crescendo { start: i32, end: i32, relative: bool },
    OffSet(u8),
    OffAdjust(i32),
    VelCompEx { n: u32, o: u32 },
    // Split (single track) -> destination track
    SplitPitch { dest: usize, lo: u8, hi: u8 },
    SplitQuant { dest: usize, unit: Tick, tol: u8 },
    SplitVel { dest: usize, lo: u8, hi: u8 },
    SplitDur { dest: usize, cutoff: Tick },
    SplitMod { dest: usize, first: usize, n: usize },
    // Random / misc
    RandPitch(u8),
    RandStart { degree: u8, max: Tick },
    RandVel(u8),
    RandDur(u8),
    Merge { source: usize },
    TrackReBar { source: usize },
    RangeReBar(TimeSig),
    // MIDI / tempo
    MRetrograde(EvSel),
    MOffset(EvSel, Tick),
    MCompEx(EvSel, u32, u32),
    MScale(EvSel, u32, u32),
    MShift(EvSel, i32),
    MInvert(EvSel),
    MMap { from: EvSel, to: EvSel },
    MapPrograms { from: u8, to: u8 },
    Fill { sel: EvSel, start: i32, end: i32, per_beat: u32, curve: i32 },
    Thin(EvSel, u32),
    ElimDupes(EvSel),
    TapTempo { reference: usize },
}

impl Xf {
    /// Transforms that use only the first track of the range.
    pub fn single_track(&self) -> bool {
        matches!(
            self,
            Xf::SplitPitch { .. } | Xf::SplitQuant { .. } | Xf::SplitVel { .. } | Xf::SplitDur { .. } | Xf::SplitMod { .. } | Xf::Merge { .. } | Xf::TrackReBar { .. } | Xf::RangeReBar(_) | Xf::TapTempo { .. }
        )
    }
}

type Abs = Vec<(Tick, Event)>;

fn take_abs(tr: &Track, ppq: u16) -> Abs {
    tr.abs_events(ppq).into_iter().map(|(t, e)| (t, e.clone())).collect()
}

fn put_abs(tr: &mut Track, abs: Abs, ppq: u16) {
    let ts = tr.measures.last().map(|m| m.ts).unwrap_or_default();
    tr.set_abs_events(abs, ppq, ts);
    fix_overlaps(tr, ppq);
}

fn in_range(t: Tick, a: Tick, b: Tick) -> bool {
    t >= a && t < b
}

fn note_mut(e: &mut Event) -> Option<(&mut u8, &mut u8, &mut u8, &mut Tick)> {
    match &mut e.kind {
        EventKind::Note { pitch, vel, off_vel, dur } => Some((pitch, vel, off_vel, dur)),
        _ => None,
    }
}

fn nearest(t: Tick, unit: Tick) -> Tick {
    if unit <= 0 {
        return t;
    }
    ((t as f64 / unit as f64).round() as Tick) * unit
}

/// Scale-degree helpers for harmonic transforms (KEYSIG).
fn degree_of(k: &KeySig, p: u8) -> Option<i32> {
    let sc = k.scale();
    let pc = p % 12;
    let i = sc.iter().position(|&x| x == pc)? as i32;
    // Octave relative to the root.
    let oct = (p as i32 - k.root as i32).div_euclid(12);
    let base = (pc as i32 - k.root as i32).rem_euclid(12);
    let _ = base;
    Some(oct * 7 + i)
}

fn pitch_of_degree(k: &KeySig, d: i32) -> i32 {
    let sc = k.scale();
    let oct = d.div_euclid(7);
    let i = d.rem_euclid(7) as usize;
    let rel = (sc[i] as i32 - k.root as i32).rem_euclid(12);
    k.root as i32 + oct * 12 + rel
}

fn snap_to_key(k: &KeySig, p: i32) -> i32 {
    (0..12).flat_map(|d| [p - d, p + d]).find(|&q| (0..128).contains(&q) && k.contains(q as u8)).unwrap_or(p)
}

/// Super-Quantize grid point nearest to `t` (with swing / offset / tuples) — returns
/// (grid point, spacing).
pub fn sq_target(sq: &SuperQuant, ppq: u16, t: f64) -> (f64, f64) {
    let base = sq.interval.clicks_f(ppq);
    let sp = base * sq.tuple_m.max(1) as f64 / sq.tuple_n.max(1) as f64;
    let rel = t - sq.offset as f64;
    let k = (rel / sp).floor() as i64;
    let mut best = (f64::MAX, 0.0);
    for kk in [k - 1, k, k + 1, k + 2] {
        let mut g = kk as f64 * sp;
        if kk.rem_euclid(2) == 1 {
            // Swung point: prev + 2·spacing·swing%.
            g = (kk - 1) as f64 * sp + 2.0 * sp * sq.swing as f64 / 100.0;
        }
        let d = (g - rel).abs();
        if d < best.0 {
            best = (d, g);
        }
    }
    (best.1 + sq.offset as f64, sp)
}

/// Apply a transform. Returns a message for the user.
pub fn apply(song: &mut Song, r: XRange, xf: &Xf, rng: &mut Rng) -> String {
    let ppq = song.ppq;
    let key = song.keysig;
    let tracks: Vec<usize> = if xf.single_track() { vec![r.t0] } else { r.tracks().collect() };
    let mut count = 0usize;
    match xf {
        Xf::SplitPitch { dest, .. } | Xf::SplitQuant { dest, .. } | Xf::SplitVel { dest, .. } | Xf::SplitDur { dest, .. } | Xf::SplitMod { dest, .. } => {
            let t = r.t0;
            if *dest == t || *dest >= song.tracks.len() {
                return "Invalid destination track".into();
            }
            let (a, b) = r.ticks(song, t);
            let src = take_abs(&song.tracks[t], ppq);
            let mut nth = 0usize;
            let (mut keep, mut moved): (Abs, Abs) = (vec![], vec![]);
            for (tt, e) in src {
                let is_match = in_range(tt, a, b)
                    && match (&e.kind, xf) {
                        (EventKind::Note { pitch, .. }, Xf::SplitPitch { lo, hi, .. }) => pitch >= lo && pitch <= hi,
                        (EventKind::Note { vel, .. }, Xf::SplitVel { lo, hi, .. }) => vel >= lo && vel <= hi,
                        (EventKind::Note { dur, .. }, Xf::SplitDur { cutoff, .. }) => dur >= cutoff,
                        (EventKind::Note { .. }, Xf::SplitQuant { unit, tol, .. }) => (tt - nearest(tt, *unit)).abs() as f64 <= *unit as f64 * *tol as f64 / 100.0,
                        (EventKind::Note { .. }, Xf::SplitMod { first, n, .. }) => {
                            nth += 1;
                            nth >= *first && (nth - *first) % (*n).max(1) == 0
                        }
                        _ => false,
                    };
                if is_match {
                    moved.push((tt, e));
                } else {
                    keep.push((tt, e));
                }
            }
            count = moved.len();
            put_abs(&mut song.tracks[t], keep, ppq);
            // Destination: take the source's meters if it is empty.
            if !song.tracks[*dest].is_recorded() {
                song.tracks[*dest].measures = song.tracks[t].measures.iter().map(|m| Measure::empty(m.ts)).collect();
                song.tracks[*dest].channel = song.tracks[t].channel;
                song.tracks[*dest].port = song.tracks[t].port;
                song.tracks[*dest].name = format!("Split of {}", t + 1);
            }
            let mut d = take_abs(&song.tracks[*dest], ppq);
            d.extend(moved);
            put_abs(&mut song.tracks[*dest], d, ppq);
            return format!("{count} note(s) moved to track {}", dest + 1);
        }
        Xf::Merge { source } => {
            let t = r.t0;
            let (a, b) = r.ticks(song, t);
            let end = song.tracks[t].length(ppq);
            let mut d = take_abs(&song.tracks[t], ppq);
            for (tt, e) in take_abs(&song.tracks[*source], ppq) {
                if in_range(tt, a, b) && tt < end {
                    d.push((tt, e));
                    count += 1;
                }
            }
            put_abs(&mut song.tracks[t], d, ppq);
            return format!("{count} event(s) merged from track {}", source + 1);
        }
        Xf::TrackReBar { source } => {
            let t = r.t0;
            let meters: Vec<TimeSig> = song.tracks[*source].measures.iter().map(|m| m.ts).collect();
            if meters.is_empty() {
                return "Source track has no measures".into();
            }
            let abs = take_abs(&song.tracks[t], ppq);
            let len = song.tracks[t].length(ppq);
            let mut ms = Vec::new();
            let mut acc = 0;
            let mut i = 0;
            while acc < len {
                let ts = meters.get(i).copied().unwrap_or(*meters.last().unwrap());
                ms.push(Measure::empty(ts));
                acc += ts.bar_len(ppq);
                i += 1;
            }
            song.tracks[t].measures = ms;
            put_abs(&mut song.tracks[t], abs, ppq);
            return "Track re-barred".into();
        }
        Xf::RangeReBar(ts) => {
            let t = r.t0;
            let tr = &song.tracks[t];
            if r.b0 >= tr.measures.len() {
                return "Range is past the end of the track".into();
            }
            let b1 = r.b1.min(tr.measures.len() - 1);
            let total: Tick = tr.measures[r.b0..=b1].iter().map(|m| m.ts.bar_len(ppq)).sum();
            let abs = take_abs(tr, ppq);
            let bl = ts.bar_len(ppq);
            let mut new: Vec<Measure> = (0..total / bl).map(|_| Measure::empty(*ts)).collect();
            let rem = total % bl;
            if rem > 0 {
                let beat = ts.beat_len(ppq);
                let extra = if rem % beat == 0 {
                    TimeSig::new((rem / beat) as u8, ts.den)
                } else {
                    TimeSig::new((rem / (ppq as Tick / 4)).max(1) as u8, 16)
                };
                new.push(Measure::empty(extra));
            }
            let tr = &mut song.tracks[t];
            tr.measures.splice(r.b0..=b1, new);
            put_abs(tr, abs, ppq);
            return "Range re-barred".into();
        }
        Xf::TapTempo { reference } => return tap_tempo(song, r, *reference),
        _ => {}
    }

    for t in tracks {
        let (a, b) = r.ticks(song, t);
        let len = song.tracks[t].length(ppq);
        let mut abs = take_abs(&song.tracks[t], ppq);
        // Indices of notes in range (sorted by time).
        let notes: Vec<usize> = (0..abs.len()).filter(|&i| abs[i].1.kind.is_note() && in_range(abs[i].0, a, b)).collect();
        let sel_ev = |k: &EventKind, s: &EvSel| s.matches(k);
        match xf {
            Xf::Quantize { unit, pct } => {
                for &i in &notes {
                    let s = abs[i].0;
                    abs[i].0 = s + (nearest(s, *unit) - s) * *pct as Tick / 100;
                }
            }
            Xf::SuperQuantize(sq) => {
                for &i in &notes {
                    let s = abs[i].0 as f64;
                    let (g, sp) = sq_target(sq, ppq, s);
                    let inside = (g - s).abs() <= sq.sensitivity as f64 / 100.0 * sp / 2.0;
                    if inside != sq.outside {
                        let delta = ((g - s) * sq.strength as f64 / 100.0).round() as Tick;
                        abs[i].0 += delta;
                        if !sq.preserve_dur {
                            if let Some((_, _, _, d)) = note_mut(&mut abs[i].1) {
                                *d = (*d - delta).max(1);
                            }
                        }
                    }
                }
            }
            Xf::QuantDur { unit, pct } => {
                for &i in &notes {
                    if let Some((_, _, _, d)) = note_mut(&mut abs[i].1) {
                        let target = nearest(*d, *unit).max(*unit);
                        *d = (*d + (target - *d) * *pct as Tick / 100).max(1);
                    }
                }
            }
            Xf::SetDur(v) => {
                for &i in &notes {
                    *note_mut(&mut abs[i].1).unwrap().3 = (*v).max(1);
                }
            }
            Xf::AdjustDur(v) => {
                for &i in &notes {
                    let d = note_mut(&mut abs[i].1).unwrap().3;
                    *d = (*d + v).max(1);
                }
            }
            Xf::Retrograde { start_only } => {
                if !notes.is_empty() {
                    let fs = notes.iter().map(|&i| abs[i].0).min().unwrap();
                    let ls = notes.iter().map(|&i| abs[i].0).max().unwrap();
                    let le = notes.iter().map(|&i| abs[i].0 + note_dur(&abs[i].1)).max().unwrap();
                    for &i in &notes {
                        let s = abs[i].0;
                        abs[i].0 = if *start_only { fs + ls - s } else { fs + le - (s + note_dur(&abs[i].1)) };
                    }
                }
            }
            Xf::Offset { amount, midi_too } => {
                for (tt, e) in abs.iter_mut() {
                    if in_range(*tt, a, b) && (e.kind.is_note() || *midi_too) {
                        *tt = (*tt + amount).max(0);
                    }
                }
            }
            Xf::CompEx { n, o, durs, midi } => {
                let f = *n as f64 / (*o).max(1) as f64;
                for (tt, e) in abs.iter_mut() {
                    if in_range(*tt, a, b) && (e.kind.is_note() || *midi) {
                        *tt = a + ((*tt - a) as f64 * f).round() as Tick;
                        if *durs {
                            if let Some((_, _, _, d)) = note_mut(e) {
                                *d = ((*d as f64 * f).round() as Tick).max(1);
                            }
                        }
                    }
                }
            }
            Xf::Transpose(s) => {
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    *p = (*p as i32 + s).clamp(0, 127) as u8;
                }
            }
            Xf::HarmXsp(s) => {
                // Semitone interval → scale degrees (7 per octave).
                let deg = (*s as f64 * 7.0 / 12.0).round() as i32;
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    let np = match degree_of(&key, *p) {
                        Some(d) => pitch_of_degree(&key, d + deg),
                        None => *p as i32 + s,
                    };
                    *p = np.clamp(0, 127) as u8;
                }
            }
            Xf::Inversion(axis) => {
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    *p = (2 * *axis as i32 - *p as i32).clamp(0, 127) as u8;
                }
            }
            Xf::HarmInv(axis) => {
                let ax = snap_to_key(&key, *axis as i32) as u8;
                let ad = degree_of(&key, ax).unwrap_or(0);
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    let np = match degree_of(&key, *p) {
                        Some(d) => pitch_of_degree(&key, 2 * ad - d),
                        None => 2 * *axis as i32 - *p as i32,
                    };
                    *p = np.clamp(0, 127) as u8;
                }
            }
            Xf::MapPitch { from, to } => {
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    if *p == *from {
                        *p = *to;
                    }
                }
            }
            Xf::VelSet(v) => notes.iter().for_each(|&i| *note_mut(&mut abs[i].1).unwrap().1 = (*v).clamp(1, 127)),
            Xf::OffSet(v) => notes.iter().for_each(|&i| *note_mut(&mut abs[i].1).unwrap().2 = (*v).min(127)),
            Xf::VelAdjust(d) => notes.iter().for_each(|&i| {
                let v = note_mut(&mut abs[i].1).unwrap().1;
                *v = (*v as i32 + d).clamp(1, 127) as u8
            }),
            Xf::OffAdjust(d) => notes.iter().for_each(|&i| {
                let v = note_mut(&mut abs[i].1).unwrap().2;
                *v = (*v as i32 + d).clamp(0, 127) as u8
            }),
            Xf::Crescendo { start, end, relative } => {
                let n = notes.len();
                for (k, &i) in notes.iter().enumerate() {
                    let x = if n > 1 { k as f64 / (n - 1) as f64 } else { 0.0 };
                    let iv = (*start as f64 + (*end - *start) as f64 * x).round() as i32;
                    let v = note_mut(&mut abs[i].1).unwrap().1;
                    *v = if *relative { *v as i32 + iv } else { iv }.clamp(1, 127) as u8;
                }
            }
            Xf::VelCompEx { n, o } => {
                if !notes.is_empty() {
                    let avg = notes.iter().map(|&i| note_vel(&abs[i].1) as f64).sum::<f64>() / notes.len() as f64;
                    let f = *n as f64 / (*o).max(1) as f64;
                    for &i in &notes {
                        let v = note_mut(&mut abs[i].1).unwrap().1;
                        *v = (avg + (*v as f64 - avg) * f).round().clamp(1.0, 127.0) as u8;
                    }
                }
            }
            Xf::RandPitch(deg) => {
                let span = (*deg as f64 / 100.0 * 12.0).max(1.0);
                for &i in &notes {
                    let p = note_mut(&mut abs[i].1).unwrap().0;
                    let np = *p as i32 + (rng.sym() * span).round() as i32;
                    *p = snap_to_key(&key, np).clamp(0, 127) as u8;
                }
            }
            Xf::RandStart { degree, max } => {
                for &i in &notes {
                    let dv = (rng.sym() * *max as f64 * *degree as f64 / 100.0).round() as Tick;
                    abs[i].0 = (abs[i].0 + dv).max(0);
                }
            }
            Xf::RandVel(deg) => {
                for &i in &notes {
                    let v = note_mut(&mut abs[i].1).unwrap().1;
                    *v = (*v as f64 + rng.sym() * 63.5 * *deg as f64 / 100.0).round().clamp(1.0, 127.0) as u8;
                }
            }
            Xf::RandDur(deg) => {
                for &i in &notes {
                    let d = note_mut(&mut abs[i].1).unwrap().3;
                    *d = ((*d as f64) * (1.0 + rng.sym() * *deg as f64 / 100.0)).round().max(1.0) as Tick;
                }
            }
            // ---- MIDI / tempo
            Xf::MRetrograde(s) => {
                let idx: Vec<usize> = (0..abs.len()).filter(|&i| in_range(abs[i].0, a, b) && sel_ev(&abs[i].1.kind, s)).collect();
                if let (Some(&f), Some(&l)) = (idx.first(), idx.last()) {
                    let (fs, ls) = (abs[f].0, abs[l].0);
                    for &i in &idx {
                        abs[i].0 = fs + ls - abs[i].0;
                    }
                }
            }
            Xf::MOffset(s, d) => abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, s)).for_each(|(tt, _)| *tt = (*tt + d).max(0)),
            Xf::MCompEx(s, n, o) => {
                let f = *n as f64 / (*o).max(1) as f64;
                abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, s)).for_each(|(tt, _)| *tt = a + ((*tt - a) as f64 * f).round() as Tick);
            }
            Xf::MScale(s, n, o) => abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, s)).for_each(|(_, e)| {
                let v = e.kind.value() as i64 * *n as i64 / (*o).max(1) as i64;
                e.kind.set_value(v as i32)
            }),
            Xf::MShift(s, d) => abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, s)).for_each(|(_, e)| {
                let v = e.kind.value() + d;
                e.kind.set_value(v)
            }),
            Xf::MInvert(s) => abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, s)).for_each(|(_, e)| {
                let v = match s.class {
                    EventClass::Bender => -e.kind.value(),
                    EventClass::Tempo => 271 - e.kind.value(),
                    _ => 127 - e.kind.value(),
                };
                e.kind.set_value(v)
            }),
            Xf::MMap { from, to } => abs.iter_mut().filter(|(tt, e)| in_range(*tt, a, b) && sel_ev(&e.kind, from)).for_each(|(_, e)| {
                let v = e.kind.value();
                let key = if to.class == EventClass::KeyAftertouch { e.kind.type_key() } else { to.ctl };
                e.kind = EventKind::make(to.class, key, v);
            }),
            Xf::MapPrograms { from, to } => abs.iter_mut().filter(|(tt, _)| in_range(*tt, a, b)).for_each(|(_, e)| {
                if e.kind == EventKind::Program(*from) {
                    e.kind = EventKind::Program(*to)
                }
            }),
            Xf::Fill { sel, start, end, per_beat, curve } => {
                abs.retain(|(tt, e)| !(in_range(*tt, a, b) && sel_ev(&e.kind, sel)));
                if *per_beat > 0 && b > a {
                    let step = (ppq as f64 / *per_beat as f64).max(1.0);
                    let ex = if *curve >= 0 { 1.0 + *curve as f64 * 3.0 / 100.0 } else { 1.0 / (1.0 - *curve as f64 * 3.0 / 100.0) };
                    let mut x = a as f64;
                    let mut last = None;
                    while (x as Tick) < b {
                        let f = ((x - a as f64) / (b - a) as f64).powf(ex);
                        let v = (*start as f64 + (*end - *start) as f64 * f).round() as i32;
                        if last != Some(v) {
                            abs.push((x as Tick, Event { start: 0, kind: EventKind::make(sel.class, sel.ctl, v) }));
                            last = Some(v);
                        }
                        x += step;
                    }
                }
            }
            Xf::Thin(s, n) => {
                let gap = if *n == 0 { Tick::MAX } else { (ppq as Tick / *n as Tick).max(1) };
                let mut last: Option<Tick> = None;
                let mut drop = vec![false; abs.len()];
                for (i, (tt, e)) in abs.iter().enumerate() {
                    if !(in_range(*tt, a, b) && sel_ev(&e.kind, s)) {
                        continue;
                    }
                    let zero = e.kind.value() == 0 && s.class != EventClass::Tempo;
                    if *n == 0 {
                        drop[i] = !zero || s.class == EventClass::Tempo;
                    } else if let Some(l) = last {
                        if *tt - l < gap && !zero {
                            drop[i] = true;
                            continue;
                        }
                    }
                    last = Some(*tt);
                }
                count = drop.iter().filter(|d| **d).count();
                abs = abs.into_iter().zip(drop).filter(|(_, d)| !d).map(|(x, _)| x).collect();
            }
            Xf::ElimDupes(s) => {
                let mut last: Option<i32> = None;
                let before = abs.len();
                abs.retain(|(tt, e)| {
                    if !(in_range(*tt, a, b) && sel_ev(&e.kind, s)) {
                        return true;
                    }
                    let v = e.kind.value();
                    let keep = last != Some(v);
                    last = Some(v);
                    keep
                });
                count = before - abs.len();
            }
            _ => {}
        }
        // Clamp note ends to the track, then rebuild (fix_overlaps removes same-pitch duplicates).
        for (tt, e) in abs.iter_mut() {
            if let Some((_, _, _, d)) = note_mut(e) {
                if *tt + *d > len {
                    *d = (len - *tt).max(1);
                }
            }
        }
        abs.retain(|(tt, _)| *tt < len.max(1));
        put_abs(&mut song.tracks[t], abs, ppq);
    }
    match xf {
        Xf::Thin(..) | Xf::ElimDupes(_) => format!("{count} event(s) removed"),
        _ => "Transform complete".into(),
    }
}

fn note_dur(e: &Event) -> Tick {
    match e.kind {
        EventKind::Note { dur, .. } => dur,
        _ => 0,
    }
}

fn note_vel(e: &Event) -> u8 {
    match e.kind {
        EventKind::Note { vel, .. } => vel,
        _ => 0,
    }
}

/// Tap-Tempo (manual p.126): quantize the free-time source track to the reference taps
/// and write a tempo event on every beat of the reference track.
fn tap_tempo(song: &mut Song, r: XRange, reference: usize) -> String {
    let ppq = song.ppq;
    let q = ppq as Tick;
    let src = r.t0;
    if reference == src || reference >= song.tracks.len() {
        return "Invalid reference track".into();
    }
    let mut taps: Vec<Tick> = song.tracks[reference]
        .abs_events(ppq)
        .into_iter()
        .filter(|(_, e)| e.kind.is_note())
        .map(|(t, _)| t)
        .collect();
    taps.dedup();
    if taps.len() < 2 {
        return "The reference track needs at least two taps".into();
    }
    let t0 = taps[0];
    let base = ((t0 as f64 / q as f64).round() as Tick) * q;
    let bpm0 = song.tempo as f64;
    let map = |t: Tick| -> Tick {
        let i = match taps.iter().rposition(|&x| x <= t) {
            Some(i) => i.min(taps.len() - 2),
            None => 0,
        };
        let (a, b) = (taps[i], taps[i + 1]);
        let frac = (t - a) as f64 / (b - a).max(1) as f64;
        base + i as Tick * q + (frac * q as f64).round() as Tick
    };
    // Remap source events (including durations).
    let abs = take_abs(&song.tracks[src], ppq);
    let mut out: Abs = Vec::new();
    for (t, mut e) in abs {
        let nt = map(t).max(0);
        if let EventKind::Note { dur, .. } = &mut e.kind {
            *dur = (map(t + *dur) - nt).max(1);
        }
        out.push((nt, e));
    }
    let need = out.iter().map(|(t, e)| t + note_dur(e)).max().unwrap_or(0);
    let ts = song.tracks[src].measures.last().map(|m| m.ts).unwrap_or(song.default_ts);
    while song.tracks[src].length(ppq) < need {
        song.tracks[src].measures.push(Measure::empty(ts));
    }
    put_abs(&mut song.tracks[src], out, ppq);
    // Reference: taps on the beats + tempo per beat.
    let mut refabs: Abs = Vec::new();
    for (i, w) in taps.windows(2).enumerate() {
        let bpm = (bpm0 * q as f64 / (w[1] - w[0]).max(1) as f64).round().clamp(16.0, 255.0) as u16;
        let t = base + i as Tick * q;
        refabs.push((t, Event { start: 0, kind: EventKind::Tempo(bpm) }));
        refabs.push((t, Event::note(0, 60, 100, q / 4)));
    }
    let rtr = &mut song.tracks[reference];
    let need = base + taps.len() as Tick * q;
    let rts = rtr.measures.last().map(|m| m.ts).unwrap_or(ts);
    while rtr.length(ppq) < need {
        rtr.measures.push(Measure::empty(rts));
    }
    put_abs(rtr, refabs, ppq);
    format!("Tap tempo: {} beats mapped; set Tempo-trk to track {} to hear the original feel", taps.len() - 1, reference + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;

    fn song_with(notes: &[(Tick, u8, u8, Tick)]) -> Song {
        let mut s = Song::new(4);
        s.tracks[0].measures = vec![Measure::empty(TimeSig::new(4, 4)); 4];
        let abs = notes.iter().map(|&(t, p, v, d)| (t, Event::note(0, p, v, d))).collect();
        s.tracks[0].set_abs_events(abs, 192, TimeSig::new(4, 4));
        s
    }

    fn all(s: &Song, t: usize) -> Vec<(Tick, u8, u8, Tick)> {
        s.tracks[t]
            .abs_events(192)
            .into_iter()
            .filter_map(|(t, e)| match e.kind {
                EventKind::Note { pitch, vel, dur, .. } => Some((t, pitch, vel, dur)),
                _ => None,
            })
            .collect()
    }

    fn whole() -> XRange {
        XRange { t0: 0, t1: 0, b0: 0, b1: 3, start: None, end: None }
    }

    #[test]
    fn quantize_50_percent_from_manual() {
        // Manual p.99: 50% — a note 24 clicks off moves 12, a note 8 off moves 4.
        let mut s = song_with(&[(24, 60, 100, 10), (192 + 8, 62, 100, 10)]);
        apply(&mut s, whole(), &Xf::Quantize { unit: 96, pct: 50 }, &mut Rng::new(1));
        assert_eq!(all(&s, 0).iter().map(|n| n.0).collect::<Vec<_>>(), vec![12, 196]);
    }

    #[test]
    fn quantize_removes_same_pitch_duplicates() {
        let mut s = song_with(&[(2, 60, 100, 10), (190, 60, 100, 10), (194, 60, 90, 10)]);
        apply(&mut s, whole(), &Xf::Quantize { unit: 192, pct: 100 }, &mut Rng::new(1));
        assert_eq!(all(&s, 0).len(), 2);
    }

    #[test]
    fn range_offsets_limit_the_transform() {
        let mut s = song_with(&[(0, 60, 100, 10), (400, 60, 100, 10)]);
        let r = XRange { start: Some(192), ..whole() };
        apply(&mut s, r, &Xf::Transpose(12), &mut Rng::new(1));
        assert_eq!(all(&s, 0).iter().map(|n| n.1).collect::<Vec<_>>(), vec![60, 72]);
    }

    #[test]
    fn modulus_split_from_manual() {
        // N = 5, first = 2 moves notes 2, 7, 12.
        let notes: Vec<_> = (0..12).map(|i| (i * 96, 60 + (i % 2) as u8 * 2, 100, 48)).collect();
        let mut s = song_with(&notes);
        apply(&mut s, whole(), &Xf::SplitMod { dest: 1, first: 2, n: 5 }, &mut Rng::new(1));
        assert_eq!(all(&s, 1).iter().map(|n| n.0).collect::<Vec<_>>(), vec![96, 6 * 96, 11 * 96]);
        assert_eq!(all(&s, 0).len(), 9);
    }

    #[test]
    fn adjust_dur_minimum_one_click() {
        let mut s = song_with(&[(0, 60, 100, 10)]);
        apply(&mut s, whole(), &Xf::AdjustDur(-500), &mut Rng::new(1));
        assert_eq!(all(&s, 0)[0].3, 1);
    }

    #[test]
    fn harmonic_transpose_stays_in_key() {
        let mut s = song_with(&[(0, 64, 100, 10), (96, 61, 100, 10)]); // E (in C), C# (out)
        s.keysig = KeySig { root: 0, mode: Mode::Major };
        apply(&mut s, whole(), &Xf::HarmXsp(4), &mut Rng::new(1)); // a "third"
        let p: Vec<u8> = all(&s, 0).iter().map(|n| n.1).collect();
        assert_eq!(p, vec![67, 65]); // E -> G (diatonic third), C# -> F (chromatic +4)
    }

    #[test]
    fn crescendo_absolute() {
        let mut s = song_with(&[(0, 60, 100, 10), (96, 60, 100, 10), (192, 60, 100, 10)]);
        apply(&mut s, whole(), &Xf::Crescendo { start: 20, end: 100, relative: false }, &mut Rng::new(1));
        assert_eq!(all(&s, 0).iter().map(|n| n.2).collect::<Vec<_>>(), vec![20, 60, 100]);
    }

    #[test]
    fn velocity_compex_around_average() {
        let mut s = song_with(&[(0, 60, 40, 10), (96, 60, 80, 10)]);
        apply(&mut s, whole(), &Xf::VelCompEx { n: 2, o: 1 }, &mut Rng::new(1));
        assert_eq!(all(&s, 0).iter().map(|n| n.2).collect::<Vec<_>>(), vec![20, 100]);
    }

    #[test]
    fn range_rebar_four_to_three_plus_one() {
        let mut s = song_with(&[(700, 60, 100, 10)]);
        let r = XRange { b0: 0, b1: 0, ..whole() };
        apply(&mut s, r, &Xf::RangeReBar(TimeSig::new(3, 4)), &mut Rng::new(1));
        let ts: Vec<TimeSig> = s.tracks[0].measures.iter().map(|m| m.ts).collect();
        assert_eq!(&ts[..2], &[TimeSig::new(3, 4), TimeSig::new(1, 4)]);
        assert_eq!(all(&s, 0)[0].0, 700);
    }

    #[test]
    fn fill_and_thin() {
        let mut s = song_with(&[]);
        let sel = EvSel::new(EventClass::Controller, 7);
        let r = XRange { b0: 0, b1: 0, ..whole() };
        apply(&mut s, r, &Xf::Fill { sel, start: 0, end: 127, per_beat: 8, curve: 0 }, &mut Rng::new(1));
        let n = s.tracks[0].measures[0].events.len();
        assert_eq!(n, 32);
        apply(&mut s, r, &Xf::Thin(sel, 2), &mut Rng::new(1));
        let left = s.tracks[0].measures[0].events.len();
        assert!(left <= 9 && left >= 8, "{left}");
    }

    #[test]
    fn super_quantize_swing_and_tuples() {
        let sq = SuperQuant { swing: 75, ..Default::default() };
        // 16ths at 192: spacing 48. Swung odd point lies 0.75·96 = 72 after the even one.
        assert_eq!(sq_target(&sq, 192, 70.0).0, 72.0);
        let sq = SuperQuant { interval: Unit::N4, tuple_n: 5, tuple_m: 1, ..Default::default() };
        assert!((sq_target(&sq, 192, 40.0).1 - 38.4).abs() < 1e-9);
        // Sensitivity: 50% of an 8th window ignores notes far from the grid.
        let mut s = song_with(&[(40, 60, 100, 10), (100, 62, 100, 10)]);
        let sq = SuperQuant { interval: Unit::N8, sensitivity: 50, ..Default::default() };
        apply(&mut s, whole(), &Xf::SuperQuantize(sq), &mut Rng::new(1));
        assert_eq!(all(&s, 0).iter().map(|n| n.0).collect::<Vec<_>>(), vec![40, 96]);
    }

    #[test]
    fn tap_tempo_maps_beats() {
        let mut s = song_with(&[(100, 60, 100, 10), (350, 62, 100, 10)]);
        s.tracks[1].measures = vec![Measure::empty(TimeSig::new(4, 4)); 2];
        // Taps every 250 clicks (slower than 192/beat).
        let taps = (0..4).map(|i| (100 + i * 250, Event::note(0, 40, 100, 10))).collect();
        s.tracks[1].set_abs_events(taps, 192, TimeSig::new(4, 4));
        apply(&mut s, whole(), &Xf::TapTempo { reference: 1 }, &mut Rng::new(1));
        // 100 -> beat 1 (192), 350 -> beat 2 (384).
        assert_eq!(all(&s, 0).iter().map(|n| n.0).collect::<Vec<_>>(), vec![192, 384]);
        let tempos: Vec<_> = s.tracks[1].abs_events(192).into_iter().filter(|(_, e)| matches!(e.kind, EventKind::Tempo(_))).collect();
        assert_eq!(tempos.len(), 3);
        assert_eq!(tempos[0].1.kind, EventKind::Tempo((120.0f64 * 192.0 / 250.0).round() as u16));
    }
}
