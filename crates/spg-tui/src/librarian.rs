//! Universal Librarian (manual pp. 187–213): the Setup screen (XSETUP), the Instrument
//! window and the Bank Arranger. Instrument definitions come from the original's
//! INSTMENT.LIB (read from the Help path, like BASHELP.SEQ); the SysEx they describe is in
//! `spg_io::instlib`. Layout and texts from SpG 4.11 (captured in DOSBox).
//!
//! Bank files hold the SysEx the bank is sent as (channel 1), so they are also ordinary
//! .syx data; the extension is the instrument's (".B13" for the DX7).

use crate::app::{App, ScreenId};
use crate::theme::f;
use crate::ui::{pad, rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent};
use spg_engine::Cmd;
use spg_io::instlib::{self, BlockDef, InstDef, Kind, Protocol, Upload};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const LINES: usize = 32;

#[derive(Clone, Debug)]
pub struct SetupLine {
    /// Index into the instrument list.
    pub inst: Option<usize>,
    pub port: u8,
    pub channel: u8,
    pub poly: bool,
    pub bank: Option<String>,
    pub prog: u8,
    pub prog_name: Option<String>,
}

impl Default for SetupLine {
    fn default() -> Self {
        SetupLine { inst: None, port: 1, channel: 1, poly: true, bank: None, prog: 0, prog_name: None }
    }
}

/// A bank in the Bank Arranger: decoded programs per data block.
#[derive(Clone, Debug)]
pub struct Bank {
    pub inst: usize,
    pub file: Option<String>,
    pub blocks: Vec<Vec<Vec<u8>>>,
    /// Program names kept beside the data (GENERIC, NAMES ONLY), first block.
    pub names: Vec<String>,
    pub modified: bool,
    pub in_inst: bool,
}

impl Bank {
    fn new(inst: usize, d: &InstDef) -> Bank {
        Bank {
            inst,
            file: None,
            blocks: d.blocks.iter().map(|b| vec![vec![0; b.program_len()]; b.programs]).collect(),
            names: vec![String::new(); d.blocks.first().map(|b| b.programs).unwrap_or(0)],
            modified: false,
            in_inst: false,
        }
    }

    /// The name of program i in block b.
    pub fn name(&self, def: &BlockDef, b: usize, i: usize) -> String {
        if def.external_names() {
            return self.names.get(i).cloned().unwrap_or_default();
        }
        self.blocks.get(b).and_then(|v| v.get(i)).map(|p| def.program_name(p)).unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Side {
    pub bank: Option<Bank>,
    pub cursor: usize,
    pub top: usize,
}

pub struct Receiving {
    pub side: usize,
    pub block: usize,
    pub up: Upload,
    pub last: Instant,
    pub failed: bool,
    /// Per-program instruments: requests still to send, one at a time (the next goes
    /// when a reply comes in, or after 600 ms) — a burst loses replies (Matrix-1000).
    pub queue: std::collections::VecDeque<Vec<u8>>,
    pub port: u8,
    pub sent: Instant,
    /// The block is asked for, or is one of the original's (else the dump is started on
    /// the instrument, and no reply is not an error).
    pub asks: bool,
}

/// Swap / Copy / Erase in the Bank Arranger: the source range, then the destination.
#[derive(Clone, Copy, Debug)]
pub struct RangeOp {
    pub op: char,
    pub side: usize,
    pub start: usize,
    /// Set when the source is chosen (Swap / Copy then pick the destination).
    pub end: Option<usize>,
}

/// Banks / Programs windows on the Setup screen.
#[derive(Clone, Debug)]
pub struct ListWin {
    pub programs: bool,
    pub items: Vec<String>,
    pub sel: usize,
    pub first: usize,
}

pub struct LibOptions {
    pub trigger: bool,
    pub changes: bool,
    pub pitch: u8,
    pub audition: bool,
    pub duration: u16,
    pub input_port: u8,
    pub velocity: u8,
}

impl Default for LibOptions {
    fn default() -> Self {
        LibOptions { trigger: false, changes: false, pitch: 60, audition: false, duration: 100, input_port: 1, velocity: 127 }
    }
}

#[derive(Default)]
pub struct LibState {
    pub lib: Option<Vec<InstDef>>,
    pub lib_error: Option<String>,
    pub lines: Vec<SetupLine>,
    pub line: usize,
    pub top: usize,
    /// Instrument window: highlighted entry and first shown; quick-find hint shown.
    pub inst_win: Option<(usize, usize, bool)>,
    pub sides: [Side; 2],
    pub side: usize,
    pub block: usize,
    pub recv: Option<Receiving>,
    pub options: Option<()>,
    pub range: Option<RangeOp>,
    /// Setup screen: field of the active line (Instrument, Pt, Ch, Mode, Bank, Prog#,
    /// Program) and Link-prog.
    pub col: usize,
    pub link: bool,
    /// Program Name window (Shift-F5) for the current track.
    pub prog_win: Option<ListWin>,
    /// The setup's file name ("NEWSETUP" until saved or loaded).
    pub setup_name: String,
    pub list: Option<ListWin>,
    pub opts: LibOptions,
    /// The user's definition files that could not be read.
    pub def_errors: Vec<String>,
}

/// Instrument definitions: INSTMENT.LIB from the Help path (where the original's
/// program directory would be), else the Librarian path or the config folder, plus the
/// built-in newer instruments. A missing library is looked for again on each use.
pub fn instruments(app: &mut App) -> &[InstDef] {
    if app.lib.lines.is_empty() {
        app.lib.lines = vec![SetupLine::default(); LINES];
    }
    if app.lib.lib.is_none() || app.lib.lib_error.is_some() {
        let dirs = [PathBuf::from(&app.cfg.help_path), PathBuf::from(&app.cfg.lib_path), spg_io::config::config_dir()];
        let found = dirs.iter().map(|d| d.join("INSTMENT.LIB")).find(|p| p.is_file());
        let mut l = match found.map(|p| std::fs::read(&p).map_err(anyhow::Error::from).and_then(|d| instlib::parse(&d))) {
            Some(Ok(l)) => {
                app.lib.lib_error = None;
                l
            }
            Some(Err(e)) => {
                app.lib.lib_error = Some(format!("INSTMENT.LIB can't be read: {e}"));
                vec![]
            }
            // The original's message (manual p.259).
            None => {
                app.lib.lib_error = Some("Unable to find INSTMENT.LIB file.  Put it in the HELP path (Config window).".into());
                vec![]
            }
        };
        // Newer instruments, after the original's list: built in, then the user's own
        // definition files (Librarian path, folder Instruments).
        l.extend(instlib::builtin());
        let (mine, errors) = spg_io::instdef::load_dir(&user_defs_dir(app));
        l.extend(mine);
        app.lib.def_errors = errors;
        // Lines chosen before the library was found keep their instrument.
        if let Some(old) = app.lib.lib.replace(l) {
            let new = app.lib.lib.as_deref().unwrap_or(&[]);
            for line in &mut app.lib.lines {
                line.inst = line.inst.and_then(|i| old.get(i)).and_then(|d| new.iter().position(|n| n.name == d.name));
            }
        }
    }
    app.lib.lib.as_deref().unwrap_or(&[])
}

/// Where the user's own instrument definition files are.
pub fn user_defs_dir(app: &App) -> PathBuf {
    PathBuf::from(&app.cfg.lib_path).join("Instruments")
}

/// The INSTRUMENT LIST window on the current setup line.
fn open_inst_win(app: &mut App) {
    instruments(app);
    if let Some(e) = app.lib.lib_error.clone() {
        app.msg(e);
    } else if let Some(e) = app.lib.def_errors.first().cloned() {
        app.msg(format!("Instrument file {e}"));
    }
    let cur = line(app).inst.and_then(|i| listed(app).iter().position(|&j| j == i)).unwrap_or(0);
    app.lib.inst_win = Some((cur, if cur < 14 { 0 } else { cur }, true));
}

fn inst<'a>(app: &'a App, i: Option<usize>) -> Option<&'a InstDef> {
    app.lib.lib.as_ref()?.get(i?)
}

fn line(app: &App) -> SetupLine {
    app.lib.lines.get(app.lib.line).cloned().unwrap_or_default()
}

fn inst_name(app: &App, i: Option<usize>) -> String {
    inst(app, i).map(|d| d.name.trim().to_string()).unwrap_or_else(|| "-".repeat(16))
}

// ---------------------------------------------------------------- Setup screen

pub fn open_setup(app: &mut App) {
    instruments(app);
    app.push_screen(ScreenId::Setup);
}

pub fn draw_setup(app: &App, p: &mut Painter) {
    let (top, bottom) = p.frame("Setup", if app.lib.inst_win.is_some() { "Inst Menu" } else { "Setup Menu" });
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let cur = line(app);
    p.put(2, 1, "Setup", lab);
    p.put(8, 1, if app.lib.setup_name.is_empty() { "NEWSETUP" } else { &app.lib.setup_name }, t);
    p.put(68, 1, "Mem", lab);
    p.put(72, 1, &app.song.mem_free().max(0).to_string(), t);
    p.put(2, 2, "Instrument", lab);
    p.put(13, 2, &inst_name(app, cur.inst), t);
    p.put(40, 2, "Prog Link", lab);
    if app.lib.link {
        p.put(50, 2, "ON", t);
    }
    p.put(2, top, "Instrument      Pt  Ch  Mode  Bank    Prog#  Program", lab);
    let rows = (bottom - top - 1) as usize;
    for (r, i) in (app.lib.top..LINES).take(rows).enumerate() {
        let l = app.lib.lines.get(i).cloned().unwrap_or_default();
        let name = inst(app, l.inst).map(|d| d.name.clone()).unwrap_or_else(|| "-".repeat(16));
        let bank = l.bank.clone().unwrap_or_else(|| "-".repeat(8));
        let pname = l.prog_name.clone().unwrap_or_else(|| "-".repeat(31));
        let s = format!("{}{:>2}{:>4}  {}  {}{:>4}   {}", pad(&name, 16), l.port, l.channel, if l.poly { "POLY" } else { "MONO" }, pad(&bank, 8), l.prog, pad(&pname, 31));
        p.put(2, top + 1 + r as u16, &s, t);
        if i == app.lib.line && app.lib.inst_win.is_none() {
            let (x, w) = FIELDS[app.lib.col];
            let sel = p.st(f::SEL_TEXT);
            p.set_style(x, top + 1 + r as u16, w, sel);
        }
    }
    p.menu("Bank Delete Instrument Link-prog Open-mem Program Report Single", "Transmit ARRANGER FILES MIDI-ANALYZER");
    if let Some((sel, first, hint)) = app.lib.inst_win {
        draw_inst_window(app, p, sel, first, hint);
    }
    if let Some(w) = &app.lib.list {
        draw_list_window(p, w);
    }
}

/// BANKS (over the Bank column) and AVAILABLE PROGRAMS windows; 14 entries shown.
fn draw_list_window(p: &mut Painter, w: &ListWin) {
    let t = p.st(f::TEXT);
    let b = p.st(f::BORDER);
    let (x, wd, title) = if w.programs { (40u16, 36usize, "AVAILABLE PROGRAMS") } else { (30, 14, "BANKS") };
    let inner = wd - 2;
    let dash = inner - title.chars().count();
    p.put(x, 4, &format!("┌{}{}{}┐", "─".repeat(dash / 2), title, "─".repeat(dash - dash / 2)), b);
    for r in 0..15usize {
        let y = 5 + r as u16;
        p.put(x, y, "│", b);
        p.put(x + wd as u16 - 1, y, "│", b);
        let i = w.first + r;
        let text = if r == 14 {
            let more = w.items.len().saturating_sub(w.first + 14);
            if more > 0 { format!("(more {more})") } else { String::new() }
        } else {
            w.items.get(i).cloned().unwrap_or_default()
        };
        let st = if r < 14 && i == w.sel && i < w.items.len() { p.st(f::SEL_TEXT) } else { t };
        p.put(x + 1, y, &pad(&format!(" {text}"), inner), st);
    }
    p.put(x, 20, &format!("└{}┘", "─".repeat(inner)), b);
    p.menu_text("Quick-find", "Press C to clear the assignment.   ESC to leave.", t);
}

/// The instruments the Instrument window lists (index into the library); entries flagged
/// 99 (ALESIS HR-16, KAWAI K4(2 blk)) are hidden in 4.11.
fn listed(app: &App) -> Vec<usize> {
    app.lib.lib.as_ref().map(|l| (0..l.len()).filter(|&i| l[i].flags != 99).collect()).unwrap_or_default()
}

/// Names shown in the window: 14, or 13 below "(more ↑)" once scrolled.
fn window_room(first: usize) -> usize {
    if first > 0 { 13 } else { 14 }
}

/// The INSTRUMENT LIST window (x 25..44, rows 4..20 in 4.11).
fn draw_inst_window(app: &App, p: &mut Painter, sel: usize, first: usize, hint: bool) {
    let t = p.st(f::TEXT);
    let b = p.st(f::BORDER);
    let lib = app.lib.lib.as_deref().unwrap_or(&[]);
    let names: Vec<&str> = listed(app).into_iter().map(|i| lib[i].name.as_str()).collect();
    p.put(25, 4, "┌──INSTRUMENT LIST─┐", b);
    let up = first > 0;
    let room = window_room(first);
    for r in 0..15usize {
        let y = 5 + r as u16;
        p.put(25, y, "│", b);
        p.put(44, y, "│", b);
        let idx = if up { (r >= 1).then(|| first + r - 1) } else { Some(first + r) };
        let text = if up && r == 0 {
            "     (more ↑)     ".to_string()
        } else if r == 14 {
            if first + room < names.len() { "     (more ↓)     ".to_string() } else { String::new() }
        } else {
            idx.and_then(|i| names.get(i)).map(|n| format!(" {}", pad(n, 16))).unwrap_or_default()
        };
        let st = if r < 14 && idx == Some(sel) && !(up && r == 0) { p.st(f::SEL_TEXT) } else { t };
        p.put(26, y, &pad(&text, 18), st);
    }
    p.put(25, 20, "└──────────────────┘", b);
    p.menu_text("Quick-find", if hint { "Quick-find:  Press the first letter of selection name (or use cursor keys)" } else { "" }, t);
}

/// Setup line fields: (x, width).
const FIELDS: [(u16, u16); 7] = [(2, 16), (18, 2), (22, 2), (26, 4), (32, 8), (41, 3), (47, 31)];

/// + - (and [ ] for Prog#) on the active field.
fn change_field(app: &mut App, d: i32) {
    let n = app.lib.line;
    match app.lib.col {
        0 => open_inst_win(app),
        1 => {
            let l = &mut app.lib.lines[n];
            l.port = (l.port as i32 + d.signum()).clamp(1, spg_midi::MAX_PORTS as i32) as u8;
        }
        2 => {
            let l = &mut app.lib.lines[n];
            l.channel = (l.channel as i32 + d.signum()).clamp(1, 16) as u8;
        }
        3 => app.lib.lines[n].poly = !app.lib.lines[n].poly,
        4 => open_banks(app),
        5 => {
            let v = (app.lib.lines[n].prog as i32 + d).clamp(0, 127) as u8;
            set_prog(app, n, v);
        }
        _ => open_programs(app),
    }
}

/// Prog# of a setup line; its name from the bank; Link-prog sets the Main tracks on the
/// same port and channel too.
fn set_prog(app: &mut App, n: usize, v: u8) {
    let l = app.lib.lines[n].clone();
    let name = match (l.inst, &l.bank) {
        (Some(i), Some(b)) => read_bank(app, i, b).and_then(|bk| {
            let def = inst(app, Some(i))?.blocks.first()?.clone();
            let count = bk.blocks[0].len().max(bk.names.len());
            ((v as usize) < count).then(|| bk.name(&def, 0, v as usize))
        }),
        _ => None,
    };
    app.lib.lines[n].prog = v;
    app.lib.lines[n].prog_name = name;
    if app.lib.link {
        let hits: Vec<usize> = (0..app.song.tracks.len()).filter(|&t| app.song.tracks[t].port == l.port && app.song.tracks[t].channel == l.channel).collect();
        if !hits.is_empty() {
            app.checkpoint();
            for t in hits {
                app.song.tracks[t].program = Some(v);
            }
            app.sync();
        }
    }
}

pub fn setup_key(app: &mut App, k: KeyEvent) {
    if app.lib.inst_win.is_some() {
        return inst_win_key(app, k);
    }
    if app.lib.list.is_some() {
        return list_key(app, k);
    }
    let rows = 16;
    match k.code {
        KeyCode::Esc => app.pop_screen(),
        KeyCode::Up => app.lib.line = app.lib.line.saturating_sub(1),
        KeyCode::Down => app.lib.line = (app.lib.line + 1).min(LINES - 1),
        KeyCode::Left => app.lib.col = (app.lib.col + 6) % 7,
        KeyCode::Right => app.lib.col = (app.lib.col + 1) % 7,
        KeyCode::Enter if matches!(app.lib.col, 0 | 4 | 6) => change_field(app, 1),
        KeyCode::PageUp => app.lib.line = app.lib.line.saturating_sub(rows),
        KeyCode::PageDown => app.lib.line = (app.lib.line + rows).min(LINES - 1),
        KeyCode::Home => app.lib.line = 0,
        KeyCode::End => app.lib.line = LINES - 1,
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'I' => open_inst_win(app),
            'D' => {
                let l = line(app);
                if l.inst.is_none() {
                    return;
                }
                let name = inst_name(app, l.inst);
                app.ask_choice(format!("Do you wish to delete Instrument {name} ?   "), &["Yes", "No", "All"], |a, i| match i {
                    0 => {
                        let n = a.lib.line;
                        a.lib.lines[n] = SetupLine::default();
                    }
                    2 => a.lib.lines = vec![SetupLine::default(); LINES],
                    _ => {}
                });
                app.select(1);
                app.hint("Enter A to delete All Instruments");
            }
            'A' => {
                if line(app).inst.is_none() {
                    return app.msg("An Instrument must be selected first");
                }
                app.lib.block = 0;
                app.push_screen(ScreenId::Arranger);
            }
            'B' => open_banks(app),
            'P' => open_programs(app),
            'M' => crate::analyzer::open(app),
            'S' => {
                let n = app.lib.line;
                send_line(app, n);
            }
            'T' => send_setup(app, 0),
            'O' => app.msg("Open-mem is not needed in this version"),
            'R' => report(app),
            'F' => {
                crate::files::open_for(app, crate::files::FileMode::Setup, None);
            }
            '+' | '=' => change_field(app, 1),
            '-' | '_' => change_field(app, -1),
            ']' if app.lib.col == 5 => change_field(app, 10),
            '[' if app.lib.col == 5 => change_field(app, -10),
            'L' => app.lib.link = !app.lib.link,
            _ => {}
        },
        _ => {}
    }
    app.lib.top = app.lib.top.min(app.lib.line).max(app.lib.line.saturating_sub(rows - 1));
}

/// Bank files for an instrument (by its extension) in the Files directory.
fn bank_files(app: &App, inst_i: usize) -> Vec<String> {
    let Some(d) = inst(app, Some(inst_i)) else { return vec![] };
    let ext = d.ext.trim_start_matches('.').to_ascii_uppercase();
    let mut v: Vec<String> = std::fs::read_dir(crate::files::mode_dir(app, crate::files::FileMode::Bank))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.to_string_lossy().to_ascii_uppercase() == ext))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_uppercase()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// A bank file's programs per block.
/// A bank file from the Files directory.
fn read_bank(app: &App, inst_i: usize, name: &str) -> Option<Bank> {
    let d = inst(app, Some(inst_i))?;
    let ext = d.ext.trim_start_matches('.');
    let path = std::fs::read_dir(crate::files::mode_dir(app, crate::files::FileMode::Bank)).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| {
        p.file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name)) && p.extension().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(ext))
    })?;
    parse_bank(inst_i, d, &std::fs::read(path).ok()?, name)
}

fn open_banks(app: &mut App) {
    let Some(i) = line(app).inst else { return app.msg("An Instrument must be selected first") };
    let items = bank_files(app, i);
    if items.is_empty() {
        return app.msg("No BANK FILES exist for this instrument");
    }
    let sel = line(app).bank.and_then(|b| items.iter().position(|x| *x == b)).unwrap_or(0);
    app.lib.list = Some(ListWin { programs: false, items, sel, first: sel.saturating_sub(13) });
}

fn open_programs(app: &mut App) {
    let l = line(app);
    let (Some(i), Some(bank)) = (l.inst, l.bank.clone()) else {
        return app.msg("An Instrument and Bank file must be selected before choosing a Program Name");
    };
    let Some(bk) = read_bank(app, i, &bank) else { return app.msg("Can't read the bank file") };
    let Some(b) = inst(app, Some(i)).and_then(|d| d.blocks.first()).cloned() else { return };
    let items: Vec<String> = (0..bk.blocks[0].len()).map(|n| format!("{:>3} {}", n + 1, bk.name(&b, 0, n))).collect();
    let sel = (l.prog as usize).min(items.len().saturating_sub(1));
    app.lib.list = Some(ListWin { programs: true, items, sel, first: sel.saturating_sub(13) });
}

fn list_key(app: &mut App, k: KeyEvent) {
    let Some(mut w) = app.lib.list.take() else { return };
    let n = w.items.len();
    let ln = app.lib.line;
    match k.code {
        KeyCode::Esc => return,
        KeyCode::Enter => {
            let l = &mut app.lib.lines[ln];
            if w.programs {
                l.prog = w.sel as u8;
                l.prog_name = w.items.get(w.sel).map(|s| s[4..].to_string());
            } else {
                l.bank = w.items.get(w.sel).cloned();
                l.prog_name = None;
            }
            return;
        }
        KeyCode::Char('c') | KeyCode::Char('C') => {
            let l = &mut app.lib.lines[ln];
            if w.programs {
                l.prog_name = None;
            } else {
                l.bank = None;
                l.prog_name = None;
            }
            return;
        }
        KeyCode::Up => w.sel = w.sel.saturating_sub(1),
        KeyCode::Down => w.sel = (w.sel + 1).min(n.saturating_sub(1)),
        KeyCode::PageUp => w.sel = w.sel.saturating_sub(14),
        KeyCode::PageDown => w.sel = (w.sel + 14).min(n.saturating_sub(1)),
        KeyCode::Home => w.sel = 0,
        KeyCode::End => w.sel = n.saturating_sub(1),
        KeyCode::Char(c) if !w.programs => {
            let lc = c.to_ascii_uppercase();
            if let Some(i) = w.items.iter().position(|x| x.starts_with(lc)) {
                w.sel = i;
                w.first = i;
            }
        }
        _ => {}
    }
    if w.sel < w.first {
        w.first = w.sel;
    }
    while w.sel >= w.first + 14 {
        w.first += 1;
    }
    app.lib.list = Some(w);
}

/// Transmit the setup from line `from` on; a PAUSE instrument waits for a key (manual
/// p.201: time to unplug an instrument that receives in OMNI mode).
fn send_setup(app: &mut App, from: usize) {
    for n in from..LINES {
        let k = inst(app, app.lib.lines[n].inst).map(|d| d.kind());
        if k == Some(Kind::Pause) {
            app.any_key("PAUSE :- Press any key to continue sending the setup.", "", move |a| send_setup(a, n + 1));
            return;
        }
        send_line(app, n);
    }
}

/// Single / Transmit: a setup line's bank, then its program change.
fn send_line(app: &mut App, n: usize) {
    let l = app.lib.lines[n].clone();
    let Some(i) = l.inst else { return };
    let Some(d) = inst(app, Some(i)).cloned() else { return };
    let mut msgs = vec![];
    // Controller snapshots: the line's program is sent as its controllers (there is no
    // program memory to send a bank to).
    let cc = d.blocks.first().is_some_and(|b| b.protocol == Protocol::Cc);
    if let Some(bank) = &l.bank {
        match read_bank(app, i, bank) {
            Some(bk) if cc => {
                let b = &d.blocks[0];
                if let Some(p) = bk.blocks[0].get(l.prog as usize) {
                    msgs.extend(b.cc_messages(l.channel, p));
                }
            }
            Some(bk) => {
                for (b, progs) in d.blocks.iter().zip(&bk.blocks) {
                    msgs.extend(b.transmit(l.channel, progs));
                }
            }
            None => return app.msg(format!("Can't read bank {bank}")),
        }
    }
    if !cc && (l.prog_name.is_some() || l.bank.is_some()) {
        msgs.push((vec![0xC0 | (l.channel.clamp(1, 16) - 1), l.prog & 0x7F], 0));
    }
    if msgs.is_empty() {
        return;
    }
    app.engine.send(Cmd::SendSeq(l.port, msgs));
    app.msg(format!("PLEASE WAIT :- Downloading data to {}", d.name.trim()));
}

fn inst_win_key(app: &mut App, k: KeyEvent) {
    let list = listed(app);
    let n = list.len();
    let Some((mut sel, mut first, _)) = app.lib.inst_win else { return };
    match k.code {
        KeyCode::Esc => {
            app.lib.inst_win = None;
            return;
        }
        KeyCode::Enter => {
            let ln = app.lib.line;
            app.lib.lines[ln].inst = list.get(sel).copied();
            app.lib.lines[ln].bank = None;
            app.lib.inst_win = None;
            return;
        }
        KeyCode::Up => sel = sel.saturating_sub(1),
        KeyCode::Down => sel = (sel + 1).min(n.saturating_sub(1)),
        KeyCode::PageUp => sel = sel.saturating_sub(13),
        KeyCode::PageDown => sel = (sel + 13).min(n.saturating_sub(1)),
        KeyCode::Home => sel = 0,
        KeyCode::End => sel = n.saturating_sub(1),
        // Quick-find: the first name starting with the letter goes to the top.
        KeyCode::Char(c) => {
            let lc = c.to_ascii_uppercase();
            let lib = app.lib.lib.as_deref().unwrap_or(&[]);
            if let Some(i) = list.iter().position(|&j| lib[j].name.trim_start().starts_with(lc)) {
                sel = i;
                first = i;
            }
        }
        _ => {}
    }
    if sel < first {
        first = sel;
    }
    while sel >= first + window_room(first) {
        first += 1;
    }
    app.lib.inst_win = Some((sel, first, false));
}

// ---------------------------------------------------------------- Bank Arranger

fn arr_inst(app: &App) -> Option<(usize, &InstDef)> {
    let i = line(app).inst?;
    Some((i, inst(app, Some(i))?))
}

fn block_def(app: &App) -> Option<BlockDef> {
    let (_, d) = arr_inst(app)?;
    d.blocks.get(app.lib.block).cloned()
}

pub fn draw_arranger(app: &App, p: &mut Painter) {
    let menu = if app.lib.options.is_some() { "Librarian Options Menu" } else { "Bank Arranger Menu" };
    let (top, bottom) = p.frame("Bank Arranger", menu);
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let side = &app.lib.sides[app.lib.side];
    p.put(2, 1, "Bank", lab);
    p.put(7, 1, &side.bank.as_ref().and_then(|b| b.file.clone()).unwrap_or_else(|| "-".repeat(8)), t);
    if let Some(b) = &side.bank {
        if b.modified {
            p.put(50, 1, "MODIFIED", t);
        }
        if b.in_inst {
            p.put(62, 1, "IN-INST", t);
        }
    }
    p.put(2, 2, "Instrument", lab);
    p.put(13, 2, &inst_name(app, line(app).inst), t);
    let blk = block_def(app);
    // While receiving: the data block and how many programs have come in.
    if let (Some(r), Some(b)) = (&app.lib.recv, &blk) {
        p.put(33, 2, &b.name, t);
        p.put(43, 2, &format!("{:>4}", r.up.received()), t);
    }
    let rows = (bottom - top - 1) as usize;
    for s in 0..2 {
        let x = if s == 0 { 2 } else { 42 };
        let sd = &app.lib.sides[s];
        let file = sd.bank.as_ref().and_then(|b| b.file.clone()).unwrap_or_else(|| "-".repeat(8));
        let bname = match (&sd.bank, &blk) {
            (Some(_), Some(b)) => b.name.clone(),
            _ => "-".repeat(16),
        };
        p.put(x, top, &format!("BANK: {}  {}", pad(&file, 8), pad(&bname, 16)), t);
        match (&sd.bank, &blk) {
            (Some(bank), Some(b)) => {
                let progs = bank.blocks.get(app.lib.block).map(|v| v.as_slice()).unwrap_or(&[]);
                let marked = |i: usize| range_marks(app, s, i);
                for (r, i) in (sd.top..progs.len()).take(rows).enumerate() {
                    let st = if s == app.lib.side && i == sd.cursor {
                        p.st(f::SEL_TEXT)
                    } else if marked(i) {
                        p.st(f::ACNT_TEXT)
                    } else {
                        t
                    };
                    p.put(x, top + 1 + r as u16, &format!("{} {}", rpad(&(i + 1).to_string(), 3), pad(&bank.name(b, app.lib.block, i), 34)), st);
                }
            }
            _ => {
                for (i, l) in ["NO BANK FILE CURRENTLY LOADED", "USE 'FILES' TO LOAD A BANK", "FROM DISK, OR 'Receive' TO", "LOAD A BANK FROM INSTRUMENT"].iter().enumerate() {
                    p.put(x + 3, top + 4 + i as u16, l, t);
                }
            }
        }
    }
    let b = p.st(f::BORDER);
    for y in top..bottom {
        p.put(40, y, "│", b);
    }
    if app.lib.options.is_some() {
        return draw_options(app, p);
    }
    p.menu("Audition Block-select Copy Delete Erase Name Receive Swap Transmit", "Xchange FILES OPTIONS VOICE-EDITOR");
    if let Some(r) = &app.lib.range {
        let what = match r.op {
            'S' => "SWAP",
            'C' => "COPY",
            _ => "ERASE",
        };
        let l1 = if r.end.is_none() {
            format!("{what}:  Move the cursor to the last program of the range, then press ◄─┘")
        } else {
            format!("{what}:  Move the cursor to the destination, then press ◄─┘")
        };
        p.menu_text(&l1, "ESC to leave.", t);
    }
    if let Some(r) = &app.lib.recv {
        let name = inst_name(app, line(app).inst);
        let l2 = if r.failed {
            "UPLOAD ERROR: Check instrument mode and channel.  Press F1 for instructions.".to_string()
        } else if r.up.received() == 0 && !r.asks {
            // Instruments that can't be asked (definition files): the user starts it.
            let what = if r.up.block.protocol == Protocol::Cc { "Move the instrument's controls" } else { "Start the SysEx dump on the instrument" };
            format!("{what}.  ◄─┘ ends, ESC cancels.")
        } else {
            format!("Received: {}", r.up.received())
        };
        p.menu_text(&format!("PLEASE WAIT :- Uploading data from {name}"), &l2, t);
    }
}

/// LIB OPTIONS window (x 4..75, rows 5..15 in 4.11).
fn draw_options(app: &App, p: &mut Painter) {
    let o = &app.lib.opts;
    p.window(4, 5, 72, 11, "LIB OPTIONS");
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let onoff = |b: bool| if b { "ON" } else { "OFF" };
    let left: [(&str, u16, String); 4] = [
        ("TRIGGER note", 32, onoff(o.trigger).into()),
        ("Trigger note PITCH", 32, format!("{:>3}", o.pitch)),
        ("Trigger note DURATION", 30, format!("{:>4} ms", o.duration)),
        ("Trigger note VELOCITY", 32, format!("{:>3}", o.velocity)),
    ];
    let right: [(&str, u16, String); 4] = [
        ("Program CHANGES", 65, onoff(o.changes).into()),
        ("Automatic AUDITION", 65, onoff(o.audition).into()),
        ("INPUT Port for Upload", 65, format!("{:>3}", o.input_port)),
        ("RECEIVE Buffer Size", 65, " 6K".into()),
    ];
    for i in 0..4 {
        let y = 7 + 2 * i as u16;
        p.put(6, y, left[i].0, lab);
        p.put(left[i].1, y, &left[i].2, t);
        p.put(42, y, right[i].0, lab);
        p.put(right[i].1, y, &right[i].2, t);
    }
    p.menu("Audition Changes Duration Input-port Pitch Receive-buffer Trigger-note", "Velocity");
}

fn need_bank(app: &mut App) -> bool {
    if app.lib.sides[app.lib.side].bank.is_none() {
        app.msg("This function cannot be used until a bank is loaded");
        return false;
    }
    true
}

pub fn arranger_key(app: &mut App, k: KeyEvent) {
    if app.lib.recv.is_some() {
        // Enter ends a receive (keeps what came in), Esc aborts it.
        match k.code {
            KeyCode::Esc => app.lib.recv = None,
            KeyCode::Enter => finish_receive(app),
            _ => {}
        }
        return;
    }
    if app.lib.options.is_some() {
        return options_key(app, k);
    }
    if app.lib.range.is_some() {
        return range_key(app, k);
    }
    let rows = 17usize;
    let s = app.lib.side;
    let n = app.lib.sides[s].bank.as_ref().and_then(|b| b.blocks.get(app.lib.block)).map(|v| v.len()).unwrap_or(0);
    match k.code {
        KeyCode::Esc => return app.pop_screen(),
        KeyCode::Left | KeyCode::Right => app.lib.side ^= 1,
        KeyCode::Up => app.lib.sides[s].cursor = app.lib.sides[s].cursor.saturating_sub(1),
        KeyCode::Down => app.lib.sides[s].cursor = (app.lib.sides[s].cursor + 1).min(n.saturating_sub(1)),
        KeyCode::PageUp => app.lib.sides[s].cursor = app.lib.sides[s].cursor.saturating_sub(rows),
        KeyCode::PageDown => app.lib.sides[s].cursor = (app.lib.sides[s].cursor + rows).min(n.saturating_sub(1)),
        KeyCode::Char(' ') => trigger_note(app),
        // GENERIC: number keys send the MIDI Data Analyzer's strings (a dump request).
        KeyCode::Char(c) if c.is_ascii_digit() && kind(app) == Kind::Generic => {
            let i = (c as usize - '0' as usize + 9) % 10;
            if let Some(b) = crate::analyzer::parse_string(app.cfg.analyzer_strings.get(i).map(|s| s.as_str()).unwrap_or("")) {
                if !b.is_empty() {
                    let port = line(app).port;
                    app.engine.send(Cmd::SendSeq(port, vec![(b, 0)]));
                }
            }
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'R' => start_receive(app),
            'T' => {
                if need_bank(app) {
                    transmit(app);
                }
            }
            'A' => {
                if need_bank(app) {
                    audition(app);
                }
            }
            'B' => {
                if need_bank(app) {
                    let nb = arr_inst(app).map(|(_, d)| d.blocks.len()).unwrap_or(1);
                    app.lib.block = (app.lib.block + 1) % nb.max(1);
                    for sd in app.lib.sides.iter_mut() {
                        sd.cursor = 0;
                        sd.top = 0;
                    }
                }
            }
            'N' => {
                // A NAMES ONLY bank starts empty and is filled in by naming.
                if kind(app) == Kind::NamesOnly && app.lib.sides[s].bank.is_none() {
                    if let Some((i, d)) = arr_inst(app).map(|(i, d)| (i, d.clone())) {
                        app.lib.sides[s].bank = Some(Bank::new(i, &d));
                    }
                }
                if need_bank(app) {
                    ask_name(app);
                }
            }
            'D' => {
                if need_bank(app) {
                    app.confirm("Do you wish to delete this bank?", move |a| a.lib.sides[s].bank = None);
                }
            }
            'C' | 'S' | 'E' => {
                if need_bank(app) {
                    let start = app.lib.sides[s].cursor;
                    app.lib.range = Some(RangeOp { op: c.to_ascii_uppercase(), side: s, start, end: None });
                }
            }
            'X' => {
                if need_bank(app) {
                    app.msg("This function cannot be used with this Instrument");
                }
            }
            'F' => open_files(app),
            'O' => app.lib.options = Some(()),
            'V' => app.msg("This function cannot be used with this Instrument"),
            _ => {}
        },
        _ => {}
    }
    let sd = &mut app.lib.sides[s];
    sd.top = sd.top.min(sd.cursor).max(sd.cursor.saturating_sub(rows - 1));
}

/// Programs shown marked by a Swap / Copy / Erase in progress.
fn range_marks(app: &App, side: usize, i: usize) -> bool {
    let Some(r) = app.lib.range else { return false };
    let cur = app.lib.sides[app.lib.side].cursor;
    let (a, b) = match r.end {
        None => (r.start.min(cur), r.start.max(cur)),
        Some(e) => (r.start.min(e), r.start.max(e)),
    };
    if side == r.side && (a..=b).contains(&i) {
        return true;
    }
    // The destination range follows the cursor.
    r.end.is_some() && side == app.lib.side && (cur..=cur + (b - a)).contains(&i)
}

fn range_key(app: &mut App, k: KeyEvent) {
    let Some(mut r) = app.lib.range else { return };
    let s = app.lib.side;
    let blk = app.lib.block;
    let len = |a: &App, side: usize| a.lib.sides[side].bank.as_ref().and_then(|b| b.blocks.get(blk)).map(|v| v.len()).unwrap_or(0);
    match k.code {
        KeyCode::Esc => {
            app.lib.range = None;
            return;
        }
        KeyCode::Up => app.lib.sides[s].cursor = app.lib.sides[s].cursor.saturating_sub(1),
        KeyCode::Down => {
            let n = len(app, s);
            app.lib.sides[s].cursor = (app.lib.sides[s].cursor + 1).min(n.saturating_sub(1));
        }
        // The destination may be in the other bank.
        KeyCode::Left | KeyCode::Right if r.end.is_some() => {
            app.lib.side ^= 1;
            let o = app.lib.side;
            if app.lib.sides[o].bank.is_none() {
                // Copy / Swap into an empty side starts a new bank for the instrument.
                if let Some((i, d)) = arr_inst(app).map(|(i, d)| (i, d.clone())) {
                    let mut b = Bank::new(i, &d);
                    b.blocks = d.blocks.iter().map(|b| vec![empty_program(b); b.programs]).collect();
                    b.modified = true;
                    app.lib.sides[o].bank = Some(b);
                }
            }
        }
        KeyCode::Enter if r.end.is_none() => {
            let cur = app.lib.sides[s].cursor;
            if r.op == 'E' {
                let (a, b) = (r.start.min(cur), r.start.max(cur));
                let def = block_def(app);
                if let (Some(def), Some(bank)) = (def, app.lib.sides[s].bank.as_mut()) {
                    for p in bank.blocks[blk][a..=b].iter_mut() {
                        *p = empty_program(&def);
                    }
                    for nm in bank.names.iter_mut().skip(a).take(b - a + 1) {
                        nm.clear();
                    }
                    bank.modified = true;
                }
                app.lib.range = None;
                return;
            }
            r.end = Some(cur);
            let (a, _) = (r.start.min(cur), r.start.max(cur));
            app.lib.sides[s].cursor = a;
        }
        KeyCode::Enter => {
            let end = r.end.unwrap();
            let (a, b) = (r.start.min(end), r.start.max(end));
            let (ds, d0) = (app.lib.side, app.lib.sides[app.lib.side].cursor);
            let n = (b - a + 1).min(len(app, ds).saturating_sub(d0));
            let names = |a: &App, side: usize, from: usize| a.lib.sides[side].bank.as_ref().map(|bk| (from..from + n).map(|i| bk.names.get(i).cloned().unwrap_or_default()).collect::<Vec<_>>()).unwrap_or_default();
            let (src_n, dst_n) = (names(app, r.side, a), names(app, ds, d0));
            let src: Vec<Vec<u8>> = app.lib.sides[r.side].bank.as_ref().map(|bk| bk.blocks[blk][a..a + n].to_vec()).unwrap_or_default();
            let dst: Vec<Vec<u8>> = app.lib.sides[ds].bank.as_ref().map(|bk| bk.blocks[blk][d0..d0 + n].to_vec()).unwrap_or_default();
            if let Some(bk) = app.lib.sides[ds].bank.as_mut() {
                bk.blocks[blk][d0..d0 + n].clone_from_slice(&src);
                for (k, nm) in src_n.iter().enumerate() {
                    if let Some(x) = bk.names.get_mut(d0 + k) {
                        *x = nm.clone();
                    }
                }
                bk.modified = true;
            }
            if r.op == 'S' {
                if let Some(bk) = app.lib.sides[r.side].bank.as_mut() {
                    for (k, nm) in dst_n.iter().enumerate() {
                        let i = a + k;
                        if !(r.side == ds && (d0..d0 + n).contains(&i)) {
                            if let Some(x) = bk.names.get_mut(i) {
                                *x = nm.clone();
                            }
                        }
                    }
                }
            }
            if r.op == 'S' {
                if let Some(bk) = app.lib.sides[r.side].bank.as_mut() {
                    // Overlapping swaps within one bank: the destination wins where they meet.
                    for (k, p) in dst.into_iter().enumerate() {
                        let i = a + k;
                        if !(r.side == ds && (d0..d0 + n).contains(&i)) {
                            bk.blocks[blk][i] = p;
                        }
                    }
                    bk.modified = true;
                }
            }
            app.lib.range = None;
            return;
        }
        _ => {}
    }
    app.lib.range = Some(r);
    let sd = &mut app.lib.sides[app.lib.side];
    sd.top = sd.top.min(sd.cursor).max(sd.cursor.saturating_sub(16));
}

/// An empty program slot: zero data with a blank name.
fn empty_program(b: &BlockDef) -> Vec<u8> {
    let mut v = vec![0; b.program_len()];
    b.set_program_name(&mut v, "");
    v
}

fn options_key(app: &mut App, k: KeyEvent) {
    let o = &mut app.lib.opts;
    match k.code {
        KeyCode::Esc => app.lib.options = None,
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'T' => o.trigger = !o.trigger,
            'C' => o.changes = !o.changes,
            'A' => o.audition = !o.audition,
            'P' => {
                let cur = o.pitch as i64;
                app.ask_number("Enter trigger note pitch (0 to 127):", "", cur, 0, 127, |a, v| a.lib.opts.pitch = v as u8);
            }
            'D' => {
                let cur = o.duration as i64;
                app.ask_number("Enter trigger note duration (10 to 5000):", "", cur, 10, 5000, |a, v| a.lib.opts.duration = v as u16);
            }
            'V' => {
                let cur = o.velocity as i64;
                app.ask_number("Enter trigger note velocity (1 to 127):", "", cur, 1, 127, |a, v| a.lib.opts.velocity = v as u8);
            }
            'I' => {
                let cur = o.input_port as i64;
                app.ask_number("Enter input port for upload (1 to 16):", "", cur, 1, 16, |a, v| a.lib.opts.input_port = v as u8);
            }
            _ => {}
        },
        _ => {}
    }
}

fn trigger_note(app: &mut App) {
    let l = line(app);
    let o = &app.lib.opts;
    app.engine.send(Cmd::PlayNote { port: l.port, ch: l.channel, pitch: o.pitch, vel: o.velocity, ms: o.duration as u32 });
}

fn kind(app: &App) -> Kind {
    arr_inst(app).map(|(_, d)| d.kind()).unwrap_or(Kind::Normal)
}

fn start_receive(app: &mut App) {
    if matches!(kind(app), Kind::NamesOnly | Kind::Pause) {
        return app.msg("This function cannot be used with this Instrument");
    }
    let Some(b) = block_def(app) else { return };
    let l = line(app);
    let mut queue: std::collections::VecDeque<Vec<u8>> = b.requests(l.channel).into_iter().map(|(m, _)| m).collect();
    let first = queue.pop_front();
    let mut up = Upload::new(&b, l.channel);
    // Front-panel dumps and snapshots go in from the highlighted program on.
    if app.lib.sides[app.lib.side].bank.as_ref().is_some_and(|bk| bk.inst == arr_inst(app).map(|(i, _)| i).unwrap_or(usize::MAX)) {
        up.start_at(app.lib.sides[app.lib.side].cursor);
    }
    app.lib.recv = Some(Receiving { side: app.lib.side, block: app.lib.block, up, last: Instant::now(), failed: false, asks: first.is_some() || !matches!(b.protocol, Protocol::Capture | Protocol::Cc), queue, port: l.port, sent: Instant::now() });
    if let Some(m) = first {
        app.engine.send(Cmd::SendNow(l.port, m));
    }
}

/// Incoming SysEx while receiving.
pub fn input(app: &mut App, bytes: &[u8]) {
    let Some(r) = app.lib.recv.as_mut() else { return };
    if bytes.first() != Some(&0xF0) && r.up.block.protocol != Protocol::Cc {
        return;
    }
    if r.up.feed(bytes) {
        r.last = Instant::now();
        r.failed = false;
        if r.up.done() {
            return finish_receive(app);
        }
        // A captured program can be several messages: the next request waits for a
        // pause (tick).
        if r.up.block.protocol == Protocol::Capture {
            return;
        }
        if let Some(m) = r.queue.pop_front() {
            r.sent = Instant::now();
            let port = r.port;
            app.engine.send(Cmd::SendNow(port, m));
        }
    }
}

/// Called regularly: an upload that stops is an error after a few seconds.
pub fn tick(app: &mut App) {
    if let Some(r) = app.lib.recv.as_mut() {
        let capture = r.up.block.protocol == Protocol::Capture;
        // Captured programs: the next request when the reply has gone quiet.
        let replied = r.last > r.sent && r.last.elapsed() > Duration::from_millis(250);
        let wait = Duration::from_millis(if capture { 2000 } else { 600 });
        // No reply to a per-program request: go on with the next one.
        if !r.queue.is_empty() && ((capture && replied) || r.sent.elapsed() > wait) {
            let m = r.queue.pop_front().unwrap();
            r.sent = Instant::now();
            r.last = Instant::now();
            let port = r.port;
            app.engine.send(Cmd::SendNow(port, m));
            return;
        }
        if r.last.elapsed() > Duration::from_secs(4) {
            if r.up.received() > 0 {
                finish_receive(app);
            } else if r.asks {
                r.failed = true;
            }
            // Without requests the dump is started on the instrument: wait for it.
        }
    }
}

fn finish_receive(app: &mut App) {
    let Some(r) = app.lib.recv.take() else { return };
    if r.up.received() == 0 {
        return;
    }
    let Some((i, d)) = arr_inst(app).map(|(i, d)| (i, d.clone())) else { return };
    let side = &mut app.lib.sides[r.side];
    let mut bank = side.bank.take().filter(|b| b.inst == i).unwrap_or_else(|| Bank::new(i, &d));
    if matches!(r.up.block.protocol, Protocol::Capture | Protocol::Cc) {
        // Only the programs that came in replace the bank's.
        for (k, p) in r.up.slots().iter().enumerate() {
            if let (Some(p), Some(slot)) = (p, bank.blocks[r.block].get_mut(k)) {
                *slot = p.clone();
            }
        }
    } else {
        bank.blocks[r.block] = r.up.programs();
    }
    bank.in_inst = true;
    bank.modified = true;
    side.bank = Some(bank);
    side.cursor = 0;
    side.top = 0;
}

fn transmit(app: &mut App) {
    if matches!(kind(app), Kind::NamesOnly | Kind::Pause) {
        return app.msg("This function cannot be used with this Instrument");
    }
    let Some(b) = block_def(app) else { return };
    let l = line(app);
    let sd = &app.lib.sides[app.lib.side];
    let Some(bank) = sd.bank.as_ref() else { return };
    let progs = bank.blocks.get(app.lib.block).cloned().unwrap_or_default();
    // A snapshot instrument holds one sound: the highlighted program.
    let msgs = if b.protocol == Protocol::Cc { progs.get(sd.cursor).map(|p| b.cc_messages(l.channel, p)).unwrap_or_default() } else { b.transmit(l.channel, &progs) };
    app.engine.send(Cmd::SendSeq(l.port, msgs));
    if let Some(bank) = app.lib.sides[app.lib.side].bank.as_mut() {
        bank.in_inst = true;
    }
    let name = inst_name(app, l.inst);
    app.msg(format!("PLEASE WAIT :- Downloading data to {name}"));
}

fn audition(app: &mut App) {
    let Some(b) = block_def(app) else { return };
    let l = line(app);
    let sd = &app.lib.sides[app.lib.side];
    let Some(p) = sd.bank.as_ref().and_then(|bk| bk.blocks.get(app.lib.block)?.get(sd.cursor).cloned()) else { return };
    match b.audition(l.channel, &p) {
        Some(m) => {
            app.engine.send(Cmd::SendSeq(l.port, m));
        }
        None => app.msg("This function cannot be used with this Instrument"),
    }
}

fn ask_name(app: &mut App) {
    let Some(b) = block_def(app) else { return };
    let s = app.lib.side;
    let blk = app.lib.block;
    let cur = app.lib.sides[s].cursor;
    let Some(old) = app.lib.sides[s].bank.as_ref().map(|bk| bk.name(&b, blk, cur)) else { return };
    // Names kept beside the data take up to 32 characters (manual p.190).
    let len = if b.external_names() { 32 } else { b.name_len };
    app.ask_text(format!("Enter new name for program {} :", cur + 1), &old, len, move |a, name| {
        if let Some(bank) = a.lib.sides[s].bank.as_mut() {
            if b.external_names() {
                if let Some(x) = bank.names.get_mut(cur) {
                    *x = name;
                }
            } else if let Some(p) = bank.blocks.get_mut(blk).and_then(|v| v.get_mut(cur)) {
                b.set_program_name(p, &name);
            }
            bank.modified = true;
        }
        // Continue with the next program (cursor down), as in the original.
        let n = a.lib.sides[s].bank.as_ref().map(|bk| bk.names.len().max(bk.blocks.get(blk).map(|v| v.len()).unwrap_or(0))).unwrap_or(0);
        a.lib.sides[s].cursor = (cur + 1).min(n.saturating_sub(1));
    });
}

// ---------------------------------------------------------------- bank files

fn open_files(app: &mut App) {
    let Some((_, d)) = arr_inst(app) else { return };
    let ext = d.ext.trim_start_matches('.').to_string();
    crate::files::open_for(app, crate::files::FileMode::Bank, Some(ext));
}

/// The bank on the active side as SysEx (all blocks, channel 1).
#[derive(serde::Serialize, serde::Deserialize)]
struct NamedBank {
    names: Vec<String>,
    /// SysEx per program (hex), empty for NAMES ONLY.
    programs: Vec<String>,
    /// The other data blocks' programs (hex), for instruments with several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    more: Vec<Vec<String>>,
}

pub fn bank_bytes(app: &App) -> Option<Vec<u8>> {
    let (_, d) = arr_inst(app)?;
    let bank = app.lib.sides[app.lib.side].bank.as_ref()?;
    // GENERIC / NAMES ONLY, captured dumps, snapshots: programs by slot, names beside
    // the data, so a small JSON file.
    if d.blocks.first().is_some_and(|b| b.json_bank()) {
        let hex = |v: &Vec<Vec<u8>>| v.iter().map(|p| p.iter().map(|b| format!("{b:02x}")).collect::<String>()).collect::<Vec<_>>();
        let nb = NamedBank { names: bank.names.clone(), programs: hex(&bank.blocks[0]), more: bank.blocks[1..].iter().map(hex).collect() };
        return serde_json::to_vec_pretty(&nb).ok();
    }
    let mut out = vec![];
    for (b, progs) in d.blocks.iter().zip(&bank.blocks) {
        for (m, _) in b.transmit(1, progs) {
            out.extend(m);
        }
    }
    Some(out)
}

pub fn saved(app: &mut App, name: &str) {
    if let Some(b) = app.lib.sides[app.lib.side].bank.as_mut() {
        b.file = Some(name.to_uppercase());
        b.modified = false;
    }
}

/// Load a bank file into the active side.
/// A bank file's contents for an instrument: SysEx, or JSON for GENERIC / NAMES ONLY.
fn parse_bank(inst_i: usize, d: &InstDef, data: &[u8], name: &str) -> Option<Bank> {
    let mut bank = Bank::new(inst_i, d);
    bank.file = Some(name.to_uppercase());
    if d.blocks.first().is_some_and(|b| b.json_bank()) {
        let nb = serde_json::from_slice::<NamedBank>(data).ok()?;
        let unhex = |s: &String| (0..s.len() / 2).filter_map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).ok()).collect::<Vec<u8>>();
        for (k, nm) in nb.names.into_iter().enumerate().take(bank.names.len()) {
            bank.names[k] = nm;
        }
        for (b, progs) in std::iter::once(&nb.programs).chain(&nb.more).enumerate().take(bank.blocks.len()) {
            for (k, p) in progs.iter().enumerate().take(bank.blocks[b].len()) {
                bank.blocks[b][k] = unhex(p);
            }
        }
        return Some(bank);
    }
    let mut msgs = vec![];
    let mut sx = None;
    spg_midi::split_messages(&mut sx, data, |m| msgs.push(m));
    let mut ups: Vec<Upload> = d.blocks.iter().map(|b| Upload::new(b, 1)).collect();
    for m in &msgs {
        for u in ups.iter_mut() {
            if u.feed(m) {
                break;
            }
        }
    }
    if ups.iter().all(|u| u.received() == 0) {
        return None;
    }
    bank.blocks = ups.iter().map(|u| u.programs()).collect();
    Some(bank)
}

/// Load a bank file into the active side.
pub fn load_bank(app: &mut App, data: &[u8], name: &str) {
    let Some((i, d)) = arr_inst(app).map(|(i, d)| (i, d.clone())) else { return };
    match parse_bank(i, &d, data, name) {
        Some(bank) => {
            let side = app.lib.side;
            app.lib.sides[side] = Side { bank: Some(bank), cursor: 0, top: 0 };
        }
        None => app.msg("This bank file is not for this instrument"),
    }
}

// ---------------------------------------------------------------- Program Name window

/// Shift-F5: the program names of the bank on the setup line that plays the current
/// track's port and channel (manual p.198).
pub fn open_prog_window(app: &mut App) {
    instruments(app);
    let Some(tr) = app.song.tracks.get(app.cur_track) else { return };
    let (port, ch, prog) = (tr.port, tr.channel, tr.program.unwrap_or(0) as usize);
    let found = app.lib.lines.iter().find(|l| l.inst.is_some() && l.bank.is_some() && l.port == port && l.channel == ch).cloned();
    let Some(l) = found else {
        return app.msg("An Instrument and Bank file must be selected before choosing a Program Name");
    };
    let i = l.inst.unwrap();
    let Some(bk) = read_bank(app, i, l.bank.as_deref().unwrap()) else { return app.msg("Can't read the bank file") };
    let Some(def) = inst(app, Some(i)).and_then(|d| d.blocks.first()).cloned() else { return };
    let n = bk.blocks[0].len().max(bk.names.len());
    let items: Vec<String> = (0..n).map(|k| format!("{:>3} {}", k + 1, bk.name(&def, 0, k))).collect();
    let sel = prog.min(n.saturating_sub(1));
    app.lib.prog_win = Some(ListWin { programs: true, items, sel, first: sel.saturating_sub(13) });
    app.window = Some(crate::app::WindowId::ProgName);
}

pub fn draw_prog_window(app: &App, p: &mut Painter) {
    if let Some(w) = &app.lib.prog_win {
        draw_list_window(p, w);
        let t = p.st(f::TEXT);
        p.menu_text("Program Name", "Select the program for the current track with ◄─┘.   ESC to leave.", t);
    }
}

pub fn prog_window_key(app: &mut App, k: KeyEvent) {
    let Some(mut w) = app.lib.prog_win.take() else {
        app.window = None;
        return;
    };
    let n = w.items.len();
    match k.code {
        KeyCode::Esc => {
            app.window = None;
            return;
        }
        KeyCode::Enter => {
            let t = app.cur_track;
            app.checkpoint();
            app.song.tracks[t].program = Some(w.sel as u8);
            app.sync();
            app.window = None;
            return;
        }
        KeyCode::Up => w.sel = w.sel.saturating_sub(1),
        KeyCode::Down => w.sel = (w.sel + 1).min(n.saturating_sub(1)),
        KeyCode::PageUp => w.sel = w.sel.saturating_sub(14),
        KeyCode::PageDown => w.sel = (w.sel + 14).min(n.saturating_sub(1)),
        KeyCode::Home => w.sel = 0,
        KeyCode::End => w.sel = n.saturating_sub(1),
        _ => {}
    }
    if w.sel < w.first {
        w.first = w.sel;
    }
    while w.sel >= w.first + 14 {
        w.first += 1;
    }
    app.lib.prog_win = Some(w);
}

// ---------------------------------------------------------------- setup files

#[derive(serde::Serialize, serde::Deserialize)]
struct SetupFile {
    link: bool,
    lines: Vec<SetupFileLine>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SetupFileLine {
    /// Instrument by name (the library's order may differ between versions).
    instrument: Option<String>,
    port: u8,
    channel: u8,
    poly: bool,
    bank: Option<String>,
    prog: u8,
    prog_name: Option<String>,
}

/// The setup as a .STP file (JSON; the original's format is not known).
pub fn setup_bytes(app: &App) -> Vec<u8> {
    let lines = app
        .lib
        .lines
        .iter()
        .map(|l| SetupFileLine {
            instrument: inst(app, l.inst).map(|d| d.name.clone()),
            port: l.port,
            channel: l.channel,
            poly: l.poly,
            bank: l.bank.clone(),
            prog: l.prog,
            prog_name: l.prog_name.clone(),
        })
        .collect();
    serde_json::to_vec_pretty(&SetupFile { link: app.lib.link, lines }).unwrap_or_default()
}

pub fn load_setup(app: &mut App, data: &[u8], name: &str) {
    instruments(app);
    let Ok(f) = serde_json::from_slice::<SetupFile>(data) else { return app.msg("This is not a setup file") };
    let lib = app.lib.lib.clone().unwrap_or_default();
    let mut lines = vec![SetupLine::default(); LINES];
    for (i, l) in f.lines.into_iter().enumerate().take(LINES) {
        lines[i] = SetupLine {
            inst: l.instrument.and_then(|n| lib.iter().position(|d| d.name == n)),
            port: l.port,
            channel: l.channel,
            poly: l.poly,
            bank: l.bank,
            prog: l.prog,
            prog_name: l.prog_name,
        };
    }
    app.lib.lines = lines;
    app.lib.link = f.link;
    app.lib.setup_name = name.to_uppercase();
}

/// Before a song is saved: keep the setup in it (SpG saved the setup with the song).
pub fn store_in_song(app: &mut App) {
    let used = app.lib.lines.iter().any(|l| l.inst.is_some());
    app.song.librarian_setup = used.then(|| String::from_utf8_lossy(&setup_bytes(app)).into_owned());
}

/// After a song is loaded: its setup, if it has one.
pub fn restore_from_song(app: &mut App) {
    if let Some(t) = app.song.librarian_setup.clone() {
        let name = app.lib.setup_name.clone();
        load_setup(app, t.as_bytes(), &name);
    }
}

// ---------------------------------------------------------------- Report / All-print

/// Today as "13-Dec-2026".
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    const MON: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d:02}-{}-{y}", MON[(m - 1) as usize])
}

/// The program list of one bank: per block, numbered names in two columns.
fn bank_report(d: &InstDef, bank: &str, bk: &Bank) -> Vec<String> {
    let mut v = vec![format!("Instrument : {}", d.name.trim()), format!("Bank       : {bank}"), String::new()];
    for (b, def) in d.blocks.iter().enumerate() {
        let n = bk.blocks.get(b).map(|p| p.len()).unwrap_or(0).max(if b == 0 { bk.names.len() } else { 0 });
        if n == 0 {
            continue;
        }
        v.push(format!("{}  ({n} program{})", def.name.trim(), if n == 1 { "" } else { "s" }));
        let rows = if n > 16 { n.div_ceil(2) } else { n };
        for r in 0..rows {
            let mut line = String::new();
            for i in [r, r + rows] {
                if i < n && (i == r || n > 16) {
                    line.push_str(&format!("  {:>3} {:<32}", i + 1, bk.name(def, b, i).trim_end()));
                }
            }
            v.push(line.trim_end().to_string());
        }
        v.push(String::new());
    }
    v
}

/// "Print" lines: a PDF in Documents/SPG Remake/Reports, opened in Preview (PRINTER =
/// PDF) or sent to the Mac's default printer (PRINTER = PRINTER).
fn print_lines(app: &mut App, title: &str, file: &str, body: Vec<String>) {
    let mut lines = vec![format!("SPG Remake  {title:<46}{:>12}", today()), String::new()];
    lines.extend(body);
    let dir = crate::config::documents_base().join("Reports");
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = file.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let path = dir.join(format!("{safe}.pdf"));
    if std::fs::write(&path, spg_io::pdf::text_pdf(title, &lines)).is_err() {
        return app.msg("Operation Failed: DOS Error writing file.");
    }
    let to_printer = app.cfg.printer == 1;
    let r = std::process::Command::new(if to_printer { "lpr" } else { "open" }).arg(&path).status();
    match r {
        Ok(s) if s.success() => app.msg(if to_printer { format!("Printing {safe}") } else { format!("Report saved: Reports/{safe}.pdf") }),
        _ => app.msg(format!("Report saved as Reports/{safe}.pdf; it could not be {}", if to_printer { "printed" } else { "opened" })),
    }
}

/// The Report text for the highlighted setup line: (file name, lines), or the message.
pub fn report_lines(app: &App) -> Result<(String, Vec<String>), String> {
    let l = line(app);
    let (Some(i), Some(bank)) = (l.inst, l.bank.clone()) else {
        return Err("An Instrument and Bank file must be selected first".into());
    };
    let bk = read_bank(app, i, &bank).ok_or_else(|| format!("Can't read bank {bank}"))?;
    let d = inst(app, Some(i)).ok_or("No instrument")?;
    Ok((format!("{} {bank}", d.name.trim()), bank_report(d, &bank, &bk)))
}

/// Setup Report (R): the programs in the highlighted line's bank.
fn report(app: &mut App) {
    match report_lines(app) {
        Ok((file, body)) => print_lines(app, "Librarian Report", &file, body),
        Err(m) => app.msg(m),
    }
}

/// Files All-print (from the Bank Arranger): every bank file of the instrument.
pub fn all_print(app: &mut App) {
    let Some((i, d)) = arr_inst(app).map(|(i, d)| (i, d.clone())) else { return };
    let banks = bank_files(app, i);
    if banks.is_empty() {
        return app.msg("No BANK FILES exist for this instrument");
    }
    let mut body = vec![];
    for (n, b) in banks.iter().enumerate() {
        if let Some(bk) = read_bank(app, i, b) {
            if n > 0 {
                body.push("\x0c".to_string());
            }
            body.extend(bank_report(&d, b, &bk));
        }
    }
    print_lines(app, "Librarian All-print", &format!("{} all banks", d.name.trim()), body);
}
