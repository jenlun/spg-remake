//! Sequencer Plus Gold 4.x `.SNG` import (reverse engineered; see docs/spec/sng-format.md).
//!
//! Verified event-for-event against Standard MIDI Files exported by the original SpG 4.11
//! (MINUETG, MAPLERAG, TAPTUTOR demo songs) and against controlled test songs.

use anyhow::{bail, Result};
use spg_core::model::{Event, EventKind, Marker, MarkerFollow, Measure, Song, Track, VolMode};
use spg_core::time::Unit;
use spg_core::{Tick, TimeSig};

const MAGIC: u16 = 0x03EF;
const TRACK_RECORDS: usize = 0xD8;
/// Older songs (magic `EB 03`, 96 PPQ; SpG 4.11 offers to update them to 192 PPQ):
/// the same track records at 0x54, a program table per MIDI channel at 0x41A
/// (16 × 8 bytes, program in the first byte) and the block table at 0x49A. No notepad
/// or markers.
const MAGIC_OLD: u16 = 0x03EB;
const OLD_TRACK_RECORDS: usize = 0x54;
const OLD_PROGRAMS: usize = 0x41A;
const OLD_TABLE: usize = 0x499; // (entries counted from the byte before the id, as elsewhere)
const TRACK_RECORD_LEN: usize = 14;
const NUM_RECORDS: usize = 64;
/// Distance from the start of the block table to the start of the heap image.
const DATA_BASE_FROM_TABLE: usize = 0x201;
/// Notepad: 23 lines of `[len u16][text][00]` at a fixed offset.
const NOTEPAD: usize = 0x12B2;
const NOTEPAD_LINES: usize = 23;

fn u16le(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

#[derive(Clone, Copy, Debug)]
struct Block {
    id: u16,
    seg: u16,
    seg_hdr: u16,
    /// Object type: 3 / 11 = track, 4 = measure buffer, 6 = terminator / free.
    kind: u16,
    /// Track number or buffer number (10 = Temp).
    index: u16,
    level: u8,
    /// Name length (the entry's last byte >> 2; verified by renaming tracks in the original).
    name_len: u8,
}

/// One block-table entry looks valid (14 bytes: tag, id, seg, len, seg-2, type, index,
/// level). The first entry must be a real object (`seg-2` field = seg − 2); later ones may
/// also be terminators / free blocks (`seg-2` field = seg).
fn entry_ok(d: &[u8], o: usize, first: bool) -> bool {
    if o + 14 > d.len() {
        return false;
    }
    let id = u16le(d, o + 1);
    let a = u16le(d, o + 3);
    let ln = u16le(d, o + 5);
    let b = u16le(d, o + 7);
    let ty = u16le(d, o + 9);
    let linked = if first { a >= 2 && b == a - 2 } else { (a >= 2 && b == a - 2) || b == a };
    id != 0 && ln > 0 && linked && (1..=15).contains(&ty) && d[o + 13] < 8
}

/// The block table follows the Notepad (23 lines at 0x12B2) and the 10 markers
/// (340 bytes, the last byte shared with the table).
fn table_after_notepad(d: &[u8]) -> Option<usize> {
    let mut o = NOTEPAD;
    for _ in 0..NOTEPAD_LINES {
        o += u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]) as usize + 3;
    }
    let t0 = o + 10 * 34 - 1;
    entry_ok(d, t0, true).then_some(t0)
}

/// Locate the block table: right after the notepad and markers; for files where that
/// fails, search for a run of valid entries ending in an all-zero entry.
fn find_table(d: &[u8]) -> Option<usize> {
    if let Some(t0) = table_after_notepad(d) {
        return Some(t0);
    }
    (0x400..d.len().saturating_sub(14)).find(|&o| {
        if !entry_ok(d, o, true) {
            return false;
        }
        let mut e = o + 14;
        while e + 14 <= d.len() {
            if u16le(d, e + 1) == 0 && u16le(d, e + 3) == 0 {
                return true;
            }
            if !entry_ok(d, e, false) {
                return false;
            }
            e += 14;
        }
        false
    })
}

/// Read entries until the all-zero entry. The table area is not cleared between songs,
/// so a table without its zero entry runs into stale bytes: stop at the first entry that
/// does not look valid, and never read past the table area (0x201 bytes).
fn read_table(d: &[u8], t0: usize) -> Vec<Block> {
    let mut v = Vec::new();
    let mut o = t0;
    while o + 14 <= d.len() && o + 14 <= t0 + DATA_BASE_FROM_TABLE {
        let id = u16le(d, o + 1);
        let seg = u16le(d, o + 3);
        if (id == 0 && seg == 0) || !entry_ok(d, o, v.is_empty()) {
            break;
        }
        let name_len = d.get(o + 14).map_or(20, |b| b >> 2);
        v.push(Block { id, seg, seg_hdr: u16le(d, o + 7), kind: u16le(d, o + 9), index: u16le(d, o + 11), level: d[o + 13], name_len });
        o += 14;
    }
    v
}

/// Printable name: cut at NUL / non-printable, trim trailing spaces.
fn clean_name(raw: &[u8]) -> String {
    raw.iter().take_while(|&&c| (0x20..0x7f).contains(&c)).map(|&c| c as char).collect::<String>().trim_end().to_string()
}

fn ts_from_bar(num: u8, blen: Tick, ppq: u16) -> TimeSig {
    // blen = num * (4*ppq/den)  =>  den = 4*ppq*num/blen
    if blen > 0 {
        let q = 4 * ppq as Tick * num as Tick;
        if q % blen == 0 {
            let den = q / blen;
            if [1, 2, 4, 8, 16, 32].contains(&den) {
                return TimeSig::new(num, den as u8);
            }
        }
        // Odd bar length: express in 16ths.
        let six = ppq as Tick / 4;
        if blen % six == 0 {
            return TimeSig::new((blen / six).clamp(1, 32) as u8, 16);
        }
    }
    TimeSig::new(num.max(1), 4)
}

struct Decoded {
    name: String,
    measures: Vec<Measure>,
    events: Vec<(Tick, Event)>,
}

fn decode_track(d: &[u8], off: usize, ppq: u16) -> Result<Decoded> {
    if off + 32 > d.len() {
        bail!("track data out of range");
    }
    let name = clean_name(&d[off..off + 20]);
    let mut o = off + 32;
    let mut bar_start: Tick = 0;
    let mut measures = Vec::new();
    let mut events: Vec<(Tick, Event)> = Vec::new();
    // pitch -> index into events of the note still being tied over
    let mut tied: std::collections::HashMap<u8, usize> = Default::default();
    while o + 5 <= d.len() && d[o] & 0xC0 == 0x80 {
        let plen = u16le(d, o + 1) as usize;
        let num = (d[o + 3] >> 3) + 1;
        let blen = ((d[o + 3] & 7) as Tick) << 8 | d[o + 4] as Tick;
        let p = &d[(o + 5).min(d.len())..(o + 5 + plen).min(d.len())];
        measures.push(Measure::empty(ts_from_bar(num, blen, ppq)));
        let mut i = 0;
        while i < p.len() {
            let r = p[i];
            if r & 0xC0 == 0xC0 {
                // Tempo: C9 bpm 00 start-lo (08 | start-hi)
                if i + 5 > p.len() {
                    break;
                }
                let st = ((p[i + 4] & 7) as Tick) << 8 | p[i + 3] as Tick;
                events.push((bar_start + st, Event { start: 0, kind: EventKind::Tempo((p[i + 1] as u16).clamp(16, 255)) }));
                i += 5;
            } else if r & 0x40 != 0 {
                if i + 5 > p.len() {
                    break;
                }
                let st = ((r & 7) as Tick) << 8 | p[i + 1] as Tick;
                let n = ((r >> 3) & 7) as usize;
                let status = p[i + 2];
                let d1 = p[i + 3] & 0x7f;
                let d2 = p[i + 4] & 0x7f;
                let kind = match status & 0xF0 {
                    0xB0 => EventKind::Controller { num: d1, value: d2 },
                    0xC0 => EventKind::Program(d1),
                    0xD0 => EventKind::Aftertouch(d1),
                    0xA0 => EventKind::KeyAftertouch { pitch: d1, value: d2 },
                    0xE0 => EventKind::Bender(((d2 as i32) << 7 | d1 as i32) as i16 - 8192),
                    _ => EventKind::Raw(std::iter::once(status).chain(p[i + 3..i + 3 + n.min(2)].iter().copied()).collect()),
                };
                events.push((bar_start + st, Event { start: 0, kind }));
                i += 5;
            } else {
                if i + 6 > p.len() {
                    break;
                }
                let st = (((r >> 3) & 7) as Tick) << 8 | p[i + 4] as Tick;
                let ties = p[i + 3] & 0x80 != 0;
                // A part that ties into the next bar lasts up to the bar line; the stored
                // length can be a click short (the original's exports use the bar line).
                let du = if ties && st < blen { blen - st } else { ((r & 7) as Tick) << 8 | p[i + 1] as Tick };
                let pitch = p[i + 2] & 0x7f;
                let cont = p[i + 2] & 0x80 != 0;
                let vel = p[i + 3] & 0x7f;
                let idx = match tied.remove(&pitch) {
                    Some(k) if cont => {
                        if let EventKind::Note { dur, .. } = &mut events[k].1.kind {
                            *dur += du;
                        }
                        k
                    }
                    _ => {
                        events.push((bar_start + st, Event { start: 0, kind: EventKind::Note { pitch, vel: vel.max(1), off_vel: p[i + 5] & 0x7f, dur: du.max(1) } }));
                        events.len() - 1
                    }
                };
                if ties {
                    tied.insert(pitch, idx);
                }
                i += 6;
            }
        }
        o += 5 + plen;
        bar_start += blen;
    }
    // A note that starts while the same pitch is still sounding is dropped, as in the
    // original's exports (seen in real songs: doubled recordings).
    events.sort_by_key(|(t, _)| *t);
    let mut end: std::collections::HashMap<u8, Tick> = Default::default();
    events.retain(|(t, e)| match e.kind {
        EventKind::Note { pitch, dur, .. } => {
            if end.get(&pitch).is_some_and(|&x| *t < x) {
                return false;
            }
            end.insert(pitch, t + dur);
            true
        }
        _ => true,
    });
    Ok(Decoded { name, measures, events })
}

/// An old (`EB 03`, 96 PPQ) song: on loading, SpG 4.11 asks "Do you want to update
/// song to 192 PPQ?" (Old songs were always recorded at 96 PPQ).
pub fn is_old(d: &[u8]) -> bool {
    d.len() >= 2 && u16le(d, 0) == MAGIC_OLD
}

/// Import an SpG `.SNG` file into a new song.
pub fn import(d: &[u8], num_tracks: usize) -> Result<Song> {
    let old = d.len() >= 0x500 && u16le(d, 0) == MAGIC_OLD;
    if d.len() < 0x500 || (u16le(d, 0) != MAGIC && !old) {
        bail!("Not a Sequencer Plus Gold song file");
    }
    let records = if old { OLD_TRACK_RECORDS } else { TRACK_RECORDS };
    let mut song = Song::new(num_tracks.max(NUM_RECORDS));
    song.ppq = if old || u16le(d, 0x28) == 1 { 96 } else { 192 };
    song.tempo = u16le(d, 0x10).clamp(16, 255);
    let (num, den) = (u16le(d, 0x1C), u16le(d, 0x1E));
    let ts = TimeSig::new(num.clamp(1, 32) as u8, den.clamp(1, 32) as u8);
    if ts.is_valid(song.ppq) {
        song.default_ts = ts;
    }
    let tt = u16le(d, 0x2E);
    let t0 = if old { Some(OLD_TABLE).filter(|&t| entry_ok(d, t, true)) } else { find_table(d) };
    let t0 = t0.ok_or_else(|| anyhow::anyhow!("block table not found"))?;
    let blocks = read_table(d, t0);
    let first = blocks.first().ok_or_else(|| anyhow::anyhow!("empty block table"))?.seg;
    let base = t0 + DATA_BASE_FROM_TABLE;
    for t in 0..NUM_RECORDS {
        let r = &d[records + t * TRACK_RECORD_LEN..records + (t + 1) * TRACK_RECORD_LEN];
        let id = u16::from_le_bytes([r[0], r[1]]);
        if id == 0 {
            continue;
        }
        let Some(b) = blocks.iter().find(|b| b.id == id && b.seg != b.seg_hdr) else { continue };
        let Some(off) = (b.seg as usize).checked_sub(first as usize).map(|n| base + n * 16) else { continue };
        let dec = decode_track(d, off, song.ppq)?;
        // All fields verified against saves from the original (docs/spec/sng-format.md).
        // The name field is not cleared when a name gets shorter ("basck just recorded"):
        // the table entry holds the real length.
        let name = if (1..=20).contains(&b.name_len) { clean_name(&d[off..off + b.name_len as usize]) } else if b.name_len == 0 { String::new() } else { dec.name };
        let mut tr = Track {
            name,
            channel: (r[6] & 0x0F) + 1,
            looped: r[6] & 0x80 != 0,
            muted: r[6] & 0x20 != 0,
            port: r[10].saturating_add(1).min(16),
            program: (r[11] != 0xFF).then_some(r[11] & 0x7F),
            quant: (1..=10).contains(&r[2]).then(|| Unit::QUANT[r[2] as usize - 1]),
            group: (r[3] < 26).then(|| (b'A' + r[3]) as char),
            transpose: i16::from_le_bytes([r[4], r[5]]),
            offset: i16::from_le_bytes([r[8], r[9]]) as Tick,
            vol_mode: if r[6] & 0x10 != 0 { VolMode::Velocity } else { VolMode::Volume },
            vol: (r[12] != 0x80).then_some(if r[6] & 0x10 != 0 { r[12] as i8 as i16 } else { (r[12] & 0x7F) as i16 }),
            pan: (r[13] != 0x80 && !old).then(|| (r[13] as i16 - 64).clamp(-64, 63) as i8),
            measures: dec.measures,
            ..Default::default()
        };
        if old {
            // Old songs: program per channel; Vol and Pan did not exist.
            tr.program = Some(d[OLD_PROGRAMS + 8 * (r[6] & 0x0F) as usize] & 0x7F);
            tr.vol = None;
            tr.vol_mode = VolMode::Velocity;
        }
        let last_ts = tr.measures.last().map(|m| m.ts).unwrap_or(song.default_ts);
        tr.set_abs_events(dec.events, song.ppq, last_ts);
        song.tracks[t] = tr;
    }
    // Measure buffers 0-9 and Temp (type 4 objects; index = buffer number, 10 = Temp).
    // Verified in the original: MINUETG's buffer 1 inserts 1 bar, Temp 24 bars.
    for b in blocks.iter().filter(|b| b.kind == 4 && b.level == 0 && b.seg != b.seg_hdr) {
        let i = b.index as usize;
        if i >= song.buffers.len() || song.buffers[i].is_some() {
            continue;
        }
        let Some(off) = (b.seg as usize).checked_sub(first as usize).map(|n| base + n * 16) else { continue };
        if off + 32 > d.len() {
            continue;
        }
        let Ok(dec) = decode_track(d, off, song.ppq) else { continue };
        if dec.measures.is_empty() {
            continue;
        }
        let mut tmp = Track { measures: dec.measures, ..Default::default() };
        let last_ts = tmp.measures.last().map(|m| m.ts).unwrap_or(song.default_ts);
        tmp.set_abs_events(dec.events, song.ppq, last_ts);
        song.buffers[i] = Some(tmp.measures);
    }
    if old {
        return Ok(song);
    }
    import_markers(d, t0, &mut song);
    song.notepad = import_notepad(d, t0).unwrap_or_default();
    if (tt as usize) < NUM_RECORDS && song.tracks[tt as usize].is_recorded() {
        song.tempo_track = Some(tt as usize);
    }
    Ok(song)
}

/// Notepad: 23 lines `[len u16][text][00]` (an empty line is `00 00 00`) at the fixed
/// offset 0x12B2, ending where the markers begin. Verified by typing two lines into the
/// original's Notepad and saving. Trailing empty lines are dropped.
fn import_notepad(d: &[u8], t0: usize) -> Option<String> {
    let end = t0.checked_sub(10 * 34 - 1)?;
    let mut o = NOTEPAD;
    let mut v = Vec::with_capacity(NOTEPAD_LINES);
    for _ in 0..NOTEPAD_LINES {
        let n = u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]) as usize;
        let text = d.get(o + 2..o + 2 + n)?;
        v.push(text.iter().map(|&b| cp437(b)).collect::<String>());
        o += n + 3;
    }
    if o != end {
        return None;
    }
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    Some(v.join("\n"))
}

/// CP437 to Unicode for text typed on a DOS keyboard (accented letters; else '?').
fn cp437(b: u8) -> char {
    const HI: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»";
    match b {
        0x20..=0x7E => b as char,
        0x09 => '\t',
        0x80..=0xAF => HI.chars().nth((b - 0x80) as usize).unwrap_or('?'),
        _ => '?',
    }
}

/// Markers: 10 records of 34 bytes ending just before the block table:
/// `[name 21][bar u16][quarter u16][click u16][SMPTE hh mm ss ff sub][follow][used]`
/// (bar/quarter/click 1-based; follow 1 = SMPTE). The last record's "used" byte is the
/// table's first byte, so a marker also counts as present if it has a name or position.
fn import_markers(d: &[u8], t0: usize, song: &mut Song) {
    let Some(start) = t0.checked_sub(10 * 34 - 1) else { return };
    let ruler = song.ruler_track(0).unwrap_or(0);
    for i in 0..10.min(song.markers.len()) {
        let o = start + i * 34;
        let r = &d[o..(o + 34).min(d.len())];
        if r.len() < 33 {
            break;
        }
        let name = clean_name(&r[..21]);
        let (bar, q, c) = (u16le(r, 21), u16le(r, 23), u16le(r, 25));
        let used = r.get(33).copied().unwrap_or(0) != 0;
        if !used && name.is_empty() && bar <= 1 && q <= 1 && c <= 1 {
            continue;
        }
        let b = (bar.max(1) - 1) as usize;
        let bar_start = song.bar_start_on_track(ruler, b);
        let ts = spg_core::measures::ts_at(song, ruler, b);
        let pos = bar_start + (q.max(1) - 1) as Tick * ts.beat_len(song.ppq) + (c.max(1) - 1) as Tick;
        let (h, m, s, f, sub) = (r[27] as f64, r[28] as f64, r[29] as f64, r[30] as f64, r[31] as f64);
        let secs = h * 3600.0 + m * 60.0 + s + (f + sub / 100.0) / 30.0;
        let follow = if r[32] == 1 { MarkerFollow::Smpte } else { MarkerFollow::Bars };
        song.markers[i] = Some(Marker { name, pos, secs, follow });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage() {
        assert!(import(&[0u8; 100], 64).is_err());
    }

    #[test]
    fn bar_meters() {
        assert_eq!(ts_from_bar(3, 576, 192), TimeSig::new(3, 4));
        assert_eq!(ts_from_bar(4, 384, 96), TimeSig::new(4, 4));
        assert_eq!(ts_from_bar(6, 576, 192), TimeSig::new(6, 8));
    }
}
