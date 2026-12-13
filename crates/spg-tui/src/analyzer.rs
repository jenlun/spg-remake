//! MIDI Data Analyzer (manual pp. 215–230): Grid, Formatted Trace and Bulk Hex views of
//! incoming MIDI, the History buffer, ten output strings and the MIDI Timecode screen.
//! Layout and texts from SpG 4.11 (captured in DOSBox; message names from its program).
//!
//! Everything shown is derived from a byte log: live, the bytes since the last Reset;
//! with History ON, the History buffer up to the History Pointer.

use crate::app::{App, ScreenId};
use crate::theme::f;
use crate::ui::Painter;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_engine::Cmd;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Grid,
    Formatted,
    Bulk,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Analyzer,
    /// Define Output Strings (Shift + number key).
    Strings,
    /// MIDI Timecode screen.
    Timecode,
}

/// Grid rows: (label, alternate label) — status 8x, 9x, Ax, Bx (controllers), Cx, Dx,
/// Ex, Bx (mode messages, controller 122 and up).
const ROWS: [(&str, &str); 8] = [
    ("OFF PTCH", "OFF VEL "),
    ("ON  PTCH", "ON  VEL "),
    ("PY  NOTE", "PY  PRES"),
    ("CTRL NUM", "CTRL VAL"),
    ("PGM CHG ", "PGM CHG "),
    ("CH PRES ", "CH PRES "),
    ("BEND HI ", "BEND LO "),
    ("MODE NUM", "MODE DAT"),
];

pub struct AnalyzerState {
    pub page: Page,
    pub display: Display,
    pub clock_en: bool,
    pub history_on: bool,
    /// History Pointer: bytes back from the newest (History ON).
    pub hist_ptr: usize,
    /// The last bytes received (the History buffer).
    pub history: VecDeque<u8>,
    /// Bytes received in all (absolute index of the next byte).
    pub total: u64,
    /// Absolute index of the first byte shown live (Reset).
    pub reset_at: u64,
    /// Grid: highlighted row and which data byte each row shows.
    pub row: usize,
    pub alt: [bool; 8],
    /// Real time monitor: running (Start/Continue) or stopped, Song Pointer in MIDI
    /// beats and clocks, last Active Sensing.
    pub running: Option<bool>,
    pub spp: (u32, u32),
    pub active_at: Option<Instant>,
    /// Define Output Strings: edited string, text and cursor; invalid-string state.
    pub edit: Option<(usize, String, usize)>,
    pub invalid: bool,
    pub insert: bool,
    /// MIDI Timecode: quarter-frame pieces, time, frame rate, frames received.
    pub qf: [u8; 8],
    pub tc: (u8, u8, u8, u8),
    pub fps: u8,
    pub frames_rx: u64,
    pub frame_monitor: bool,
    pub mtc_test: bool,
}

impl Default for AnalyzerState {
    fn default() -> Self {
        AnalyzerState {
            page: Page::Analyzer,
            display: Display::Grid,
            clock_en: true,
            history_on: false,
            hist_ptr: 0,
            history: VecDeque::new(),
            total: 0,
            reset_at: 0,
            row: 0,
            alt: [false; 8],
            running: None,
            spp: (0, 0),
            active_at: None,
            edit: None,
            invalid: false,
            insert: true,
            qf: [0; 8],
            tc: (0, 0, 0, 0),
            fps: 24,
            frames_rx: 0,
            frame_monitor: true,
            mtc_test: false,
        }
    }
}

// ---------------------------------------------------------------- input

/// Incoming MIDI while an Analyzer screen is up.
pub fn input(app: &mut App, bytes: &[u8]) {
    if app.screen() != ScreenId::Analyzer {
        return;
    }
    let a = &mut app.analyzer;
    // Real time monitor and timecode work in History mode too.
    monitor(a, bytes);
    if a.history_on {
        return;
    }
    let cap = app.cfg.history_size.clamp(1_000, 32_000);
    for &b in bytes {
        a.history.push_back(b);
        a.total += 1;
    }
    while a.history.len() > cap {
        a.history.pop_front();
    }
}

fn monitor(a: &mut AnalyzerState, b: &[u8]) {
    match b.first().copied() {
        Some(0xFA) => {
            a.running = Some(true);
            a.spp = (0, 0);
        }
        Some(0xFB) => a.running = Some(true),
        Some(0xFC) => a.running = Some(false),
        Some(0xF8) if a.running == Some(true) => {
            a.spp.1 += 1;
            if a.spp.1 == 6 {
                a.spp = (a.spp.0 + 1, 0);
            }
        }
        Some(0xF2) if b.len() >= 3 => a.spp = ((b[1] as u32) | (b[2] as u32) << 7, 0),
        Some(0xFE) => a.active_at = Some(Instant::now()),
        Some(0xF1) if b.len() >= 2 => {
            let (piece, v) = ((b[1] >> 4) as usize & 7, b[1] & 0x0F);
            a.qf[piece] = v;
            if piece == 0 || piece == 4 {
                a.frames_rx += 1;
            }
            if piece == 7 {
                let q = &a.qf;
                let h = q[6] | (q[7] & 1) << 4;
                a.tc = (h, q[4] | q[5] << 4, q[2] | q[3] << 4, q[0] | q[1] << 4);
                a.fps = [24, 25, 30, 30][((q[7] >> 1) & 3) as usize];
            }
        }
        // Full frame: F0 7F cc 01 01 hh mm ss ff F7.
        Some(0xF0) if b.len() >= 10 && b[1] == 0x7F && b[3] == 0x01 && b[4] == 0x01 => {
            a.tc = (b[5] & 0x1F, b[6], b[7], b[8]);
            a.fps = [24, 25, 30, 30][((b[5] >> 5) & 3) as usize];
            a.frames_rx += 1;
        }
        _ => {}
    }
}

/// The bytes on screen: live since Reset, or History up to the pointer.
fn shown(a: &AnalyzerState) -> Vec<u8> {
    let first_abs = a.total - a.history.len() as u64;
    if a.history_on {
        let end = a.history.len().saturating_sub(a.hist_ptr);
        a.history.iter().take(end).copied().collect()
    } else {
        let skip = a.reset_at.saturating_sub(first_abs) as usize;
        a.history.iter().skip(skip).copied().collect()
    }
}

/// Split a byte stream into messages (status kept with its data; SysEx whole).
fn messages(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let mut sx = None;
    spg_midi::split_messages(&mut sx, bytes, |m| out.push(m));
    if let Some(s) = sx {
        out.push(s);
    }
    out
}

fn is_clock(b: u8) -> bool {
    b == 0xF8 || b == 0xFE
}

// ---------------------------------------------------------------- grid

#[derive(Default)]
struct Grid {
    cells: [[Option<(u8, u8)>; 16]; 8],
    sysex: Vec<u8>,
    eox: bool,
    song_ptr: Option<u32>,
    song_sel: Option<u8>,
    tune: bool,
    tc: Option<u8>,
    reset: bool,
    unknown: Option<u8>,
}

fn grid(bytes: &[u8]) -> Grid {
    let mut g = Grid::default();
    for m in messages(bytes) {
        let st = m[0];
        let d1 = m.get(1).copied().unwrap_or(0);
        let d2 = m.get(2).copied().unwrap_or(0);
        let ch = (st & 0x0F) as usize;
        let row = match st & 0xF0 {
            0x80 => Some(0),
            0x90 => Some(1),
            0xA0 => Some(2),
            0xB0 if d1 < 122 => Some(3),
            0xB0 => Some(7),
            0xC0 => Some(4),
            0xD0 => Some(5),
            0xE0 => {
                g.cells[6][ch] = Some((d2, d1));
                None
            }
            _ => None,
        };
        if let Some(r) = row {
            g.cells[r][ch] = Some((d1, d2));
            continue;
        }
        match st {
            0xF0 => {
                g.sysex = m[1..].iter().copied().filter(|&b| b != 0xF7).take(16).collect();
                g.eox = m.last() == Some(&0xF7);
            }
            0xF7 => g.eox = true,
            0xF1 => g.tc = Some(d1),
            0xF2 => g.song_ptr = Some((d1 as u32) | (d2 as u32) << 7),
            0xF3 => g.song_sel = Some(d1),
            0xF6 => g.tune = true,
            0xFF => g.reset = true,
            0xF4 | 0xF5 | 0xF9 | 0xFD => g.unknown = Some(st),
            _ => {}
        }
    }
    g
}

// ---------------------------------------------------------------- formatted trace

fn name_of(m: &[u8]) -> String {
    let st = m[0];
    match st & 0xF0 {
        0x80 => "Note Off :".into(),
        0x90 if m.get(2) == Some(&0) => "Note Off :".into(),
        0x90 => "Note On :".into(),
        0xA0 => "Poly Pressure :".into(),
        0xB0 if m.get(1).copied().unwrap_or(0) >= 122 => "Mode Message :".into(),
        0xB0 => "Control Change :".into(),
        0xC0 => "Program Change :".into(),
        0xD0 => "Channel Pressure :".into(),
        0xE0 => "Pitch Bend :".into(),
        _ => match st {
            0xF0 => "Sysex:".into(),
            0xF1 => "TC:".into(),
            0xF2 => "Song Ptr:".into(),
            0xF3 => "Song Sel:".into(),
            0xF6 => "Tune:".into(),
            0xF7 => "EOX:".into(),
            0xF8 => "Clock:".into(),
            0xFA => "Start:".into(),
            0xFB => "Continue:".into(),
            0xFC => "Stop:".into(),
            0xFE => "Active Sense:".into(),
            0xFF => "Reset:".into(),
            _ => format!("Unknown midi command : {st:2x}"),
        },
    }
}

/// One command per line, "name : bytes"; the name only when it changes. Clock and
/// Active Sense messages share lines.
fn trace(bytes: &[u8], clock_en: bool, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    let mut last = String::new();
    let mut rt_line = false;
    for m in messages(bytes) {
        if is_clock(m[0]) && !clock_en {
            continue;
        }
        let name = name_of(&m);
        let hex: String = m.iter().map(|b| format!(" {b:2x}")).collect();
        if is_clock(m[0]) {
            if rt_line && name == last {
                let l = lines.last_mut().unwrap();
                if l.chars().count() + 3 <= width {
                    l.push_str(&hex);
                    continue;
                }
                lines.push(format!("{}{hex}", " ".repeat(name.len())));
                continue;
            }
            lines.push(format!("{name}{hex}"));
            rt_line = true;
            last = name;
            continue;
        }
        rt_line = false;
        let shown_name = if name == last { " ".repeat(name.chars().count()) } else { name.clone() };
        let mut l = format!("{shown_name}{hex}");
        if l.chars().count() > width {
            l = l.chars().take(width).collect();
        }
        lines.push(l);
        last = name;
    }
    lines
}

// ---------------------------------------------------------------- bulk hex

/// (text, status byte) cells, 26 per line; MIDI-encoded ASCII (F0 03 21 xx F7) as text.
fn bulk(bytes: &[u8], clock_en: bool) -> Vec<Vec<(String, bool)>> {
    let mut lines: Vec<Vec<(String, bool)>> = vec![vec![]];
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(&[0xF0, 0x03, 0x21]) && bytes.get(i + 4) == Some(&0xF7) {
            let c = bytes[i + 3];
            if c == 0x0D || c == 0x0A {
                lines.push(vec![]);
            } else {
                lines.last_mut().unwrap().push(((c as char).to_string(), false));
            }
            i += 5;
            continue;
        }
        let b = bytes[i];
        i += 1;
        if is_clock(b) && !clock_en {
            continue;
        }
        let l = lines.last_mut().unwrap();
        l.push((format!("{b:02X}"), b >= 0x80));
        if l.len() >= 26 {
            lines.push(vec![]);
        }
    }
    lines
}

// ---------------------------------------------------------------- drawing

fn status(app: &App, p: &mut Painter, timecode: bool) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    let acc = p.st(f::ACNT_TEXT);
    p.put(1, 1, &format!("  Clock enable: {:<3}      RECEIVE ", if a.clock_en { "ON" } else { "OFF" }), t);
    let left = if a.history_on { format!("  History Pointer: {:<5} ", a.hist_ptr) } else { "  History: OFF           ".to_string() };
    let right = if timecode {
        format!("Total frames received: {:<8}", a.frames_rx)
    } else {
        format!("Display mode: {:<15}", ["GRID", "FORMATTED TRACE", "BULK HEX TRACE"][a.display as usize])
    };
    p.put(1, 2, &format!("{left}{right}"), t);
    // The real time monitor (Grid and Timecode screens).
    if !a.history_on && (timecode || a.display == Display::Grid) {
        let on = |b: bool| if b { acc } else { t };
        p.put(61, 1, "START", on(a.running == Some(true)));
        p.put(67, 1, "STOP", on(a.running == Some(false)));
        let active = a.active_at.is_some_and(|i| i.elapsed() < Duration::from_millis(350));
        p.put(73, 1, "ACTIVE", on(active));
        p.put(66, 2, &format!("{:5}:{:1}", a.spp.0, a.spp.1), t);
    }
}

pub fn draw(app: &App, p: &mut Painter) {
    let a = &app.analyzer;
    let (name, menu) = match a.page {
        Page::Analyzer => ("Midi Data Analyzer", "MIDI Data Analyzer Menu"),
        Page::Strings => ("Define Output Strings", "MIDI Data Analyzer Menu"),
        Page::Timecode => ("Midi Timecode", "Timecode Reader Menu"),
    };
    let (top, bottom) = p.frame(name, menu);
    status(app, p, a.page == Page::Timecode);
    match a.page {
        Page::Analyzer => {
            match a.display {
                Display::Grid => draw_grid(app, p),
                Display::Formatted => draw_trace(app, p, top, bottom),
                Display::Bulk => draw_bulk(app, p, top, bottom),
            }
            p.menu("ALL-Reset Clock-en Display History Panic Reset Transmit FILES", "MIDI-TIMECODE");
        }
        Page::Strings => draw_strings(app, p),
        Page::Timecode => {
            draw_timecode(app, p);
            p.menu("Frames Test", "");
            if a.mtc_test {
                let t = p.st(f::TEXT);
                p.menu_text("Please wait :- sending timecode data..", "", t);
            }
        }
    }
}

fn draw_grid(app: &App, p: &mut Painter) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let g = grid(&shown(a));
    p.put(1, 5, "   CHANNEL   1   2   3   4   5   6   7   8   9  10  11  12  13  14  15  16", lab);
    p.put(1, 6, "           ┌───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┬───┐", t);
    for (r, (l1, l2)) in ROWS.iter().enumerate() {
        let y = 7 + r as u16;
        let st = if r == a.row { p.st(f::SEL_TEXT) } else { lab };
        p.put(2, y, if a.alt[r] { l2 } else { l1 }, st);
        let mut line = String::from("│");
        for ch in 0..16 {
            let cell = match g.cells[r][ch] {
                Some((b1, b2)) => format!("{:3}", if a.alt[r] { b2 } else { b1 }),
                None => "...".into(),
            };
            line.push_str(&cell);
            line.push('│');
        }
        p.put(12, y, &line, t);
    }
    p.put(1, 15, "           └───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┴───┘", t);
    p.put(1, 16, "    Sysex:", lab);
    p.put(1, 17, "      EOX:          Song Ptr:           Song Sel:           Tune:", lab);
    p.put(1, 18, "                          TC:              Reset:        Unknown:", lab);
    let sx: String = g.sysex.iter().map(|b| format!("{b:3x}")).collect();
    p.put(11, 16, &sx, t);
    let x = |b: bool| if b { "X" } else { "" };
    p.put(12, 17, x(g.eox), t);
    p.put(31, 17, &g.song_ptr.map(|v| v.to_string()).unwrap_or_default(), t);
    p.put(51, 17, &g.song_sel.map(|v| v.to_string()).unwrap_or_default(), t);
    p.put(67, 17, x(g.tune), t);
    p.put(31, 18, &g.tc.map(|v| format!("{v:x}")).unwrap_or_default(), t);
    p.put(52, 18, x(g.reset), t);
    p.put(67, 18, &g.unknown.map(|v| format!("{v:x}")).unwrap_or_default(), t);
}

fn draw_trace(app: &App, p: &mut Painter, top: u16, bottom: u16) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    let lines = trace(&shown(a), a.clock_en, 76);
    let rows = (bottom - top) as usize;
    for (i, l) in lines.iter().skip(lines.len().saturating_sub(rows)).enumerate() {
        p.put(2, top + i as u16, l, t);
    }
}

fn draw_bulk(app: &App, p: &mut Painter, top: u16, bottom: u16) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    let rev = p.reverse(f::TEXT);
    let lines = bulk(&shown(a), a.clock_en);
    let rows = (bottom - top) as usize;
    for (i, l) in lines.iter().skip(lines.len().saturating_sub(rows)).enumerate() {
        // 26 bytes a line, from the left border (manual p.225).
        let mut x = 1u16;
        for (s, status) in l {
            p.put(x, top + i as u16, s, if *status { rev } else { t });
            x += if s.chars().count() == 1 { 1 } else { 3 };
        }
    }
}

fn draw_strings(app: &App, p: &mut Painter) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    for i in 0..10 {
        let y = 7 + i as u16;
        p.put(2, y, &format!("#{}:", i + 1), t);
        let s = match &a.edit {
            Some((e, s, _)) if *e == i => s.clone(),
            _ => app.cfg.analyzer_strings.get(i).cloned().unwrap_or_default(),
        };
        let st = if a.edit.as_ref().is_some_and(|e| e.0 == i) { p.st(f::SEL_TEXT) } else { t };
        p.put(9, y, &s, st);
    }
    p.menu_text(
        "** ENTER MIDI STRING **             Use ← → HOME END to position cursor.",
        if a.invalid { "INVALID MIDI STRING.  Press any key to re-enter, or ESC to quit." } else { "INS - insert, DEL - delete, CTRL_END - clear to end, ESC - abort entry" },
        t,
    );
}

/// The terminal cursor while a string is edited.
pub fn cursor(app: &App) -> Option<(u16, u16)> {
    let a = &app.analyzer;
    if app.screen() != ScreenId::Analyzer || a.page != Page::Strings || a.invalid {
        return None;
    }
    a.edit.as_ref().map(|(i, _, c)| (9 + *c as u16, 7 + *i as u16))
}

fn draw_timecode(app: &App, p: &mut Painter) {
    let a = &app.analyzer;
    let t = p.st(f::TEXT);
    p.put(51, 4, &format!("{:<2}  Frames/Second", a.fps), t);
    if a.frame_monitor {
        p.put(3, 5, "Frames:", t);
        let n = a.tc.3 as usize;
        p.put(11, 5, &"▌".repeat(n.min(30)), t);
    }
    let big = p.st(f::TEXT);
    let (h, m, s, _) = a.tc;
    let digits = [h / 10, h % 10, m / 10, m % 10, s / 10, s % 10];
    for (i, d) in digits.iter().enumerate() {
        let x = [3u16, 14, 29, 40, 55, 66][i];
        crate::windows::draw_big_digit(p, x, 9, *d, big);
    }
    for x in [26u16, 52] {
        p.put(x, 11, "█▌", big);
        p.put(x, 15, "█▌", big);
    }
}

// ---------------------------------------------------------------- keys

/// Shift + number key: the string it defines (0 = #10). Shift+digit when the terminal
/// reports it, else the symbol (US layout, Swedish where the two differ).
fn string_key(k: &KeyEvent) -> Option<usize> {
    let KeyCode::Char(c) = k.code else { return None };
    if k.modifiers.contains(KeyModifiers::SHIFT) && c.is_ascii_digit() {
        return Some((c as usize - '0' as usize + 9) % 10);
    }
    let i = match c {
        '!' => 1,
        '@' | '"' => 2,
        '#' => 3,
        '$' | '¤' => 4,
        '%' => 5,
        '^' | '&' => 6,
        '/' => 7,
        '*' | '(' => 8,
        ')' => 9,
        '=' => 0,
        _ => return None,
    };
    Some((i + 9) % 10)
}

pub fn open(app: &mut App) {
    app.analyzer.page = Page::Analyzer;
    app.push_screen(ScreenId::Analyzer);
}

pub fn key(app: &mut App, k: KeyEvent) {
    match app.analyzer.page {
        Page::Strings => strings_key(app, k),
        Page::Timecode => timecode_key(app, k),
        Page::Analyzer => analyzer_key(app, k),
    }
}

fn out_port(app: &App) -> u8 {
    app.song.tracks.get(app.cur_track).map(|t| t.port).unwrap_or(1)
}

fn send_bytes(app: &App, bytes: &[u8]) {
    let port = out_port(app);
    for m in messages(bytes) {
        app.engine.send(Cmd::SendNow(port, m));
    }
}

fn analyzer_key(app: &mut App, k: KeyEvent) {
    if let Some(i) = string_key(&k) {
        let s = app.cfg.analyzer_strings.get(i).cloned().unwrap_or_default();
        let n = s.chars().count();
        app.analyzer.edit = Some((i, s, n));
        app.analyzer.invalid = false;
        app.analyzer.page = Page::Strings;
        return;
    }
    let a = &mut app.analyzer;
    match k.code {
        KeyCode::Esc => return app.pop_screen(),
        KeyCode::Up => a.row = (a.row + 7) % 8,
        KeyCode::Down => a.row = (a.row + 1) % 8,
        KeyCode::Char('+') | KeyCode::Char('-') | KeyCode::Char('=') if a.display == Display::Grid => {
            let r = a.row;
            a.alt[r] = !a.alt[r];
        }
        KeyCode::PageUp if a.history_on => {
            a.hist_ptr = (a.hist_ptr + 256).min(a.history.len());
        }
        KeyCode::PageDown if a.history_on => a.hist_ptr = a.hist_ptr.saturating_sub(256),
        KeyCode::Char(c) if c.is_ascii_digit() => {
            // Number keys transmit their string.
            let i = (c as usize - '0' as usize + 9) % 10;
            match parse_string(app.cfg.analyzer_strings.get(i).map(|s| s.as_str()).unwrap_or("")) {
                Some(b) if !b.is_empty() => send_bytes(app, &b),
                _ => {}
            }
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'A' => {
                a.history.clear();
                a.reset_at = a.total;
                a.hist_ptr = 0;
                a.spp = (0, 0);
            }
            'C' => a.clock_en = !a.clock_en,
            'D' => {
                a.display = match a.display {
                    Display::Grid => Display::Formatted,
                    Display::Formatted => Display::Bulk,
                    Display::Bulk => Display::Grid,
                }
            }
            'H' => {
                a.history_on = !a.history_on;
                a.hist_ptr = 0;
            }
            'P' => {
                let port = out_port(app);
                for ch in 0..16u8 {
                    for n in 0..128u8 {
                        app.engine.send(Cmd::SendNow(port, vec![0x80 | ch, n, 0]));
                    }
                    app.engine.send(Cmd::SendNow(port, vec![0xB0 | ch, 123, 0]));
                }
                app.msg("PLEASE WAIT :- Sending Note Off data.   ESC to stop.");
            }
            'R' if a.history_on => app.msg("Not a valid option in history mode."),
            'R' => {
                a.reset_at = a.total;
                a.spp = (0, 0);
            }
            'T' => {
                if a.history.is_empty() {
                    app.msg("Midi Analyzer buffer is empty.  Can't transmit.");
                } else {
                    let b: Vec<u8> = a.history.iter().copied().collect();
                    send_bytes(app, &b);
                }
            }
            'F' => {
                crate::files::open_for(app, crate::files::FileMode::Mdi, None);
            }
            'M' => a.page = Page::Timecode,
            _ => {}
        },
        _ => {}
    }
}

/// Hex bytes separated by spaces, each FE or less, at most 22 (manual p.229).
pub fn parse_string(s: &str) -> Option<Vec<u8>> {
    let v: Option<Vec<u8>> = s.split_whitespace().map(|w| u8::from_str_radix(w, 16).ok().filter(|&b| b <= 0xFE && w.len() <= 2)).collect();
    v.filter(|v| v.len() <= 22)
}

fn strings_key(app: &mut App, k: KeyEvent) {
    let a = &mut app.analyzer;
    if a.invalid {
        a.invalid = false;
        if k.code == KeyCode::Esc {
            a.edit = None;
            a.page = Page::Analyzer;
        }
        return;
    }
    let Some((i, mut s, mut c)) = a.edit.take() else {
        a.page = Page::Analyzer;
        return;
    };
    let mut chars: Vec<char> = s.chars().collect();
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    match k.code {
        KeyCode::Esc => {
            a.page = Page::Analyzer;
            return;
        }
        KeyCode::Enter => match parse_string(&s) {
            Some(_) => {
                let v = &mut app.cfg.analyzer_strings;
                v.resize(10, String::new());
                v[i] = s.trim().to_lowercase();
                app.analyzer.page = Page::Analyzer;
                return;
            }
            None => a.invalid = true,
        },
        // Up / Down choose another string (only Shift + number keys in the original).
        KeyCode::Up | KeyCode::Down => {
            let n = if k.code == KeyCode::Up { (i + 9) % 10 } else { (i + 1) % 10 };
            let t = app.cfg.analyzer_strings.get(n).cloned().unwrap_or_default();
            let l = t.chars().count();
            app.analyzer.edit = Some((n, t, l));
            return;
        }
        KeyCode::Left => c = c.saturating_sub(1),
        KeyCode::Right => c = (c + 1).min(chars.len()),
        KeyCode::Home => c = 0,
        KeyCode::End if ctrl => chars.truncate(c),
        KeyCode::End => c = chars.len(),
        KeyCode::Insert => a.insert = !a.insert,
        KeyCode::Delete => {
            if c < chars.len() {
                chars.remove(c);
            }
        }
        KeyCode::Backspace => {
            if c > 0 {
                chars.remove(c - 1);
                c -= 1;
            }
        }
        // Any character; the string is checked on Enter (original 4.11).
        KeyCode::Char(ch) if !ctrl && (ch.is_ascii_graphic() || ch == ' ') => {
            if a.insert || c >= chars.len() {
                if chars.len() < 70 {
                    chars.insert(c, ch.to_ascii_lowercase());
                    c += 1;
                }
            } else {
                chars[c] = ch.to_ascii_lowercase();
                c += 1;
            }
        }
        _ => {}
    }
    s = chars.into_iter().collect();
    a.edit = Some((i, s, c.min(70)));
}

fn timecode_key(app: &mut App, k: KeyEvent) {
    let a = &mut app.analyzer;
    match k.code {
        KeyCode::Esc => {
            if a.mtc_test {
                a.mtc_test = false;
                app.engine.send(Cmd::MtcTest(None));
            }
            app.analyzer.page = Page::Analyzer;
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'F' => a.frame_monitor = !a.frame_monitor,
            'T' => {
                // 30 frames/s non-drop quarter frames on the output port (manual p.230).
                a.mtc_test = !a.mtc_test;
                let on = a.mtc_test;
                let port = out_port(app);
                app.engine.send(Cmd::MtcTest(on.then_some(port)));
            }
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_rows_and_system() {
        let g = grid(&[0x92, 55, 32, 0xB0, 7, 100, 0xB0, 123, 0, 0xE1, 0x10, 0x40, 0xF2, 0x10, 0x01, 0xF6]);
        assert_eq!(g.cells[1][2], Some((55, 32)));
        assert_eq!(g.cells[3][0], Some((7, 100)));
        assert_eq!(g.cells[7][0], Some((123, 0)));
        assert_eq!(g.cells[6][1], Some((0x40, 0x10)));
        assert_eq!(g.song_ptr, Some(0x10 | 1 << 7));
        assert!(g.tune);
    }

    #[test]
    fn trace_names_once_and_clocks_on_a_line() {
        let l = trace(&[0x91, 0x37, 0x4d, 0x91, 0x38, 0x4d, 0xF8, 0xF8, 0x81, 0x37, 0x40], true, 76);
        assert_eq!(l, vec!["Note On : 91 37 4d", "          91 38 4d", "Clock: f8 f8", "Note Off : 81 37 40"]);
        let l = trace(&[0xF8, 0x90, 1, 2], false, 76);
        assert_eq!(l, vec!["Note On :  1  2".replace("Note On :  1  2", "Note On : 90  1  2")]);
    }

    #[test]
    fn strings() {
        assert_eq!(parse_string("f0 7e 7f 06 01 f7"), Some(vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]));
        assert_eq!(parse_string("ff"), None);
        assert_eq!(parse_string("zz"), None);
    }
}
