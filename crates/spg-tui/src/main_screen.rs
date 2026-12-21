//! Main Screen + Group/Arrange menu (manual pp. 39–65).

use crate::app::{App, ScreenId, WindowId};
use crate::status;
use crate::theme::f;
use crate::ui::{pad, rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_core::ops;
use spg_core::time::{fmt_quarters_clicks, parse_quarters_clicks, Unit};
use spg_core::VolMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainMode {
    #[default]
    Main,
    Group,
    /// Group "Assign": typing a letter sets the group of the current track.
    Assign,
}

#[derive(Default)]
pub struct MainState {
    /// Field column (see FIELDS).
    pub col: usize,
    pub top: usize,
    /// Inline numeric entry buffer.
    pub edit: Option<String>,
    pub mode: MainMode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Pt,
    Ch,
    Gp,
    Prg,
    Trans,
    Quant,
    Loop,
    Mute,
    Offset,
    Vol,
    Pan,
}

/// (field, header, header x, value x, value width) — columns as in SpG 4.11.
pub const FIELDS: [(Field, &str, u16, u16, usize); 12] = [
    (Field::Name, "Name", 5, 5, 20),
    (Field::Pt, "Pt", 25, 25, 2),
    (Field::Ch, "Ch", 28, 28, 2),
    (Field::Gp, "Gp", 31, 31, 2),
    (Field::Prg, "Prg", 34, 34, 3),
    (Field::Trans, "Trans", 39, 39, 5),
    (Field::Quant, "Quant", 45, 46, 3),
    (Field::Loop, "Loop", 51, 51, 3),
    (Field::Mute, "Mute", 56, 56, 4),
    (Field::Offset, "Offset", 62, 62, 6),
    (Field::Vol, "Vol", 70, 69, 4),
    (Field::Pan, "Pan", 75, 73, 4),
];

const MENU1: &str = "Beat-learn Chase Delete Loop Mute Name Quit Record Solo Tempo EDIT";
const MENU2: &str = "FILES GROUP H_MULTI OPTIONS PUNCH-IN VIEW XSETUP";
const GROUP1: &str = "Assign Backup Close EndSolo Gsort Hide Jump Mute Open Rename Solo";
const GROUP2: &str = "Un-mute";

pub fn trans_label(semis: i16, chromatic: bool) -> String {
    if semis == 0 {
        return "-----".into();
    }
    let arrow = if semis > 0 { '↑' } else { '↓' };
    let a = semis.unsigned_abs();
    if chromatic {
        const IV: [&str; 12] = ["P8", "m2", "M2", "m3", "M3", "P4", "TT", "P5", "m6", "M6", "m7", "M7"];
        let oct = a / 12;
        let iv = if a % 12 == 0 { "P8" } else { IV[(a % 12) as usize] };
        let oct = if a % 12 == 0 { oct - 1 } else { oct };
        if oct > 0 {
            format!("{oct}+{iv}{arrow}")
        } else {
            format!("{iv}{arrow}")
        }
    } else {
        format!("{}:{}{}", a / 12, a % 12, arrow)
    }
}

pub fn offset_label(off: i64, ppq: u16) -> String {
    if off == 0 {
        return "------".into();
    }
    format!("{}{}", fmt_quarters_clicks(off, ppq), if off > 0 { '→' } else { '←' })
}

fn field_text(app: &App, i: usize, field: Field) -> String {
    let s = &app.song;
    let t = &s.tracks[i];
    match field {
        Field::Name => t.display_name(),
        Field::Pt => t.port.to_string(),
        Field::Ch => t.channel.to_string(),
        Field::Gp => t.group.map(|c| c.to_string()).unwrap_or_else(|| ".".into()),
        Field::Prg => t.program.map(|p| p.to_string()).unwrap_or_else(|| ".".into()),
        Field::Trans => trans_label(t.transpose, app.cfg.xpose_chromatic),
        Field::Quant => t.quant.map(|q| q.quant_label().to_string()).unwrap_or_else(|| "---".into()),
        Field::Loop => if t.looped { "ON".into() } else { "---".into() },
        Field::Mute => {
            if s.solo == Some(i) {
                "SOLO".into()
            } else if t.muted {
                "MUTE".into()
            } else {
                "----".into()
            }
        }
        Field::Offset => offset_label(t.offset, s.ppq),
        Field::Vol => match (t.vol, t.vol_mode) {
            (None, _) => ".".into(),
            (Some(v), VolMode::Volume) => v.to_string(),
            (Some(v), VolMode::Velocity) => {
                if v > 0 {
                    format!("+{v}")
                } else {
                    v.to_string()
                }
            }
        },
        Field::Pan => t.pan.map(|p| p.to_string()).unwrap_or_else(|| ".".into()),
    }
}

pub fn visible_rows(p_h: u16) -> usize {
    // work area minus header line
    (p_h.saturating_sub(8) as usize).saturating_sub(1).max(1)
}

pub fn draw(app: &App, p: &mut Painter) {
    let menu_title = match app.main.mode {
        _ if app.hmulti.is_some() => "Multi Channel Rec Menu",
        MainMode::Main => "Main Menu",
        _ => "Group / Arrange Menu",
    };
    let (top, bottom) = p.frame("Main", menu_title);
    status::draw(app, p);
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    p.put(1, top, "Trk", lab);
    for (_, name, x, _, _) in FIELDS {
        p.put(x, top, name, lab);
    }
    let rows = (bottom - top - 1) as usize;
    let st = &app.main;
    let n = app.song.tracks.len();
    for r in 0..rows {
        let i = st.top + r;
        if i >= n {
            break;
        }
        let y = top + 1 + r as u16;
        let t = &app.song.tracks[i];
        let num = if app.song.tempo_track == Some(i) { "  T".to_string() } else { rpad(&(i + 1).to_string(), 3) };
        let in_block = app.hmulti.as_ref().map(|h| h.block(app.cur_track).contains(&i)).unwrap_or(false);
        let num_style = if i == app.cur_track || in_block { p.st(f::SEL_TEXT) } else { text };
        p.put(1, y, &num, num_style);
        for (fi, (field, _, _, x, w)) in FIELDS.iter().enumerate() {
            let mut s = field_text(app, i, *field);
            let is_cursor = i == app.cur_track && fi == st.col;
            if is_cursor {
                if let Some(e) = &st.edit {
                    s = e.clone();
                }
            }
            let right = !matches!(field, Field::Name | Field::Mute | Field::Offset | Field::Trans);
            // "." (no setting) sits in the middle of the Prg column, numbers are right-aligned.
            let cell = if *field == Field::Prg && s == "." { " . ".to_string() } else if right { rpad(&s, *w) } else { pad(&s, *w) };
            let mut style = text;
            if matches!(field, Field::Mute) && app.song.solo == Some(i) {
                style = p.st(f::FLASH);
            }
            if !t.is_recorded() && t.name.is_empty() && matches!(field, Field::Name) {
                style = text;
            }
            if is_cursor && app.window.is_none() {
                style = p.st(f::SEL_TEXT);
            }
            p.put(*x, y, &cell, style);
        }
    }
    if app.hmulti.is_some() {
        return crate::windows::draw_hmulti_menu(app, p);
    }
    match app.main.mode {
        MainMode::Main => p.menu(MENU1, MENU2),
        MainMode::Group => p.menu(GROUP1, GROUP2),
        MainMode::Assign => {
            let text = p.st(f::TEXT);
            p.menu_text("GROUP ENTRY : Use ↑↓, press group letter or DOT.  Enter or ESC to exit", "", text)
        }
    }
}

fn ensure_visible(app: &mut App, rows: usize) {
    let c = app.cur_track;
    if c < app.main.top {
        app.main.top = c;
    } else if c >= app.main.top + rows {
        app.main.top = c + 1 - rows;
    }
}

fn move_track(app: &mut App, to: isize, rows: usize) {
    let n = app.song.tracks.len() as isize;
    let t = to.clamp(0, n - 1) as usize;
    app.main.edit = None;
    app.set_current_track(t);
    ensure_visible(app, rows);
}

pub fn toggle_solo(app: &mut App) {
    let c = app.cur_track;
    app.song.solo = if app.song.solo == Some(c) { None } else { Some(c) };
    app.dirty = true;
    app.sync();
}

fn rows_for(app: &App) -> usize {
    let h = crate::ui::screen_size().1.max(25);
    let _ = app;
    visible_rows(h)
}

pub fn key(app: &mut App, k: KeyEvent) {
    let rows = rows_for(app);
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);

    // Inline numeric entry.
    if let Some(buf) = app.main.edit.clone() {
        match k.code {
            KeyCode::Enter => {
                app.main.edit = None;
                commit_edit(app, &buf);
                return;
            }
            KeyCode::Esc => {
                app.main.edit = None;
                return;
            }
            KeyCode::Backspace => {
                let mut b = buf;
                b.pop();
                app.main.edit = if b.is_empty() { None } else { Some(b) };
                return;
            }
            KeyCode::Char(c) if c.is_ascii_digit() || c == ':' || c == '-' => {
                let mut b = buf;
                if b.len() < 7 {
                    b.push(c);
                }
                app.main.edit = Some(b);
                return;
            }
            _ => {
                app.main.edit = None;
            }
        }
    }

    if app.hmulti.is_some() && crate::windows::hmulti_key(app, k, 0) {
        return;
    }

    // Navigation (all modes).
    match k.code {
        KeyCode::Up => return move_track(app, app.cur_track as isize - 1, rows),
        KeyCode::Down => return move_track(app, app.cur_track as isize + 1, rows),
        KeyCode::PageUp if ctrl => return move_track(app, 0, rows),
        KeyCode::PageDown if ctrl => return move_track(app, app.song.tracks.len() as isize - 1, rows),
        KeyCode::PageUp => return move_track(app, app.cur_track as isize - rows as isize, rows),
        KeyCode::PageDown => return move_track(app, app.cur_track as isize + rows as isize, rows),
        KeyCode::Tab | KeyCode::BackTab => {
            let back = k.code == KeyCode::BackTab || shift;
            let n = app.song.tracks.len();
            let mut i = app.cur_track;
            for _ in 0..n {
                i = if back { (i + n - 1) % n } else { (i + 1) % n };
                if app.song.tracks[i].is_recorded() {
                    return move_track(app, i as isize, rows);
                }
            }
            return;
        }
        _ => {}
    }

    match app.main.mode {
        MainMode::Assign => {
            match k.code {
                KeyCode::Char(c) if c.is_ascii_alphabetic() => {
                    app.checkpoint();
                    app.song.tracks[app.cur_track].group = Some(c.to_ascii_uppercase());
                    app.sync();
                }
                KeyCode::Char('.') => {
                    app.checkpoint();
                    app.song.tracks[app.cur_track].group = None;
                }
                _ => app.main.mode = MainMode::Group,
            }
            return;
        }
        MainMode::Group => {
            group_key(app, k);
            return;
        }
        MainMode::Main => {}
    }

    match k.code {
        KeyCode::Left => {
            app.main.col = app.main.col.saturating_sub(1);
            return;
        }
        KeyCode::Right => {
            app.main.col = (app.main.col + 1).min(FIELDS.len() - 1);
            return;
        }
        KeyCode::Home => {
            app.main.col = 0;
            return;
        }
        KeyCode::End => {
            app.main.col = FIELDS.len() - 1;
            return;
        }
        KeyCode::Char(' ') => {
            app.toggle_play(0, true);
            return;
        }
        KeyCode::Esc => return,
        _ => {}
    }

    let field = FIELDS[app.main.col].0;
    if ctrl {
        if let KeyCode::Char(c) = k.code {
            ctrl_key(app, c);
        }
        return;
    }
    match k.code {
        KeyCode::Enter => match field {
            Field::Name => ask_name(app),
            Field::Vol => {
                app.checkpoint();
                let t = &mut app.song.tracks[app.cur_track];
                // Toggle mode, converting the value (manual p.48: Volume 100 ≈ +72).
                match t.vol_mode {
                    VolMode::Volume => {
                        t.vol_mode = VolMode::Velocity;
                        t.vol = t.vol.map(|v| (v as i32 - 28).clamp(-127, 127) as i16);
                    }
                    VolMode::Velocity => {
                        t.vol_mode = VolMode::Volume;
                        t.vol = t.vol.map(|v| (v as i32 + 28).clamp(0, 127) as i16);
                    }
                }
                app.sync();
            }
            _ => {}
        },
        // Quant: a digit opens the original's QUANTIZE prompt (16, 8t, 0 = off …).
        KeyCode::Char(c) if c.is_ascii_digit() && field == Field::Quant => ask_quant(app, c, false),
        KeyCode::Char(c) if c.is_ascii_digit() || (c == ':' && matches!(field, Field::Offset | Field::Trans)) => {
            if matches!(field, Field::Pt | Field::Ch | Field::Prg | Field::Vol | Field::Pan | Field::Offset | Field::Trans) {
                app.main.edit = Some(c.to_string());
            }
        }
        KeyCode::Char(c) if "+=-_[]{}<>,.".contains(c) => step_field(app, field, c),
        KeyCode::Char(c) => command(app, c.to_ascii_uppercase()),
        _ => {}
    }
}

pub fn ctrl_key(app: &mut App, c: char) {
    let t = app.cur_track;
    let ntr = app.song.tracks.len() as i64;
    match c.to_ascii_lowercase() {
        'b' | 'j' if !app.song.tracks[t].is_recorded() => app.msg("This function can not be performed on an empty track."),
        'b' => ask_dest(app, true, move |a, d| {
            a.checkpoint();
            match ops::backup_track(&mut a.song, t, d) {
                Ok(()) => a.sync(),
                Err(e) => a.msg(e),
            }
        }),
        'j' => ask_dest(app, true, move |a, d| {
            a.checkpoint();
            match ops::jump_track(&mut a.song, t, d) {
                Ok(()) => {
                    a.set_current_track(d);
                    a.sync()
                }
                Err(e) => a.msg(e),
            }
        }),
        'c' => {
            if app.is_running() {
                return app.msg("Can't change channel while playing");
            }
            let cur = app.song.tracks[t].channel as i64;
            app.ask_number("Enter CHANNEL number :", "", cur, 1, 16, move |a, n| {
                a.checkpoint();
                a.song.tracks[t].channel = n as u8;
                a.sync();
            });
            app.hint("Press ESC to avoid making a change");
        }
        'o' => {
            if app.is_running() {
                return app.msg("Can't change port while playing");
            }
            let cur = app.song.tracks[t].port as i64;
            app.ask_number("Enter PORT number :", "", cur, 1, spg_midi::MAX_PORTS as i64, move |a, n| {
                a.checkpoint();
                a.song.tracks[t].port = n as u8;
                a.sync();
            });
            app.hint("Press ESC to avoid making a change");
        }
        'p' => {
            let cur = app.song.tracks[t].program.unwrap_or(0) as i64;
            app.ask_number("Enter PROGRAM number :", "", cur, 0, 127, move |a, n| {
                a.checkpoint();
                a.song.tracks[t].program = Some(n as u8);
                a.sync();
                send_program(a, t);
            });
            app.hint("Press ESC to avoid making a change");
        }
        'g' => app.ask_number("Enter track number to go to:", "", (t + 1) as i64, 1, ntr, |a, n| {
            let rows = rows_for(a);
            move_track(a, n as isize - 1, rows)
        }),
        'r' => arm_record(app),
        _ => {}
    }
}

/// Backup / Jump destination: must be an empty track; the original asks again
/// ("Please re-enter destination track", "Track must be empty.").
fn ask_dest(app: &mut App, first: bool, f: impl FnOnce(&mut App, usize) + 'static) {
    let ntr = app.song.tracks.len() as i64;
    let cur = app.cur_track as i64 + 1;
    let text = if first { "Enter destination track" } else { "Please re-enter destination track :" };
    app.ask_number(text, "", cur, 1, ntr, move |a, n| {
        let d = (n - 1) as usize;
        if a.song.tracks[d].is_recorded() {
            ask_dest(a, false, f);
        } else {
            f(a, d)
        }
    });
    app.hint(if first { "Press ESC to avoid making a change" } else { "Track must be empty." });
}

fn arm_record(app: &mut App) {
    if app.is_running() {
        return;
    }
    app.rec_armed = !app.rec_armed;
    if app.rec_armed {
        app.msg(format!("Record armed on track {} — press [Spacebar] to start", app.cur_track + 1));
    }
}

fn ask_name(app: &mut App) {
    let t = app.cur_track;
    app.ask_text("Enter new track name up to 20 characters :", "", spg_core::NAME_LEN, move |a, s| {
        a.checkpoint();
        a.song.tracks[t].name = s;
        a.sync();
    });
}

pub fn command(app: &mut App, c: char) {
    let t = app.cur_track;
    match c {
        'B' => app.msg("Beat-learn needs a tape click input (V-24s) — not available"),
        'C' => app.chase(),
        'D' => {
            // As in the original: default No, and A deletes all tracks at once.
            app.ask_choice(format!("Do you wish to delete track {:>2} ? Enter Y or N.", t + 1), &["Yes", "No", "All"], move |a, i| match i {
                0 => {
                    a.checkpoint();
                    let keep = a.cfg.keep_on_delete;
                    ops::delete_track(&mut a.song, t, keep);
                    a.sync();
                }
                2 => {
                    a.checkpoint();
                    ops::delete_all(&mut a.song);
                    a.sync();
                }
                _ => {}
            });
            app.select(1);
            app.hint("Enter A to delete ALL tracks");
        }
        'L' => {
            app.checkpoint();
            app.song.tracks[t].looped = !app.song.tracks[t].looped;
            app.sync();
        }
        'M' => {
            app.song.tracks[t].muted = !app.song.tracks[t].muted;
            app.dirty = true;
            app.sync();
        }
        'N' => ask_name(app),
        'Q' => app.ask_quit(),
        'R' => arm_record(app),
        'S' => toggle_solo(app),
        'T' => {
            let cur = app.song.tempo as i64;
            app.ask_number("Enter new TEMPO value :", "", cur, 16, 255, |a, n| {
                a.song.tempo = n as u16;
                a.dirty = true;
                a.engine.send(spg_engine::Cmd::SetTempo(n as u16));
                a.sync();
            });
        }
        'F' => app.push_screen(ScreenId::Files),
        'G' => app.main.mode = MainMode::Group,
        'O' => app.window = Some(WindowId::Options),
        'V' => {
            app.view.bar = 0;
            app.push_screen(ScreenId::View)
        }
        'H' => crate::windows::enter_hmulti(app),
        'P' => {
            crate::windows::punch_defaults(app);
            app.window = Some(WindowId::PunchIn)
        }
        'E' => crate::edit::open(app, 0),
        'X' => crate::librarian::open_setup(app),
        _ => {}
    }
}

fn group_key(app: &mut App, k: KeyEvent) {
    let KeyCode::Char(c) = k.code else {
        if k.code == KeyCode::Esc {
            app.main.mode = MainMode::Main;
        }
        return;
    };
    let t = app.cur_track;
    let ntr = app.song.tracks.len() as i64;
    // The original's group-letter prompt: one key picks the group (default A).
    let ask_group = |app: &mut App, what: &str, f: fn(&mut App, char)| {
        let opts: Vec<String> = ('A'..='Z').map(String::from).chain(std::iter::once("*".to_string())).collect();
        let o: Vec<&str> = opts.iter().map(|s| s.as_str()).collect();
        app.ask_choice(format!("Press the GROUP letter to {what} (* for ALL Groups) : "), &o, move |a, i| f(a, if i == 26 { '*' } else { (b'A' + i as u8) as char }));
        app.hint("Press a letter A-Z or *.                   ESC to exit.");
    };
    match c.to_ascii_uppercase() {
        'A' => app.main.mode = MainMode::Assign,
        'B' => ctrl_key(app, 'b'),
        'J' => ctrl_key(app, 'j'),
        'C' if app.song.tracks[t].is_recorded() => app.msg("You must be on an empty track to close"),
        'O' | 'H' if !app.song.tracks[t].is_recorded() => app.msg("This function can not be performed on an empty track."),
        'C' => {
            app.checkpoint();
            match ops::close_track(&mut app.song, t) {
                Ok(()) => app.sync(),
                Err(e) => app.msg(e),
            }
        }
        'O' => {
            app.checkpoint();
            match ops::open_track(&mut app.song, t) {
                Ok(()) => app.sync(),
                Err(e) => app.msg(e),
            }
        }
        'H' => {
            app.checkpoint();
            match ops::hide_track(&mut app.song, t) {
                Ok(d) => {
                    app.msg(format!("Track hidden in track {}", d + 1));
                    app.sync()
                }
                Err(e) => app.msg(e),
            }
        }
        'G' => {
            app.ask_choice("Do you want to put spaces between groups?  ", &["Yes", "No"], |a, i| {
                a.checkpoint();
                ops::gsort(&mut a.song, i == 0);
                a.sync();
            });
            app.hint("Press 'Y', 'N', Esc or Enter");
        }
        'M' => ask_group(app, "MUTE", |a, g| {
            ops::group_mute(&mut a.song, g, true);
            a.sync();
        }),
        'U' => ask_group(app, "UN-MUTE", |a, g| {
            ops::group_mute(&mut a.song, g, false);
            a.sync();
        }),
        'S' => ask_group(app, "SOLO", |a, g| {
            ops::group_solo(&mut a.song, g);
            a.sync();
        }),
        'E' => {
            ops::group_end_solo(&mut app.song);
            app.sync();
        }
        'R' => ask_group(app, "RENAME", |a, from| {
            let letters: Vec<String> = ('A'..='Z').map(String::from).collect();
            let o: Vec<&str> = letters.iter().map(|s| s.as_str()).collect();
            a.ask_choice(format!("Rename Group {from} to Group : "), &o, move |a, i| {
                a.checkpoint();
                ops::group_rename(&mut a.song, from, (b'A' + i as u8) as char);
                a.sync();
            });
            a.hint("Press a letter A-Z.                        ESC to exit.");
        }),
        ' ' => app.toggle_play(0, true),
        _ => {}
    }
    let _ = ntr;
}

fn commit_edit(app: &mut App, buf: &str) {
    let t = app.cur_track;
    let field = FIELDS[app.main.col].0;
    let ppq = app.song.ppq;
    let n: Option<i64> = buf.parse().ok();
    let running = app.is_running();
    app.checkpoint();
    let tr = &mut app.song.tracks[t];
    match field {
        Field::Pt if !running => {
            if let Some(n) = n.filter(|n| (1..=spg_midi::MAX_PORTS as i64).contains(n)) {
                tr.port = n as u8
            }
        }
        Field::Ch if !running => {
            if let Some(n) = n.filter(|n| (1..=16).contains(n)) {
                tr.channel = n as u8
            }
        }
        Field::Pt | Field::Ch => {
            app.msg("Can't change while playing");
            return;
        }
        Field::Prg => {
            if let Some(n) = n.filter(|n| (0..=127).contains(n)) {
                tr.program = Some(n as u8)
            }
        }
        Field::Vol => {
            if let Some(n) = n {
                tr.vol = Some(match tr.vol_mode {
                    VolMode::Volume => n.clamp(0, 127),
                    VolMode::Velocity => n.clamp(-127, 127),
                } as i16)
            }
        }
        Field::Pan => {
            if let Some(n) = n {
                tr.pan = Some(n.clamp(-64, 63) as i8)
            }
        }
        Field::Offset => {
            if let Some(v) = parse_quarters_clicks(buf, ppq) {
                // Sign kept from the current direction (use - to go earlier).
                tr.offset = if tr.offset < 0 && v > 0 { -v } else { v };
            }
        }
        Field::Trans => {
            // "oct:semi" or plain semitones; keeps current direction.
            let v = match buf.split_once(':') {
                Some((o, s)) => o.parse::<i16>().unwrap_or(0) * 12 + s.parse::<i16>().unwrap_or(0),
                None => buf.parse::<i16>().unwrap_or(0),
            };
            tr.transpose = if tr.transpose < 0 { -v.abs() } else { v }.clamp(-127, 127);
        }
        _ => {}
    }
    app.sync();
    if field == Field::Prg {
        send_program(app, t);
    }
}

/// Modern addition (SpG sent Prg only at the start of playback): a changed Prg is sent at
/// once on the track's port and channel, so presets can be browsed with + -. Follows the
/// Options Programs setting: nothing is sent when it is Off or Dynamic.
pub fn send_program(app: &mut App, t: usize) {
    if app.cfg.engine.programs != spg_engine::Programs::On {
        return;
    }
    let tr = &app.song.tracks[t];
    if let Some(p) = tr.program {
        let ch = (tr.channel.clamp(1, 16) - 1) as u8;
        app.engine.send(spg_engine::Cmd::SendNow(tr.port, vec![0xC0 | ch, p & 0x7F]));
    }
}

/// "Enter QUANTIZE value : 16" (typed after a digit in the Quant column); 0 turns it off,
/// a value that isn't 4, 8, 16, 32 or 64 (t for triplets) is asked again (original 4.11).
fn ask_quant(app: &mut App, first: char, again: bool) {
    let text = if again { "Please re-enter QUANTIZE value : " } else { "Enter QUANTIZE value : " };
    let init = if again { String::new() } else { first.to_string() };
    app.ask_text(text, &init, 4, |a, s| {
        let v = s.trim().to_lowercase();
        let q = if v == "0" { Some(None) } else { Unit::QUANT.iter().find(|u| u.quant_label() == v).map(|u| Some(*u)) };
        match q {
            Some(q) => {
                let t = a.cur_track;
                a.checkpoint();
                a.song.tracks[t].quant = q;
                a.sync();
            }
            None => ask_quant(a, ' ', true),
        }
    });
    if let Some(p) = app.prompt.as_mut() {
        p.fresh = false;
    }
    app.hint(if again { "QUANTIZE must be : 0, 4, 8, 16, 32 or 64 followed by t for triplets." } else { "Enter 0 to turn off Quantize. Press ESC to leave unchanged." });
}

fn step_field(app: &mut App, field: Field, c: char) {
    let (d, big) = match c {
        '+' | '=' => (1, false),
        '-' | '_' => (-1, false),
        ']' | '}' => (1, true),
        '[' | '{' => (-1, true),
        '>' | '.' if field == Field::Offset => (1, false),
        '<' | ',' if field == Field::Offset => (-1, false),
        '.' => (0, false),
        _ => return,
    };
    let t = app.cur_track;
    let ppq = app.song.ppq as i64;
    let running = app.is_running();
    if running && matches!(field, Field::Pt | Field::Ch) {
        return app.msg("Can't change while playing");
    }
    if field == Field::Mute {
        app.song.tracks[t].muted = !app.song.tracks[t].muted;
        app.dirty = true;
        app.sync();
        return;
    }
    app.checkpoint();
    let tr = &mut app.song.tracks[t];
    let step = if big { 10 } else { 1 };
    match field {
        Field::Pt => tr.port = (tr.port as i32 + d * step).clamp(1, spg_midi::MAX_PORTS as i32) as u8,
        Field::Ch => tr.channel = (tr.channel as i32 + d * step).clamp(1, 16) as u8,
        Field::Gp => {
            if c == '.' {
                tr.group = None;
            } else {
                let cur = tr.group.map(|g| g as i32 - 'A' as i32 + 1).unwrap_or(0);
                let n = (cur + d * step).clamp(0, 26);
                tr.group = if n == 0 { None } else { Some((b'A' + (n - 1) as u8) as char) };
            }
        }
        Field::Prg => {
            if c == '.' {
                tr.program = None
            } else {
                tr.program = Some(match tr.program {
                    None => 0,
                    Some(p) => (p as i32 + d * step).clamp(0, 127) as u8,
                })
            }
        }
        Field::Trans => {
            let s = if big { 12 } else { 1 };
            tr.transpose = (tr.transpose + (d * s) as i16).clamp(-127, 127)
        }
        Field::Quant => {
            // + - one step round "---", 64t … 4; ] [ four steps (original 4.11).
            let list = Unit::QUANT;
            let i: i32 = tr.quant.and_then(|q| list.iter().position(|u| *u == q)).map(|p| p as i32 + 1).unwrap_or(0);
            let n = if big { (i + 4 * d).clamp(0, list.len() as i32) } else { (i + d).rem_euclid(list.len() as i32 + 1) };
            tr.quant = if n == 0 { None } else { Some(list[(n - 1) as usize]) };
        }
        Field::Loop => tr.looped = !tr.looped,
        Field::Offset => {
            let unit = if matches!(c, '<' | '>' | ',' | '.') { 1 } else if big { ppq * 4 } else { ppq };
            tr.offset += d as i64 * unit;
        }
        Field::Vol => {
            if c == '.' {
                tr.vol = None
            } else {
                let (lo, hi) = if tr.vol_mode == VolMode::Volume { (0, 127) } else { (-127, 127) };
                let base = tr.vol.unwrap_or(if tr.vol_mode == VolMode::Volume { 100 } else { 0 });
                tr.vol = Some((base as i32 + d * step).clamp(lo, hi) as i16)
            }
        }
        Field::Pan => {
            if c == '.' {
                tr.pan = None
            } else {
                tr.pan = Some((tr.pan.unwrap_or(0) as i32 + d * step).clamp(-64, 63) as i8)
            }
        }
        Field::Name | Field::Mute => {}
    }
    app.sync();
    if field == Field::Prg {
        send_program(app, t);
    }
}
