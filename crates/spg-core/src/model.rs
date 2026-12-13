//! Song / track / measure / event model (manual pp. 39–49, 89–93).

use crate::time::{Tick, TimeSig, Unit, DEFAULT_PPQ};
use serde::{Deserialize, Serialize};

pub const DEFAULT_TRACKS: usize = 64;
pub const NUM_BUFFERS: usize = 11; // 0..9 + Temp
pub const TEMP_BUFFER: usize = 10;
pub const NUM_MARKERS: usize = 10;
pub const NAME_LEN: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Note {
        pitch: u8,
        vel: u8,
        off_vel: u8,
        dur: Tick,
    },
    Program(u8),
    /// Channel aftertouch.
    Aftertouch(u8),
    /// -8192..=8191, 0 = centre.
    Bender(i16),
    /// Key (polyphonic) aftertouch.
    KeyAftertouch { pitch: u8, value: u8 },
    Controller { num: u8, value: u8 },
    /// SpG's own in-track tempo event (BPM 16..255).
    Tempo(u16),
    /// Raw data passed through (sysex etc).
    Raw(Vec<u8>),
}

/// MIDI Edit "classes" (manual p.90).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventClass {
    Program,
    Aftertouch,
    Bender,
    Tempo,
    KeyAftertouch,
    Controller,
}

impl EventClass {
    pub const ALL: [EventClass; 6] = [
        EventClass::Program,
        EventClass::Aftertouch,
        EventClass::Bender,
        EventClass::Tempo,
        EventClass::KeyAftertouch,
        EventClass::Controller,
    ];
    pub fn symbol(&self) -> char {
        match self {
            EventClass::Program => 'P',
            EventClass::Aftertouch => 'A',
            EventClass::Bender => 'B',
            EventClass::Tempo => 'T',
            EventClass::KeyAftertouch => 'K',
            EventClass::Controller => 'C',
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            EventClass::Program => "Program Change",
            EventClass::Aftertouch => "Aftertouch",
            EventClass::Bender => "Bender",
            EventClass::Tempo => "Tempo",
            EventClass::KeyAftertouch => "Key Aftertouch",
            EventClass::Controller => "Controller",
        }
    }
    pub fn value_range(&self) -> (i32, i32) {
        match self {
            EventClass::Bender => (-8192, 8191),
            EventClass::Tempo => (16, 255),
            _ => (0, 127),
        }
    }
}

impl EventKind {
    pub fn class(&self) -> Option<EventClass> {
        Some(match self {
            EventKind::Program(_) => EventClass::Program,
            EventKind::Aftertouch(_) => EventClass::Aftertouch,
            EventKind::Bender(_) => EventClass::Bender,
            EventKind::Tempo(_) => EventClass::Tempo,
            EventKind::KeyAftertouch { .. } => EventClass::KeyAftertouch,
            EventKind::Controller { .. } => EventClass::Controller,
            _ => return None,
        })
    }
    pub fn is_note(&self) -> bool {
        matches!(self, EventKind::Note { .. })
    }
    /// Controller number for controllers, pitch for key aftertouch, else 0.
    pub fn type_key(&self) -> u8 {
        match self {
            EventKind::Controller { num, .. } => *num,
            EventKind::KeyAftertouch { pitch, .. } => *pitch,
            _ => 0,
        }
    }
    pub fn value(&self) -> i32 {
        match self {
            EventKind::Program(v) | EventKind::Aftertouch(v) => *v as i32,
            EventKind::Bender(v) => *v as i32,
            EventKind::Tempo(v) => *v as i32,
            EventKind::KeyAftertouch { value, .. } => *value as i32,
            EventKind::Controller { value, .. } => *value as i32,
            EventKind::Note { vel, .. } => *vel as i32,
            EventKind::Raw(_) => 0,
        }
    }
    pub fn set_value(&mut self, v: i32) {
        let c7 = v.clamp(0, 127) as u8;
        match self {
            EventKind::Program(x) | EventKind::Aftertouch(x) => *x = c7,
            EventKind::Bender(x) => *x = v.clamp(-8192, 8191) as i16,
            EventKind::Tempo(x) => *x = v.clamp(16, 255) as u16,
            EventKind::KeyAftertouch { value, .. } => *value = c7,
            EventKind::Controller { value, .. } => *value = c7,
            EventKind::Note { vel, .. } => *vel = v.clamp(1, 127) as u8,
            EventKind::Raw(_) => {}
        }
    }
    pub fn make(class: EventClass, type_key: u8, value: i32) -> EventKind {
        let mut k = match class {
            EventClass::Program => EventKind::Program(0),
            EventClass::Aftertouch => EventKind::Aftertouch(0),
            EventClass::Bender => EventKind::Bender(0),
            EventClass::Tempo => EventKind::Tempo(120),
            EventClass::KeyAftertouch => EventKind::KeyAftertouch { pitch: type_key, value: 0 },
            EventClass::Controller => EventKind::Controller { num: type_key, value: 0 },
        };
        k.set_value(value);
        k
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Start in clicks relative to the start of the owning measure.
    pub start: Tick,
    pub kind: EventKind,
}

impl Event {
    pub fn note(start: Tick, pitch: u8, vel: u8, dur: Tick) -> Self {
        Event { start, kind: EventKind::Note { pitch, vel, off_vel: 64, dur } }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measure {
    pub ts: TimeSig,
    /// Sorted by start.
    pub events: Vec<Event>,
}

impl Measure {
    pub fn empty(ts: TimeSig) -> Self {
        Measure { ts, events: Vec::new() }
    }
    pub fn has_data(&self) -> bool {
        !self.events.is_empty()
    }
    pub fn sort(&mut self) {
        self.events.sort_by_key(|e| e.start);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VolMode {
    /// CC7, 0..127.
    Volume,
    /// Signed velocity offset -127..127 (the original's default for new tracks).
    #[default]
    Velocity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    /// 1-based port.
    pub port: u8,
    /// 1-based channel.
    pub channel: u8,
    /// 'A'..'Z' or None ('.').
    pub group: Option<char>,
    pub program: Option<u8>,
    /// Signed semitones.
    pub transpose: i16,
    pub quant: Option<Unit>,
    pub looped: bool,
    pub muted: bool,
    /// Signed clicks; positive = later.
    pub offset: Tick,
    pub vol_mode: VolMode,
    pub vol: Option<i16>,
    /// Signed -64..63 (0 = centre).
    pub pan: Option<i8>,
    pub measures: Vec<Measure>,
}

impl Default for Track {
    fn default() -> Self {
        Track {
            name: String::new(),
            port: 1,
            channel: 1,
            group: None,
            program: None,
            transpose: 0,
            quant: None,
            looped: false,
            muted: false,
            offset: 0,
            vol_mode: VolMode::Velocity,
            vol: None,
            pan: None,
            measures: Vec::new(),
        }
    }
}

impl Track {
    /// "Recorded" = has measures (possibly empty ones).
    pub fn is_recorded(&self) -> bool {
        !self.measures.is_empty()
    }
    pub fn has_data(&self) -> bool {
        self.measures.iter().any(|m| m.has_data())
    }
    /// Start tick of each measure plus the total length at the end (len = measures + 1).
    pub fn measure_starts(&self, ppq: u16) -> Vec<Tick> {
        let mut v = Vec::with_capacity(self.measures.len() + 1);
        let mut t = 0;
        v.push(0);
        for m in &self.measures {
            t += m.ts.bar_len(ppq);
            v.push(t);
        }
        v
    }
    pub fn length(&self, ppq: u16) -> Tick {
        self.measures.iter().map(|m| m.ts.bar_len(ppq)).sum()
    }
    pub fn measure_start(&self, idx: usize, ppq: u16) -> Tick {
        self.measures.iter().take(idx).map(|m| m.ts.bar_len(ppq)).sum()
    }
    /// Measure index containing absolute tick `t` (None if past the end).
    pub fn measure_at(&self, t: Tick, ppq: u16) -> Option<(usize, Tick)> {
        let mut s = 0;
        for (i, m) in self.measures.iter().enumerate() {
            let l = m.ts.bar_len(ppq);
            if t < s + l {
                return Some((i, s));
            }
            s += l;
        }
        None
    }
    /// All events with absolute ticks.
    pub fn abs_events(&self, ppq: u16) -> Vec<(Tick, &Event)> {
        let mut out = Vec::new();
        let mut s = 0;
        for m in &self.measures {
            for e in &m.events {
                out.push((s + e.start, e));
            }
            s += m.ts.bar_len(ppq);
        }
        out
    }
    /// Clear notes/events, keep settings (Main "Delete" with /KEEP semantics are applied by caller).
    pub fn clear_data(&mut self) {
        self.measures.clear();
    }
    /// A track without a name shows dashes, recorded or not (original 4.11).
    pub fn display_name(&self) -> String {
        if !self.name.is_empty() {
            self.name.clone()
        } else {
            "-".repeat(NAME_LEN)
        }
    }
    /// Rebuild measures from absolute events. Events beyond the existing measures extend
    /// the track with measures of `ts_for_new`.
    pub fn set_abs_events(&mut self, mut evs: Vec<(Tick, Event)>, ppq: u16, ts_for_new: TimeSig) {
        evs.sort_by_key(|(t, _)| *t);
        for m in &mut self.measures {
            m.events.clear();
        }
        if let Some((last, _)) = evs.last() {
            while self.length(ppq) <= *last {
                self.measures.push(Measure::empty(ts_for_new));
            }
        }
        let starts = self.measure_starts(ppq);
        let mut mi = 0;
        for (t, mut e) in evs {
            while mi + 1 < starts.len() - 1 && t >= starts[mi + 1] {
                mi += 1;
            }
            e.start = t - starts[mi];
            self.measures[mi].events.push(e);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkerFollow {
    #[default]
    Bars,
    Smpte,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub name: String,
    /// Absolute tick on the song bar ruler.
    pub pos: Tick,
    /// Seconds (for SMPTE follow).
    pub secs: f64,
    pub follow: MarkerFollow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Major,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Minor,
    Lochrian,
}

impl Mode {
    pub const ALL: [Mode; 7] =
        [Mode::Major, Mode::Dorian, Mode::Phrygian, Mode::Lydian, Mode::Mixolydian, Mode::Minor, Mode::Lochrian];
    pub fn steps(&self) -> [u8; 7] {
        match self {
            Mode::Major => [2, 2, 1, 2, 2, 2, 1],
            Mode::Dorian => [2, 1, 2, 2, 2, 1, 2],
            Mode::Phrygian => [1, 2, 2, 2, 1, 2, 2],
            Mode::Lydian => [2, 2, 2, 1, 2, 2, 1],
            Mode::Mixolydian => [2, 2, 1, 2, 2, 1, 2],
            Mode::Minor => [2, 1, 2, 2, 1, 2, 2],
            Mode::Lochrian => [1, 2, 2, 1, 2, 2, 2],
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Mode::Major => "Major",
            Mode::Dorian => "Dorian",
            Mode::Phrygian => "Phrygian",
            Mode::Lydian => "Lydian",
            Mode::Mixolydian => "Mixolydian",
            Mode::Minor => "Minor",
            Mode::Lochrian => "Lochrian",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySig {
    /// Pitch class 0..11.
    pub root: u8,
    pub mode: Mode,
}

impl KeySig {
    /// Pitch classes of the scale, ascending from root.
    pub fn scale(&self) -> [u8; 7] {
        let mut out = [0u8; 7];
        let mut pc = self.root;
        for (i, s) in self.mode.steps().iter().enumerate() {
            out[i] = pc % 12;
            pc += s;
        }
        out
    }
    pub fn contains(&self, pitch: u8) -> bool {
        self.scale().contains(&(pitch % 12))
    }
}

/// Where measure numbering / metronome meter comes from (Options "Source", manual p.181).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TsSource {
    CurTrk,
    FixTrk,
    #[default]
    Default,
    Smart,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub name: String,
    pub ppq: u16,
    /// Main-screen tempo (BPM).
    pub tempo: u16,
    pub tracks: Vec<Track>,
    /// 0-based track index of the tempo track.
    pub tempo_track: Option<usize>,
    /// Tempo Track window On-Off: when false, tempo changes are ignored.
    #[serde(default = "yes")]
    pub tempo_track_on: bool,
    pub ts_source: TsSource,
    pub default_ts: TimeSig,
    pub fixed_ts_track: usize,
    pub keysig: KeySig,
    pub buffers: Vec<Option<Vec<Measure>>>,
    pub buffer_names: Vec<String>,
    pub markers: Vec<Option<Marker>>,
    pub notepad: String,
    /// Track index soloed from Main (S / Shift-F8).
    pub solo: Option<usize>,
    /// Mute states saved by Group Solo (restored by EndSolo).
    pub saved_mutes: Option<Vec<bool>>,
    /// The Librarian setup saved with the song (as SpG did), kept as the setup file's
    /// text so the core needs no Librarian types.
    #[serde(default)]
    pub librarian_setup: Option<String>,
}

fn yes() -> bool {
    true
}

impl Default for Song {
    fn default() -> Self {
        Song::new(DEFAULT_TRACKS)
    }
}

impl Song {
    pub fn new(num_tracks: usize) -> Self {
        Song {
            name: "NEW-SONG".into(),
            ppq: DEFAULT_PPQ,
            tempo: 120,
            tracks: vec![Track::default(); num_tracks],
            tempo_track: None,
            tempo_track_on: true,
            ts_source: TsSource::Default,
            default_ts: TimeSig::default(),
            fixed_ts_track: 0,
            keysig: KeySig::default(),
            buffers: vec![None; NUM_BUFFERS],
            buffer_names: (0..NUM_BUFFERS)
                .map(|i| if i == TEMP_BUFFER { "Temp".into() } else { format!("Buffer {i}") })
                .collect(),
            markers: vec![None; NUM_MARKERS],
            notepad: String::new(),
            solo: None,
            saved_mutes: None,
            librarian_setup: None,
        }
    }

    /// Whether a track is audible considering mute + solo.
    pub fn is_audible(&self, idx: usize) -> bool {
        match self.solo {
            Some(s) => s == idx,
            None => !self.tracks[idx].muted,
        }
    }

    /// Longest track (by length in ticks).
    pub fn longest_track(&self) -> Option<usize> {
        let ppq = self.ppq;
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_recorded())
            .max_by_key(|(_, t)| t.length(ppq))
            .map(|(i, _)| i)
    }

    /// Track that defines the bar ruler (status bar:beat, metronome accents).
    pub fn ruler_track(&self, current: usize) -> Option<usize> {
        match self.ts_source {
            TsSource::CurTrk => Some(current).filter(|&i| self.tracks[i].is_recorded()),
            TsSource::FixTrk => Some(self.fixed_ts_track).filter(|&i| self.tracks[i].is_recorded()),
            TsSource::Default => None,
            TsSource::Smart => {
                if self.tracks[current].is_recorded() {
                    Some(current)
                } else {
                    self.longest_track()
                }
            }
        }
    }

    /// Meter + bar start for absolute tick `t` on the ruler (bar index 0-based).
    pub fn ruler_bar_at(&self, t: Tick, current: usize) -> (i64, Tick, TimeSig) {
        let ppq = self.ppq;
        if t < 0 {
            let l = self.default_ts.bar_len(ppq);
            let bar = (t.div_euclid(l)) as i64;
            return (bar, bar * l, self.default_ts);
        }
        let mut s = 0;
        let mut bar = 0i64;
        if let Some(ti) = self.ruler_track(current) {
            for m in &self.tracks[ti].measures {
                let l = m.ts.bar_len(ppq);
                if t < s + l {
                    return (bar, s, m.ts);
                }
                s += l;
                bar += 1;
            }
        }
        let l = self.default_ts.bar_len(ppq);
        let extra = (t - s) / l;
        (bar + extra, s + extra * l, self.default_ts)
    }

    /// Bar:beat:click for display (1-based bar and beat).
    pub fn bar_beat(&self, t: Tick, current: usize) -> crate::time::BarBeat {
        let (bar, start, ts) = self.ruler_bar_at(t, current);
        let within = t - start;
        let bl = ts.beat_len(self.ppq);
        crate::time::BarBeat { bar: bar + 1, beat: within / bl + 1, click: within % bl }
    }

    /// Absolute tick at the start of 0-based bar on the given track (falls back to default meter).
    pub fn bar_start_on_track(&self, track: usize, bar: usize) -> Tick {
        let ppq = self.ppq;
        let t = &self.tracks[track];
        if bar <= t.measures.len() {
            t.measure_start(bar, ppq)
        } else {
            t.length(ppq) + (bar - t.measures.len()) as Tick * self.default_ts.bar_len(ppq)
        }
    }

    pub fn highest_empty_track(&self) -> Option<usize> {
        (0..self.tracks.len()).rev().find(|&i| !self.tracks[i].is_recorded() && self.tracks[i].name.is_empty())
    }

    pub fn first_empty_track(&self) -> Option<usize> {
        (0..self.tracks.len()).find(|&i| !self.tracks[i].is_recorded() && self.tracks[i].name.is_empty())
    }

    /// Song length in ticks (longest non-looped track, or longest track if all loop).
    pub fn length(&self) -> Tick {
        let ppq = self.ppq;
        let nonloop = self.tracks.iter().filter(|t| !t.looped).map(|t| t.length(ppq)).max().unwrap_or(0);
        if nonloop > 0 {
            nonloop
        } else {
            self.tracks.iter().map(|t| t.length(ppq)).max().unwrap_or(0)
        }
    }

    /// Change PPQ, converting every tick value (manual p.191).
    pub fn convert_ppq(&mut self, new_ppq: u16) {
        if new_ppq == self.ppq {
            return;
        }
        let (n, d) = (new_ppq as Tick, self.ppq as Tick);
        let sc = |t: Tick| (t * n + d / 2).div_euclid(d);
        for tr in &mut self.tracks {
            tr.offset = sc(tr.offset);
            for m in &mut tr.measures {
                for e in &mut m.events {
                    e.start = sc(e.start);
                    if let EventKind::Note { dur, .. } = &mut e.kind {
                        *dur = sc(*dur).max(1);
                    }
                }
            }
        }
        for b in self.buffers.iter_mut().flatten() {
            for m in b {
                for e in &mut m.events {
                    e.start = sc(e.start);
                    if let EventKind::Note { dur, .. } = &mut e.kind {
                        *dur = sc(*dur).max(1);
                    }
                }
            }
        }
        for m in self.markers.iter_mut().flatten() {
            m.pos = sc(m.pos);
        }
        self.ppq = new_ppq;
    }
}

/// Controller names from the MIDI Edit screen (manual p.91).
pub fn controller_name(n: u8) -> Option<&'static str> {
    Some(match n {
        1 => "MOD WHEEL",
        2 => "BREATH",
        4 => "FOOT PEDAL",
        5 => "PORTAMENTO TIME",
        6 => "DATA SLIDER",
        7 => "MAIN VOLUME",
        8 => "CONTINUOUS RELEASE",
        9 => "PARAMETER NUMBER",
        10 => "PAN POSITION",
        64 => "DAMPER SWITCH",
        65 => "PORTAMENTO SWITCH",
        66 => "SOSTENUTO SWITCH",
        67 => "SOFT SWITCH",
        68 => "2ND RELEASE SWITCH",
        96 => "DATA PLUS",
        97 => "DATA MINUS",
        122 => "LOCAL CONTROL",
        123 => "ALL NOTES OFF",
        124 => "OMNI MODE OFF",
        125 => "OMNI MODE ON",
        126 => "MONO MODE ON",
        127 => "POLY MODE ON",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales() {
        let c_major = KeySig { root: 0, mode: Mode::Major };
        assert_eq!(c_major.scale(), [0, 2, 4, 5, 7, 9, 11]);
        let a_minor = KeySig { root: 9, mode: Mode::Minor };
        assert_eq!(a_minor.scale(), [9, 11, 0, 2, 4, 5, 7]);
    }

    #[test]
    fn set_abs_events_extends_and_splits() {
        let mut t = Track::default();
        t.set_abs_events(
            vec![(0, Event::note(0, 60, 100, 96)), (800, Event::note(0, 62, 100, 96))],
            192,
            TimeSig::new(4, 4),
        );
        assert_eq!(t.measures.len(), 2);
        assert_eq!(t.measures[1].events[0].start, 800 - 768);
    }

    #[test]
    fn ruler_counts_bars_and_beats() {
        let mut s = Song::new(4);
        s.ts_source = TsSource::Smart;
        s.tracks[0].measures = vec![Measure::empty(TimeSig::new(3, 4)); 2];
        let bb = s.bar_beat(576 + 192 + 5, 0);
        assert_eq!((bb.bar, bb.beat, bb.click), (2, 2, 5));
        // Past the end falls back to default 4/4.
        let bb = s.bar_beat(1152 + 768, 0);
        assert_eq!((bb.bar, bb.beat), (4, 1));
    }

    #[test]
    fn ppq_conversion() {
        let mut s = Song::new(1);
        s.tracks[0].measures.push(Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(192, 60, 100, 96)] });
        s.convert_ppq(96);
        assert_eq!(s.tracks[0].measures[0].events[0].start, 96);
        assert_eq!(s.tracks[0].length(96), 384);
    }
}

/// Bytes a track's bars take in SpG's internal (.SNG) encoding: per bar a 5-byte header,
/// 6 bytes per note piece (notes crossing bar lines store one piece per bar), 5 bytes per
/// other event. Used for the original's "Mem" displays.
pub fn encoded_bar_bytes(measures: &[Measure], ppq: u16) -> usize {
    let starts: Vec<crate::Tick> = measures
        .iter()
        .scan(0, |acc, m| {
            let s = *acc;
            *acc += m.ts.bar_len(ppq);
            Some(s)
        })
        .collect();
    let mut bytes = 5 * measures.len();
    for (i, m) in measures.iter().enumerate() {
        for e in &m.events {
            match e.kind {
                EventKind::Note { dur, .. } => {
                    let end = starts[i] + e.start + dur;
                    let mut pieces = 1;
                    let mut j = i + 1;
                    while j < measures.len() && starts[j] < end {
                        pieces += 1;
                        j += 1;
                    }
                    bytes += 6 * pieces;
                }
                _ => bytes += 5,
            }
        }
    }
    bytes
}

impl Song {
    /// "Mem" on the edit screens: free bytes in the current track (64K segment).
    pub fn track_mem_free(&self, t: usize) -> i64 {
        65535 - (encoded_bar_bytes(&self.tracks[t].measures, self.ppq) as i64 + 1)
    }

    /// "Mem" on the other screens: free song memory (SpG 4.11 heap, 64 tracks).
    pub fn mem_free(&self) -> i64 {
        let alloc = |bars: &[Measure]| -> i64 {
            let len = encoded_bar_bytes(bars, self.ppq) as i64 + 1;
            (len + 32 + 15) / 16 * 16
        };
        let tracks: i64 = self.tracks.iter().filter(|t| t.is_recorded()).map(|t| alloc(&t.measures)).sum();
        let bufs: i64 = self.buffers.iter().flatten().filter(|b| !b.is_empty()).map(|b| alloc(b)).sum();
        316_704 - tracks - bufs
    }
}
