//! Note / MIDI-event editing used by the Edit, Note Edit, Step Record and MIDI Edit
//! screens (manual pp. 71–93).
//!
//! Invariants kept after every edit:
//! * no two notes of the same pitch overlap (the earlier one is truncated);
//! * no two notes of the same pitch start at the same click (one is removed);
//! * no two MIDI events of the same class + type share a start.

use crate::model::{Event, EventClass, EventKind, Measure, Track};
use crate::time::{Tick, TimeSig};

/// Make sure the track has a measure at `bar` (padding with `ts`).
pub fn ensure_bar(tr: &mut Track, bar: usize, ts: TimeSig) {
    while tr.measures.len() <= bar {
        let t = tr.measures.last().map(|m| m.ts).unwrap_or(ts);
        tr.measures.push(Measure::empty(t));
    }
}

/// Enforce the same-pitch rules across the whole track.
pub fn fix_overlaps(tr: &mut Track, ppq: u16) {
    let len = tr.length(ppq);
    let mut abs: Vec<(Tick, Event)> = tr.abs_events(ppq).into_iter().map(|(t, e)| (t, e.clone())).collect();
    abs.sort_by_key(|(t, _)| *t);
    let mut keep = vec![true; abs.len()];
    let mut last: std::collections::HashMap<u8, usize> = Default::default();
    for i in 0..abs.len() {
        let (t, ref e) = abs[i];
        if let EventKind::Note { pitch, .. } = e.kind {
            if let Some(&j) = last.get(&pitch) {
                let tj = abs[j].0;
                if tj == t {
                    keep[j] = false;
                } else if let EventKind::Note { dur, .. } = &mut abs[j].1.kind {
                    if tj + *dur > t {
                        *dur = (t - tj).max(1);
                    }
                }
            }
            last.insert(pitch, i);
        }
    }
    let mut out: Vec<(Tick, Event)> = abs.into_iter().zip(keep).filter(|(_, k)| *k).map(|(x, _)| x).collect();
    // Notes may not extend past the end of the track.
    for (t, e) in &mut out {
        if let EventKind::Note { dur, .. } = &mut e.kind {
            if *t + *dur > len {
                *dur = (len - *t).max(1);
            }
        }
    }
    let ts = tr.measures.last().map(|m| m.ts).unwrap_or_default();
    tr.set_abs_events(out, ppq, ts);
}

/// Find an event in a bar by value (after re-sorting).
fn find(tr: &Track, bar: usize, start: Tick, kind: &EventKind) -> Option<usize> {
    tr.measures.get(bar)?.events.iter().position(|e| e.start == start && &e.kind == kind)
}

/// Insert a note; returns its (bar, index) after the overlap fix.
#[allow(clippy::too_many_arguments)]
pub fn insert_note(tr: &mut Track, ppq: u16, bar: usize, start: Tick, pitch: u8, dur: Tick, vel: u8, off_vel: u8, ts: TimeSig) -> Option<(usize, usize)> {
    ensure_bar(tr, bar, ts);
    let kind = EventKind::Note { pitch, vel: vel.clamp(1, 127), off_vel: off_vel.min(127), dur: dur.max(1) };
    let m = &mut tr.measures[bar];
    m.events.retain(|e| !(e.start == start && matches!(e.kind, EventKind::Note { pitch: p, .. } if p == pitch)));
    m.events.push(Event { start, kind });
    m.sort();
    // Truncate the new note at the next same-pitch note before the generic fix (so the
    // new note, not the old one, gets shortened).
    let abs_start = tr.measure_start(bar, ppq) + start;
    let next = tr
        .abs_events(ppq)
        .into_iter()
        .filter(|(t, e)| *t > abs_start && matches!(e.kind, EventKind::Note { pitch: p, .. } if p == pitch))
        .map(|(t, _)| t)
        .min();
    let i = tr.measures[bar].events.iter().position(|e| e.start == start && matches!(e.kind, EventKind::Note { pitch: p, .. } if p == pitch))?;
    if let (Some(n), EventKind::Note { dur, .. }) = (next, &mut tr.measures[bar].events[i].kind) {
        *dur = (*dur).min(n - abs_start).max(1);
    }
    let kind = tr.measures[bar].events[i].kind.clone();
    fix_overlaps(tr, ppq);
    locate(tr, ppq, abs_start, &kind)
}

/// Locate an event by absolute start + identity.
pub fn locate(tr: &Track, ppq: u16, abs_start: Tick, kind: &EventKind) -> Option<(usize, usize)> {
    let (bar, bs) = tr.measure_at(abs_start, ppq)?;
    let i = find(tr, bar, abs_start - bs, kind).or_else(|| {
        // Duration may have been truncated: match on pitch only.
        let p = match kind {
            EventKind::Note { pitch, .. } => *pitch,
            _ => return None,
        };
        tr.measures[bar].events.iter().position(|e| e.start == abs_start - bs && matches!(e.kind, EventKind::Note { pitch, .. } if pitch == p))
    })?;
    Some((bar, i))
}

pub fn delete_event(tr: &mut Track, bar: usize, idx: usize) -> Option<Event> {
    let m = tr.measures.get_mut(bar)?;
    (idx < m.events.len()).then(|| m.events.remove(idx))
}

/// Replace a note's pitch / start (relative to its bar, may leave the bar) / duration.
/// Returns the new location.
pub fn modify_note(tr: &mut Track, ppq: u16, bar: usize, idx: usize, pitch: u8, start: Tick, dur: Tick) -> Option<(usize, usize)> {
    let old = tr.measures.get(bar)?.events.get(idx)?.clone();
    let EventKind::Note { vel, off_vel, .. } = old.kind else { return None };
    let bs = tr.measure_start(bar, ppq);
    let abs = (bs + start).clamp(0, (tr.length(ppq) - 1).max(0));
    tr.measures[bar].events.remove(idx);
    let (nb, nbs) = tr.measure_at(abs, ppq)?;
    let ts = tr.measures[nb].ts;
    insert_note(tr, ppq, nb, abs - nbs, pitch, dur, vel, off_vel, ts)
}

pub fn set_velocity(tr: &mut Track, bar: usize, idx: usize, v: u8, off: bool) {
    if let Some(Event { kind: EventKind::Note { vel, off_vel, .. }, .. }) = tr.measures.get_mut(bar).and_then(|m| m.events.get_mut(idx)) {
        if off {
            *off_vel = v.min(127);
        } else {
            *vel = v.clamp(1, 127);
        }
    }
}

/// Notes of a bar: (index, start, pitch, dur).
pub fn notes_in_bar(tr: &Track, bar: usize) -> Vec<(usize, Tick, u8, Tick)> {
    let Some(m) = tr.measures.get(bar) else { return vec![] };
    let mut v: Vec<_> = m
        .events
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e.kind {
            EventKind::Note { pitch, dur, .. } => Some((i, e.start, pitch, dur)),
            _ => None,
        })
        .collect();
    v.sort_by_key(|&(_, s, p, _)| (s, std::cmp::Reverse(p)));
    v
}

/// Notes from earlier bars still sounding at the start of `bar`: (pitch, end relative to bar).
pub fn sustained_into(tr: &Track, ppq: u16, bar: usize) -> Vec<(u8, Tick)> {
    let bs = tr.measure_start(bar, ppq);
    tr.abs_events(ppq)
        .into_iter()
        .filter_map(|(t, e)| match e.kind {
            EventKind::Note { pitch, dur, .. } if t < bs && t + dur > bs => Some((pitch, t + dur - bs)),
            _ => None,
        })
        .collect()
}

/// Insert / replace a MIDI event (one per class+type+start).
pub fn put_event(tr: &mut Track, bar: usize, start: Tick, kind: EventKind, ts: TimeSig) -> usize {
    ensure_bar(tr, bar, ts);
    let class = kind.class();
    let key = kind.type_key();
    let m = &mut tr.measures[bar];
    m.events.retain(|e| !(e.start == start && e.kind.class() == class && class.is_some() && (!matches!(class, Some(EventClass::Controller) | Some(EventClass::KeyAftertouch)) || e.kind.type_key() == key)));
    m.events.push(Event { start, kind: kind.clone() });
    m.sort();
    m.events.iter().position(|e| e.start == start && e.kind == kind).unwrap_or(0)
}

/// Events of a class (and type for controllers / key aftertouch) in a bar: (index, start).
/// Events of `class` (None = all classes) in a bar; `type_key` limits controllers to
/// one controller number (the MIDI Line's one-Type mode).
pub fn class_events(tr: &Track, bar: usize, class: Option<EventClass>, type_key: Option<u8>) -> Vec<(usize, Tick)> {
    let Some(m) = tr.measures.get(bar) else { return vec![] };
    m.events
        .iter()
        .enumerate()
        .filter(|(_, e)| match (class, e.kind.class()) {
            (None, Some(_)) => true,
            (Some(c), Some(ec)) if c == ec => !matches!(c, EventClass::Controller) || type_key.is_none_or(|k| e.kind.type_key() == k),
            _ => false,
        })
        .map(|(i, e)| (i, e.start))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr() -> Track {
        let mut t = Track::default();
        t.measures = vec![Measure::empty(TimeSig::new(4, 4)); 2];
        t
    }

    fn notes(t: &Track) -> Vec<(Tick, u8, Tick)> {
        t.abs_events(192)
            .into_iter()
            .filter_map(|(s, e)| match e.kind {
                EventKind::Note { pitch, dur, .. } => Some((s, pitch, dur)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn insert_truncates_same_pitch() {
        let mut t = tr();
        insert_note(&mut t, 192, 0, 0, 60, 384, 100, 64, TimeSig::default());
        insert_note(&mut t, 192, 0, 192, 60, 96, 100, 64, TimeSig::default());
        assert_eq!(notes(&t), vec![(0, 60, 192), (192, 60, 96)]);
        // A new long note before an existing one is cut at it.
        insert_note(&mut t, 192, 0, 96, 62, 96, 100, 64, TimeSig::default());
        let r = insert_note(&mut t, 192, 0, 48, 62, 400, 100, 64, TimeSig::default()).unwrap();
        assert_eq!(r, (0, 1));
        assert!(notes(&t).contains(&(48, 62, 48)));
    }

    #[test]
    fn move_note_across_bar() {
        let mut t = tr();
        let (b, i) = insert_note(&mut t, 192, 0, 700, 60, 48, 100, 64, TimeSig::default()).unwrap();
        let (nb, _) = modify_note(&mut t, 192, b, i, 61, 700 + 96, 48).unwrap();
        assert_eq!(nb, 1);
        assert_eq!(notes(&t), vec![(796, 61, 48)]);
    }

    #[test]
    fn note_clamped_to_track_end() {
        let mut t = tr();
        insert_note(&mut t, 192, 1, 700, 60, 500, 100, 64, TimeSig::default());
        assert_eq!(notes(&t), vec![(1468, 60, 68)]);
    }

    #[test]
    fn put_event_no_duplicates() {
        let mut t = tr();
        put_event(&mut t, 0, 10, EventKind::Controller { num: 7, value: 1 }, TimeSig::default());
        put_event(&mut t, 0, 10, EventKind::Controller { num: 7, value: 2 }, TimeSig::default());
        put_event(&mut t, 0, 10, EventKind::Controller { num: 1, value: 3 }, TimeSig::default());
        put_event(&mut t, 0, 10, EventKind::Program(5), TimeSig::default());
        assert_eq!(t.measures[0].events.len(), 3);
        assert_eq!(class_events(&t, 0, Some(EventClass::Controller), Some(7)).len(), 1);
        assert_eq!(class_events(&t, 0, None, None).len(), 3);
    }
}
