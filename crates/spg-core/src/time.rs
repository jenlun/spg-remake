//! Time units and conversions (manual pp. 72–74, 80, 182).
//!
//! All song time is measured in *clicks* (ticks). PPQ is 96 or 192.

use serde::{Deserialize, Serialize};

/// Clicks. Signed so offsets and deltas can share the type.
pub type Tick = i64;

pub const DEFAULT_PPQ: u16 = 192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeSig {
    pub num: u8,
    pub den: u8,
}

impl TimeSig {
    pub const fn new(num: u8, den: u8) -> Self {
        Self { num, den }
    }
    /// Clicks in one beat (one denominator note).
    pub fn beat_len(&self, ppq: u16) -> Tick {
        ppq as Tick * 4 / self.den as Tick
    }
    /// Clicks in one measure.
    pub fn bar_len(&self, ppq: u16) -> Tick {
        self.beat_len(ppq) * self.num as Tick
    }
    /// Whether this meter can be represented (manual: 1/2..10/2, 1/4..21/4, 1/8..32/8, 1/16..32/16).
    pub fn is_valid(&self, ppq: u16) -> bool {
        let max = match self.den {
            2 => 10,
            4 => 21,
            8 | 16 => 32,
            _ => return false,
        };
        self.num >= 1 && self.num <= max && !(ppq == 192 && self.den == 2 && self.num == 10)
    }
}

impl Default for TimeSig {
    fn default() -> Self {
        Self::new(4, 4)
    }
}

impl std::fmt::Display for TimeSig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

/// Edit-screen time units / playback quantize values (manual p.73).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    N4,
    N4T,
    N8,
    N8T,
    N16,
    N16T,
    N32,
    N32T,
    N64,
    N64T,
    /// Single clicks.
    High,
}

impl Unit {
    /// Cycle order used by `+`/`-` in Units prompts and Quant column.
    pub const ALL: [Unit; 11] = [
        Unit::N4,
        Unit::N4T,
        Unit::N8,
        Unit::N8T,
        Unit::N16,
        Unit::N16T,
        Unit::N32,
        Unit::N32T,
        Unit::N64,
        Unit::N64T,
        Unit::High,
    ];
    /// The playback quantize column omits HIGH.
    /// In the original's + order (after "---"); the .SNG stores the 1-based position.
    pub const QUANT: [Unit; 10] = [
        Unit::N64T,
        Unit::N64,
        Unit::N32T,
        Unit::N32,
        Unit::N16T,
        Unit::N16,
        Unit::N8T,
        Unit::N8,
        Unit::N4T,
        Unit::N4,
    ];

    pub fn clicks(&self, ppq: u16) -> Tick {
        let q = ppq as Tick;
        match self {
            Unit::N4 => q,
            Unit::N4T => q * 2 / 3,
            Unit::N8 => q / 2,
            Unit::N8T => q / 3,
            Unit::N16 => q / 4,
            Unit::N16T => q / 6,
            Unit::N32 => q / 8,
            Unit::N32T => q / 12,
            Unit::N64 => q / 16,
            Unit::N64T => q / 24,
            Unit::High => 1,
        }
    }

    /// Exact (fractional) length, used by Super-Quantize.
    pub fn clicks_f(&self, ppq: u16) -> f64 {
        let q = ppq as f64;
        match self {
            Unit::N4 => q,
            Unit::N4T => q * 2.0 / 3.0,
            Unit::N8 => q / 2.0,
            Unit::N8T => q / 3.0,
            Unit::N16 => q / 4.0,
            Unit::N16T => q / 6.0,
            Unit::N32 => q / 8.0,
            Unit::N32T => q / 12.0,
            Unit::N64 => q / 16.0,
            Unit::N64T => q / 24.0,
            Unit::High => 1.0,
        }
    }

    /// Short label as on the Edit screens ("32nd", "16T", "High").
    pub fn label(&self) -> &'static str {
        match self {
            Unit::N4 => "4th",
            Unit::N4T => "4T",
            Unit::N8 => "8th",
            Unit::N8T => "8T",
            Unit::N16 => "16th",
            Unit::N16T => "16T",
            Unit::N32 => "32nd",
            Unit::N32T => "32T",
            Unit::N64 => "64th",
            Unit::N64T => "64T",
            Unit::High => "High",
        }
    }

    /// Label as in the Main screen Quant column ("8", "16t").
    pub fn quant_label(&self) -> &'static str {
        match self {
            Unit::N4 => "4",
            Unit::N4T => "4t",
            Unit::N8 => "8",
            Unit::N8T => "8t",
            Unit::N16 => "16",
            Unit::N16T => "16t",
            Unit::N32 => "32",
            Unit::N32T => "32t",
            Unit::N64 => "64",
            Unit::N64T => "64t",
            Unit::High => "HI",
        }
    }

    pub fn step(self, list: &[Unit], delta: i32) -> Unit {
        let i = list.iter().position(|u| *u == self).unwrap_or(0) as i32;
        let n = list.len() as i32;
        list[((i + delta).rem_euclid(n)) as usize]
    }
}

/// `quarters:clicks` as used by Offset, Durations, transform amounts.
pub fn fmt_quarters_clicks(t: Tick, ppq: u16) -> String {
    let a = t.abs();
    format!("{}:{}", a / ppq as Tick, a % ppq as Tick)
}

/// Parse "q:c", ":c", "q" into clicks (unsigned magnitude; caller applies sign).
pub fn parse_quarters_clicks(s: &str, ppq: u16) -> Option<Tick> {
    let s = s.trim();
    let neg = s.starts_with('-');
    let s = s.trim_start_matches(['-', '+']);
    let (q, c) = match s.split_once(':') {
        Some((q, c)) => (q.trim(), c.trim()),
        None => (s, ""),
    };
    let q: Tick = if q.is_empty() { 0 } else { q.parse().ok()? };
    let c: Tick = if c.is_empty() { 0 } else { c.parse().ok()? };
    let v = q * ppq as Tick + c;
    Some(if neg { -v } else { v })
}

/// Musical position as displayed (1-based bar, 1-based beat, 0-based click).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BarBeat {
    pub bar: i64,
    pub beat: i64,
    pub click: Tick,
}

/// Note names. Middle C (MIDI 60) is "C 5" in SpG numbering.
pub const SHARP_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const FLAT_NAMES: [&str; 12] = ["C", "D-", "D", "E-", "E", "F", "G-", "G", "A-", "A", "B-", "B"];

pub fn note_octave(pitch: u8) -> i32 {
    pitch as i32 / 12
}

pub fn note_name(pitch: u8, flats: bool) -> String {
    let n = if flats { FLAT_NAMES } else { SHARP_NAMES }[pitch as usize % 12];
    format!("{} {}", n, note_octave(pitch))
}

/// Parse "NOTE:OCTAVE" ("A#:5", "G 5", "e-:4", "60").
pub fn parse_note(s: &str) -> Option<u8> {
    let s = s.trim();
    if let Ok(n) = s.parse::<u8>() {
        return (n < 128).then_some(n);
    }
    let up = s.to_ascii_uppercase();
    let split = up.find(|c: char| c == ':' || c == ' ' || c.is_ascii_digit())?;
    let (name, oct) = up.split_at(split);
    let oct: i32 = oct.trim_start_matches([':', ' ']).trim().parse().ok()?;
    let name = name.trim();
    let pc = SHARP_NAMES
        .iter()
        .position(|n| *n == name)
        .or_else(|| FLAT_NAMES.iter().position(|n| *n == name))
        .or_else(|| {
            // "Bb" style flats.
            let b = name.strip_suffix('B').filter(|r| !r.is_empty())?;
            FLAT_NAMES.iter().position(|n| n.trim_end_matches('-') == b && n.ends_with('-'))
        })? as i32;
    let v = oct * 12 + pc;
    (0..128).contains(&v).then_some(v as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_lengths_from_manual() {
        // Manual p.183: 3/4 at 192 PPQ = 576 clicks, 4/4 = 768.
        assert_eq!(TimeSig::new(3, 4).bar_len(192), 576);
        assert_eq!(TimeSig::new(4, 4).bar_len(192), 768);
        assert_eq!(TimeSig::new(6, 8).bar_len(96), 288);
    }

    #[test]
    fn units() {
        assert_eq!(Unit::N64.clicks(192), 12);
        assert_eq!(Unit::N16T.clicks(192), 32);
        assert_eq!(Unit::N4T.clicks(96), 64);
    }

    #[test]
    fn quarters_clicks() {
        assert_eq!(parse_quarters_clicks("0:112", 192), Some(112));
        assert_eq!(parse_quarters_clicks(":12", 192), Some(12));
        assert_eq!(parse_quarters_clicks("-2:98", 192), Some(-(2 * 192 + 98)));
        assert_eq!(fmt_quarters_clicks(2 * 192 + 98, 192), "2:98");
    }

    #[test]
    fn notes() {
        assert_eq!(note_name(60, false), "C 5");
        assert_eq!(note_name(70, false), "A# 5");
        assert_eq!(note_name(70, true), "B- 5");
        assert_eq!(parse_note("A#:5"), Some(70));
        assert_eq!(parse_note("G 5"), Some(67));
        assert_eq!(parse_note("e-:4"), Some(51));
        assert_eq!(parse_note("64"), Some(64));
    }
}
