//! Edit, Note Edit, Step Record and MIDI Edit screens (manual pp. 71–93).
//!
//! All four share the piano-roll grid: one measure wide, one row per semitone,
//! one column per 64th note (scaled for long bars), `█` for notes.

use crate::app::{App, ScreenId, WindowId};
use crate::status;
use crate::theme::f;
use crate::ui::{rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_core::edit as ed;
use spg_core::measures as ms;
use spg_core::model::{EventClass, EventKind, Track};
use spg_core::render::tempo_map;
use spg_core::time::{note_name, Unit, FLAT_NAMES, SHARP_NAMES};
use spg_core::Tick;
use spg_engine::{Cmd, Transport};
use spg_midi::InMsg;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sub {
    #[default]
    Edit,
    Note,
    Step,
    Midi,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Param {
    #[default]
    Pitch,
    Length,
    Start,
    /// Note Edit / Step Record only (V and O select them; manual p.82).
    Velocity,
    OffVel,
}

/// What the MIDI Line shows (MIDI-Line command: All, current Class, one controller Type).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MidiLine {
    #[default]
    All,
    Class,
    Type,
}

/// The MIDI Event box field selected with C, T, P, S or V (changed with + - [ ] < >).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MField {
    Class,
    Type,
    Pitch,
    Start,
    Value,
}

pub struct EditState {
    pub sub: Sub,
    /// Cursor position within the bar (clicks).
    pub t: Tick,
    pub pitch: u8,
    /// Lowest displayed pitch.
    pub low: u8,
    /// Highlighted note (event index in the current bar).
    pub sel: Option<usize>,
    pub param: Param,
    /// Track snapshot before an uncommitted edit (Esc restores while the note flashes).
    pub pending: Option<(Track, usize, Tick, u8, Option<usize>)>,
    pub midi_class: EventClass,
    pub midi_line: MidiLine,
    pub midi_type: u8,
    /// Key Aftertouch pitch for new events.
    pub midi_pitch: u8,
    pub mfield: Option<MField>,
    /// A value being typed into the MIDI Event box's Value field.
    pub mentry: Option<String>,
    /// Note Edit / Step Record: the selected parameter is highlighted (after a
    /// parameter key or Tab; not right after entering the screen).
    pub hl: bool,
    /// Edit "Mem" as last shown: ((track, bar), free bytes).
    pub mem_cache: std::cell::Cell<Option<((usize, usize), i64)>>,
    /// Step record: keys currently held and notes entered in the current chord.
    pub held: Vec<u8>,
    pub chord: Vec<u8>,
    pub damper: bool,
    /// A buffer command (Copy, Delete, Zap, Insert, Replace) is asking its questions:
    /// the Buffer Contents Line is shown (manual p.74).
    pub buf_cmd: bool,
}

impl Default for EditState {
    fn default() -> Self {
        EditState {
            sub: Sub::Edit,
            t: 0,
            pitch: 60,
            low: 52,
            sel: None,
            param: Param::Pitch,
            pending: None,
            midi_class: EventClass::Program,
            midi_line: MidiLine::All,
            midi_type: 1,
            midi_pitch: 0,
            mfield: None,
            mentry: None,
            hl: false,
            mem_cache: std::cell::Cell::new(None),
            held: vec![],
            chord: vec![],
            damper: false,
            buf_cmd: false,
        }
    }
}

const EDIT1: &str = "Add Copy Delete Goto-Bar Insert Length Pitch Replace Start Track";
const EDIT2: &str = "Units Zap KBD_ENTRY MIDI NOTE OPTIONS";
const NOTE1: &str = "Accidentals Durations Freeze Goto-Bar Hit-point Length Note-trig";
const NOTE2: &str = "Off-vel Pitch Start Track Units Velocity";
const STEP1: &str = "Articulation Durations Goto-Bar Length Mode Off-vel Pitch Start";
const STEP2: &str = "Track Units Velocity";
const MIDI1: &str = "Class Goto-Bar Hit-point MIDI-Line Pitch Start Type Units Value";

// ---------------------------------------------------------------- helpers

fn ppq(app: &App) -> u16 {
    app.song.ppq
}

fn unit(app: &App) -> Tick {
    app.cfg.units.clicks(app.song.ppq).max(1)
}

fn track(app: &App) -> &Track {
    &app.song.tracks[app.cur_track]
}

fn bar(app: &App) -> usize {
    app.view.bar
}

fn bar_ts(app: &App) -> spg_core::TimeSig {
    ms::ts_at(&app.song, app.cur_track, bar(app))
}

fn bar_len(app: &App) -> Tick {
    bar_ts(app).bar_len(ppq(app))
}

/// Bar actually displayed (follows playback).
fn shown_bar(app: &App) -> usize {
    let st = app.engine.status();
    if st.transport != Transport::Stopped {
        if let Some((b, _)) = track(app).measure_at(st.tick.max(0), ppq(app)) {
            return b;
        }
    }
    bar(app)
}

/// Pitch label (3 columns) by Accidentals mode.
pub fn pitch_label(p: u8, mode: u8) -> String {
    let pc = (p % 12) as usize;
    let oct5 = p / 12 == 5;
    let black = matches!(pc, 1 | 3 | 6 | 8 | 10);
    let case = |s: &str| if oct5 || pc == 0 { s.to_string() } else { s.to_lowercase() };
    match mode {
        0 => {
            if black {
                "▓▓ ".into()
            } else {
                format!("{:<3}", case(SHARP_NAMES[pc]))
            }
        }
        1 => format!("{:<3}", case(SHARP_NAMES[pc])),
        2 => format!("{:<3}", case(FLAT_NAMES[pc])),
        _ => format!("{:<3}", p),
    }
}

#[cfg(test)]
fn parse_uc(s: &str, u: Tick) -> Option<Tick> {
    let s = s.trim();
    let (a, b) = match s.split_once([':', ' ']) {
        Some((a, b)) => (a.trim(), b.trim()),
        None => (s, "0"),
    };
    let units: Tick = a.parse().ok()?;
    let clicks: Tick = b.trim_start_matches('+').parse().ok()?;
    Some((units - 1) * u + clicks)
}

fn sel_note(app: &App) -> Option<(Tick, u8, u8, u8, Tick)> {
    let i = app.edit.sel?;
    let e = track(app).measures.get(bar(app))?.events.get(i)?;
    match e.kind {
        EventKind::Note { pitch, vel, off_vel, dur } => Some((e.start, pitch, vel, off_vel, dur)),
        _ => None,
    }
}

fn note_trig(app: &App, pitch: u8, vel: u8) {
    if app.cfg.note_trig && !app.is_running() {
        let t = track(app);
        app.engine.send(Cmd::PlayNote { port: t.port, ch: t.channel, pitch, vel, ms: 250 });
    }
}

/// Recompute the selection from the cursor (note under the cursor at the cursor pitch).
fn select_under_cursor(app: &mut App) {
    let (t, p) = (app.edit.t, app.edit.pitch);
    let u = unit(app);
    app.edit.sel = ed::notes_in_bar(track(app), bar(app))
        .into_iter()
        .find(|&(_, s, np, d)| np == p && ((t >= s && t < s + d) || (s >= t && s < t + u)))
        .map(|(i, ..)| i);
    if let Some((_, p, v, ..)) = sel_note(app) {
        note_trig(app, p, v);
    }
}

fn commit_pending(app: &mut App) {
    app.edit.pending = None;
}

fn ensure_pitch_visible(app: &mut App, rows: usize) {
    let p = app.edit.pitch;
    if p < app.edit.low {
        app.edit.low = p;
    } else if p as usize >= app.edit.low as usize + rows {
        app.edit.low = (p as usize + 1 - rows) as u8;
    }
    app.edit.low = app.edit.low.min((128 - rows.min(128)) as u8);
}

/// When not frozen, the pitch range follows the notes of each new measure.
fn follow_notes(app: &mut App, rows: usize) {
    if app.cfg.freeze {
        return;
    }
    let notes = ed::notes_in_bar(track(app), bar(app));
    if notes.is_empty() {
        return;
    }
    let lo = notes.iter().map(|n| n.2).min().unwrap() as usize;
    let hi = notes.iter().map(|n| n.2).max().unwrap() as usize;
    if lo < app.edit.low as usize || hi >= app.edit.low as usize + rows {
        let mid = (lo + hi) / 2;
        app.edit.low = mid.saturating_sub(rows / 2).min(127 - rows.min(127)) as u8;
    }
}

/// Number of pitch rows for the current sub-screen (original: Edit 15, Note/Step 9,
/// MIDI 10 at 25 lines; taller terminals get more).
fn grid_rows(app: &App, h: u16) -> usize {
    let extra = h.saturating_sub(25) as usize;
    extra + match app.edit.sub {
        Sub::Edit => 15,
        Sub::Midi => 10,
        _ => 9,
    }
}

fn term_h() -> u16 {
    crate::ui::screen_size().1.max(25)
}

/// (header row, first grid row) for the current sub-screen.
fn layout(app: &App) -> (u16, u16) {
    match app.edit.sub {
        Sub::Edit => (4, 5),
        Sub::Midi => (9, 10),
        _ => (10, 11),
    }
}

/// Column geometry: clicks per column and number of columns for this bar. Like the
/// original, the finest of 64T, 64th, 32T, 32nd, ... that fits in 72 columns.
fn columns(app: &App, b: usize) -> (Tick, usize) {
    let p = ppq(app) as Tick;
    let len = ms::ts_at(&app.song, app.cur_track, b).bar_len(ppq(app));
    let mut cc = (p / 24).max(1);
    for div in [24, 16, 12, 8, 6, 4, 3, 2, 1] {
        cc = (p / div).max(1);
        if (len + cc - 1) / cc <= 72 {
            break;
        }
    }
    (cc, ((len + cc - 1) / cc) as usize)
}

/// Put the cursor pitch on the original's row (rows/2 + 1 above the bottom row).
fn recenter(app: &mut App) {
    let rows = grid_rows(app, term_h());
    app.edit.low = app.edit.pitch.saturating_sub((rows / 2 + 1) as u8).min((128 - rows.min(128)) as u8);
}

/// A Start or Pitch change not yet committed (Note Edit's "Note Movement Menu").
fn note_moving(app: &App) -> bool {
    app.edit.pending.is_some() && matches!(app.edit.param, Param::Start | Param::Pitch)
}

/// Move the edit cursor (used by tests and the mouse later).
pub fn set_cursor(app: &mut App, t: Tick, pitch: u8) {
    app.edit.t = t;
    app.edit.pitch = pitch;
    select_under_cursor(app);
}

pub fn set_sub(app: &mut App, sub: Sub) {
    app.edit.sub = sub;
    app.edit.mem_cache.set(None);
    app.edit.hl = false;
    app.edit.mfield = None;
    app.edit.mentry = None;
    if sub == Sub::Edit && matches!(app.edit.param, Param::Velocity | Param::OffVel) {
        app.edit.param = Param::Pitch;
    }
    recenter(app);
}

pub fn open(app: &mut App, from_bar: usize) {
    app.view.bar = from_bar;
    app.edit.mem_cache.set(None);
    app.edit.sub = Sub::Edit;
    app.edit.t = 0;
    app.edit.sel = None;
    app.edit.pending = None;
    let rows = grid_rows(app, term_h());
    follow_notes(app, rows);
    if let Some(&(_, s, p, _)) = ed::notes_in_bar(track(app), bar(app)).first() {
        app.edit.pitch = p;
        app.edit.t = s;
    } else {
        app.edit.pitch = app.edit.low + (rows / 2) as u8;
    }
    recenter(app);
    ensure_pitch_visible(app, rows);
    select_under_cursor(app);
    app.push_screen(ScreenId::Edit);
}

// ---------------------------------------------------------------- drawing

pub fn draw(app: &App, p: &mut Painter) {
    let (name, menu_title) = match app.edit.sub {
        Sub::Edit => ("Edit", "Edit Menu"),
        Sub::Note if note_moving(app) => ("Note Edit", "Note Movement Menu"),
        Sub::Note => ("Note Edit", "Note Menu"),
        Sub::Step => ("Step Record", "Step Record Menu"),
        Sub::Midi => ("MIDI Edit", "MIDI Menu"),
    };
    let (_, bottom) = p.frame(name, menu_title);
    status::draw(app, p);
    let (hdr, y0) = layout(app);
    match app.edit.sub {
        Sub::Edit => {}
        Sub::Midi => {
            draw_midi_panel(app, p);
            p.sep(8);
        }
        _ => {
            draw_panel(app, p);
            p.sep(9);
        }
    }
    let b = shown_bar(app);
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let ts = ms::ts_at(&app.song, app.cur_track, b);
    if app.edit.sub == Sub::Note || app.edit.sub == Sub::Step {
        let bd = p.st(f::BORDER);
        p.put(4, hdr, "│", bd);
        let (_, ncols) = columns(app, b);
        p.put(5 + ncols as u16, hdr, "│", bd);
    } else {
        p.put(5, hdr, &ts.to_string(), text);
    }
    p.put(16, hdr, "BAR", lab);
    p.put(19, hdr, &rpad(&(b + 1).to_string(), 3), text);
    p.put(28, hdr, "OCTAVE", lab);
    p.put(34, hdr, &rpad(&(app.edit.pitch / 12).to_string(), 3), text);
    if app.edit.sub == Sub::Edit && app.edit.sel.is_some() {
        let param = match app.edit.param {
            Param::Pitch => "PITCH",
            Param::Length => "LENGTH",
            Param::Start => "START",
            Param::Velocity => "VELOCITY",
            Param::OffVel => "OFF-VEL",
        };
        p.put(55, hdr, &format!("EDIT CURRENT  {param}"), lab);
    }
    let rows = grid_rows(app, p.h()) as u16;
    draw_grid(app, p, b, y0, y0 + rows);
    if app.edit.sub == Sub::Midi {
        draw_midi_line(app, p, b, bottom - 1);
    }
    if app.edit.buf_cmd && app.prompt.is_some() {
        // Buffer Contents Line: "T:24   1:1" (buffers in use and their bar counts).
        let t = p.st(f::TEXT);
        p.fill(1, bottom - 1, p.w() - 2, 1, t);
        let mut x = 2;
        let order = std::iter::once(spg_core::TEMP_BUFFER).chain(0..10);
        for i in order {
            if let Some(n) = app.song.buffers[i].as_ref().map(|v| v.len()).filter(|&n| n > 0) {
                let label = if i == spg_core::TEMP_BUFFER { "T".to_string() } else { i.to_string() };
                p.put(x, bottom - 1, &format!("{label}:{n}"), t);
                x += 7;
            }
        }
    }
    match app.edit.sub {
        Sub::Edit => p.menu(EDIT1, EDIT2),
        // While a note is being moved (S / P then + - …) the original shows this menu.
        Sub::Note if note_moving(app) => p.menu("Length Pitch Start", ""),
        Sub::Note => p.menu(NOTE1, NOTE2),
        Sub::Step => p.menu(STEP1, STEP2),
        Sub::Midi if app.edit.mfield == Some(MField::Start) => {
            let t = p.st(f::TEXT);
            p.menu_text(
                "Use   [, ], +, -, < or >     to change Start Time of MIDI Event.",
                "Press Ins to insert Event;   Del to delete it;   Esc to cancel operation.",
                t,
            );
        }
        Sub::Midi => p.menu(MIDI1, ""),
    }
}

fn draw_grid(app: &App, p: &mut Painter, b: usize, y0: u16, y1: u16) {
    let rows = (y1 - y0) as usize;
    let (cc, ncols) = columns(app, b);
    let ts = ms::ts_at(&app.song, app.cur_track, b);
    let beat = ts.beat_len(ppq(app));
    let len = ts.bar_len(ppq(app));
    let x0 = 5u16;
    let tr = track(app);
    let notes = ed::notes_in_bar(tr, b);
    let sustained = ed::sustained_into(tr, ppq(app), b);
    let text = p.st(f::TEXT);
    let ind = p.st(f::INDICATORS);
    let bdr = p.st(f::BORDER);
    let flashing = app.edit.pending.is_some() && !app.blink_on();
    for r in 0..rows {
        let pitch = app.edit.low as usize + rows - 1 - r;
        if pitch > 127 {
            continue;
        }
        let pitch = pitch as u8;
        let y = y0 + r as u16;
        let lstyle = if pitch % 12 == 0 { ind } else { text };
        p.put(2, y, &pitch_label(pitch, app.cfg.accidentals).chars().take(2).collect::<String>(), lstyle);
        p.put(4, y, "│", bdr);
        p.put(x0 + ncols as u16, y, "│", bdr);
        // Row cells: background, then notes.
        let mut cells: Vec<char> = (0..ncols).map(|c| {
            let t = c as Tick * cc;
            if t > 0 && t % beat == 0 { '■' } else { '·' }
        }).collect();
        let mut filled = vec![false; ncols];
        let mut sel_cols: Option<(usize, usize)> = None;
        for &(pp, end) in &sustained {
            if pp == pitch {
                let c1 = ((end + cc - 1) / cc).min(ncols as Tick) as usize;
                for c in 0..c1 {
                    cells[c] = '▀';
                    filled[c] = true;
                }
            }
        }
        for &(i, s0, np, d) in &notes {
            if np != pitch {
                continue;
            }
            let c0 = (s0 / cc) as usize;
            let end = s0 + d;
            let c1 = (((end + cc - 1) / cc) as usize).max(c0 + 1).min(ncols);
            for c in c0..c1 {
                // ≈ marks a note starting inside a cell another note already covers.
                cells[c] = if c == c0 && filled[c] { '≈' } else { '▀' };
                filled[c] = true;
            }
            if end > len && c1 == ncols {
                cells[ncols - 1] = '→';
            }
            if app.edit.sel == Some(i) && b == bar(app) {
                sel_cols = Some((c0, c1));
            }
        }
        let bars_st = p.st(f::BARS);
        let notes_st = p.st(f::NOTES);
        for (c, ch) in cells.iter().enumerate() {
            let st = match ch {
                '■' => ind,
                '·' => bars_st,
                _ => notes_st,
            };
            p.put(x0 + c as u16, y, &ch.to_string(), st);
        }
        if let Some((c0, c1)) = sel_cols {
            let st = if flashing { p.st(f::FLASH) } else { p.st(f::SEL_NOTES) };
            p.set_style(x0 + c0 as u16, y, (c1 - c0) as u16, st);
        }
        // Cursor cell.
        if pitch == app.edit.pitch && b == bar(app) && app.window.is_none() {
            let c = (app.edit.t / cc) as u16;
            if c < ncols as u16 {
                p.set_style(x0 + c, y, 1, p.st(f::SEL_BARS));
            }
        }
    }
}

/// Start shown as nearest unit (1-based) ± clicks, length as nearest unit count ± clicks.
fn uc_parts(v: Tick, u: Tick, start: bool) -> (Tick, Tick) {
    let n = (v as f64 / u as f64).round() as Tick;
    (if start { n + 1 } else { n }, v - n * u)
}

fn put_uc(p: &mut Painter, y: u16, v: Tick, u: Tick, start: bool) {
    let (n, c) = uc_parts(v, u, start);
    let t = p.st(f::TEXT);
    p.put(66, y, &rpad(&n.to_string(), 6), t);
    if c != 0 {
        p.put(75, y, if c < 0 { "-" } else { "+" }, t);
    }
    p.put(76, y, &rpad(&c.abs().to_string(), 2), t);
}

fn note_text(pitch: u8, acc: u8) -> String {
    if acc == 3 {
        return pitch.to_string();
    }
    format!("{:<2} {}", pitch_label(pitch, acc.max(1)).trim(), pitch / 12)
}

fn draw_panel(app: &App, p: &mut Painter) {
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let b = p.st(f::BORDER);
    for y in 4..9 {
        p.put(39, y, "│", b);
    }
    let units = app.cfg.units;
    let acc = ["Keyboard", "Sharps", "Flats", "Numbers"][app.cfg.accidentals as usize % 4];
    match app.edit.sub {
        Sub::Note => {
            p.put(2, 4, "Environment", lab);
            p.put(2, 5, "Time Sig:", lab);
            p.put(15, 5, &bar_ts(app).to_string(), text);
            p.put(22, 5, acc, text);
            p.put(2, 6, "Time Units:", lab);
            p.put(15, 6, units.label(), text);
            p.put(2, 7, "Freeze:", lab);
            p.put(15, 7, if app.cfg.freeze { "ON" } else { "OFF" }, text);
            p.put(22, 7, "Note-trig:", lab);
            p.put(33, 7, if app.cfg.note_trig { "ON" } else { "OFF" }, text);
        }
        _ => {
            p.put(2, 4, "Step Settings", lab);
            p.put(2, 5, "Mode:", lab);
            p.put(15, 5, STEP_MODES[app.cfg.step_mode as usize % 3], text);
            p.put(2, 6, "Time Units:", lab);
            p.put(15, 6, &format!("{}, {}%", units.label(), app.cfg.step_artic), text);
            p.put(2, 7, "Velocity:", lab);
            p.put(15, 7, &app.cfg.step_vel.map(|v| v.to_string()).unwrap_or_else(|| "KBD".into()), text);
            p.put(2, 8, "Off-vel:", lab);
            p.put(15, 8, &app.cfg.step_off.map(|v| v.to_string()).unwrap_or_else(|| "KBD".into()), text);
        }
    }
    let u = unit(app);
    let sel = sel_note(app);
    let (title, start, pitch, vel, off, dur) = match sel {
        Some((s, pi, v, o, d)) => (" CURRENT NOTE", s, pi, v, o, d),
        None => (
            "*INSERT NOTE*",
            app.edit.t,
            app.edit.pitch,
            app.cfg.ins_vel,
            app.cfg.ins_off,
            app.cfg.ins_dur * ppq(app) as Tick / 192,
        ),
    };
    p.put(41, 4, title, lab);
    p.put(61, 4, "Units:", lab);
    p.put(68, 4, units.label(), text);
    p.put(74, 4, "Fine", lab);
    p.put(42, 5, "Pitch:", lab);
    p.put(51, 5, &note_text(pitch, app.cfg.accidentals), text);
    p.put(59, 5, "Start:", lab);
    put_uc(p, 5, start, u, true);
    p.put(42, 6, "Velocity:", lab);
    p.put(52, 6, &rpad(&vel.to_string(), 3), text);
    p.put(59, 6, "Length:", lab);
    put_uc(p, 6, dur, u, false);
    p.put(42, 7, "Off Vel:", lab);
    p.put(52, 7, &rpad(&off.to_string(), 3), text);
    // The Insert Note's own values are starred (pitch and start come from the cursor).
    if sel.is_none() {
        for (x, y) in [(41, 6), (58, 6), (41, 7)] {
            p.put(x, y, "*", lab);
        }
    }
    // The parameter + - [ ] < > change (original 4.11: label and value in Sel Text).
    if app.edit.hl {
        let (x, y, w) = match app.edit.param {
            Param::Pitch => (42, 5, 13),
            Param::Velocity => (41, 6, 14),
            Param::OffVel => (41, 7, 14),
            Param::Start => (58, 5, 20),
            Param::Length => (58, 6, 20),
        };
        let st = p.st(f::SEL_TEXT);
        p.set_style(x, y, w, st);
    }
}

/// Classes in the order the original's Class field steps through them.
const CLASS_ORDER: [EventClass; 6] =
    [EventClass::Program, EventClass::Aftertouch, EventClass::Bender, EventClass::Tempo, EventClass::KeyAftertouch, EventClass::Controller];

/// What the MIDI Line shows: (class, controller type).
fn midi_filter(app: &App) -> (Option<EventClass>, Option<u8>) {
    let e = &app.edit;
    match e.midi_line {
        MidiLine::All => (None, None),
        MidiLine::Class => (Some(e.midi_class), None),
        MidiLine::Type => (Some(e.midi_class), (e.midi_class == EventClass::Controller).then_some(e.midi_type)),
    }
}

/// Event under the MIDI cursor (of the classes on the MIDI Line) in the current bar.
fn midi_event_at(app: &App) -> Option<usize> {
    let (class, ty) = midi_filter(app);
    let u = unit(app);
    let t = app.edit.t;
    ed::class_events(track(app), bar(app), class, ty).into_iter().find(|&(_, s)| s >= t && s < t + u).map(|(i, _)| i)
}

/// Controller names as the original's MIDI Edit screen shows them (SPG_411.OV1).
fn controller_label(n: u8) -> Option<String> {
    Some(
        match n {
            1 => "Mod Wheel",
            2 => "Breath",
            4 => "Foot Pedal",
            5 => "Porta Time",
            6 => "Data Entry",
            7 => "Main Volume",
            8 => "Cont. Release",
            9 => "Param Number",
            10 => "Pan Position",
            64 => "Damper Sw.",
            65 => "Porta Sw.",
            66 => "Sustenuto Sw.",
            67 => "Soft Sw.",
            68 => "2nd Rel. Sw.",
            96 => "Data Plus",
            97 => "Data Minus",
            122 => "Local Control",
            123 => "All Notes OFF",
            124 => "Omni OFF",
            125 => "Omni ON",
            126 => "Mono ON",
            127 => "Poly ON",
            _ => return None,
        }
        .to_string(),
    )
}

/// The MIDI Line label in the panel (original 4.11).
fn midi_line_label(app: &App) -> String {
    let e = &app.edit;
    match (e.midi_line, e.midi_class) {
        (MidiLine::All, _) => "ALL CLASSES".into(),
        (MidiLine::Type, EventClass::Controller) => controller_label(e.midi_type).unwrap_or_else(|| format!("Controller {}", e.midi_type)),
        (_, EventClass::Controller) => "ALL Controllers".into(),
        (_, c) => c.name().into(),
    }
}

fn draw_midi_panel(app: &App, p: &mut Painter) {
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let b = p.st(f::BORDER);
    for y in 4..8 {
        p.put(29, y, "│", b);
    }
    p.put(2, 4, "MIDI Line:", lab);
    p.put(14, 4, &midi_line_label(app), text);
    p.put(2, 5, "Time Units:", lab);
    p.put(14, 5, app.cfg.units.label(), text);
    let u = unit(app);
    p.put(31, 4, "MIDI EVENT", lab);
    p.put(60, 4, "Units:", lab);
    p.put(68, 4, app.cfg.units.label(), text);
    p.put(74, 4, "Fine", lab);
    let ev = midi_event_at(app).and_then(|i| track(app).measures.get(bar(app))?.events.get(i).cloned());
    let class = ev.as_ref().and_then(|e| e.kind.class()).unwrap_or(app.edit.midi_class);
    p.put(31, 5, "Class:", lab);
    p.put(39, 5, class.name(), text);
    if class == EventClass::Controller {
        let n = ev.as_ref().map(|e| e.kind.type_key()).unwrap_or(app.edit.midi_type);
        p.put(31, 6, "Type:", lab);
        p.put(39, 6, &n.to_string(), text);
        if let Some(name) = controller_label(n) {
            p.put(43, 6, &name, text);
        }
    }
    if class == EventClass::KeyAftertouch {
        let n = ev.as_ref().map(|e| e.kind.type_key()).unwrap_or(app.edit.midi_pitch);
        p.put(31, 6, "Pitch:", lab);
        p.put(39, 6, &note_name(n, false), text);
    }
    p.put(58, 5, "Start:", lab);
    put_uc(p, 5, ev.as_ref().map(|e| e.start).unwrap_or(app.edit.t), u, true);
    p.put(58, 6, "Value:", lab);
    match (&app.edit.mentry, &ev) {
        (Some(s), _) => p.put(68, 6, s, text),
        (None, Some(e)) => p.put(68, 6, &e.kind.value().to_string(), text),
        _ => {}
    }
    // The selected field: label and value in Sel Text (original 4.11).
    if let Some(fl) = app.edit.mfield {
        let ((x1, y, w1), (x2, w2)) = match fl {
            MField::Class => ((31, 5, 6), (39, 14)),
            MField::Type => ((31, 6, 6), (39, 18)),
            MField::Pitch => ((31, 6, 6), (39, 4)),
            MField::Start => ((58, 5, 6), (68, 10)),
            MField::Value => ((58, 6, 6), (68, 5)),
        };
        let st = p.st(f::SEL_TEXT);
        p.set_style(x1, y, w1, st);
        p.set_style(x2, y, w2, st);
    }
}

fn draw_midi_line(app: &App, p: &mut Painter, b: usize, y: u16) {
    let (cc, ncols) = columns(app, b);
    let (class, ty) = midi_filter(app);
    let tr = track(app);
    let evs = ed::class_events(tr, b, class, ty);
    let lab = p.st(f::LABELS);
    p.put(2, y, "ML:", lab);
    let mut cells = vec![(0usize, ' '); ncols];
    for (i, s0) in evs {
        let c = ((s0 / cc) as usize).min(ncols - 1);
        let sym = tr.measures[b].events[i].kind.class().map(|c| c.symbol()).unwrap_or('?');
        cells[c].0 += 1;
        cells[c].1 = sym;
    }
    for (c, (n, sym)) in cells.iter().enumerate() {
        let ch = match n {
            0 => ' ',
            1 => *sym,
            _ => '▓', // overlap symbol
        };
        let mut st = p.st(f::NOTES);
        if b == bar(app) && (app.edit.t / cc) as usize == c {
            st = p.st(f::SEL_BARS);
        }
        p.put(5 + c as u16, y, &ch.to_string(), st);
    }
}

// ---------------------------------------------------------------- keys

pub fn key(app: &mut App, k: KeyEvent) {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    let rows = grid_rows(app, term_h());
    let u = unit(app);
    if app.edit.sub == Sub::Midi && midi_entry_key(app, k.code) {
        return;
    }
    if k.code == KeyCode::Esc {
        let moving = app.edit.sub == Sub::Midi && app.edit.mfield == Some(MField::Start);
        if moving {
            // "Esc to cancel operation": the event goes back where it was.
            app.edit.mfield = None;
        }
        if let Some((tr, b, ct, cp, sel)) = app.edit.pending.take() {
            let t = app.cur_track;
            app.song.tracks[t] = tr;
            app.undo.pop();
            app.view.bar = b;
            app.edit.t = ct;
            app.edit.pitch = cp;
            app.edit.sel = sel;
            app.sync();
            return app.msg("Edit cancelled");
        }
        if moving {
            return;
        }
        if app.edit.sub != Sub::Edit {
            set_sub(app, Sub::Edit);
        } else {
            app.pop_screen();
        }
        return;
    }
    // Movement commits pending edits.
    let moved = match k.code {
        KeyCode::Up => {
            app.edit.pitch = (app.edit.pitch + 1).min(127);
            true
        }
        KeyCode::Down => {
            app.edit.pitch = app.edit.pitch.saturating_sub(1);
            true
        }
        KeyCode::Left => {
            move_t(app, if ctrl { -4 * u } else { -u });
            true
        }
        KeyCode::Right => {
            move_t(app, if ctrl { 4 * u } else { u });
            true
        }
        KeyCode::Home if ctrl => {
            goto_bar(app, 0, rows);
            true
        }
        KeyCode::End if ctrl => {
            let n = track(app).measures.len().saturating_sub(1);
            goto_bar(app, n, rows);
            true
        }
        KeyCode::Home => {
            let b = bar(app).saturating_sub(1);
            goto_bar(app, b, rows);
            true
        }
        KeyCode::End => {
            let b = bar(app) + 1;
            goto_bar(app, b, rows);
            true
        }
        KeyCode::PageUp if ctrl => {
            search_note(app, true, rows);
            true
        }
        KeyCode::PageDown if ctrl => {
            search_note(app, false, rows);
            true
        }
        KeyCode::PageUp => {
            app.edit.pitch = (app.edit.pitch + 12).min(127);
            app.edit.low = app.edit.low.saturating_add(12).min((128 - rows.min(128)) as u8);
            true
        }
        KeyCode::PageDown => {
            app.edit.pitch = app.edit.pitch.saturating_sub(12);
            app.edit.low = app.edit.low.saturating_sub(12);
            true
        }
        KeyCode::Tab | KeyCode::BackTab => {
            tab_note(app, k.code == KeyCode::BackTab || shift);
            commit_pending(app);
            ensure_pitch_visible(app, rows);
            return;
        }
        _ => false,
    };
    if moved {
        commit_pending(app);
        ensure_pitch_visible(app, rows);
        if app.edit.sub != Sub::Midi {
            select_under_cursor(app);
        }
        return;
    }
    // Inserting / deleting.
    match k.code {
        KeyCode::Insert => return insert_here(app, None),
        KeyCode::Delete => return delete_here(app),
        KeyCode::Char(' ') => {
            commit_pending(app);
            let b = bar(app);
            return app.toggle_play(b, false);
        }
        _ => {}
    }
    if ctrl {
        if let KeyCode::Char(c) = k.code {
            match c {
                'n' => insert_here(app, None),
                'w' | 'd' | 'h' | 'q' | 'e' | 's' | 't' if app.edit.sub != Sub::Midi => {
                    let i = "wdhqest".find(c).unwrap();
                    let d = app.cfg.durations[i] * ppq(app) as Tick / 192;
                    insert_here(app, Some(d));
                }
                'b' | 'j' | 'c' | 'o' | 'p' | 'g' => crate::main_screen::ctrl_key(app, c),
                _ => {}
            }
        }
        return;
    }
    if let KeyCode::Char(c) = k.code {
        if "+=-_[]{}<>".contains(c) {
            return adjust(app, c);
        }
        if c == '*' {
            if let Some((_, _, v, o, d)) = sel_note(app) {
                app.cfg.ins_vel = v;
                app.cfg.ins_off = o;
                app.cfg.ins_dur = d * 192 / ppq(app) as Tick;
                app.msg("Note copied to the Insert Note Buffer");
            }
            return;
        }
        let c = c.to_ascii_uppercase();
        match app.edit.sub {
            Sub::Edit => edit_cmd(app, c),
            Sub::Note => note_cmd(app, c),
            Sub::Step => step_cmd(app, c),
            Sub::Midi => midi_cmd(app, c),
        }
    }
}

fn move_t(app: &mut App, d: Tick) {
    let mut t = app.edit.t + d;
    let rows = grid_rows(app, term_h());
    if t < 0 {
        if bar(app) == 0 {
            t = 0;
        } else {
            let b = bar(app) - 1;
            goto_bar(app, b, rows);
            t += bar_len(app);
        }
    } else if t >= bar_len(app) {
        t -= bar_len(app);
        let b = bar(app) + 1;
        goto_bar(app, b, rows);
    }
    app.edit.t = t.clamp(0, bar_len(app) - 1);
}

fn goto_bar(app: &mut App, b: usize, rows: usize) {
    app.view.bar = b;
    app.edit.t = app.edit.t.min(bar_len(app) - 1);
    app.edit.sel = None;
    follow_notes(app, rows);
}

fn search_note(app: &mut App, up: bool, rows: usize) {
    let top = app.edit.low as usize + rows;
    let notes = ed::notes_in_bar(track(app), bar(app));
    let found = if up {
        notes.iter().filter(|n| n.2 as usize >= top).min_by_key(|n| n.2)
    } else {
        notes.iter().filter(|n| n.2 < app.edit.low).max_by_key(|n| n.2)
    };
    match found {
        Some(&(_, s, p, _)) => {
            app.edit.pitch = p;
            app.edit.t = s;
        }
        None => app.msg("No notes found"),
    }
}

fn tab_note(app: &mut App, back: bool) {
    if app.edit.sub == Sub::Midi {
        let (class, ty) = midi_filter(app);
        let evs = ed::class_events(track(app), bar(app), class, ty);
        let t = app.edit.t;
        let next = if back { evs.iter().rev().find(|e| e.1 < t) } else { evs.iter().find(|e| e.1 > t) };
        if let Some(&(_, s)) = next {
            app.edit.t = s;
        }
        return;
    }
    app.edit.hl = true;
    let notes = ed::notes_in_bar(track(app), bar(app));
    if notes.is_empty() {
        return;
    }
    let pos = app.edit.sel.and_then(|s| notes.iter().position(|n| n.0 == s));
    let i = match (pos, back) {
        (Some(p), false) => (p + 1) % notes.len(),
        (Some(p), true) => (p + notes.len() - 1) % notes.len(),
        (None, _) => {
            let t = app.edit.t;
            if back {
                notes.iter().rposition(|n| n.1 < t).unwrap_or(notes.len() - 1)
            } else {
                notes.iter().position(|n| n.1 >= t).unwrap_or(0)
            }
        }
    };
    let (idx, s, p, _) = notes[i];
    app.edit.sel = Some(idx);
    app.edit.t = s;
    app.edit.pitch = p;
    if let Some((_, p, v, ..)) = sel_note(app) {
        note_trig(app, p, v);
    }
}

fn insert_here(app: &mut App, dur: Option<Tick>) {
    if app.is_running() {
        return app.msg("Stop playback first");
    }
    commit_pending(app);
    if app.edit.sub == Sub::Midi {
        return insert_midi(app);
    }
    let d = dur.unwrap_or(app.cfg.ins_dur * ppq(app) as Tick / 192);
    let (t, b, p) = (app.cur_track, bar(app), app.edit.pitch);
    let (vel, off, ts) = (app.cfg.ins_vel, app.cfg.ins_off, bar_ts(app));
    let start = app.edit.t;
    app.checkpoint();
    let pq = ppq(app);
    let r = ed::insert_note(&mut app.song.tracks[t], pq, b, start, p, d, vel, off, ts);
    if let Some((nb, i)) = r {
        app.view.bar = nb;
        app.edit.sel = Some(i);
    }
    note_trig(app, p, vel);
    app.sync();
}

fn delete_here(app: &mut App) {
    if app.is_running() {
        return app.msg("Stop playback first");
    }
    commit_pending(app);
    let idx = if app.edit.sub == Sub::Midi { midi_event_at(app) } else { app.edit.sel };
    if let Some(i) = idx {
        app.checkpoint();
        let (t, b) = (app.cur_track, bar(app));
        ed::delete_event(&mut app.song.tracks[t], b, i);
        app.edit.sel = None;
        app.sync();
    }
}

/// `+ - ] [ < >` on the current parameter (manual p.74 summary table).
fn adjust(app: &mut App, c: char) {
    if app.edit.sub == Sub::Midi {
        return adjust_midi(app, c);
    }
    let u = unit(app);
    let (d1, d4, dc) = match c {
        '+' | '=' => (1, 0, 0),
        '-' | '_' => (-1, 0, 0),
        ']' | '}' => (0, 1, 0),
        '[' | '{' => (0, -1, 0),
        '>' => (0, 0, 1),
        '<' => (0, 0, -1),
        _ => return,
    };
    if matches!(app.edit.param, Param::Velocity | Param::OffVel) {
        // Original 4.11: + - and < > step 1, ] [ step 10.
        let off = app.edit.param == Param::OffVel;
        let d: i64 = d1 + d4 * 10 + dc;
        let lo = if off { 0 } else { 1 };
        match sel_note(app) {
            Some((_, _, v, o, _)) => {
                let nv = ((if off { o } else { v }) as i64 + d).clamp(lo, 127) as u8;
                set_note_value(app, move |a, b, i| {
                    let t = a.cur_track;
                    ed::set_velocity(&mut a.song.tracks[t], b, i, nv, off)
                });
            }
            None => {
                let cur = if off { &mut app.cfg.ins_off } else { &mut app.cfg.ins_vel };
                *cur = (*cur as i64 + d).clamp(lo, 127) as u8;
            }
        }
        return;
    }
    let Some((start, pitch, _, _, dur)) = sel_note(app) else {
        // No note: Length keys adjust the Insert Note Buffer.
        if app.edit.param == Param::Length {
            let pq = ppq(app) as Tick;
            let cur = app.cfg.ins_dur * pq / 192;
            let n = step_on_grid(cur, u, d1 + 4 * d4, dc).max(1);
            app.cfg.ins_dur = n * 192 / pq;
        }
        return app.msg("Highlight a note first ([Tab])");
    };
    if app.is_running() {
        return app.msg("Stop playback first");
    }
    if app.edit.pending.is_none() {
        app.checkpoint();
        app.edit.pending = Some((track(app).clone(), bar(app), app.edit.t, app.edit.pitch, app.edit.sel));
    }
    let (mut np, mut ns, mut nd) = (pitch as i64, start, dur);
    match app.edit.param {
        Param::Pitch => np += d1 + d4 * 12 + dc,
        // Start and Length move along the Unit grid (original 4.11: a note at 5 -3 goes
        // to 5 0 with +, then 6 0); < > move one click.
        Param::Start => ns = step_on_grid(ns, u, d1 + 4 * d4, dc),
        Param::Length => {
            let n = step_on_grid(nd, u, d1 + 4 * d4, dc);
            if n >= 1 {
                nd = n;
            }
        }
        Param::Velocity | Param::OffVel => {}
    }
    let np = np.clamp(0, 127) as u8;
    let (t, b, i) = (app.cur_track, bar(app), app.edit.sel.unwrap());
    let pq = ppq(app);
    if let Some((nb, ni)) = ed::modify_note(&mut app.song.tracks[t], pq, b, i, np, ns, nd) {
        app.view.bar = nb;
        app.edit.sel = Some(ni);
        app.edit.pitch = np;
        let s = app.song.tracks[t].measures[nb].events[ni].start;
        app.edit.t = s;
        if app.edit.param == Param::Pitch {
            note_trig(app, np, 100);
        }
    }
    let rows = grid_rows(app, term_h());
    ensure_pitch_visible(app, rows);
    app.sync();
}

/// + - (`steps` grid points, ] [ = 4) or < > (`clicks`) on a time: + goes to the next
/// grid point after `v`, - to the one before it, so an off-grid value lands on the grid.
pub fn step_on_grid(v: Tick, u: Tick, steps: i64, clicks: i64) -> Tick {
    if steps == 0 {
        return v + clicks;
    }
    let mut v = v;
    for _ in 0..steps.unsigned_abs() {
        v = if steps > 0 { (v.div_euclid(u) + 1) * u } else { (v - 1).div_euclid(u) * u };
    }
    v
}

/// The original's two-step bar range ("COPY:    First Bar? 1", then
/// "COPY:    First Bar: 1        Last Bar? 1").
fn ask_bar_range(app: &mut App, what: &'static str, f: impl FnOnce(&mut App, usize, usize) + 'static) {
    let cur = bar(app) as i64 + 1;
    app.ask_number(format!("{what}:    First Bar?"), "", cur, 1, 9999, move |a, from| {
        a.ask_number(format!("{what}:    First Bar: {from}        Last Bar?"), "", from, from, 9999, move |a, to| f(a, (from - 1) as usize, (to - 1) as usize));
        a.hint(" ");
    });
    app.hint(" ");
}

fn ask_buffer(app: &mut App, text: &str, f: impl FnOnce(&mut App, usize) + 'static) {
    crate::view::ask_buffer(app, text, f)
}

/// "Enter new Time Units value :  16th"; + goes to larger units (16th -> 8T), as in the
/// original.
fn ask_units(app: &mut App) {
    let cur = app.cfg.units;
    units_prompt(app, cur, |a, u| a.cfg.units = u);
}

/// The original's Time Units prompt (Edit screens, Quantize transforms).
pub fn units_prompt(app: &mut App, cur: Unit, f: impl FnOnce(&mut App, Unit) + 'static) {
    let order: Vec<Unit> = Unit::ALL.iter().rev().copied().collect();
    let labels: Vec<String> = order.iter().map(|u| format!("{:>4}", u.label())).collect();
    let l: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let i = order.iter().position(|u| *u == cur).unwrap_or(0);
    let map: Vec<(String, usize)> = order.iter().enumerate().filter_map(|(k, u)| typed_name(*u).map(|t| (t.to_string(), k))).collect();
    app.ask_choice("Enter new Time Units value :", &l, move |a, i| f(a, order[i]));
    app.select(i);
    app.hint("Use +, -, [ or ], or enter number , then press ◄─┘  (or Esc).");
    app.typed_entry(map, "Please re-enter Time Units value :", "Time Units must be : 0, 4, 8, 16, 32 or 64 followed by t for triplets.");
}

/// What is typed for a unit in the Time Units prompt (0 = High, i.e. single clicks).
fn typed_name(u: Unit) -> Option<&'static str> {
    Some(match u {
        Unit::High => "0",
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
    })
}

fn ask_track(app: &mut App) {
    let n = app.song.tracks.len() as i64;
    let cur = app.cur_track as i64 + 1;
    app.ask_number("New Track?  ", "", cur, 1, n, |a, v| {
        a.set_current_track((v - 1) as usize);
        a.edit.sel = None;
        let rows = grid_rows(a, term_h());
        follow_notes(a, rows);
    });
    let name = app.song.tracks[app.cur_track].name.clone();
    app.hint(format!("Current track is '{name:<20}'"));
}

fn edit_cmd(app: &mut App, c: char) {
    let t = app.cur_track;
    app.edit.buf_cmd = matches!(c, 'C' | 'D' | 'Z' | 'I' | 'R');
    match c {
        'A' => {
            app.ask_number("How many Bar(s) to insert?         ", "", 1, 1, 999, move |a, n| {
                let bars = if n == 1 { "Bar" } else { "Bars" };
                a.ask_choice(format!("Insert {n} {bars} 'B'efore or 'A'fter Current Bar?"), &["Before", "After"], move |a, i| {
                    let cur = bar_ts(a);
                    a.ask_text(format!("DEFAULT Time Signature is {cur}.  Select New Time Signature?"), "", 5, move |a, s| {
                        let ts = if s.trim().is_empty() {
                            cur
                        } else {
                            let Some(ts) = crate::view::parse_ts(&s, a.song.ppq) else { return a.msg("Invalid time signature") };
                            ts
                        };
                        a.checkpoint();
                        let b = bar(a) + i;
                        ms::add_blank(&mut a.song.tracks[t], b, n as usize, ts, cur);
                        a.sync();
                    });
                    a.hint("Press ◄─┘ to use current value, or enter number ( ESC to leave)");
                });
                a.hint(" ");
            });
            app.hint(" ");
        }
        'C' | 'D' | 'Z' => {
            let what = match c {
                'C' => "COPY",
                'D' => "DELETE",
                _ => "ZAP",
            };
            ask_bar_range(app, what, move |a, b0, b1| {
                ask_buffer(a, "Into Buffer?", move |a, buf| {
                    a.checkpoint();
                    let tr = &mut a.song.tracks[t];
                    let bars = match c {
                        'C' => ms::copy_bars(tr, b0, b1),
                        'D' => ms::delete_bars(tr, b0, b1),
                        _ => ms::zap_bars(tr, b0, b1),
                    };
                    a.song.buffers[buf] = Some(bars);
                    a.edit.sel = None;
                    a.sync();
                });
            })
        }
        'G' => {
            let n = track(app).measures.len().max(1) as i64;
            let cur = bar(app) as i64 + 1;
            app.ask_number("Bar number to go to?   ", "", cur, 1, n, |a, v| {
                let rows = grid_rows(a, term_h());
                goto_bar(a, (v - 1) as usize, rows);
            });
            app.hint(" ");
        }
        'I' => ask_buffer(app, "Buffer?", move |a, buf| {
            let label = crate::view::buffer_label(buf);
            a.ask_number(format!(" Repeat {label} how many times?  "), "", 1, 1, 999, move |a, n| {
                let Some(bars) = a.song.buffers[buf].clone().filter(|b| !b.is_empty()) else { return a.msg("Buffer is empty") };
                let copies = if n == 1 { "Copy" } else { "Copies" };
                a.ask_choice(format!("Insert {n} {copies} of {label} 'B'efore or 'A'fter Current Bar?"), &["Before", "After"], move |a, i| {
                    a.checkpoint();
                    let b = bar(a) + i;
                    let ts = bar_ts(a);
                    ms::insert_bars(&mut a.song.tracks[t], b, &bars, n as usize, ts);
                    a.sync();
                });
                a.hint(" ");
            });
            a.hint(" ");
        }),
        'R' => ask_buffer(app, "Buffer?", move |a, buf| {
            let label = crate::view::buffer_label(buf);
            a.ask_number(format!(" Repeat {label} how many times?  "), "", 1, 1, 999, move |a, n| {
                let Some(one) = a.song.buffers[buf].clone().filter(|b| !b.is_empty()) else { return a.msg("Buffer is empty") };
                let bars: Vec<_> = (0..n as usize).flat_map(|_| one.iter().cloned()).collect();
                let b = bar(a);
                let (l1, l2) = crate::view::destroy_lines(b, bars.len(), n as usize, buf);
                a.confirm_text(l1, l2, move |a| {
                    a.checkpoint();
                    let ts = bar_ts(a);
                    ms::replace_bars(&mut a.song.tracks[t], b, &bars, ts);
                    a.edit.sel = None;
                    a.sync();
                });
            });
            a.hint(" ");
        }),
        'L' => set_param(app, Param::Length),
        'P' => set_param(app, Param::Pitch),
        'S' => set_param(app, Param::Start),
        'T' => ask_track(app),
        'U' => ask_units(app),
        'K' => set_sub(app, Sub::Step),
        'M' => set_sub(app, Sub::Midi),
        'N' => set_sub(app, Sub::Note),
        'O' => app.window = Some(WindowId::Options),
        _ => {}
    }
}

fn set_param(app: &mut App, p: Param) {
    commit_pending(app);
    app.edit.param = p;
    app.edit.hl = true;
    if app.edit.sub == Sub::Edit && app.edit.sel.is_none() && p != Param::Length {
        app.msg("Highlight a note with [Tab] or the cursor keys");
    }
}

fn set_note_value(app: &mut App, f: impl FnOnce(&mut App, usize, usize)) {
    let (b, i) = (bar(app), app.edit.sel.unwrap());
    app.checkpoint();
    f(app, b, i);
    app.sync();
}

fn note_cmd(app: &mut App, c: char) {
    match c {
        'A' => app.cfg.accidentals = (app.cfg.accidentals + 1) % 4,
        'D' => ask_durations(app),
        'F' => app.cfg.freeze = !app.cfg.freeze,
        'G' => edit_cmd(app, 'G'),
        'H' => hit_point(app),
        'N' => app.cfg.note_trig = !app.cfg.note_trig,
        'T' => ask_track(app),
        'U' => ask_units(app),
        // The original selects the parameter; + - [ ] < > then change it.
        'P' => set_param(app, Param::Pitch),
        'S' => set_param(app, Param::Start),
        'L' => set_param(app, Param::Length),
        'V' => set_param(app, Param::Velocity),
        'O' => set_param(app, Param::OffVel),
        _ => {}
    }
}

/// Names in the original's Durations prompt, in Ctrl-W D H Q E S T order.
const DUR_NAMES: [&str; 7] = ["Whole", "Dotted half", "Half", "Quarter", "8th", "16th", "32nd"];

fn ask_durations(app: &mut App) {
    app.ask_choice("Press control code for note you want to change: ", &DUR_NAMES, |a, i| {
        let cur = a.cfg.durations[i];
        a.ask_text(format!("Enter new default length for {} note : ", DUR_NAMES[i]), &format!("{}:{}", cur / 192, cur % 192), 8, move |a, s| {
            match spg_core::time::parse_quarters_clicks(&s, 192) {
                Some(v) if v > 0 => a.cfg.durations[i] = v,
                _ => a.msg("Format is quarters:clicks.  192 clicks = 1 quarter note."),
            }
        });
        a.hint("Format is quarters:clicks.  192 clicks = 1 quarter note.");
    });
    app.hint("^W, ^D, ^H, ^Q, ^E, ^S, ^T and Escape are valid keys.");
    app.hotkeys(&"wdhqest".chars().map(|c| (c, true)).collect::<Vec<_>>());
    app.on_bad("Invalid key.  Try again:");
}

/// Hit-point: move the cursor to an SMPTE time (manual p.81).
fn hit_point(app: &mut App) {
    if app.globals.smpte_count == 0 {
        return app.msg("SMPTE counter must be on.");
    }
    app.ask_text("Enter SMPTE value of point to go to : ", "00:00:00:00:00", 14, |a, s| {
        let v: Option<Vec<f64>> = s.split(':').map(|x| x.trim().parse().ok()).collect();
        let Some(v) = v else { return a.msg("Format is hh:mm:ss:ff:sub") };
        let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
        let secs = g(0) * 3600.0 + g(1) * 60.0 + g(2) + (g(3) + g(4) / 100.0) / 30.0;
        let tick = tempo_map(&a.song).secs_to_tick(secs).round() as Tick;
        let pq = ppq(a);
        match track(a).measure_at(tick, pq) {
            Some((b, bs)) => {
                let rows = grid_rows(a, term_h());
                goto_bar(a, b, rows);
                a.edit.t = tick - bs;
            }
            None => a.msg("That time is past the end of the track"),
        }
    });
}

// ---------------------------------------------------------------- Step Record

pub const STEP_MODES: [&str; 3] = ["Step entry", "Edit existing", "Preserve rhythm"];

fn step_cmd(app: &mut App, c: char) {
    match c {
        'A' => {
            let cur = app.cfg.step_artic as i64;
            app.ask_number("Enter articulation percentage (1 to 100):", "", cur, 1, 100, |a, v| a.cfg.step_artic = v as u8);
            app.hint("Press ESC to avoid making a change");
        }
        'D' => ask_durations(app),
        'G' => edit_cmd(app, 'G'),
        'L' | 'P' | 'S' => edit_cmd(app, c),
        'M' => {
            app.ask_choice("Enter mode for step record:", &STEP_MODES, |a, i| {
                a.cfg.step_mode = i as u8;
                a.edit.held.clear();
                a.edit.chord.clear();
            });
            let cur = app.cfg.step_mode as usize % 3;
            app.select(cur);
            app.hint(" ");
            app.on_bad(STEP_MODES.join(", "));
        }
        'T' => ask_track(app),
        'U' => ask_units(app),
        'V' | 'O' => {
            let off = c == 'O';
            let q = if off { "Do you want to use the keyboard off velocity:" } else { "Do you want to use the keyboard velocity:" };
            app.ask_choice(q, &["Yes", "No"], move |a, i| {
                if i == 0 {
                    if off {
                        a.cfg.step_off = None
                    } else {
                        a.cfg.step_vel = None
                    }
                    return;
                }
                let (lo, cur) = if off { (0, a.cfg.step_off.unwrap_or(64)) } else { (1, a.cfg.step_vel.unwrap_or(64)) };
                let q = if off { "Enter preset off velocity (0 to 127):" } else { "Enter preset velocity (1 to 127):" };
                a.ask_number(q, "", cur as i64, lo, 127, move |a, v| {
                    if off {
                        a.cfg.step_off = Some(v as u8)
                    } else {
                        a.cfg.step_vel = Some(v as u8)
                    }
                });
                a.hint("Press ESC to avoid making a change");
            });
            app.hint("Press 'Y', 'N', Esc or Enter");
            app.on_bad("Please enter 'Y' or 'N'");
        }
        _ => {}
    }
}

/// Advance the step cursor one unit, extending the track at its end.
fn step_advance(app: &mut App) {
    let u = unit(app);
    let ts = bar_ts(app);
    let t = app.cur_track;
    let b = bar(app);
    if app.edit.t + u >= bar_len(app) {
        ed::ensure_bar(&mut app.song.tracks[t], b + 1, ts);
    }
    move_t(app, u);
}

/// MIDI input while the Step Record screen is open (manual pp. 86–87).
pub fn step_input(app: &mut App, m: &InMsg) {
    if app.screen() != ScreenId::Edit || app.edit.sub != Sub::Step || app.is_running() || app.prompt.is_some() {
        return;
    }
    let b = &m.bytes;
    if b.len() < 3 {
        return;
    }
    let kind = b[0] & 0xF0;
    let (d1, d2) = (b[1], b[2]);
    let on = kind == 0x90 && d2 > 0;
    let off = kind == 0x80 || (kind == 0x90 && d2 == 0);
    // Damper pedal = rest (step entry) or next note (edit modes).
    if kind == 0xB0 && d1 == 64 {
        let down = d2 >= 64;
        if down && !app.edit.damper {
            if app.cfg.step_mode == 0 {
                step_advance(app);
            } else {
                tab_note(app, false);
            }
        }
        app.edit.damper = down;
        return;
    }
    let vel = app.cfg.step_vel.unwrap_or(d2.max(1));
    match app.cfg.step_mode {
        0 => {
            if on {
                let tr = app.cur_track;
                let (bb, t0) = (bar(app), app.edit.t);
                if app.edit.held.is_empty() {
                    app.edit.chord.clear();
                }
                app.edit.held.push(d1);
                if app.edit.chord.contains(&d1) {
                    // Re-struck while holding the chord: remove it.
                    app.checkpoint();
                    if let Some(&(i, ..)) = ed::notes_in_bar(&app.song.tracks[tr], bb).iter().find(|n| n.1 == t0 && n.2 == d1) {
                        ed::delete_event(&mut app.song.tracks[tr], bb, i);
                    }
                    app.edit.chord.retain(|&p| p != d1);
                } else {
                    let u = unit(app);
                    let dur = (u * app.cfg.step_artic as Tick / 100).max(1);
                    let off_v = app.cfg.step_off.unwrap_or(64);
                    let ts = bar_ts(app);
                    let pq = ppq(app);
                    app.checkpoint();
                    if let Some((_, i)) = ed::insert_note(&mut app.song.tracks[tr], pq, bb, t0, d1, dur, vel, off_v, ts) {
                        app.edit.sel = Some(i);
                    }
                    app.edit.chord.push(d1);
                    app.edit.pitch = d1;
                }
                app.sync();
            } else if off {
                app.edit.held.retain(|&p| p != d1);
                if app.edit.held.is_empty() && !app.edit.chord.is_empty() {
                    step_advance(app);
                    app.edit.chord.clear();
                }
            }
        }
        mode => {
            if on {
                if let Some((s, _, _, _, d)) = sel_note(app) {
                    let (t, bb, i) = (app.cur_track, bar(app), app.edit.sel.unwrap());
                    let pq = ppq(app);
                    app.checkpoint();
                    if let Some((nb, ni)) = ed::modify_note(&mut app.song.tracks[t], pq, bb, i, d1, s, d) {
                        ed::set_velocity(&mut app.song.tracks[t], nb, ni, vel, false);
                        app.view.bar = nb;
                        app.edit.sel = Some(ni);
                        app.edit.pitch = d1;
                    }
                    app.sync();
                } else {
                    app.msg("Highlight a note with [Tab] first");
                }
            } else if off && mode == 2 {
                tab_note(app, false);
            }
        }
    }
}

// ---------------------------------------------------------------- MIDI Edit

fn midi_cmd(app: &mut App, c: char) {
    commit_pending(app);
    app.edit.mentry = None;
    let class = app.edit.midi_class;
    match c {
        // C T P S V select a field of the MIDI Event box; + - [ ] < > change it.
        'C' => app.edit.mfield = Some(MField::Class),
        'T' if class == EventClass::Controller => app.edit.mfield = Some(MField::Type),
        'T' => app.msg("You may only select 'Type' for Controller Events!"),
        'P' if class == EventClass::KeyAftertouch => app.edit.mfield = Some(MField::Pitch),
        'P' => app.msg("You may only select 'Pitch' for Key Aftertouch Events!"),
        'S' => app.edit.mfield = Some(MField::Start),
        'V' => app.edit.mfield = Some(MField::Value),
        'G' => edit_cmd(app, 'G'),
        'H' => hit_point(app),
        'M' => {
            app.ask_choice("Press a key to select the CLASS of MIDI Events you want to see & work with. ", &["A", "C", "T"], |a, i| {
                a.edit.midi_line = [MidiLine::All, MidiLine::Class, MidiLine::Type][i];
            });
            let cur = app.edit.midi_line as usize;
            app.select(cur);
            app.hint("'A'- ALL Classes;  'C'- current Class only;   'T'-  one Controller Type only.");
        }
        'U' => ask_units(app),
        _ => {}
    }
}

/// Ins: a new event of the current class at the cursor, value 0 (original 4.11).
fn insert_midi(app: &mut App) {
    let class = app.edit.midi_class;
    if app.edit.midi_line == MidiLine::All {
        app.edit.midi_line = MidiLine::Class;
    }
    if midi_event_at(app).is_some() {
        return;
    }
    let (lo, hi) = class.value_range();
    let v = if class == EventClass::Tempo { app.song.tempo as i32 } else { 0 };
    let type_key = if class == EventClass::KeyAftertouch { app.edit.midi_pitch } else { app.edit.midi_type };
    let (t, b, s, ts) = (app.cur_track, bar(app), app.edit.t, bar_ts(app));
    app.checkpoint();
    ed::put_event(&mut app.song.tracks[t], b, s, EventKind::make(class, type_key, v.clamp(lo, hi)), ts);
    app.sync();
}

/// Typing a value into the Value field (digits, '-' first for negative values).
fn midi_entry_key(app: &mut App, k: KeyCode) -> bool {
    let Some(entry) = app.edit.mentry.clone() else {
        return match k {
            KeyCode::Char(c) if app.edit.mfield == Some(MField::Value) && (c.is_ascii_digit() || c == '-') && midi_event_at(app).is_some() => {
                app.edit.mentry = Some(c.to_string());
                true
            }
            _ => false,
        };
    };
    match k {
        KeyCode::Char(c) if c.is_ascii_digit() && entry.len() < 6 => app.edit.mentry = Some(entry + &c.to_string()),
        KeyCode::Backspace => app.edit.mentry = Some(entry[..entry.len().saturating_sub(1)].to_string()).filter(|s| !s.is_empty()),
        KeyCode::Enter => {
            app.edit.mentry = None;
            if let (Ok(v), Some(i)) = (entry.parse::<i32>(), midi_event_at(app)) {
                set_midi_value(app, i, |_| v);
            }
        }
        KeyCode::Esc => app.edit.mentry = None,
        _ => {
            app.edit.mentry = None;
            return false;
        }
    }
    true
}

fn set_midi_value(app: &mut App, i: usize, f: impl FnOnce(i32) -> i32) {
    let (t, b) = (app.cur_track, bar(app));
    let Some(e) = app.song.tracks[t].measures.get(b).and_then(|m| m.events.get(i)) else { return };
    let (lo, hi) = e.kind.class().map(|c| c.value_range()).unwrap_or((0, 127));
    let v = f(e.kind.value()).clamp(lo, hi);
    app.checkpoint();
    app.song.tracks[t].measures[b].events[i].kind.set_value(v);
    app.sync();
}

/// + - ] [ > < on the selected field of the MIDI Event box (original 4.11).
fn adjust_midi(app: &mut App, c: char) {
    let step: i32 = match c {
        '+' | '=' => 1,
        '-' | '_' => -1,
        ']' | '}' => 10,
        '[' | '{' => -10,
        '>' => 1,
        '<' => -1,
        _ => return,
    };
    let big = matches!(c, ']' | '}' | '[' | '{');
    match app.edit.mfield {
        Some(MField::Class) => {
            let i = CLASS_ORDER.iter().position(|&k| k == app.edit.midi_class).unwrap_or(0) as i32;
            app.edit.midi_class = CLASS_ORDER[(i + step.signum()).rem_euclid(6) as usize];
            app.edit.midi_line = MidiLine::Class;
        }
        Some(MField::Type) => {
            app.edit.midi_type = (app.edit.midi_type as i32 + step).clamp(0, 127) as u8;
            app.edit.midi_line = MidiLine::Type;
        }
        Some(MField::Pitch) => {
            let d = if big { 12 * step.signum() } else { step };
            match midi_event_at(app) {
                Some(i) => {
                    let (t, b) = (app.cur_track, bar(app));
                    if let EventKind::KeyAftertouch { pitch, value } = app.song.tracks[t].measures[b].events[i].kind {
                        let np = (pitch as i32 + d).clamp(0, 127) as u8;
                        app.checkpoint();
                        app.song.tracks[t].measures[b].events[i].kind = EventKind::KeyAftertouch { pitch: np, value };
                        app.edit.midi_pitch = np;
                        app.sync();
                    }
                }
                None => app.edit.midi_pitch = (app.edit.midi_pitch as i32 + d).clamp(0, 127) as u8,
            }
        }
        Some(MField::Value) => {
            // '-' types a negative value (midi_entry_key); < > do nothing here.
            let Some(i) = midi_event_at(app) else { return };
            if matches!(c, '<' | '>') {
                return;
            }
            let bender = matches!(track(app).measures[bar(app)].events[i].kind, EventKind::Bender(_));
            let d = if big && bender { 128 * step.signum() } else { step };
            set_midi_value(app, i, |v| v + d);
        }
        Some(MField::Start) => {
            let Some(i) = midi_event_at(app) else { return };
            if app.is_running() {
                return app.msg("Stop playback first");
            }
            let u = unit(app);
            let (t, b) = (app.cur_track, bar(app));
            let e = app.song.tracks[t].measures[b].events[i].clone();
            let ns = match c {
                '<' | '>' => e.start + step as Tick,
                ']' | '}' | '[' | '{' => (e.start + 4 * u * step.signum() as Tick).div_euclid(u) * u,
                _ => e.start + u * step as Tick,
            }
            .clamp(0, bar_len(app) - 1);
            // It can't land on an event of the same class and type.
            let same = ed::class_events(track(app), b, e.kind.class(), Some(e.kind.type_key()));
            if ns == e.start || same.iter().any(|&(j, s)| j != i && s == ns) {
                return;
            }
            if app.edit.pending.is_none() {
                app.checkpoint();
                app.edit.pending = Some((track(app).clone(), b, app.edit.t, app.edit.pitch, app.edit.sel));
            }
            if let Some(ev) = ed::delete_event(&mut app.song.tracks[t], b, i) {
                let ts = bar_ts(app);
                ed::put_event(&mut app.song.tracks[t], b, ns, ev.kind, ts);
                app.edit.t = ns;
            }
            app.sync();
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(pitch_label(60, 0), "C  ");
        assert_eq!(pitch_label(61, 0), "▓▓ ");
        assert_eq!(pitch_label(77, 1), "f  ");
        assert_eq!(pitch_label(78, 1), "f# ");
        assert_eq!(pitch_label(63, 2), "E- ");
        assert_eq!(pitch_label(72, 2), "C  ");
        assert_eq!(pitch_label(78, 3), "78 ");
    }

    #[test]
    fn start_and_length_step_on_the_grid() {
        // Captured from SpG 4.11 (16th = 48 clicks): Start 5 -3 (189) + → 5 0, + → 6 0,
        // - → 5 0; ] → +4 units; > → one click.
        assert_eq!(step_on_grid(189, 48, 1, 0), 192);
        assert_eq!(step_on_grid(192, 48, 1, 0), 240);
        assert_eq!(step_on_grid(240, 48, -1, 0), 192);
        assert_eq!(step_on_grid(189, 48, -1, 0), 144);
        assert_eq!(step_on_grid(96, 48, 4, 0), 288);
        assert_eq!(step_on_grid(288, 48, -4, 0), 96);
        assert_eq!(step_on_grid(96, 48, 0, 1), 97);
        // Length 3 -4 (140) + → 3 0 (144).
        assert_eq!(step_on_grid(140, 48, 1, 0), 144);
    }

    #[test]
    fn units_clicks() {
        assert_eq!(parse_uc("6:+8", 48), Some(5 * 48 + 8));
        assert_eq!(parse_uc("10:-11", 48), Some(9 * 48 - 11));
        // Original Note Edit: start 189 -> "5 - 3", length 140 -> "3 - 4" (16th units).
        assert_eq!(uc_parts(189, 48, true), (5, -3));
        assert_eq!(uc_parts(140, 48, false), (3, -4));
    }
}

// ---------------------------------------------------------------- mouse (manual pp. 32–34, 76)

/// Grid cell under a screen position: (clicks into the bar, pitch).
pub fn mouse_cell(app: &App, x: u16, y: u16) -> Option<(Tick, u8)> {
    let (_, y0) = layout(app);
    let rows = grid_rows(app, term_h()) as u16;
    let (cc, ncols) = columns(app, bar(app));
    if y < y0 || y >= y0 + rows || x < 5 || x >= 5 + ncols as u16 {
        return None;
    }
    let pitch = app.edit.low as usize + (rows - 1 - (y - y0)) as usize;
    (pitch <= 127).then_some(((x - 5) as Tick * cc, pitch as u8))
}

/// Click: move the cursor there (and highlight the note under it).
pub fn mouse_click(app: &mut App, x: u16, y: u16) {
    if let Some((t, p)) = mouse_cell(app, x, y) {
        commit_pending(app);
        set_cursor(app, t, p);
    }
}

/// Double-click: delete the highlighted note, or insert one on an empty spot.
pub fn mouse_double(app: &mut App, x: u16, y: u16) {
    if mouse_cell(app, x, y).is_none() {
        return;
    }
    mouse_click(app, x, y);
    if app.edit.sel.is_some() {
        delete_here(app);
    } else {
        insert_here(app, None);
    }
}

/// Drag with the left button moves the highlighted note; with the right button
/// left/right changes its length.
pub fn mouse_drag(app: &mut App, x: u16, y: u16, right: bool) {
    let Some((t, p)) = mouse_cell(app, x, y) else { return };
    let Some((start, pitch, _, _, dur)) = sel_note(app) else { return };
    let (cc, _) = columns(app, bar(app));
    let (ns, np, nd) = if right { (start, pitch, (t + cc - start).max(1)) } else { (t, p, dur) };
    if (ns, np, nd) == (start, pitch, dur) {
        return;
    }
    if app.edit.pending.is_none() {
        app.checkpoint();
        app.edit.pending = Some((track(app).clone(), bar(app), app.edit.t, app.edit.pitch, app.edit.sel));
    }
    let (tr, b, i) = (app.cur_track, bar(app), app.edit.sel.unwrap());
    let pq = ppq(app);
    if let Some((nb, ni)) = ed::modify_note(&mut app.song.tracks[tr], pq, b, i, np, ns, nd) {
        app.view.bar = nb;
        app.edit.sel = Some(ni);
        app.edit.pitch = np;
        app.edit.t = app.song.tracks[tr].measures[nb].events[ni].start;
    }
    app.sync();
}

pub fn mouse_up(app: &mut App) {
    commit_pending(app);
}
