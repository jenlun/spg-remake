//! Global pop-up windows: Configuration [F4], Display Setup [Shift-F6], DDL Calculator
//! [Shift-F10], Metronome [Shift-F2], MIDI Thru [Shift-F9], Sync [F6], QWERTY Synth
//! [Shift-F1] (manual pp. 147–193).

use crate::app::{App, WindowId};
use crate::config::{ClockSource, FileDisplay, SortCriteria};
use crate::theme::{f, Pc, Theme, FIELD_NAMES};
use crate::ui::{rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent};
use spg_engine::{ClockIn, Cmd, MetroOutput, RealTimeOut, ThruMode};

#[derive(Default)]
pub struct GlobalsState {
    pub ds_row: usize,
    pub ds_col: usize,
    pub ddl_tempo: Option<u16>,
    /// Metronome: selected row (0 accented, 1 unaccented).
    pub metro_row: usize,
    /// Thru matrix cursor: row 0/1 = inputs, 2 = channel row; col = output.
    pub thru_row: usize,
    pub thru_col: usize,
    pub sync_sel: usize,
    pub qw_octave: u8,
    pub qw_dur: u32,
    pub qw_vel: u8,
    pub qw_sel: usize,
    pub frame_rate: usize,
    pub bits_100: bool,
    pub smpte_count: usize,
}

impl GlobalsState {
    pub fn new() -> Self {
        GlobalsState { qw_octave: 5, qw_dur: 300, qw_vel: 64, bits_100: true, ..Default::default() }
    }
}



/// Set the clock source (Options C, Alt keys, Sync window).
pub fn set_clock(app: &mut App, c: ClockSource) {
    let ci = match c {
        ClockSource::Internal => Some(ClockIn::Internal),
        ClockSource::NoSpp => Some(ClockIn::NoSpp),
        ClockSource::SongPtr => Some(ClockIn::SongPtr),
        ClockSource::Smpte | ClockSource::Mtc => None,
    };
    match ci {
        Some(ci) => {
            app.cfg.clock = c;
            app.cfg.engine.clock_in = ci;
            app.push_cfg();
        }
        None => app.msg(format!("{} sync is not supported — use MIDI clock (NO SPP / SONG PTR)", c.label())),
    }
}

// ---------------------------------------------------------------- Configuration [F4]

/// The original's LPT1..COM2; here a report is a PDF, opened in Preview or sent to the
/// Mac's default printer.
const PRINTERS: [&str; 2] = ["PDF", "PRINTER"];

pub fn draw_config(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 4..61, y = 4..19.
    let (x0, y0, w, h) = (4u16, 5u16, 58u16, 15u16);
    p.window(x0, y0, w, h, "CONFIGURATION");
    let c = &app.cfg;
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let b = p.st(f::BORDER);
    let fit = |v: &str, n: usize| -> String {
        if v.chars().count() <= n {
            v.to_string()
        } else {
            format!("…{}", v.chars().rev().take(n - 1).collect::<Vec<_>>().into_iter().rev().collect::<String>())
        }
    };
    p.put(6, 7, "EDIT Size", lab);
    p.put(21, 7, if c.edit_expanded { "EXPANDED" } else { "NORMAL" }, t);
    p.put(34, 7, "XPOSE Display", lab);
    p.put(49, 7, if c.xpose_chromatic { "CHROMATIC" } else { "NUMERIC" }, t);
    p.put(34, 8, "PRINTER", lab);
    p.put(49, 8, PRINTERS[app.cfg_printer() % 2], t);
    let path_or_dashes = |v: &str| if v.is_empty() { "-----".to_string() } else { fit(v, 35) };
    let paths = [
        ('┌', "FILES", fit(&c.files_path, 35)),
        ('├', "HELP", if app.help_texts.is_some() { fit(&c.help_path, 35) } else { "-----".into() }),
        ('┼', "LIBRARIAN", path_or_dashes(&c.lib_path)),
        ('├', "NOTE Page", if c.notes_path.is_empty() { fit(&c.files_path, 35) } else { fit(&c.notes_path, 35) }),
        ('├', "Midi ANALYZER", path_or_dashes(&c.analyzer_path)),
        ('└', "MIDI Files", fit(&c.midi_path, 35)),
    ];
    for (i, (tick, l, v)) in paths.iter().enumerate() {
        let y = 10 + i as u16;
        p.put(10, y, &tick.to_string(), b);
        p.put(11, y, l, lab);
        p.put(25, y, v, t);
    }
    p.put(6, 12, "Path", lab);
    let disp = match c.file_display {
        FileDisplay::All => "NAME, SIZE, DATE & TIME",
        FileDisplay::NameDate => "NAME, DATE & TIME",
        FileDisplay::NameSize => "NAME & SIZE",
        FileDisplay::Name => "NAME",
    };
    p.put(6, 17, "File DISPLAY", lab);
    p.put(21, 17, disp, t);
    let crit = match c.sort {
        SortCriteria::Name => "NAME",
        SortCriteria::Ext => "EXT",
        SortCriteria::Size => "SIZE",
        SortCriteria::Date => "DATE",
        SortCriteria::None => "NONE",
    };
    p.put(6, 18, "Sort CRITERIA", lab);
    p.put(21, 18, crit, t);
    p.put(34, 18, "Sort ORDER", lab);
    p.put(49, 18, if c.sort_descending { "DESCENDING" } else { "ASCENDING" }, t);
    p.screen_menu("Config Menu", "Analyzer Criteria Display Edit Files Help Librarian MIDI Note Order", "Printer Reset-Interface Save Tune Upload Xpose-mode");
}

pub fn config_key(app: &mut App, k: KeyEvent) {
    let KeyCode::Char(ch) = k.code else {
        if matches!(k.code, KeyCode::Esc | KeyCode::Enter) {
            app.window = None;
        }
        return;
    };
    // "Path:" with "PATH is: …" below (original 4.11); a bad path is asked again.
    fn path_prompt(app: &mut App, _label: &str, cur: String, f: fn(&mut App, String)) {
        ask_cfg_path(app, cur, false, f);
    }
    match ch.to_ascii_uppercase() {
        'A' => {
            let cur = app.cfg.analyzer_path.clone();
            path_prompt(app, "MIDI Analyzer", cur, |a, p| a.cfg.analyzer_path = p)
        }
        'L' => {
            let cur = app.cfg.lib_path.clone();
            path_prompt(app, "Librarian", cur, |a, p| a.cfg.lib_path = p)
        }
        'N' => {
            let cur = if app.cfg.notes_path.is_empty() { app.cfg.files_path.clone() } else { app.cfg.notes_path.clone() };
            path_prompt(app, "Note Page", cur, |a, p| a.cfg.notes_path = p)
        }
        'H' => {
            let cur = app.cfg.help_path.clone();
            path_prompt(app, "Help file (BASHELP.SEQ)", cur, |a, p| {
                a.help_texts = crate::help::load(&p);
                a.cfg.help_path = p;
                if a.help_texts.is_none() {
                    a.msg("BASHELP.SEQ not found in that folder");
                }
            })
        }
        'C' => {
            let all = [SortCriteria::None, SortCriteria::Name, SortCriteria::Date, SortCriteria::Size, SortCriteria::Ext];
            let i = all.iter().position(|x| *x == app.cfg.sort).unwrap_or(0);
            app.cfg.sort = all[(i + 1) % all.len()];
        }
        'D' => {
            let all = [FileDisplay::All, FileDisplay::NameDate, FileDisplay::NameSize, FileDisplay::Name];
            let i = all.iter().position(|x| *x == app.cfg.file_display).unwrap_or(0);
            app.cfg.file_display = all[(i + 1) % all.len()];
        }
        'E' => app.cfg.edit_expanded = !app.cfg.edit_expanded,
        'F' => {
            let cur = app.cfg.files_path.clone();
            path_prompt(app, "Song", cur, |a, p| {
                a.cfg.files_path = p.clone();
                a.files.dir = p.into();
            })
        }
        'M' => {
            let cur = app.cfg.midi_path.clone();
            path_prompt(app, "MIDI files", cur, |a, p| a.cfg.midi_path = p)
        }
        'O' => app.cfg.sort_descending = !app.cfg.sort_descending,
        'P' => app.cfg_printer_next(),
        'R' => {
            app.engine.send(Cmd::RefreshPorts);
            let ports = app.engine.status().num_ports.max(1);
            for port in 1..=ports as u8 {
                for ch in 0..16u8 {
                    app.engine.send(Cmd::SendNow(port, vec![0xB0 | ch, 123, 0]));
                }
            }
            app.msg("MIDI interface reset");
        }
        // The original saves CONFIG.SEQ at once.
        'S' => app.save_cfg(),
        'T' => app.msg("Tune: undocumented in the manual — no function"),
        'U' => {
            let c: crate::config::Config = spg_io::config::load(crate::config::FILE);
            if spg_io::config::exists(crate::config::FILE) {
                app.cfg = c;
                app.push_cfg();
                app.msg("Configuration loaded");
            } else {
                app.msg("No saved configuration");
            }
        }
        'X' => app.cfg.xpose_chromatic = !app.cfg.xpose_chromatic,
        _ => {}
    }
}

// ---------------------------------------------------------------- Display Setup [Shift-F6]

pub fn draw_display(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 12..65, y = 4..19.
    let (x0, y0, w, h) = (12u16, 4u16, 54u16, 16u16);
    p.window(x0, y0, w, h, "DISPLAY SETUP");
    let lab = p.st(f::LABELS);
    p.put(15, 5, "Field", lab);
    p.put(25, 5, "Foreground", lab);
    p.put(37, 5, "Background", lab);
    p.put(49, 5, "Bright", lab);
    p.put(57, 5, "Blink", lab);
    let g = &app.globals;
    // Colour names are centred on a 4-letter name ("Magenta" one column left).
    let centre = |s: &str, x: u16, _w: usize| (x as i32 + 3 - (s.len() as i32 - 4) / 2) as u16;
    for (i, name) in FIELD_NAMES.iter().enumerate() {
        let a = app.cfg.theme.fields[i];
        let y = 6 + i as u16;
        p.put(14, y, name, a.style());
        let cells = [
            (centre(a.fg.name(), 25, 10), a.fg.name().to_string()),
            (centre(a.bg.name(), 37, 10), a.bg.name().to_string()),
            (50, if a.bright { "ON".into() } else { "OFF".into() }),
            (58, if a.blink { "ON".into() } else { "OFF".into() }),
        ];
        for (c, (x, v)) in cells.iter().enumerate() {
            let st = if g.ds_row == i && g.ds_col == c { p.st(f::SEL_TEXT) } else { p.st(f::TEXT) };
            p.put(*x, y, v, st);
        }
    }
    p.screen_menu("Display Setup Menu", "Blue-color Color Draw-screen Hybrid LCD-C1 Monochrome Reverse-color", "Window-size");
}

pub fn display_key(app: &mut App, k: KeyEvent) {
    let g = &mut app.globals;
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Up => g.ds_row = (g.ds_row + 12) % 13,
        KeyCode::Down => g.ds_row = (g.ds_row + 1) % 13,
        KeyCode::Left => g.ds_col = (g.ds_col + 3) % 4,
        KeyCode::Right => g.ds_col = (g.ds_col + 1) % 4,
        KeyCode::Char(c) if "+=-_ ".contains(c) => {
            let d: i32 = if c == '-' || c == '_' { -1 } else { 1 };
            let a = &mut app.cfg.theme.fields[g.ds_row];
            let step = |pc: Pc| Pc::ALL[((Pc::ALL.iter().position(|x| *x == pc).unwrap() as i32 + d).rem_euclid(8)) as usize];
            match g.ds_col {
                0 => a.fg = step(a.fg),
                1 => a.bg = step(a.bg),
                2 => a.bright = !a.bright,
                _ => a.blink = !a.blink,
            }
            app.cfg.theme_preset = "Custom".into();
        }
        KeyCode::Char(c) => {
            let preset = match c.to_ascii_uppercase() {
                'B' => Some("Blue-color"),
                'C' => Some("Color"),
                'H' => Some("Hybrid"),
                'L' => Some("LCD-C1"),
                'M' => Some("Monochrome"),
                'R' => Some("Reverse-color"),
                'D' => {
                    app.msg("Display attributes applied (Config F4 → Save keeps them)");
                    None
                }
                'W' => {
                    app.cfg.edit_expanded = !app.cfg.edit_expanded;
                    None
                }
                _ => None,
            };
            if let Some(n) = preset {
                app.cfg.theme = Theme::preset(n);
                app.cfg.theme_preset = n.into();
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- DDL Calculator [Shift-F10]

/// (label, fraction of a quarter note)
const DDL: [(&str, f64); 10] =
    [("4th", 1.0), ("4T", 2.0 / 3.0), ("8th", 0.5), ("8T", 1.0 / 3.0), ("16th", 0.25), ("16T", 1.0 / 6.0), ("32nd", 0.125), ("32T", 1.0 / 12.0), ("64th", 0.0625), ("64T", 1.0 / 24.0)];

/// Delay in ms, truncated to 0.1 ms like the original (93.75 shows 93.7).
pub fn ddl_ms(bpm: f64, frac: f64) -> f64 {
    ((60000.0 / bpm * frac) * 10.0).floor() / 10.0
}

pub fn draw_ddl(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 25..50, y = 4..18.
    let (x0, y0, w, h) = (25u16, 4u16, 26u16, 15u16);
    p.window(x0, y0, w, h, "DDL CALCULATOR");
    let bpm = app.globals.ddl_tempo.unwrap_or_else(|| {
        let st = app.engine.status();
        if st.transport != spg_engine::Transport::Stopped {
            st.bpm.round() as u16
        } else {
            app.song.tempo
        }
    });
    let lab = p.st(f::LABELS);
    let t = p.st(f::TEXT);
    p.put(29, 5, "Unit", lab);
    p.put(42, 5, "Msec", lab);
    for (i, (l, fr)) in DDL.iter().enumerate() {
        let y = 6 + i as u16;
        p.put(29, y, &rpad(l, 4), lab);
        p.put(40, y, &rpad(&format!("{:.1}", ddl_ms(bpm as f64, *fr)), 6), t);
    }
    p.put(30, 17, &format!("Tempo = {bpm} bpm"), t);
    p.screen_menu("DDL Menu", "Tempo", "");
}

pub fn ddl_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => {
            app.window = None;
            app.globals.ddl_tempo = None;
        }
        KeyCode::Char('t') | KeyCode::Char('T') => {
            let cur = app.globals.ddl_tempo.unwrap_or(app.song.tempo) as i64;
            app.ask_number("Enter new TEMPO value :", "", cur, 16, 255, |a, n| {
                if a.is_running() {
                    a.globals.ddl_tempo = Some(n as u16);
                } else {
                    // Used while stopped it works like the Main screen Tempo command.
                    a.song.tempo = n as u16;
                    a.globals.ddl_tempo = None;
                    a.sync();
                }
            });
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- Metronome [Shift-F2]

pub fn draw_metronome(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 1..78, y = 4..13.
    let (x0, y0, w, h) = (1u16, 4u16, 78u16, 10u16);
    p.window(x0, y0, w, h, "Metronome");
    let m = &app.cfg.engine.metronome;
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    p.put(3, 6, "Metronome", lab);
    p.put(14, 6, if m.on { "ON" } else { "OFF" }, t);
    p.put(42, 6, "Channel", lab);
    p.put(53, 6, &m.channel.to_string(), t);
    let out = match m.output {
        MetroOutput::Speaker => "Speaker",
        MetroOutput::Midi => "MIDI",
        MetroOutput::Both => "Both",
    };
    p.put(3, 7, "Output", lab);
    p.put(14, 7, out, t);
    p.put(42, 7, "Port", lab);
    p.put(53, 7, &m.port.to_string(), t);
    p.put(20, 9, "Frequency (speaker)   Note (MIDI)   Velocity   Duration", lab);
    let rows = [("Accented click", m.freq.0, m.note.0, m.vel.0, m.dur_ms.0), ("Unaccntd click", m.freq.1, m.note.1, m.vel.1, m.dur_ms.1)];
    for (r, (name, fr, nt, vel, dur)) in rows.iter().enumerate() {
        let y = 10 + r as u16;
        let st = if app.globals.metro_row == r { p.st(f::SEL_TEXT) } else { lab };
        p.put(3, y, name, st);
        p.put(25, y, &rpad(&fr.to_string(), 4), t);
        p.put(30, y, "Hz", t);
        let nn = format!("{:<2} {}", spg_core::time::SHARP_NAMES[*nt as usize % 12], spg_core::time::note_octave(*nt));
        p.put(46, y, &nn, t);
        p.put(58, y, &rpad(&vel.to_string(), 3), t);
        p.put(68, y, &rpad(&dur.to_string(), 3), t);
        p.put(72, y, "ms", t);
    }
    p.screen_menu("MIDI Metronome Menu", "Accented Channel Duration Frequency Metronome Note Output Port", "Unaccented Velocity");
}

pub fn metronome_key(app: &mut App, k: KeyEvent) {
    let KeyCode::Char(ch) = k.code else {
        match k.code {
            KeyCode::Esc | KeyCode::Enter => app.window = None,
            KeyCode::Up | KeyCode::Down => app.globals.metro_row ^= 1,
            _ => {}
        }
        return;
    };
    let r = app.globals.metro_row;
    let m = app.cfg.engine.metronome.clone();
    let pick = |t: (u16, u16)| if r == 0 { t.0 } else { t.1 } as i64;
    let pick8 = |t: (u8, u8)| if r == 0 { t.0 } else { t.1 } as i64;
    match ch.to_ascii_uppercase() {
        'A' => app.globals.metro_row = 0,
        'U' => app.globals.metro_row = 1,
        'M' => app.cfg.engine.metronome.on = !m.on,
        'O' => {
            app.cfg.engine.metronome.output = match m.output {
                MetroOutput::Speaker => MetroOutput::Midi,
                MetroOutput::Midi => MetroOutput::Both,
                MetroOutput::Both => MetroOutput::Speaker,
            }
        }
        'C' => app.ask_number("Enter the MIDI channel (1 to 16):", "", m.channel as i64, 1, 16, |a, v| {
            a.cfg.engine.metronome.channel = v as u8;
            a.push_cfg()
        }),
        'P' => app.ask_number("Enter the port number (1 to 16):", "", m.port as i64, 1, 16, |a, v| {
            a.cfg.engine.metronome.port = v as u8;
            a.push_cfg()
        }),
        'F' => app.ask_number("Enter the frequency (100 to 5000):", "", pick(m.freq), 100, 5000, move |a, v| {
            let f = &mut a.cfg.engine.metronome.freq;
            if r == 0 { f.0 = v as u16 } else { f.1 = v as u16 }
            a.push_cfg()
        }),
        'D' => app.ask_number("Enter the duration (5 to 999):", "", pick(m.dur_ms), 5, 999, move |a, v| {
            let f = &mut a.cfg.engine.metronome.dur_ms;
            if r == 0 { f.0 = v as u16 } else { f.1 = v as u16 }
            a.push_cfg()
        }),
        'N' => {
            // "Enter the note (1 to 127):  G  5" (pitch, octave; original 4.11).
            let n = pick8(m.note) as u8;
            let cur = format!("{:<2}{:>2}", spg_core::time::SHARP_NAMES[n as usize % 12], spg_core::time::note_octave(n));
            app.ask_text("Enter the note (1 to 127):", &cur, 6, move |a, s| match spg_core::time::parse_note(&s).filter(|&v| v >= 1) {
                Some(v) => {
                    let f = &mut a.cfg.engine.metronome.note;
                    if r == 0 { f.0 = v } else { f.1 = v }
                    a.push_cfg()
                }
                None => a.msg(" Format is pitch, octave"),
            });
            app.hint(" Format is pitch, octave");
        }
        'V' => app.ask_number("Enter the velocity (1 to 127):", "", pick8(m.vel), 1, 127, move |a, v| {
            let f = &mut a.cfg.engine.metronome.vel;
            if r == 0 { f.0 = v as u8 } else { f.1 = v as u8 }
            a.push_cfg()
        }),
        _ => {}
    }
    if let Some(p) = app.prompt.as_mut() {
        if p.hint.is_empty() {
            p.hint = "Press ESC to avoid making a change".into();
        }
    }
    app.push_cfg();
}

// ---------------------------------------------------------------- MIDI Thru [Shift-F9]

const NOUT: usize = 16;

pub fn draw_thru(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 18..67, y = 4..17.
    let (x0, y0, w, h) = (18u16, 4u16, 50u16, 14u16);
    p.window(x0, y0, w, h, "MIDI THRU STATUS");
    let th = &app.cfg.engine.thru;
    let g = &app.globals;
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let mode = match th.mode {
        ThruMode::Off => "OFF",
        ThruMode::Current => "CURRENT",
        ThruMode::Map => "MAP",
    };
    p.put(29, 6, "Mode:", lab);
    p.put(35, 6, mode, t);
    p.put(44, 6, "Rechannelize:", lab);
    p.put(59, 6, if th.rechannel { "ON" } else { "OFF" }, t);
    match th.mode {
        ThruMode::Off => p.put(35, 12, "MIDI THRU IS OFF", t),
        ThruMode::Current => {
            p.put(25, 11, "MIDI IN is echoed to the port of the", t);
            p.put(25, 12, "current track", t);
            if th.rechannel {
                p.put(39, 12, "on its channel", t);
            }
        }
        ThruMode::Map => {
            // Matrix: outputs 1-8 and 9-16, inputs 1-2, rechannel row.
            let used: Vec<u8> = app.song.tracks.iter().filter(|t| t.is_recorded()).map(|t| t.port).collect();
            for half in 0..2usize {
                let yb = 8 + half as u16 * 4;
                p.put(21, yb, "Out", lab);
                p.put(21, yb + 1, "Chan", lab);
                p.put(21, yb + 2, "In 1", lab);
                p.put(21, yb + 3, "In 2", lab);
                for k in 0..8usize {
                    let o = half * 8 + k;
                    let cx = 31 + k as u16 * 4;
                    let mark = if used.contains(&(o as u8 + 1)) { "◆" } else { " " };
                    p.put(cx - 1, yb, mark, t);
                    p.put(cx, yb, &rpad(&(o + 1).to_string(), 2), t);
                    let chs = th.out_channel.get(o).copied().flatten().map(|c| c.to_string()).unwrap_or_else(|| "--".into());
                    let st = if g.thru_row == 2 && g.thru_col == o { p.st(f::SEL_TEXT) } else { t };
                    p.put(cx, yb + 1, &rpad(&chs, 2), st);
                    for inp in 0..2 {
                        let on = th.matrix.get(inp).and_then(|r| r.get(o)).copied().unwrap_or(false);
                        let st = if g.thru_row == inp && g.thru_col == o { p.st(f::SEL_TEXT) } else { t };
                        p.put(cx + 1, yb + 2 + inp as u16, if on { "■" } else { "·" }, st);
                    }
                }
            }
        }
    }
    p.screen_menu("Midi Thru Menu", "Clear Mode Rechannel", "");
}

pub fn thru_key(app: &mut App, k: KeyEvent) {
    let g = &mut app.globals;
    let th = &mut app.cfg.engine.thru;
    th.matrix.resize(2, vec![false; NOUT]);
    for r in th.matrix.iter_mut() {
        r.resize(NOUT, false);
    }
    th.out_channel.resize(NOUT, None);
    match k.code {
        KeyCode::Esc | KeyCode::Enter => {
            app.window = None;
            return;
        }
        KeyCode::Up => g.thru_row = (g.thru_row + 2) % 3,
        KeyCode::Down => g.thru_row = (g.thru_row + 1) % 3,
        KeyCode::Left => g.thru_col = (g.thru_col + NOUT - 1) % NOUT,
        KeyCode::Right => g.thru_col = (g.thru_col + 1) % NOUT,
        KeyCode::Char(c) if "+=-_[]".contains(c) => {
            if g.thru_row < 2 {
                let v = &mut th.matrix[g.thru_row][g.thru_col];
                *v = !*v;
            } else {
                let d = match c {
                    '+' | '=' => 1,
                    '-' | '_' => -1,
                    ']' => 10,
                    _ => -10,
                };
                let cur = th.out_channel[g.thru_col].unwrap_or(0) as i32;
                let n = (cur + d).clamp(0, 16);
                th.out_channel[g.thru_col] = if n == 0 { None } else { Some(n as u8) };
            }
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'C' => {
                th.matrix = vec![vec![false; NOUT]; 2];
                th.out_channel = vec![None; NOUT];
            }
            'M' => {
                th.mode = match th.mode {
                    ThruMode::Off => ThruMode::Map,
                    ThruMode::Current => ThruMode::Off,
                    ThruMode::Map => ThruMode::Current,
                }
            }
            'R' => th.rechannel = !th.rechannel,
            _ => {}
        },
        _ => {}
    }
    app.push_cfg();
}

// ---------------------------------------------------------------- Sync [F6]

const FRAME_RATES: [&str; 5] = ["24 FRAMES", "25 FRAMES", "30 DROP", "30 NON-DROP", "29.97"];
const SMPTE_COUNT: [&str; 3] = ["OFF", "ABSOLUTE", "RELATIVE"];

/// (label, x, y, value x, help) in the SpG 4.11 layout; values come from sync_value().
const SYNC_FIELDS: [(&str, u16, u16, u16, &str); 17] = [
    ("Clock Source", 17, 6, 32, "Determines clock source for synchronization"),
    ("PPQ Rate", 17, 7, 32, "Clock resolution: 96 or 192 pulses per quarter note"),
    ("Real Time out", 17, 8, 32, "Send MIDI clock, start/stop and song position"),
    ("Sync Out port", 17, 9, 32, "Port that sends MIDI clock"),
    ("Sync In port", 17, 10, 32, "Input port that receives MIDI clock"),
    ("Tape Offset", 43, 6, 56, "SMPTE time of the first bar (needs SMPTE hardware)"),
    ("Disp Offset", 43, 7, 56, "Offset added to the SMPTE display"),
    ("Frame rate", 43, 8, 56, "SMPTE frame rate"),
    ("Bits", 43, 9, 56, "Sub-frame display resolution"),
    ("SMPTE count", 43, 10, 56, "SMPTE counter: OFF, ABSOLUTE or RELATIVE"),
    ("MTC output", 43, 11, 56, "Send MIDI Time Code (needs SMPTE hardware)"),
    ("Vari-Trak", 17, 14, 37, "Follow tape speed changes"),
    ("Max dropout", 17, 15, 37, "Frames of dropout tolerated"),
    ("Stall detection", 17, 16, 37, "Detect a stopped tape"),
    ("Auto rate detect", 17, 17, 37, "Detect the SMPTE frame rate"),
    ("Click lockout time", 17, 18, 37, "Milliseconds between detected clicks (Beat-learn)"),
    ("MASTER Pre-Roll", 17, 19, 37, "Pre-roll in MASTER sync mode"),
];

fn sync_value(app: &App, i: usize) -> String {
    let e = &app.cfg.engine;
    let g = &app.globals;
    match i {
        0 => app.cfg.clock.label().to_string(),
        1 => app.song.ppq.to_string(),
        2 => match e.real_time_out {
            RealTimeOut::On => "ON",
            RealTimeOut::Off => "OFF",
            RealTimeOut::NoSpp => "NO SPP",
        }
        .into(),
        3 => e.sync_out_port.to_string(),
        4 => if e.sync_in_port == 0 { "ALL".into() } else { e.sync_in_port.to_string() },
        5 | 6 => "00:00:00:00:00".into(),
        7 => FRAME_RATES[g.frame_rate % 5].into(),
        8 => if g.bits_100 { "100th".into() } else { "80th".into() },
        9 => SMPTE_COUNT[g.smpte_count % 3].into(),
        10 | 11 | 13 => "OFF".into(),
        12 => "6".into(),
        14 => "ON".into(),
        15 => "10".into(),
        _ => "0".into(),
    }
}

pub fn draw_sync(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 14..71, y = 4..20.
    let (x0, y0, w, h) = (15u16, 4u16, 58u16, 17u16);
    p.window(x0, y0, w, h, "SYNC");
    let lab = p.st(f::LABELS);
    let t = p.st(f::TEXT);
    p.put(19, 12, "SMPTE Reader Settings", lab);
    for (i, (l, x, y, vx, _)) in SYNC_FIELDS.iter().enumerate() {
        p.put(*x, *y, l, lab);
        let st = if app.globals.sync_sel == i { p.st(f::SEL_TEXT) } else { t };
        p.put(*vx, *y, &sync_value(app, i), st);
    }
    let help = SYNC_FIELDS[app.globals.sync_sel % SYNC_FIELDS.len()].4;
    p.screen_menu("Sync Menu", "Generate", help);
}

pub fn sync_key(app: &mut App, k: KeyEvent) {
    let n = SYNC_FIELDS.len();
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Up => app.globals.sync_sel = (app.globals.sync_sel + n - 1) % n,
        KeyCode::Down => app.globals.sync_sel = (app.globals.sync_sel + 1) % n,
        KeyCode::Char('g') | KeyCode::Char('G') => app.msg("Your MIDI interface doesn't have a SMPTE generator."),
        KeyCode::Char(c) if "+=-_ ".contains(c) => {
            let d: i32 = if c == '-' || c == '_' { -1 } else { 1 };
            match app.globals.sync_sel {
                0 => {
                    let all = [ClockSource::Internal, ClockSource::NoSpp, ClockSource::SongPtr];
                    let i = all.iter().position(|x| *x == app.cfg.clock).unwrap_or(0) as i32;
                    set_clock(app, all[((i + d).rem_euclid(3)) as usize]);
                }
                1 => {
                    let new = if app.song.ppq == 192 { 96 } else { 192 };
                    app.ask_choice("Do you really want to change timebase?   ", &["Yes", "No"], move |a, i| {
                        if i != 0 {
                            return;
                        }
                        if a.is_running() {
                            return a.msg("Stop playback first");
                        }
                        a.checkpoint();
                        a.song.convert_ppq(new);
                        a.sync();
                    });
                    app.hint("You will change the song in memory if you do");
                    app.on_bad("Please enter 'Y' or 'N'");
                }
                2 => {
                    let all = [RealTimeOut::On, RealTimeOut::Off, RealTimeOut::NoSpp];
                    let i = all.iter().position(|x| *x == app.cfg.engine.real_time_out).unwrap_or(0) as i32;
                    app.cfg.engine.real_time_out = all[((i + d).rem_euclid(3)) as usize];
                }
                3 => app.cfg.engine.sync_out_port = (app.cfg.engine.sync_out_port as i32 + d).clamp(1, 16) as u8,
                4 => app.cfg.engine.sync_in_port = (app.cfg.engine.sync_in_port as i32 + d).clamp(0, 2) as u8,
                7 => app.globals.frame_rate = ((app.globals.frame_rate as i32 + d).rem_euclid(5)) as usize,
                8 => app.globals.bits_100 = !app.globals.bits_100,
                9 => app.globals.smpte_count = ((app.globals.smpte_count as i32 + d).rem_euclid(3)) as usize,
                _ => app.msg("This setting needs SMPTE / tape-sync hardware — not available"),
            }
            app.push_cfg();
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- QWERTY Synth [Shift-F1]

const LOWER: &str = "zsxdcvgbhnjm";
const UPPER: &str = "q2w3er5t6y7u";

/// Semitone offset (from the window's lower C) for a QWERTY key.
pub fn qwerty_offset(c: char) -> Option<u8> {
    let c = c.to_ascii_lowercase();
    LOWER.find(c).map(|i| i as u8).or_else(|| UPPER.find(c).map(|i| 12 + i as u8)).or((c == 'i').then_some(24))
}

/// The keyboard picture of the original QWERTY Synth window (rows 5..17, from x = 2).
const QW_PIC: [&str; 13] = [
    " C C#  D D#  E  F F#  G G#  A A#  B C C#  D D#  E  F F#  G G#  A A#  B  C",
    "│              │                   │              │                   │",
    "│              │                   │              │                   │",
    "│              │                   │              │                   │",
    "│              │                   │              │                   │",
    "│              │                   │              │                   │",
    "│    │    │    │    │    │    │    │    │    │    │    │    │    │    │",
    "│    │    │    │    │    │    │    │    │    │    │    │    │    │    │",
    "│    │    │    │    │    │    │    │    │    │    │    │    │    │    │",
    "│    │    │    │    │    │    │    │    │    │    │    │    │    │    │",
    "│    │    │    │    │    │    │    │    │    │    │    │    │    │    │",
    "   S     D        G     H      J      2     3        5     6      7",
    "  Z    X    C    V    B    N    M    Q    W    E    R    T    Y    U    I",
];

pub fn draw_qwerty(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 1..78, y = 4..20.
    let (x0, y0, w, h) = (1u16, 4u16, 78u16, 17u16);
    p.window(x0, y0, w, h, "QWERTY Synth");
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let b = p.st(f::BORDER);
    for (i, l) in QW_PIC.iter().enumerate() {
        let st = if i == 0 || i >= 11 { lab } else { b };
        p.put(2, 5 + i as u16, l, st);
    }
    // Black keys: dark cells between the white-key lines (rows 6-10), as SpG drew them.
    let black = ratatui::style::Style::default().bg(Pc::Black.rgb(false));
    for x in [5u16, 10, 20, 25, 30, 40, 45, 55, 60, 65] {
        for y in 6..11 {
            p.put(x, y, "   ", black);
        }
    }
    let g = &app.globals;
    let fields = [(3u16, "Octave:", 11u16, g.qw_octave.to_string()), (20, "Duration in milliseconds", 45, g.qw_dur.to_string()), (54, "Velocity:", 64, g.qw_vel.to_string())];
    for (i, (lx, l, vx, v)) in fields.iter().enumerate() {
        p.put(*lx, 19, l, lab);
        let st = if g.qw_sel == i { p.st(f::SEL_TEXT) } else { t };
        p.put(*vx, 19, v, st);
    }
    let hh = p.h();
    p.hrule(hh - 4, '╠', '═', '╣', Some("QWERTY Synth Menu"));
    p.menu_text("", "", t);
    p.put(27, hh - 3, "(no menu for this window)", t);
}

pub fn qwerty_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc => app.window = None,
        KeyCode::Left => app.globals.qw_sel = (app.globals.qw_sel + 2) % 3,
        KeyCode::Right => app.globals.qw_sel = (app.globals.qw_sel + 1) % 3,
        KeyCode::Char(' ') => {
            let b = crate::windows::current_bar(app);
            app.toggle_play(b, b == 0)
        }
        KeyCode::Char(c) if "+=-_[]{}".contains(c) => {
            let (d, big) = match c {
                '+' | '=' => (1, false),
                '-' | '_' => (-1, false),
                ']' | '}' => (1, true),
                _ => (-1, true),
            };
            let g = &mut app.globals;
            match g.qw_sel {
                0 => g.qw_octave = (g.qw_octave as i32 + d).clamp(1, 8) as u8,
                1 => g.qw_dur = (g.qw_dur as i32 + d * if big { 1000 } else { 100 }).clamp(100, 9900) as u32,
                _ => g.qw_vel = (g.qw_vel as i32 + d * if big { 10 } else { 1 }).clamp(1, 127) as u8,
            }
        }
        KeyCode::Char(c) => {
            if let Some(off) = qwerty_offset(c) {
                let g = &app.globals;
                let pitch = (g.qw_octave as u16 * 12 + off as u16).min(127) as u8;
                let tr = &app.song.tracks[app.cur_track];
                app.engine.send(Cmd::QwertyNote { port: tr.port, ch: tr.channel, pitch, vel: g.qw_vel, ms: g.qw_dur });
            }
        }
        _ => {}
    }
}

/// Open the window for a global Shift/F-key.
pub fn open(app: &mut App, w: WindowId) {
    app.window = if app.window == Some(w) { None } else { Some(w) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddl_table_from_manual() {
        // Manual p.159 at 160 BPM: 4th 375.0, 16th 93.7 (truncated), 32T 31.2.
        assert_eq!(ddl_ms(160.0, 1.0), 375.0);
        assert_eq!(ddl_ms(160.0, 0.25), 93.7);
        assert_eq!(ddl_ms(160.0, 1.0 / 12.0), 31.2);
        assert_eq!(ddl_ms(160.0, 2.0 / 3.0), 250.0);
    }

    #[test]
    fn qwerty_layout() {
        assert_eq!(qwerty_offset('z'), Some(0));
        assert_eq!(qwerty_offset('S'), Some(1));
        assert_eq!(qwerty_offset('m'), Some(11));
        assert_eq!(qwerty_offset('q'), Some(12));
        assert_eq!(qwerty_offset('7'), Some(22));
        assert_eq!(qwerty_offset('i'), Some(24));
        assert_eq!(qwerty_offset('a'), None);
    }
}

/// The Config window's path prompt (same as the Files screen's Path).
fn ask_cfg_path(app: &mut App, cur: String, retry: bool, f: fn(&mut App, String)) {
    let text = if retry { "Please re-enter PATH :" } else { "Path:" };
    let c2 = cur.clone();
    app.ask_text(text, "", 200, move |a, s| {
        let s = s.trim().to_string();
        if s.is_empty() {
            return;
        }
        let p = if let Some(r) = s.strip_prefix('~') { format!("{}{}", std::env::var("HOME").unwrap_or_default(), r) } else { s };
        if std::path::Path::new(&p).is_dir() {
            f(a, p)
        } else {
            ask_cfg_path(a, c2, true, f)
        }
    });
    let shown = if cur.is_empty() { "-----".to_string() } else { format!("{}/", cur.trim_end_matches('/')) };
    app.hint(format!("PATH is: {shown}"));
}
