//! Real-time transport: playback, record, metronome, MIDI thru, MIDI clock out.
//!
//! The engine runs on its own thread. Events are scheduled with CoreMIDI host-time
//! stamps a short lookahead ahead of "now", so UI work never causes timing jitter.

use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use spg_core::ops::RecordedMsg;
use spg_core::render::{render_song, tempo_map, Msg, TempoMap, TrackTimeline};
use spg_core::{Song, Tick};
use spg_midi::{host_now, host_to_nanos, nanos_to_host, InMsg, Midi, PortConfig};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

pub mod audio;

const LOOKAHEAD_NS: u64 = 15_000_000;
const VIRTUAL_LOOKAHEAD_NS: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetroOutput {
    #[default]
    Speaker,
    Midi,
    Both,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetronomeCfg {
    pub on: bool,
    pub output: MetroOutput,
    pub port: u8,
    pub channel: u8,
    /// (accented, unaccented)
    pub freq: (u16, u16),
    pub note: (u8, u8),
    pub vel: (u8, u8),
    pub dur_ms: (u16, u16),
}

impl Default for MetronomeCfg {
    fn default() -> Self {
        MetronomeCfg {
            on: false,
            output: MetroOutput::Speaker,
            port: 1,
            channel: 1,
            freq: (1569, 523),
            note: (67, 60),
            vel: (90, 64),
            dur_ms: (60, 40),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThruMode {
    Off,
    #[default]
    Current,
    Map,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThruCfg {
    pub mode: ThruMode,
    pub rechannel: bool,
    /// Map mode: matrix[input-1][output-1].
    pub matrix: Vec<Vec<bool>>,
    /// Map mode rechannel per output (None = "--"). Saved as -1 for None:
    /// TOML can't hold a missing value inside an array.
    #[serde(with = "opt_list")]
    pub out_channel: Vec<Option<u8>>,
}

mod opt_list {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[Option<u8>], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|c| c.map_or(-1, i16::from)))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Option<u8>>, D::Error> {
        Ok(Vec::<i16>::deserialize(d)?.into_iter().map(|c| u8::try_from(c).ok()).collect())
    }
}

impl Default for ThruCfg {
    fn default() -> Self {
        ThruCfg { mode: ThruMode::Off, rechannel: false, matrix: vec![vec![false; 16]; 2], out_channel: vec![None; 16] }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RealTimeOut {
    On,
    #[default]
    Off,
    NoSpp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Programs {
    #[default]
    On,
    Off,
    Dynamic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockIn {
    #[default]
    Internal,
    /// MIDI clock; Continue is treated as Start.
    NoSpp,
    /// MIDI clock with Song Position Pointer chase.
    SongPtr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineCfg {
    pub clock_in: ClockIn,
    /// Input port carrying sync (0 = any).
    pub sync_in_port: u8,
    pub metronome: MetronomeCfg,
    pub thru: ThruCfg,
    pub real_time_out: RealTimeOut,
    pub sync_out_port: u8,
    pub programs: Programs,
    pub xped: bool,
}

impl Default for EngineCfg {
    fn default() -> Self {
        EngineCfg {
            clock_in: ClockIn::Internal,
            sync_in_port: 1,
            metronome: MetronomeCfg::default(),
            thru: ThruCfg::default(),
            real_time_out: RealTimeOut::Off,
            sync_out_port: 1,
            programs: Programs::On,
            xped: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RecSpec {
    /// Track receiving the data (H_Multi passes several via `multi`).
    pub track: usize,
    /// 0-based bar where recording starts.
    pub from_bar: usize,
    /// Tick where recording starts (bar start on the track).
    pub from_tick: Tick,
    /// Input port filter (None = all inputs).
    pub input_port: Option<u8>,
    /// Punch range (ticks): only data inside is kept.
    pub punch: Option<(Tick, Tick)>,
    /// H_Multi: (block of tracks, fixed mode).
    pub multi: Option<(Vec<usize>, bool)>,
    /// Punch: (in bar, out bar).
    pub punch_bars: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct PlaySpec {
    /// Tick to start sounding from (bar start).
    pub from: Tick,
    /// Count-in ticks before `from` (lead-in).
    pub lead_in: Tick,
    /// Stop at this tick (Play Range / punch) if set.
    pub stop_at: Option<Tick>,
    /// Loop [from, stop_at) (Play Range loop).
    pub loop_range: bool,
    pub send_init: bool,
    pub record: Option<RecSpec>,
    /// Current track (for SMART meter + thru).
    pub current_track: usize,
}

pub enum Cmd {
    /// SysEx messages one after another on a port: (message, pause after it in ms). On
    /// a 5-pin port each byte takes 320 µs, so the next message waits for the wire.
    SendSeq(u8, Vec<(Vec<u8>, u64)>),
    /// MIDI Data Analyzer's timecode test: 30 f/s non-drop MTC quarter frames on a port
    /// (None stops).
    MtcTest(Option<u8>),
    SetSong(Arc<Song>),
    Play(PlaySpec),
    Stop,
    SetTempo(u16),
    SetCfg(EngineCfg),
    SetCurrentTrack(usize),
    /// Send immediately (QWERTY synth, note trigger, kill controllers).
    SendNow(u8, Vec<u8>),
    /// Note on now + note off after ms.
    PlayNote { port: u8, ch: u8, pitch: u8, vel: u8, ms: u32 },
    /// QWERTY synth note: sounds like PlayNote and is recorded when recording.
    QwertyNote { port: u8, ch: u8, pitch: u8, vel: u8, ms: u32 },
    SetPorts(PortConfig),
    RefreshPorts,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transport {
    #[default]
    Stopped,
    Playing,
    /// Armed, waiting for external MIDI clock Start/Continue.
    WaitingSync,
    /// Record armed, still in lead-in.
    RecArmed,
    Recording,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub transport: Transport,
    /// Current song position (at "now").
    pub tick: Tick,
    pub bpm: f64,
    /// Number of output ports configured.
    pub num_ports: usize,
    pub port_labels: Vec<String>,
    /// Ports that currently resolve to an endpoint.
    pub ports_active: Vec<bool>,
    pub last_error: Option<String>,
    /// Incremented each time a message arrives (for activity indicators).
    pub midi_in_count: u64,
}

pub enum Notice {
    /// Recording finished: data to commit.
    Recorded { spec: RecSpec, msgs: Vec<RecordedMsg>, end_tick: Tick },
    Stopped { at: Tick },
    /// Incoming message (forwarded for Step Record / QWERTY etc).
    Input(InMsg),
}

pub struct EngineHandle {
    pub tx: Sender<Cmd>,
    pub status: Arc<Mutex<Status>>,
    pub notices: Receiver<Notice>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl EngineHandle {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    pub fn status(&self) -> Status {
        self.status.lock().clone()
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Start the engine. If CoreMIDI fails, the engine still runs (silently) and reports the error.
pub fn start(ports: PortConfig, cfg: EngineCfg) -> EngineHandle {
    let (tx, rx) = crossbeam_channel::unbounded();
    let (ntx, nrx) = crossbeam_channel::unbounded();
    let status = Arc::new(Mutex::new(Status { bpm: 120.0, ..Default::default() }));
    let st = status.clone();
    let thread = std::thread::Builder::new()
        .name("spg-engine".into())
        .spawn(move || {
            let (midi, in_rx) = match Midi::new(ports) {
                Ok((m, r)) => (Some(m), r),
                Err(e) => {
                    st.lock().last_error = Some(e.to_string());
                    (None, crossbeam_channel::never())
                }
            };
            let mut eng = Engine::new(midi, cfg, st, ntx);
            eng.run(rx, in_rx);
        })
        .expect("spawn engine");
    EngineHandle { tx, status, notices: nrx, thread: Some(thread) }
}

struct Cursor {
    idx: usize,
    /// Loop iteration offset (ticks).
    base: Tick,
}

#[derive(Default)]
struct ExtSync {
    /// Song position from the last SPP (ticks).
    spp_tick: Tick,
    /// Clocks received since start.
    clocks: i64,
    start_tick: Tick,
    last_clock: u64,
    bpm: f64,
    meter: ClockMeter,
}

/// Tempo of an external MIDI clock, averaged over the last two beats (48 clocks)
/// so per-clock jitter cancels out. `shown` is the whole-number value for the
/// status line; it moves only when the average is clearly off it, so it does
/// not flicker between two neighbours.
#[derive(Default)]
struct ClockMeter {
    /// Host times of the last clocks, in nanoseconds.
    times: std::collections::VecDeque<u64>,
    shown: f64,
}

impl ClockMeter {
    const WINDOW: usize = 49;

    /// Add a clock at `ns`; returns the averaged tempo once two clocks are in.
    fn push(&mut self, ns: u64) -> Option<f64> {
        if let Some(&last) = self.times.back() {
            let inst = 60.0e9 / (24.0 * ns.saturating_sub(last).max(1) as f64);
            if !(8.0..400.0).contains(&inst) {
                // A gap (clock stopped) or garbage: start averaging afresh.
                self.times.clear();
            }
        }
        self.times.push_back(ns);
        while self.times.len() > Self::WINDOW {
            self.times.pop_front();
        }
        let n = self.times.len();
        if n < 2 {
            return None;
        }
        let span = (self.times[n - 1] - self.times[0]) as f64;
        let bpm = 60.0e9 * (n - 1) as f64 / (24.0 * span);
        if self.shown == 0.0 || (bpm - self.shown).abs() >= 0.8 {
            self.shown = bpm.round();
        }
        Some(bpm)
    }
}

struct Playing {
    /// Following external MIDI clock.
    external: bool,
    spec: PlaySpec,
    map: TempoMap,
    /// Host time of tick `anchor_tick`.
    anchor_host: u64,
    anchor_tick: Tick,
    anchor_secs: f64,
    /// Everything up to (excluding) this tick has been scheduled.
    sched_tick: Tick,
    cursors: Vec<Cursor>,
    next_beat: Tick,
    /// Speaker clicks are scheduled further ahead than MIDI (audio output latency).
    next_click: Tick,
    next_clock: Tick,
    recorded: Vec<RecordedMsg>,
    started_rec: bool,
}

struct Engine {
    midi: Option<Midi>,
    cfg: EngineCfg,
    status: Arc<Mutex<Status>>,
    notices: Sender<Notice>,
    song: Arc<Song>,
    timelines: Vec<TrackTimeline>,
    tempo: u16,
    current_track: usize,
    playing: Option<Playing>,
    /// Sounding notes: (port, status&0x0F | 0x80, pitch) -> count.
    sounding: HashMap<(u8, u8, u8), u32>,
    /// Note-offs scheduled for the future (host time, port, bytes).
    future_offs: Vec<(u64, u8, [u8; 3])>,
    /// Immediate notes to turn off later (QWERTY / note trigger).
    timed_offs: Vec<(u64, u8, [u8; 3])>,
    /// QWERTY note-offs to record when due.
    rec_offs: Vec<(u64, [u8; 3])>,
    /// Play request waiting for external sync.
    armed: Option<PlaySpec>,
    ext: ExtSync,
    clicker: Option<audio::Clicker>,
    /// MTC test generator: (port, start host time, next quarter frame).
    mtc_test: Option<(u8, u64, u64)>,
    /// Thru notes currently held (port, bytes) — released when thru routing changes.
    thru_held: HashMap<(u8, u8, u8), u8>,
}

impl Engine {
    fn new(midi: Option<Midi>, cfg: EngineCfg, status: Arc<Mutex<Status>>, notices: Sender<Notice>) -> Self {
        let e = Engine {
            midi,
            cfg,
            status,
            notices,
            song: Arc::new(Song::default()),
            timelines: Vec::new(),
            tempo: 120,
            current_track: 0,
            playing: None,
            sounding: HashMap::new(),
            future_offs: Vec::new(),
            timed_offs: Vec::new(),
            rec_offs: Vec::new(),
            armed: None,
            ext: ExtSync::default(),
            clicker: None,
            mtc_test: None,
            thru_held: HashMap::new(),
        };
        e.publish_ports();
        e
    }

    fn publish_ports(&self) {
        let mut st = self.status.lock();
        if let Some(m) = &self.midi {
            st.num_ports = m.num_outputs();
            st.port_labels = m.config().outputs.iter().map(|o| o.label()).collect();
            st.ports_active = (1..=m.num_outputs()).map(|p| m.port_active(p as u8)).collect();
        }
    }

    fn run(&mut self, rx: Receiver<Cmd>, in_rx: Receiver<InMsg>) {
        if self.cfg.metronome.on {
            self.ensure_clicker();
        }
        loop {
            while let Ok(c) = rx.try_recv() {
                if !self.handle(c) {
                    self.stop();
                    return;
                }
            }
            while let Ok(m) = in_rx.try_recv() {
                self.on_input(m);
            }
            if let Some(m) = &mut self.midi {
                if m.setup_changed.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = m.refresh();
                    self.publish_ports();
                }
            }
            self.tick();
            std::thread::sleep(Duration::from_micros(800));
        }
    }

    fn handle(&mut self, c: Cmd) -> bool {
        match c {
            Cmd::Quit => return false,
            Cmd::SetSong(s) => self.set_song(s),
            Cmd::Play(spec) => {
                if self.cfg.clock_in != ClockIn::Internal && self.playing.is_none() {
                    self.armed = Some(spec);
                    self.status.lock().transport = Transport::WaitingSync;
                } else {
                    self.play(spec)
                }
            }
            Cmd::Stop => {
                if self.armed.take().is_some() {
                    self.status.lock().transport = Transport::Stopped;
                }
                self.stop()
            }
            Cmd::QwertyNote { port, ch, pitch, vel, ms } => {
                let c = (ch.clamp(1, 16) - 1) & 0x0F;
                let now = host_now();
                self.send(port, 0, &[0x90 | c, pitch, vel]);
                let off = now + nanos_to_host(ms as u64 * 1_000_000);
                self.timed_offs.push((off, port, [0x80 | c, pitch, 0]));
                self.record_msg(now, 1, &[0x90 | c, pitch, vel]);
                self.rec_offs.push((off, [0x80 | c, pitch, 0]));
            }
            Cmd::SetTempo(t) => {
                self.tempo = t;
                let mut s = (*self.song).clone();
                s.tempo = t;
                self.set_song(Arc::new(s));
            }
            Cmd::SetCfg(c) => {
                if c.thru != self.cfg.thru {
                    self.release_thru();
                }
                self.cfg = c;
                if self.cfg.metronome.on {
                    self.ensure_clicker();
                }
            }
            Cmd::SetCurrentTrack(t) => {
                if t != self.current_track {
                    self.release_thru();
                }
                self.current_track = t;
            }
            Cmd::SendNow(port, bytes) => self.send(port, 0, &bytes),
            Cmd::SendSeq(port, msgs) => {
                let mut at = host_now() + nanos_to_host(2_000_000);
                for (m, pause) in msgs {
                    let h = if self.is_virtual(port) { 0 } else { at };
                    self.send(port, h, &m);
                    at += nanos_to_host(m.len() as u64 * 320_000 + pause * 1_000_000);
                }
            }
            Cmd::MtcTest(p) => self.mtc_test = p.map(|port| (port, host_now() + nanos_to_host(5_000_000), 0)),
            Cmd::PlayNote { port, ch, pitch, vel, ms } => {
                let c = (ch.clamp(1, 16) - 1) & 0x0F;
                self.send(port, 0, &[0x90 | c, pitch, vel]);
                self.timed_offs.push((host_now() + nanos_to_host(ms as u64 * 1_000_000), port, [0x80 | c, pitch, 0]));
            }
            Cmd::SetPorts(p) => {
                self.all_notes_off();
                if let Some(m) = &mut self.midi {
                    if let Err(e) = m.apply_config(p) {
                        self.status.lock().last_error = Some(e.to_string());
                    }
                }
                self.publish_ports();
            }
            Cmd::RefreshPorts => {
                if let Some(m) = &mut self.midi {
                    let _ = m.refresh();
                }
                self.publish_ports();
            }
        }
        true
    }

    fn send(&self, port: u8, host_time: u64, bytes: &[u8]) {
        if let Some(m) = &self.midi {
            m.send(port, host_time, bytes);
        }
    }

    fn is_virtual(&self, port: u8) -> bool {
        self.midi.as_ref().map(|m| m.is_virtual(port)).unwrap_or(false)
    }

    fn set_song(&mut self, s: Arc<Song>) {
        let progs = self.cfg.programs != Programs::Off;
        self.tempo = s.tempo;
        self.timelines = render_song(&s, progs);
        self.song = s;
        // Re-sync cursors and tempo while playing (edits, mute/solo, tempo changes).
        if let Some(p) = self.playing.take() {
            let now = host_now();
            let cur_tick = self.tick_at_host(&p, now);
            let map = self.make_map(&p.spec);
            let mut np = p;
            np.anchor_secs = map.tick_to_secs(cur_tick);
            np.anchor_tick = cur_tick;
            np.anchor_host = now;
            np.map = map;
            // Silence notes from tracks that became inaudible.
            let resume = np.sched_tick;
            np.cursors = self.seek_cursors(resume, np.spec.loop_range.then_some(()).and(np.spec.stop_at).map(|e| (np.spec.from, e)));
            self.playing = Some(np);
            self.silence_inaudible();
        }
        self.status.lock().bpm = self.tempo as f64;
    }

    fn make_map(&self, _spec: &PlaySpec) -> TempoMap {
        tempo_map(&self.song)
    }

    fn silence_inaudible(&mut self) {
        let song = self.song.clone();
        let audible_ports: Vec<(u8, u8)> = self
            .timelines
            .iter()
            .filter(|tl| song.is_audible(tl.track))
            .map(|tl| (tl.port, song.tracks[tl.track].channel - 1))
            .collect();
        let keys: Vec<_> = self.sounding.keys().cloned().collect();
        for k in keys {
            if !audible_ports.contains(&(k.0, k.1 & 0x0F)) {
                self.send(k.0, 0, &[0x80 | (k.1 & 0x0F), k.2, 0]);
                self.sounding.remove(&k);
            }
        }
    }

    /// Position each track cursor at the first event >= t.
    fn seek_cursors(&self, t: Tick, loop_range: Option<(Tick, Tick)>) -> Vec<Cursor> {
        let _ = loop_range;
        self.timelines
            .iter()
            .map(|tl| {
                let base = if tl.looped && tl.length > 0 && t >= tl.length { (t / tl.length) * tl.length } else { 0 };
                let local = t - base;
                let idx = tl.events.partition_point(|e| e.tick < local);
                Cursor { idx, base }
            })
            .collect()
    }

    fn play(&mut self, spec: PlaySpec) {
        if self.playing.is_some() {
            self.stop();
        }
        self.current_track = spec.current_track;
        let map = tempo_map(&self.song);
        let start = spec.from - spec.lead_in;
        // Start a little in the future so the first events are on time; with the speaker
        // metronome, past the audio output latency so beat 1 is heard on time too.
        let speaker = self.cfg.metronome.on && matches!(self.cfg.metronome.output, MetroOutput::Speaker | MetroOutput::Both);
        if speaker {
            self.ensure_clicker();
        }
        let pre = match (&self.clicker, speaker) {
            (Some(c), true) => (c.latency_ns() + 5_000_000).clamp(5_000_000, 100_000_000),
            _ => 5_000_000,
        };
        // Initial program / volume / pan (sent from Main start, manual p.47). On a 5-pin
        // MIDI port each byte takes 320 µs, so the start waits until the burst is out;
        // otherwise it delays the first beats.
        let mut burst: HashMap<u8, u64> = HashMap::new();
        if spec.send_init && self.cfg.programs != Programs::Dynamic {
            let song = self.song.clone();
            for tl in &self.timelines {
                if song.is_audible(tl.track) {
                    for m in &tl.init {
                        if self.cfg.programs == Programs::Off && m.status() & 0xF0 == 0xC0 {
                            continue;
                        }
                        self.send(tl.port, 0, m.bytes());
                        if !self.is_virtual(tl.port) {
                            *burst.entry(tl.port).or_default() += m.bytes().len() as u64;
                        }
                    }
                }
            }
        }
        let burst_ns = burst.values().max().map(|b| b * 320_000 + 2_000_000).unwrap_or(0);
        let now = host_now() + nanos_to_host(pre.max(burst_ns).min(300_000_000));
        // MIDI clock out.
        if self.cfg.real_time_out != RealTimeOut::Off {
            let p = self.cfg.sync_out_port;
            if spec.from == 0 || self.cfg.real_time_out == RealTimeOut::NoSpp {
                self.send(p, now, &[0xFA]);
            } else {
                let sixteenths = (spec.from * 4 / self.song.ppq as Tick).clamp(0, 16383) as u16;
                self.send(p, now, &[0xF2, (sixteenths & 0x7F) as u8, (sixteenths >> 7) as u8]);
                self.send(p, now, &[0xFB]);
            }
        }
        let cursors = self.seek_cursors(spec.from.max(0), None);
        let clock_step = (self.song.ppq / 24).max(1) as Tick;
        let p = Playing {
            external: false,
            anchor_secs: map.tick_to_secs(start),
            map,
            anchor_host: now,
            anchor_tick: start,
            sched_tick: start,
            cursors,
            next_beat: start,
            next_click: start,
            next_clock: spec.from.div_euclid(clock_step) * clock_step,
            recorded: Vec::new(),
            started_rec: false,
            spec,
        };
        let tr = if p.spec.record.is_some() { if p.spec.lead_in > 0 { Transport::RecArmed } else { Transport::Recording } } else { Transport::Playing };
        self.playing = Some(p);
        let mut st = self.status.lock();
        st.transport = tr;
        st.tick = start;
    }

    fn host_at_tick(&self, p: &Playing, t: Tick) -> u64 {
        let secs = p.map.tick_to_secs(t) - p.anchor_secs;
        if secs >= 0.0 {
            p.anchor_host + nanos_to_host((secs * 1e9) as u64)
        } else {
            p.anchor_host.saturating_sub(nanos_to_host((-secs * 1e9) as u64))
        }
    }

    fn tick_at_host(&self, p: &Playing, h: u64) -> Tick {
        self.tick_at_host_f(p, h).floor() as Tick
    }

    fn tick_at_host_f(&self, p: &Playing, h: u64) -> f64 {
        let dsecs = if h >= p.anchor_host {
            host_to_nanos(h - p.anchor_host) as f64 / 1e9
        } else {
            -(host_to_nanos(p.anchor_host - h) as f64 / 1e9)
        };
        p.map.secs_to_tick(p.anchor_secs + dsecs)
    }

    fn tick(&mut self) {
        let now = host_now();
        self.mtc_tick(now);
        // Timed note-offs for immediate notes.
        if !self.rec_offs.is_empty() {
            let due: Vec<_> = self.rec_offs.iter().filter(|(t, _)| *t <= now).cloned().collect();
            self.rec_offs.retain(|(t, _)| *t > now);
            for (t, b) in due {
                self.record_msg(t, 1, &b);
            }
        }
        if !self.timed_offs.is_empty() {
            let due: Vec<_> = self.timed_offs.iter().filter(|(t, _, _)| *t <= now).cloned().collect();
            self.timed_offs.retain(|(t, _, _)| *t > now);
            for (_, p, b) in due {
                self.send(p, 0, &b);
            }
        }
        self.future_offs.retain(|(t, _, _)| *t > now);
        let Some(mut p) = self.playing.take() else { return };
        let now_tick = self.tick_at_host(&p, now);
        // Recording state.
        {
            let mut st = self.status.lock();
            st.tick = now_tick;
            if let Some(r) = &p.spec.record {
                if now_tick >= r.from_tick && !p.started_rec {
                    p.started_rec = true;
                    st.transport = Transport::Recording;
                }
            }
        }
        // Stop / loop at stop_at.
        if let Some(end) = p.spec.stop_at {
            if now_tick >= end {
                if p.spec.loop_range && p.spec.record.is_none() {
                    // Restart the range (short pause like SpG).
                    let spec = p.spec.clone();
                    self.playing = Some(p);
                    self.stop_notes_only();
                    self.playing = None;
                    self.play(PlaySpec { lead_in: 0, send_init: false, ..spec });
                    return;
                }
                self.playing = Some(p);
                self.stop();
                return;
            }
        }
        // End of song: stop when nothing is left to play (unless recording or looping tracks).
        if p.spec.record.is_none() && p.spec.stop_at.is_none() {
            let song_len = self.song.length();
            let any_loop = self.timelines.iter().any(|tl| tl.looped && self.song.is_audible(tl.track) && tl.length > 0);
            let last_off = self.timelines.iter().filter_map(|tl| tl.events.last().map(|e| e.tick)).max().unwrap_or(0);
            if !any_loop && now_tick > song_len.max(last_off) + self.song.ppq as Tick / 2 {
                self.playing = Some(p);
                self.stop();
                return;
            }
        }
        // Schedule window.
        let win_hw = now + nanos_to_host(LOOKAHEAD_NS);
        let win_virt = now + nanos_to_host(VIRTUAL_LOOKAHEAD_NS);
        let end_tick_hw = self.tick_at_host(&p, win_hw) + 1;
        let end_tick_virt = self.tick_at_host(&p, win_virt) + 1;
        let song = self.song.clone();
        let stop_at = p.spec.stop_at;
        let from = p.spec.from;
        let mut cursors = std::mem::take(&mut p.cursors);
        for (ti, tl) in self.timelines.iter().enumerate() {
            let virt = self.is_virtual(tl.port);
            let end = if virt { end_tick_virt } else { end_tick_hw };
            let end = stop_at.map(|s| end.min(s)).unwrap_or(end);
            let audible = song.is_audible(tl.track);
            let cur = &mut cursors[ti];
            loop {
                if cur.idx >= tl.events.len() {
                    if tl.looped && tl.length > 0 && cur.base + tl.length < end {
                        cur.base += tl.length;
                        cur.idx = 0;
                        continue;
                    }
                    break;
                }
                let ev = &tl.events[cur.idx];
                let t = ev.tick + cur.base;
                if t >= end {
                    break;
                }
                cur.idx += 1;
                if t < from && !(ev.msg.status() & 0xF0 == 0x80) {
                    continue;
                }
                if !audible {
                    continue;
                }
                let h = self.host_at_tick(&p, t).max(now);
                let h = if virt { 0 } else { h };
                let b = ev.msg.bytes();
                if let Some(m) = &self.midi {
                    m.send(tl.port, h, b);
                }
                track_sounding(&mut self.sounding, &mut self.future_offs, tl.port, h, &ev.msg);
            }
        }
        p.cursors = cursors;
        // Metronome (also during lead-in): MIDI clicks within the MIDI window, speaker
        // clicks further ahead (the audio callback places them exactly).
        let mc = self.cfg.metronome.clone();
        let midi_out = matches!(mc.output, MetroOutput::Midi | MetroOutput::Both);
        let speaker = matches!(mc.output, MetroOutput::Speaker | MetroOutput::Both);
        if mc.on && speaker {
            self.ensure_clicker();
        }
        let ch = (mc.channel.clamp(1, 16) - 1) as u8;
        if mc.on && midi_out {
            while p.next_beat < end_tick_hw {
                let t = p.next_beat;
                let (next, beat) = beat_at(&song, t, p.spec.current_track);
                if let Some(accent) = beat {
                    let (note, vel, dur) = if accent { (mc.note.0, mc.vel.0, mc.dur_ms.0) } else { (mc.note.1, mc.vel.1, mc.dur_ms.1) };
                    let h = self.host_at_tick(&p, t).max(now);
                    self.send(mc.port, h, &[0x90 | ch, note, vel]);
                    let off = h + nanos_to_host(dur as u64 * 1_000_000);
                    self.send(mc.port, off, &[0x80 | ch, note, 0]);
                    self.future_offs.push((off, mc.port, [0x80 | ch, note, 0]));
                }
                p.next_beat = next;
            }
        } else {
            p.next_beat = p.next_beat.max(end_tick_hw);
        }
        let end_click = self.tick_at_host(&p, now + nanos_to_host(audio::LOOKAHEAD_NS)) + 1;
        let end_click = stop_at.map(|s| end_click.min(s)).unwrap_or(end_click);
        if mc.on && speaker && self.clicker.is_some() {
            while p.next_click < end_click {
                let t = p.next_click;
                let (next, beat) = beat_at(&song, t, p.spec.current_track);
                if let Some(accent) = beat {
                    let h = self.host_at_tick(&p, t);
                    let (freq, dur) = if accent { (mc.freq.0, mc.dur_ms.0) } else { (mc.freq.1, mc.dur_ms.1) };
                    if let Some(c) = &self.clicker {
                        c.click(audio::Click { host: h, freq: freq as f32, dur_ms: dur as u32 });
                    }
                }
                p.next_click = next;
            }
        } else {
            p.next_click = p.next_click.max(end_click);
        }
        // MIDI clock (24 ppqn).
        if self.cfg.real_time_out != RealTimeOut::Off {
            let step = (song.ppq / 24).max(1) as Tick;
            while p.next_clock < end_tick_hw {
                if p.next_clock >= from {
                    let h = self.host_at_tick(&p, p.next_clock).max(now);
                    self.send(self.cfg.sync_out_port, h, &[0xF8]);
                }
                p.next_clock += step;
            }
        }
        p.sched_tick = end_tick_hw;
        self.playing = Some(p);
    }

    fn on_input(&mut self, m: InMsg) {
        self.status.lock().midi_in_count += 1;
        let st = m.bytes.first().copied().unwrap_or(0);
        if st >= 0xF0 && self.cfg.clock_in != ClockIn::Internal && (self.cfg.sync_in_port == 0 || self.cfg.sync_in_port == m.port) {
            let h = if m.host_time == 0 { host_now() } else { m.host_time };
            self.on_sync(st, &m.bytes, h);
        }
        let h = if m.host_time == 0 { host_now() } else { m.host_time };
        if st < 0xF8 {
            self.record_msg(h, m.port, &m.bytes);
        }
        // Thru.
        if st < 0xF0 {
            self.thru(&m);
        }
        let _ = self.notices.send(Notice::Input(m));
    }

    /// External MIDI clock (manual p.191): Start/Continue/Stop/SPP/Clock.
    fn on_sync(&mut self, st: u8, b: &[u8], h: u64) {
        let ppq = self.song.ppq as Tick;
        match st {
            0xF2 if b.len() >= 3 => {
                let sixteenths = (b[1] as Tick) | (b[2] as Tick) << 7;
                self.ext.spp_tick = sixteenths * ppq / 4;
            }
            0xFA | 0xFB => {
                let Some(mut spec) = self.armed.take() else { return };
                if self.cfg.clock_in == ClockIn::SongPtr {
                    spec.from = if st == 0xFA { 0 } else { self.ext.spp_tick };
                }
                spec.lead_in = 0;
                let bpm = if self.ext.bpm > 0.0 { self.ext.bpm } else { self.tempo as f64 };
                self.ext.clocks = 0;
                self.ext.start_tick = spec.from;
                self.ext.last_clock = 0;
                self.play(spec);
                if let Some(p) = &mut self.playing {
                    p.external = true;
                    p.map = TempoMap::constant(self.song.ppq, bpm);
                    p.anchor_host = h;
                    p.anchor_tick = self.ext.start_tick;
                    p.anchor_secs = p.map.tick_to_secs(p.anchor_tick);
                }
            }
            0xFC => {
                if self.playing.as_ref().map(|p| p.external).unwrap_or(false) {
                    self.stop();
                }
            }
            0xF8 => {
                if let Some(b) = self.ext.meter.push(host_to_nanos(h)) {
                    self.ext.bpm = b;
                }
                self.ext.last_clock = h;
                let bpm = self.ext.bpm;
                if let Some(p) = &mut self.playing {
                    if p.external {
                        self.ext.clocks += 1;
                        let t = self.ext.start_tick + self.ext.clocks * ppq / 24;
                        if bpm > 0.0 {
                            p.map = TempoMap::constant(self.song.ppq, bpm);
                        }
                        p.anchor_host = h;
                        p.anchor_tick = t;
                        p.anchor_secs = p.map.tick_to_secs(t);
                        self.status.lock().bpm = self.ext.meter.shown;
                    }
                }
            }
            _ => {}
        }
    }

    fn record_msg(&mut self, h: u64, port: u8, bytes: &[u8]) {
        if let Some(p) = &mut self.playing {
            if let Some(r) = &p.spec.record {
                let st = bytes.first().copied().unwrap_or(0);
                if st < 0xF8 && r.input_port.map(|ip| ip == port).unwrap_or(true) {
                    let dsecs = if h >= p.anchor_host {
                        host_to_nanos(h - p.anchor_host) as f64 / 1e9
                    } else {
                        -(host_to_nanos(p.anchor_host - h) as f64 / 1e9)
                    };
                    let t = p.map.secs_to_tick(p.anchor_secs + dsecs);
                    let keep = match r.punch {
                        Some((a, b)) => t >= a as f64 && t < b as f64 || (st & 0xF0 == 0x80 || st & 0xF0 == 0x90 && bytes.get(2) == Some(&0)),
                        None => true,
                    };
                    if keep {
                        p.recorded.push(RecordedMsg { tick: t, bytes: bytes.to_vec(), port });
                    }
                }
            }
        }
    }

    fn thru(&mut self, m: &InMsg) {
        let st = m.bytes[0];
        match self.cfg.thru.mode {
            ThruMode::Off => {}
            ThruMode::Current => {
                let Some(tr) = self.song.tracks.get(self.current_track) else { return };
                let mut b = m.bytes.clone();
                if self.cfg.thru.rechannel {
                    b[0] = (st & 0xF0) | ((tr.channel.clamp(1, 16) - 1) & 0x0F);
                }
                self.thru_send(tr.port, b);
            }
            ThruMode::Map => {
                let inp = (m.port as usize).saturating_sub(1);
                let Some(row) = self.cfg.thru.matrix.get(inp).cloned() else { return };
                for (o, on) in row.iter().enumerate() {
                    if *on {
                        let mut b = m.bytes.clone();
                        if let Some(Some(c)) = self.cfg.thru.out_channel.get(o) {
                            b[0] = (st & 0xF0) | ((c.clamp(&1, &16) - 1) & 0x0F);
                        }
                        self.thru_send(o as u8 + 1, b);
                    }
                }
            }
        }
    }

    fn thru_send(&mut self, port: u8, b: Vec<u8>) {
        let kind = b[0] & 0xF0;
        if b.len() >= 3 && (kind == 0x90 || kind == 0x80) {
            let key = (port, b[0] & 0x0F, b[1]);
            if kind == 0x90 && b[2] > 0 {
                self.thru_held.insert(key, 1);
            } else {
                self.thru_held.remove(&key);
            }
        }
        self.send(port, 0, &b);
    }

    /// "any change to the thru assignment ... sends note-offs to held thru notes".
    fn release_thru(&mut self) {
        let held: Vec<_> = self.thru_held.drain().map(|(k, _)| k).collect();
        for (port, ch, pitch) in held {
            self.send(port, 0, &[0x80 | ch, pitch, 0]);
        }
    }

    fn stop_notes_only(&mut self) {
        if let Some(m) = &self.midi {
            m.flush();
        }
        let offs: Vec<_> = self.future_offs.drain(..).collect();
        for (_, p, b) in offs {
            self.send(p, 0, &b);
        }
        let keys: Vec<_> = self.sounding.drain().map(|(k, _)| k).collect();
        for (p, ch, pitch) in keys {
            self.send(p, 0, &[0x80 | (ch & 0x0F), pitch, 0]);
        }
    }

    fn all_notes_off(&mut self) {
        self.stop_notes_only();
    }

    /// MTC test: quarter frames 120 a second (30 f/s), each 8 describing 2 frames.
    fn mtc_tick(&mut self, now: u64) {
        let Some((port, start, mut n)) = self.mtc_test else { return };
        let until = now + nanos_to_host(LOOKAHEAD_NS);
        loop {
            let h = start + nanos_to_host(n * 1_000_000_000 / 120);
            if h >= until {
                break;
            }
            let frames = (n / 8) * 2;
            let (ff, ss, mm, hh) = (frames % 30, (frames / 30) % 60, (frames / 1800) % 60, (frames / 108_000) % 24);
            let piece = n % 8;
            let v = match piece {
                0 => ff & 0xF,
                1 => ff >> 4,
                2 => ss & 0xF,
                3 => ss >> 4,
                4 => mm & 0xF,
                5 => mm >> 4,
                6 => hh & 0xF,
                _ => (hh >> 4) | 3 << 1,
            };
            self.send(port, h, &[0xF1, ((piece << 4) | v) as u8]);
            n += 1;
        }
        self.mtc_test = Some((port, start, n));
    }

    /// Keep the speaker metronome's audio stream open while it is selected, so the first
    /// clicks after a start aren't lost to the stream starting up.
    fn ensure_clicker(&mut self) {
        let speaker = matches!(self.cfg.metronome.output, MetroOutput::Speaker | MetroOutput::Both);
        if speaker && self.clicker.is_none() {
            self.clicker = audio::Clicker::new();
        }
    }

    fn stop(&mut self) {
        if let Some(c) = &self.clicker {
            c.cancel();
        }
        let Some(p) = self.playing.take() else {
            self.status.lock().transport = Transport::Stopped;
            return;
        };
        self.stop_notes_only();
        if self.cfg.real_time_out != RealTimeOut::Off {
            self.send(self.cfg.sync_out_port, 0, &[0xFC]);
        }
        let now_tick = self.tick_at_host(&p, host_now());
        // Xped: damper up + bender centre on every channel used.
        if self.cfg.xped {
            let mut used: Vec<(u8, u8)> = self
                .timelines
                .iter()
                .map(|tl| (tl.port, self.song.tracks[tl.track].channel.clamp(1, 16) - 1))
                .collect();
            used.sort();
            used.dedup();
            for (port, ch) in used {
                self.send(port, 0, &[0xB0 | ch, 64, 0]);
                self.send(port, 0, &[0xE0 | ch, 0, 0x40]);
            }
        }
        if let Some(r) = p.spec.record.clone() {
            let end = p.spec.stop_at.map(|s| s.min(now_tick)).unwrap_or(now_tick);
            let _ = self.notices.send(Notice::Recorded { spec: r, msgs: p.recorded, end_tick: end });
        }
        {
            let mut st = self.status.lock();
            st.transport = Transport::Stopped;
            st.tick = now_tick;
        }
        let _ = self.notices.send(Notice::Stopped { at: now_tick });
    }
}

fn track_sounding(sounding: &mut HashMap<(u8, u8, u8), u32>, future_offs: &mut Vec<(u64, u8, [u8; 3])>, port: u8, h: u64, msg: &Msg) {
    if let Msg::Short { len: 3, data } = msg {
        let kind = data[0] & 0xF0;
        let key = (port, data[0] & 0x0F, data[1]);
        if kind == 0x90 && data[2] > 0 {
            *sounding.entry(key).or_insert(0) += 1;
        } else if kind == 0x80 || kind == 0x90 {
            if let Some(c) = sounding.get_mut(&key) {
                *c -= 1;
                if *c == 0 {
                    sounding.remove(&key);
                }
            }
            if h > 0 {
                future_offs.push((h, port, [0x80 | (data[0] & 0x0F), data[1], 0]));
            }
        }
    }
}

/// Kill-controllers (Options window, manual p.180): on all 16 channels of a port.
pub fn kill_controllers_msgs() -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for ch in 0..16u8 {
        v.push(vec![0xB0 | ch, 1, 0]);
        v.push(vec![0xB0 | ch, 2, 0]);
        v.push(vec![0xB0 | ch, 7, 127]);
        v.push(vec![0xB0 | ch, 64, 0]);
        v.push(vec![0xB0 | ch, 65, 0]);
        v.push(vec![0xE0 | ch, 0, 0x40]);
        v.push(vec![0xD0 | ch, 0]);
    }
    v
}

/// The metronome beat at tick `t` (Some(accent) on a beat) and the next tick to look at.
fn beat_at(song: &Song, t: Tick, current_track: usize) -> (Tick, Option<bool>) {
    let (_, bar_start, ts) = song.ruler_bar_at(t, current_track);
    let bl = ts.beat_len(song.ppq);
    let within = t - bar_start;
    let beat = (within % bl == 0).then_some(within == 0);
    let next = bar_start + (within / bl + 1) * bl;
    (next.max(t + 1), beat)
}

#[cfg(test)]
mod tests {
    use super::ClockMeter;

    /// Clocks at 120.5 BPM with ±1 ms jitter: the shown value must settle and
    /// stay put instead of flipping between 120 and 121.
    #[test]
    fn clock_meter_steady_with_jitter() {
        let period = 60.0e9 / (24.0 * 120.5);
        let mut m = ClockMeter::default();
        let mut seen = std::collections::BTreeSet::new();
        let mut seed = 1u64;
        for i in 0..2000u64 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let jitter = ((seed >> 33) % 2_000_001) as f64 - 1_000_000.0;
            m.push(1_000_000_000 + (i as f64 * period + jitter) as u64);
            if i > 96 {
                seen.insert(m.shown as i64);
            }
        }
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert!((120.0..=121.0).contains(&(*seen.iter().next().unwrap() as f64)));
    }

    #[test]
    fn clock_meter_follows_tempo_change() {
        let mut m = ClockMeter::default();
        let mut t = 0u64;
        for bpm in [100.0, 140.0, 141.0, 140.0] {
            for _ in 0..96 {
                t += (60.0e9 / (24.0 * bpm)) as u64;
                m.push(t);
            }
            assert_eq!(m.shown, bpm);
        }
    }
}
