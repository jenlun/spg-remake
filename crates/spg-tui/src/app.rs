//! Application state, global keys, prompts, transport.

use crate::config::{ClockSource, Config};
use crate::files::FilesState;
use crate::main_screen::MainState;
use crate::options::OptionsState;
use crate::hardware::HwState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_core::ops::RecordFilter;
use spg_core::{Song, Tick};
use spg_engine::{Cmd, EngineHandle, Notice, PlaySpec, RecSpec, Transport};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenId {
    Main,
    View,
    Edit,
    Notepad,
    Files,
    /// XSETUP: the Librarian's Setup screen (leads to the MIDI Data Analyzer).
    Setup,
    Analyzer,
    /// The Librarian's Bank Arranger.
    Arranger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowId {
    Help,
    Options,
    Hardware,
    Tempo,
    PlayRange,
    PunchIn,
    Markers,
    BarNumber,
    Xforms,
    KeySig,
    SuperQuant,
    Config,
    DisplaySetup,
    Ddl,
    Metronome,
    Thru,
    Sync,
    Qwerty,
    /// Program Name window (Shift-F5): the Librarian's program names for the track.
    ProgName,
}

/// Play Range window state [F5] (manual p.173).
#[derive(Default)]
pub struct PlayRange {
    pub on: bool,
    /// 0-based bars, inclusive.
    pub start: usize,
    pub end: usize,
    pub looped: bool,
}

/// Punch-In window state (manual p.175).
#[derive(Default)]
pub struct Punch {
    pub in_bar: usize,
    pub out_bar: usize,
    pub armed: bool,
    pub track: usize,
    pub old: Option<spg_core::Track>,
    pub new: Option<spg_core::Track>,
    pub showing_new: bool,
}

/// H_Multi (Multi Channel Rec) state (manual p.52).
pub struct HMulti {
    pub anchor: usize,
    pub fixed: bool,
}

impl HMulti {
    pub fn block(&self, cur: usize) -> Vec<usize> {
        (self.anchor.min(cur)..=self.anchor.max(cur)).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerDisplay {
    #[default]
    Bars,
    Markers,
    Both,
}

pub enum PromptKind {
    /// Free text up to max chars.
    Text { max: usize },
    /// Integer in range.
    Number { min: i64, max: i64 },
    /// Pick one by first letter or highlight + Enter.
    Choice { options: Vec<String>, sel: usize },
}

pub enum Answer {
    Text(String),
    Number(i64),
    Choice(usize),
}

type PromptFn = Box<dyn FnOnce(&mut App, Answer)>;

pub struct Prompt {
    pub text: String,
    pub kind: PromptKind,
    pub input: String,
    /// Key used to remember the last answer as the next default.
    pub memo: Option<String>,
    /// First typed character replaces the default value.
    pub fresh: bool,
    /// Second menu line (the original's help line under a prompt); empty = default
    /// for the kind.
    pub hint: String,
    /// Choice prompts: one description per option, shown on the second line.
    pub descs: Vec<String>,
    /// Choice prompts: don't show the current answer after the text (two-line
    /// "Press Enter to continue, Esc to exit" confirmations).
    pub quiet: bool,
    /// Choice prompts: the key of each option as (letter, needs Ctrl); empty = the
    /// options' first letters.
    pub hot: Vec<(char, bool)>,
    /// Choice prompts: second line shown after an invalid key (empty = ignore it).
    pub bad: String,
    /// Any key but Esc answers (choice 0): "Press any key to continue".
    pub any: bool,
    /// Choice prompts that also take a typed value (Time Units): accepted texts → option,
    /// the text being typed, and the prompt / help shown after an invalid value.
    pub typed_map: Vec<(String, usize)>,
    pub typed: Option<String>,
    pub retype: (String, String),
    pub on_done: PromptFn,
}

pub struct App {
    pub song: Song,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub cfg: Config,
    pub engine: EngineHandle,
    pub stack: Vec<ScreenId>,
    pub window: Option<WindowId>,
    pub prompt: Option<Prompt>,
    pub message: Option<(String, Instant)>,
    pub undo: Vec<Song>,
    pub quit: bool,
    pub cur_track: usize,
    /// Recording armed (REC flashing) — Space starts.
    pub rec_armed: bool,
    pub memos: HashMap<String, String>,
    pub main: MainState,
    pub files: FilesState,
    pub options: OptionsState,
    pub hw: HwState,
    pub view: crate::view::ViewState,
    pub edit: crate::edit::EditState,
    pub xform: crate::xforms::XformState,
    pub globals: crate::globals::GlobalsState,
    pub notepad: crate::notepad::NotepadState,
    pub analyzer: crate::analyzer::AnalyzerState,
    pub lib: crate::librarian::LibState,
    pub jukebox: Option<crate::files::Jukebox>,
    /// Menu help mode: highlighted item of the current menu.
    pub help_sel: Option<usize>,
    pub help_texts: Option<Vec<String>>,
    pub mouse: crate::mouse::MouseState,
    pub play_range: PlayRange,
    pub punch: Punch,
    pub hmulti: Option<HMulti>,
    pub marker_sel: usize,
    pub marker_display: MarkerDisplay,
    pub barnum: (bool, bool, bool),
    pub started: Instant,
    /// Last position (stopped) for status display.
    pub position: Tick,
    /// Title screen shown at start (splash.rs).
    pub splash: Option<crate::splash::Splash>,
    /// Update check / install in the background (update.rs).
    pub updater: Option<crate::update::Updater>,
    pub update_offered: bool,
}

impl App {
    pub fn new(cfg: Config, engine: EngineHandle) -> Self {
        let mut song = Song::new(cfg.tracks.max(1));
        song.tempo = cfg.tempo;
        song.ts_source = cfg.ts_source;
        song.default_ts = cfg.default_ts;
        song.fixed_ts_track = cfg.fixed_track;
        if cfg.default_group_a {
            for t in &mut song.tracks {
                t.group = Some('A');
            }
        }
        let files = FilesState::new(&cfg);
        let mut app = App {
            song,
            path: None,
            dirty: false,
            cfg,
            engine,
            stack: vec![ScreenId::Main],
            window: None,
            prompt: None,
            message: None,
            undo: Vec::new(),
            quit: false,
            cur_track: 0,
            rec_armed: false,
            memos: HashMap::new(),
            main: MainState::default(),
            files,
            options: OptionsState::default(),
            hw: HwState::default(),
            view: Default::default(),
            edit: Default::default(),
            xform: Default::default(),
            globals: crate::globals::GlobalsState::new(),
            notepad: Default::default(),
            analyzer: Default::default(),
            lib: Default::default(),
            jukebox: None,
            help_sel: None,
            help_texts: None,
            mouse: Default::default(),
            play_range: Default::default(),
            punch: Default::default(),
            hmulti: None,
            marker_sel: 0,
            marker_display: MarkerDisplay::Bars,
            barnum: (true, true, false),
            started: Instant::now(),
            position: 0,
            splash: None,
            updater: None,
            update_offered: false,
        };
        app.help_texts = crate::help::load(&app.cfg.help_path);
        app.push_cfg();
        app.sync();
        app
    }

    pub fn screen(&self) -> ScreenId {
        *self.stack.last().unwrap_or(&ScreenId::Main)
    }

    pub fn push_screen(&mut self, s: ScreenId) {
        if self.screen() != s {
            self.stack.push(s);
        }
        if s == ScreenId::Files {
            self.files.refresh(&self.cfg);
        }
    }

    pub fn pop_screen(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn blink_on(&self) -> bool {
        (self.started.elapsed().as_millis() / 400) % 2 == 0
    }

    pub fn msg(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), Instant::now()));
    }

    pub fn transport(&self) -> Transport {
        self.engine.status.lock().transport
    }

    pub fn is_running(&self) -> bool {
        self.transport() != Transport::Stopped
    }

    /// Chase (F9, Main C): wait for external sync until any key is pressed (manual p.192).
    pub fn chase(&mut self) {
        if self.cfg.engine.clock_in == spg_engine::ClockIn::Internal {
            self.msg("Chase needs an external clock source (F6 Sync: NO SPP or SONG PTR)");
        } else if !self.is_running() {
            let b = crate::windows::current_bar(self);
            self.toggle_play(b, b == 0);
        }
    }

    /// Save a snapshot for undo (Ctrl-U). Call before mutating the song.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.song.clone());
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.dirty = true;
    }

    /// Send the current song to the engine (after any change).
    pub fn sync(&mut self) {
        self.engine.send(Cmd::SetSong(Arc::new(self.song.clone())));
        self.engine.send(Cmd::SetCurrentTrack(self.cur_track));
    }

    pub fn push_cfg(&mut self) {
        self.engine.send(Cmd::SetCfg(self.cfg.engine.clone()));
    }

    pub fn save_cfg(&mut self) {
        if let Err(e) = spg_io::config::save(crate::config::FILE, &self.cfg) {
            self.msg(format!("Config save failed: {e}"));
        } else {
            self.msg("Configuration saved");
        }
    }

    pub fn set_current_track(&mut self, t: usize) {
        self.cur_track = t.min(self.song.tracks.len() - 1);
        self.engine.send(Cmd::SetCurrentTrack(self.cur_track));
    }

    // ---------------- prompts ----------------

    pub fn ask_text(&mut self, text: impl Into<String>, initial: &str, max: usize, f: impl FnOnce(&mut App, String) + 'static) {
        self.prompt = Some(Prompt {
            text: text.into(),
            kind: PromptKind::Text { max },
            input: initial.to_string(),
            memo: None,
            fresh: true,
            hint: String::new(),
            descs: Vec::new(),
            quiet: false,
            hot: Vec::new(),
            bad: String::new(),
            any: false,
            typed_map: Vec::new(),
            typed: None,
            retype: (String::new(), String::new()),
            on_done: Box::new(move |a, ans| {
                if let Answer::Text(s) = ans {
                    f(a, s)
                }
            }),
        });
    }

    pub fn ask_number(
        &mut self,
        text: impl Into<String>,
        memo: &str,
        default: i64,
        min: i64,
        max: i64,
        f: impl FnOnce(&mut App, i64) + 'static,
    ) {
        // An empty memo key: always start from `default` (e.g. the field's current value).
        let initial = if memo.is_empty() { default.to_string() } else { self.memos.get(memo).cloned().unwrap_or_else(|| default.to_string()) };
        self.prompt = Some(Prompt {
            text: text.into(),
            kind: PromptKind::Number { min, max },
            input: initial,
            memo: (!memo.is_empty()).then(|| memo.to_string()),
            fresh: true,
            hint: String::new(),
            descs: Vec::new(),
            quiet: false,
            hot: Vec::new(),
            bad: String::new(),
            any: false,
            typed_map: Vec::new(),
            typed: None,
            retype: (String::new(), String::new()),
            on_done: Box::new(move |a, ans| {
                if let Answer::Number(n) = ans {
                    f(a, n)
                }
            }),
        });
    }

    pub fn ask_choice(&mut self, text: impl Into<String>, options: &[&str], f: impl FnOnce(&mut App, usize) + 'static) {
        self.prompt = Some(Prompt {
            text: text.into(),
            kind: PromptKind::Choice { options: options.iter().map(|s| s.to_string()).collect(), sel: 0 },
            input: String::new(),
            memo: None,
            fresh: true,
            hint: String::new(),
            descs: Vec::new(),
            quiet: false,
            hot: Vec::new(),
            bad: String::new(),
            any: false,
            typed_map: Vec::new(),
            typed: None,
            retype: (String::new(), String::new()),
            on_done: Box::new(move |a, ans| {
                if let Answer::Choice(i) = ans {
                    f(a, i)
                }
            }),
        });
    }

    /// Pre-select an option of the choice prompt just opened.
    pub fn select(&mut self, i: usize) {
        if let Some(Prompt { kind: PromptKind::Choice { sel, options }, .. }) = &mut self.prompt {
            *sel = i.min(options.len().saturating_sub(1));
        }
    }

    /// Set the second menu line of the prompt just opened.
    pub fn hint(&mut self, s: impl Into<String>) {
        if let Some(p) = &mut self.prompt {
            p.hint = s.into();
        }
    }

    /// Descriptions of the options of the choice prompt just opened (second line).
    pub fn descs(&mut self, d: &[&str]) {
        if let Some(p) = &mut self.prompt {
            p.descs = d.iter().map(|s| s.to_string()).collect();
        }
    }

    /// Keys of the options of the choice prompt just opened: (letter, needs Ctrl).
    pub fn hotkeys(&mut self, k: &[(char, bool)]) {
        if let Some(p) = &mut self.prompt {
            p.hot = k.to_vec();
        }
    }

    /// Second line shown when an invalid key is pressed at the choice prompt just opened.
    pub fn on_bad(&mut self, s: impl Into<String>) {
        if let Some(p) = &mut self.prompt {
            p.bad = s.into();
        }
    }

    /// Two-line confirmation without an answer field: Enter (or Y) continues, Esc exits.
    pub fn confirm_text(&mut self, line1: impl Into<String>, line2: impl Into<String>, f: impl FnOnce(&mut App) + 'static) {
        self.confirm(line1, f);
        self.hint(line2);
        if let Some(p) = &mut self.prompt {
            p.quiet = true;
        }
    }

    /// Let the choice prompt just opened take a typed value: `map` lists the accepted
    /// texts (lower case) and their options; an invalid value asks again with `retype`.
    pub fn typed_entry(&mut self, map: Vec<(String, usize)>, retype_text: impl Into<String>, retype_hint: impl Into<String>) {
        if let Some(p) = &mut self.prompt {
            p.typed_map = map;
            p.retype = (retype_text.into(), retype_hint.into());
        }
    }

    /// Two lines; any key but Esc continues (the original's Load warning, Free).
    pub fn any_key(&mut self, line1: impl Into<String>, line2: impl Into<String>, f: impl FnOnce(&mut App) + 'static) {
        self.confirm_text(line1, line2, f);
        if let Some(p) = &mut self.prompt {
            p.any = true;
        }
    }

    /// Y/N confirmation ("Enter or Y executes, N aborts").
    pub fn confirm(&mut self, text: impl Into<String>, f: impl FnOnce(&mut App) + 'static) {
        self.ask_choice(text, &["Yes", "No"], move |a, i| {
            if i == 0 {
                f(a)
            }
        });
    }

    fn prompt_key(&mut self, k: KeyEvent) {
        let Some(mut p) = self.prompt.take() else { return };
        let enter = matches!(k.code, KeyCode::Enter);
        match k.code {
            KeyCode::Esc => {
                self.msg("Command aborted");
                return;
            }
            _ => {}
        }
        if p.any {
            (p.on_done)(self, Answer::Choice(0));
            return;
        }
        match &mut p.kind {
            PromptKind::Text { max } => match k.code {
                KeyCode::Enter => {
                    let s = p.input.clone();
                    (p.on_done)(self, Answer::Text(s));
                    return;
                }
                KeyCode::Backspace => {
                    p.input.pop();
                    p.fresh = false;
                }
                KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                    if p.fresh {
                        p.input.clear();
                        p.fresh = false;
                    }
                    if p.input.chars().count() < *max {
                        p.input.push(c);
                    }
                }
                _ => {}
            },
            PromptKind::Number { min, max } => {
                let (min, max) = (*min, *max);
                let cur: i64 = p.input.trim().parse().unwrap_or(min.max(0).min(max));
                match k.code {
                    KeyCode::Enter => match p.input.trim().parse::<i64>() {
                        Ok(n) if n >= min && n <= max => {
                            if let Some(m) = p.memo.clone() {
                                self.memos.insert(m, n.to_string());
                            }
                            (p.on_done)(self, Answer::Number(n));
                            return;
                        }
                        _ => {
                            self.msg(format!("Value must be {min} to {max}"));
                        }
                    },
                    KeyCode::Backspace => {
                        p.input.pop();
                        p.fresh = false;
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') => p.input = (cur + 1).min(max).to_string(),
                    KeyCode::Char('-') | KeyCode::Char('_') if !p.fresh || min >= 0 => {
                        p.input = (cur - 1).max(min).to_string();
                        p.fresh = false;
                    }
                    KeyCode::Char(']') | KeyCode::Char('}') => p.input = (cur + 10).min(max).to_string(),
                    KeyCode::Char('[') | KeyCode::Char('{') => p.input = (cur - 10).max(min).to_string(),
                    KeyCode::Char(c) if c.is_ascii_digit() || (c == '-' && min < 0 && (p.fresh || p.input.is_empty())) => {
                        // First keystroke replaces the default.
                        if p.fresh {
                            p.input.clear();
                            p.fresh = false;
                        }
                        if p.input.len() < 8 {
                            p.input.push(c);
                        }
                    }
                    _ => {}
                }
            }
            PromptKind::Choice { options, sel } if !p.typed_map.is_empty() => {
                // Time Units: + - step round the list, ] [ go to the ends, or type a value.
                let n = options.len();
                match (k.code, p.typed.as_mut()) {
                    (KeyCode::Enter, None) => {
                        let s = *sel;
                        (p.on_done)(self, Answer::Choice(s));
                        return;
                    }
                    (KeyCode::Enter, Some(t)) => {
                        let want = t.trim().to_lowercase();
                        if let Some(&(_, i)) = p.typed_map.iter().find(|(s, _)| *s == want) {
                            (p.on_done)(self, Answer::Choice(i));
                            return;
                        }
                        p.text = p.retype.0.clone();
                        p.hint = p.retype.1.clone();
                        p.typed = Some(String::new());
                    }
                    (KeyCode::Backspace, Some(t)) => {
                        t.pop();
                    }
                    (KeyCode::Char(c), Some(t)) if !c.is_control() => {
                        if t.len() < 4 {
                            t.push(c);
                        }
                    }
                    (KeyCode::Char('+') | KeyCode::Char('='), None) => *sel = (*sel + 1) % n,
                    (KeyCode::Char('-') | KeyCode::Char('_'), None) => *sel = (*sel + n - 1) % n,
                    (KeyCode::Char(']'), None) => *sel = n - 1,
                    (KeyCode::Char('['), None) => *sel = 0,
                    (KeyCode::Char(c), None) if c.is_ascii_alphanumeric() => p.typed = Some(c.to_string()),
                    _ => {}
                }
            }
            PromptKind::Choice { options, sel } => match k.code {
                // Option keys '↑' / '↓' are the arrow keys (Transpose's "↑ Up or ↓ Down").
                KeyCode::Up | KeyCode::Down if p.hot.iter().any(|h| "↑↓".contains(h.0)) => {
                    let c = if k.code == KeyCode::Up { '↑' } else { '↓' };
                    if let Some(i) = p.hot.iter().position(|h| h.0 == c) {
                        (p.on_done)(self, Answer::Choice(i));
                        return;
                    }
                }
                KeyCode::Enter => {
                    let s = *sel;
                    (p.on_done)(self, Answer::Choice(s));
                    return;
                }
                KeyCode::Left => *sel = sel.saturating_sub(1),
                KeyCode::Right => *sel = (*sel + 1) % options.len(),
                KeyCode::Char('-') if p.hot.is_empty() => *sel = sel.saturating_sub(1),
                KeyCode::Char('+') | KeyCode::Char(' ') if p.hot.is_empty() => *sel = (*sel + 1) % options.len(),
                KeyCode::Tab if p.bad.is_empty() => *sel = (*sel + 1) % options.len(),
                KeyCode::Char(c) => {
                    let lc = c.to_ascii_lowercase();
                    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                    let found = if p.hot.is_empty() {
                        options.iter().position(|o| o.chars().next().map(|x| x.to_ascii_lowercase()) == Some(lc))
                    } else {
                        p.hot.iter().position(|&(h, need)| h == lc && need == ctrl)
                    };
                    match found {
                        Some(i) => {
                            (p.on_done)(self, Answer::Choice(i));
                            return;
                        }
                        None if !p.bad.is_empty() => p.hint = p.bad.clone(),
                        None => {}
                    }
                }
                _ if !p.bad.is_empty() => p.hint = p.bad.clone(),
                _ => {}
            },
        }
        let _ = enter;
        self.prompt = Some(p);
    }

    // ---------------- transport ----------------

    /// Space: Run/Stop. `from_bar` is the 0-based bar to start from (Main = 0).
    /// Play Range, Punch-In and H_Multi modify what actually happens (manual pp. 173–176).
    pub fn toggle_play(&mut self, from_bar: usize, send_init: bool) {
        if self.is_running() {
            self.engine.send(Cmd::Stop);
            return;
        }
        let ppq = self.song.ppq;
        let ruler = self.ruler_or_current();
        let mut from_bar = from_bar;
        let mut stop_at = None;
        let mut loop_range = false;
        let range_on = self.play_range.on;
        if range_on {
            from_bar = self.play_range.start;
            stop_at = Some(self.song.bar_start_on_track(ruler, self.play_range.end + 1));
            loop_range = self.play_range.looped;
        }
        let ct = self.cur_track;
        let record = if self.punch.armed {
            self.punch.armed = false;
            let (pin, pout) = (self.punch.in_bar, self.punch.out_bar);
            if !range_on {
                from_bar = pin;
            }
            let a = self.song.bar_start_on_track(ct, pin);
            let b = self.song.bar_start_on_track(ct, pout + 1);
            Some(RecSpec { track: ct, from_bar: pin, from_tick: a, input_port: None, punch: Some((a, b)), multi: None, punch_bars: Some((pin, pout)) })
        } else if self.rec_armed {
            self.rec_armed = false;
            let multi = self.hmulti.as_ref().map(|h| (h.block(ct), h.fixed));
            let input_port = if multi.as_ref().map(|m| m.1).unwrap_or(false) { Some(1) } else { None };
            Some(RecSpec { track: ct, from_bar, from_tick: self.song.bar_start_on_track(ct, from_bar), input_port, punch: None, multi, punch_bars: None })
        } else {
            None
        };
        let from = match &record {
            Some(r) if r.punch.is_none() => r.from_tick,
            _ => self.song.bar_start_on_track(ruler, from_bar),
        };
        // "With Punch-in, the Start Bar [of a play range] overrides the Lead-in setting."
        let lead_in = if !range_on && (record.is_some() || from_bar > 0) {
            self.cfg.lead_in as Tick * self.song.default_ts.bar_len(ppq)
        } else {
            0
        };
        let spec = PlaySpec { from, lead_in, stop_at, loop_range, send_init: send_init || from_bar == 0, record, current_track: ct };
        self.engine.send(Cmd::Play(spec));
    }

    pub fn ruler_or_current(&self) -> usize {
        self.song.ruler_track(self.cur_track).unwrap_or(self.cur_track)
    }

    pub fn record_filter(&self) -> RecordFilter {
        RecordFilter {
            in_channel: self.cfg.in_channel,
            bender: self.cfg.bender,
            velocity_offset: self.cfg.velocity_offset,
            auto_channel: self.cfg.auto_channel,
        }
    }

    /// One pass of the UI loop: engine notices, and the status message timeout.
    pub fn tick(&mut self) {
        self.poll_engine();
        if self.splash.is_some() || self.updater.is_some() {
            crate::splash::tick(self);
        }
        if self.screen() == ScreenId::View && self.window.is_none() {
            crate::view::follow_play(self);
        }
        if let Some((_, t)) = &self.message {
            if t.elapsed() > std::time::Duration::from_secs(6) {
                self.message = None;
            }
        }
    }

    pub fn poll_engine(&mut self) {
        crate::librarian::tick(self);
        while let Ok(n) = self.engine.notices.try_recv() {
            match n {
                Notice::Recorded { spec, msgs, end_tick } => {
                    let has_data = msgs.iter().any(|m| m.bytes.first().map(|b| *b < 0xF0).unwrap_or(false));
                    if !has_data {
                        self.msg("Nothing recorded");
                        continue;
                    }
                    self.checkpoint();
                    let ts = self.song.default_ts;
                    let filter = self.record_filter();
                    if let Some((pin, pout)) = spec.punch_bars {
                        let take = spg_core::measures::punch_take(&self.song, spec.track, pin, pout + 1, &msgs, &filter);
                        self.punch.old = Some(self.song.tracks[spec.track].clone());
                        self.punch.new = Some(take.clone());
                        self.punch.track = spec.track;
                        self.punch.showing_new = true;
                        self.song.tracks[spec.track] = take;
                        self.msg("Punch-in recorded: Current Take NEW (Swap-take / Keep)");
                    } else if let Some((block, fixed)) = &spec.multi {
                        let used = spg_core::ops::commit_multi(&mut self.song, block, *fixed, spec.from_bar, &msgs, end_tick, &filter, ts);
                        self.msg(format!("Recorded {} track(s)", used.len()));
                    } else {
                        spg_core::ops::commit_recording(&mut self.song, spec.track, spec.from_bar, &msgs, end_tick, &filter, ts);
                        self.msg("Recording kept");
                    }
                    self.sync();
                }
                Notice::Stopped { at } => {
                    self.position = at;
                    if self.jukebox.as_ref().map(|j| !j.waiting).unwrap_or(false) {
                        crate::files::jukebox_next(self);
                    }
                }
                Notice::Input(m) => {
                    crate::analyzer::input(self, &m.bytes);
                    crate::librarian::input(self, &m.bytes);
                    crate::edit::step_input(self, &m)
                }
            }
        }
    }

    // ---------------- keys ----------------

    pub fn handle_key(&mut self, mut k: KeyEvent) {
        // Some terminals report Shift-F1..F12 as F13..F24.
        if let KeyCode::F(n) = k.code {
            if (13..=24).contains(&n) {
                k.code = KeyCode::F(n - 12);
                k.modifiers |= KeyModifiers::SHIFT;
            }
        }
        if self.prompt.is_some() {
            self.prompt_key(k);
            return;
        }
        if self.splash.is_some() {
            return crate::splash::key(self);
        }
        self.message = None;
        if self.transport() == spg_engine::Transport::WaitingSync {
            self.engine.send(Cmd::Stop);
            self.msg("External sync cancelled");
            return;
        }
        if self.help_sel.is_some() {
            return self.help_key(k);
        }
        if let KeyCode::Char(c @ ('/' | '?')) = k.code {
            let typing = self.screen() == ScreenId::Notepad
                || self.window == Some(WindowId::Qwerty)
                || self.files.quick.is_some()
                || self.main.edit.is_some();
            if !typing && crate::help::current_menu(self).is_some() {
                let _ = c;
                self.help_sel = Some(0);
                return;
            }
        }
        if self.jukebox.is_some() && self.prompt.is_none() {
            match k.code {
                KeyCode::Esc => {
                    self.jukebox = None;
                    self.engine.send(Cmd::Stop);
                    self.msg("Jukebox stopped");
                    return;
                }
                KeyCode::Char(' ') => {
                    let waiting = self.jukebox.as_ref().map(|j| j.waiting).unwrap_or(false);
                    if waiting {
                        if let Some(j) = self.jukebox.as_mut() {
                            j.waiting = false;
                        }
                        crate::files::jukebox_play(self);
                    } else {
                        // Skip: stopping triggers the next song.
                        self.engine.send(Cmd::Stop);
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.global_key(k) {
            return;
        }
        if let Some(w) = self.window {
            match w {
                // "Press any key to leave."
                WindowId::Help => self.window = None,
                WindowId::Options => crate::options::key(self, k),
                WindowId::Hardware => crate::hardware::key(self, k),
                WindowId::Tempo => crate::tempo_win::key(self, k),
                WindowId::PlayRange => crate::windows::play_range_key(self, k),
                WindowId::PunchIn => crate::windows::punch_key(self, k),
                WindowId::Markers => crate::windows::markers_key(self, k),
                WindowId::BarNumber => crate::windows::barnum_key(self, k),
                WindowId::Xforms => crate::xforms::key(self, k),
                WindowId::KeySig => crate::xforms::keysig_key(self, k),
                WindowId::SuperQuant => crate::xforms::superq_key(self, k),
                WindowId::Config => crate::globals::config_key(self, k),
                WindowId::DisplaySetup => crate::globals::display_key(self, k),
                WindowId::Ddl => crate::globals::ddl_key(self, k),
                WindowId::Metronome => crate::globals::metronome_key(self, k),
                WindowId::Thru => crate::globals::thru_key(self, k),
                WindowId::Sync => crate::globals::sync_key(self, k),
                WindowId::Qwerty => crate::globals::qwerty_key(self, k),
                WindowId::ProgName => crate::librarian::prog_window_key(self, k),
            }
            return;
        }
        match self.screen() {
            ScreenId::Main => crate::main_screen::key(self, k),
            ScreenId::View => crate::view::key(self, k),
            ScreenId::Edit => crate::edit::key(self, k),
            ScreenId::Notepad => crate::notepad::key(self, k),
            ScreenId::Files => crate::files::key(self, k),
            ScreenId::Setup => crate::setup::key(self, k),
            ScreenId::Analyzer => crate::analyzer::key(self, k),
            ScreenId::Arranger => crate::librarian::arranger_key(self, k),
        }
    }

    /// Keys available everywhere (manual p.29–30). Returns true if handled.
    fn global_key(&mut self, k: KeyEvent) -> bool {
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::F(1) if !shift => {
                self.window = if self.window == Some(WindowId::Help) { None } else { Some(WindowId::Help) };
            }
            KeyCode::F(2) if !shift => {
                self.cfg.engine.metronome.on = !self.cfg.engine.metronome.on;
                self.push_cfg();
                self.msg(if self.cfg.engine.metronome.on { "Metronome ON" } else { "Metronome OFF" });
            }
            KeyCode::F(3) if !shift => {
                self.window = Some(WindowId::Options);
            }
            KeyCode::F(8) if shift => {
                crate::main_screen::toggle_solo(self);
            }
            KeyCode::F(5) if shift && self.screen() != ScreenId::Notepad => crate::librarian::open_prog_window(self),
            KeyCode::F(5) if !shift => {
                self.window = if self.window == Some(WindowId::PlayRange) { None } else { Some(WindowId::PlayRange) };
            }
            KeyCode::F(8) => {
                self.window = if self.window == Some(WindowId::BarNumber) { None } else { Some(WindowId::BarNumber) };
            }
            KeyCode::F(4) if shift => {
                self.window = Some(WindowId::Markers);
            }
            KeyCode::F(7) if shift => match spg_core::measures::check_bar_sync(&self.song) {
                Some(b) => self.msg(format!("Tracks are out of sync starting at bar {}", b + 1)),
                None => self.msg("All tracks are in bar sync"),
            },
            KeyCode::F(10) if !shift => self.ask_quit(),
            KeyCode::F(n) if shift => {
                use crate::globals::open;
                match n {
                    1 => open(self, WindowId::Qwerty),
                    2 => open(self, WindowId::Metronome),
                    3 if self.screen() == ScreenId::Arranger => self.lib.options = Some(()),
                    3 => self.msg("Librarian Options are in the Bank Arranger (XSETUP, then A)"),
                    5 => self.msg("Function not available from this screen"),
                    6 => open(self, WindowId::DisplaySetup),
                    9 => open(self, WindowId::Thru),
                    10 => open(self, WindowId::Ddl),
                    _ => return false,
                }
            }
            KeyCode::F(4) => crate::globals::open(self, WindowId::Config),
            KeyCode::F(6) => crate::globals::open(self, WindowId::Sync),
            KeyCode::F(7) => {
                if self.screen() == ScreenId::Notepad {
                    self.pop_screen();
                } else {
                    self.window = None;
                    self.push_screen(ScreenId::Notepad);
                }
            }
            KeyCode::F(9) => self.chase(),
            KeyCode::Char(c) if alt && !ctrl => {
                let src = match c.to_ascii_lowercase() {
                    'i' => ClockSource::Internal,
                    'm' => ClockSource::Mtc,
                    's' => ClockSource::SongPtr,
                    't' => ClockSource::Smpte,
                    'd' => {
                        self.msg("Alt-D: FM card drum mode does not apply to CoreMIDI");
                        return true;
                    }
                    'x' => {
                        self.msg("Alt-X: Sound Blaster MIDI IN/OUT does not apply to CoreMIDI");
                        return true;
                    }
                    _ => return false,
                };
                crate::globals::set_clock(self, src);
            }
            KeyCode::Char('u') if ctrl => {
                if let Some(s) = self.undo.pop() {
                    if self.is_running() {
                        self.undo.push(s);
                        self.msg("Stop playback before undo");
                    } else {
                        self.song = s;
                        self.sync();
                        self.msg("Undone");
                    }
                } else {
                    self.msg("Nothing to undo");
                }
            }
            _ => return false,
        }
        true
    }

    /// Keys in menu-help mode ('/' or '?').
    fn help_key(&mut self, k: KeyEvent) {
        let Some((_, _, items)) = crate::help::current_menu(self) else {
            self.help_sel = None;
            return;
        };
        let n = items.len();
        let cur = self.help_sel.unwrap_or(0).min(n.saturating_sub(1));
        match k.code {
            KeyCode::Esc => self.help_sel = None,
            KeyCode::Left => self.help_sel = Some((cur + n - 1) % n),
            KeyCode::Right | KeyCode::Tab => self.help_sel = Some((cur + 1) % n),
            KeyCode::Enter => {
                self.help_sel = None;
                let key = crate::help::item_key(items[cur].0);
                self.handle_key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE));
            }
            KeyCode::Char(c) => {
                // Next item starting with this letter (after the current one).
                let c = c.to_ascii_lowercase();
                if let Some(j) = (1..=n).map(|d| (cur + d) % n).find(|&j| crate::help::item_key(items[j].0) == c) {
                    self.help_sel = Some(j);
                }
            }
            _ => {}
        }
    }

    pub fn cfg_printer(&self) -> usize {
        self.cfg.printer as usize
    }

    pub fn cfg_printer_next(&mut self) {
        self.cfg.printer = (self.cfg.printer + 1) % 2;
    }

    pub fn ask_quit(&mut self) {
        // As in the original: Esc stays, S saves the song and exits, Q exits directly.
        self.ask_choice("IF YOU DO NOT WANT TO QUIT, PRESS  ESC", &["Esc", "Save", "Quit"], |a, i| match i {
            1 => {
                let path = a.path.clone().unwrap_or_else(|| a.files.dir.join(format!("{}.SPG", a.song.name)));
                crate::librarian::store_in_song(a);
                match spg_io::native::save(&a.song, &path) {
                    Ok(()) => a.quit = true,
                    Err(e) => a.msg(format!("Save failed: {e}")),
                }
            }
            2 => a.quit = true,
            _ => {}
        });
        self.hint("Press 'S' to Save song and exit, or 'Q' to exit directly");
    }
}

