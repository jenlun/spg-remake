//! Transforms windows, Key Signature window, Super-Quantize window (manual pp. 95–127).
//!
//! Flow: X in View → pick a transform → select a range in View (R reset, K keep,
//! S/E start/end offsets) → [Enter] → answer prompts → transform runs.

use crate::app::{App, WindowId};
use crate::theme::f;
use crate::ui::Painter;
use crate::view::{SelOp, Selection};
use crossterm::event::{KeyCode, KeyEvent};
use spg_core::model::{EventClass, KeySig, Mode};
use spg_core::time::{fmt_quarters_clicks, parse_note, parse_quarters_clicks, Unit, FLAT_NAMES, SHARP_NAMES};
use spg_core::transforms::{apply, EvSel, Rng, SuperQuant, XRange, Xf};
use spg_core::Tick;

#[derive(Default)]
pub struct XformState {
    /// 0 = Normal, 1 = MIDI/Tempo.
    pub page: usize,
    pub col: usize,
    pub row: usize,
    /// Transform chosen, waiting for a range.
    pub chosen: Option<XfId>,
    /// Range offsets (quarters:clicks into first / last bar); persist between transforms.
    pub start: Option<Tick>,
    pub end: Option<Tick>,
    pub last_range: Option<XRange>,
    /// The transform whose questions are being asked (its name titles the menu box).
    pub running: Option<XfId>,
    /// The Super Quantize window has been set up (opened) this session.
    pub sq_ready: bool,
    /// Key signature window: column (0 roots, 1 modes) and highlighted rows.
    pub ks_col: usize,
    pub ks_root: usize,
    pub ks_mode: usize,
    pub ks_flats: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XfId {
    Quantize,
    SuperQuant,
    QuantDur,
    SetDur,
    AdjustDur,
    Retrograde,
    Offset,
    CompEx,
    Transpose,
    HarmXsp,
    Inversion,
    HarmInv,
    MapPitch,
    VelSet,
    VelAdjust,
    Crescendo,
    SetNoteOff,
    AdjustNoteOff,
    VelCompEx,
    SplitPitch,
    SplitQuant,
    SplitVel,
    SplitDur,
    SplitMod,
    RandPitch,
    RandStart,
    RandVel,
    RandDur,
    Merge,
    TrackReBar,
    RangeReBar,
    MRetrograde,
    MOffset,
    MCompEx,
    MScale,
    MShift,
    MInvert,
    MMap,
    MapPrograms,
    Fill,
    MCrescendo,
    Thin,
    ElimDupes,
    Accelerando,
    TScale,
    TShift,
    TThin,
    TElimDupes,
    TapTempo,
}

use XfId::*;

type Col = (&'static str, &'static [(&'static str, XfId, &'static str)]);

pub const NORMAL: [Col; 5] = [
    (
        "TIME",
        &[
            ("Quantize", Quantize, "Quantize note starts."),
            ("Super-Quant", SuperQuant, "Enhanced quantization feature."),
            ("Quant-Dur", QuantDur, "Quantize note durations."),
            ("Set-Dur", SetDur, "Set length of all notes to a new value."),
            ("Adjust-Dur", AdjustDur, "Make notes longer or shorter than their present value."),
            ("Retrograde", Retrograde, "Reverse order, and rhythm, of notes."),
            ("Offset", Offset, "Slip notes and midi controllers in time."),
            ("CompEx", CompEx, "Compress or expand time between notes."),
        ],
    ),
    (
        "PITCH",
        &[
            ("Transpose", Transpose, "Transpose note pitches."),
            ("Harmonic-Xsp", HarmXsp, "Transpose, but keep pitches in the current key.  Use ksig window to set key."),
            ("Inversion", Inversion, "Invert note pitches chromatically."),
            ("Harmonic-Inv", HarmInv, "Invert note pitches, but keep them in key.  Use ksig window to set key."),
            ("Map", MapPitch, "Change all notes of a certain pitch to a new pitch."),
        ],
    ),
    (
        "VELOCITY",
        &[
            ("Set", VelSet, "Set note-on velocity of all notes to a new value."),
            ("Adjust", VelAdjust, "Move all note-on velocities up or down."),
            ("Crescendo", Crescendo, "Change velocity so it goes smoothly from one value to another."),
            ("Set-NoteOff", SetNoteOff, "Set note-off velocity of all notes to a new value."),
            ("Adjust-NoteOff", AdjustNoteOff, "Move all note-off velocities up or down."),
            ("CompEx", VelCompEx, "Compress or Expand Note-on velocities."),
        ],
    ),
    (
        "SPLIT",
        &[
            ("Pitch", SplitPitch, "Take all pitches within certain range, and put them in a new track."),
            ("Quantize", SplitQuant, "Split tracks based on quantization."),
            ("Velocity", SplitVel, "Take all velocities within certain range, and put them in a new track."),
            ("Duration", SplitDur, "Split tracks based on note duration."),
            ("Modulus", SplitMod, "Split tracks based on note modulus (every x notes)."),
        ],
    ),
    (
        "RANDOM/MISC",
        &[
            ("Pitch", RandPitch, "Randomize pitches harmonically."),
            ("Start Time", RandStart, "Randomize start times of notes."),
            ("Velocity", RandVel, "Randomize velocities."),
            ("Duration", RandDur, "Randomize durations."),
            ("Merge", Merge, "Merge the contents of two tracks together."),
            ("Track ReBar", TrackReBar, "Adjust the time signature of a track to match another track."),
            ("Range ReBar", RangeReBar, "Change the time signature of a selected range of bars."),
        ],
    ),
];

pub const MIDITEMPO: [Col; 4] = [
    (
        "TIME",
        &[
            ("Retrograde", MRetrograde, "Reverse order of MIDI events."),
            ("Offset", MOffset, "Slip MIDI events in time."),
            ("CompEx", MCompEx, "Compress or expand time between MIDI events."),
        ],
    ),
    (
        "VALUE",
        &[
            ("Scale", MScale, "Compress or expand MIDI event values."),
            ("Shift", MShift, "Increase or decrease MIDI event values."),
            ("Invert", MInvert, "Invert MIDI event values."),
            ("Map", MMap, "Change one type of MIDI event to another."),
            ("Map-Programs", MapPrograms, "Change one program to another."),
        ],
    ),
    (
        "INS/DEL",
        &[
            ("Fill", Fill, "Insert continuous MIDI events."),
            ("Crescendo", MCrescendo, "Fill Controller #7 (volume)."),
            ("Thin", Thin, "Limit the density of MIDI events."),
            ("Elim-Dupes", ElimDupes, "Eliminate successive MIDI events with equal values."),
        ],
    ),
    (
        "TEMPO",
        &[
            ("Accelerando", Accelerando, "Change tempos smoothly from one point to another."),
            ("Scale", TScale, "Speed up or slow down a range of bars by changing their tempos."),
            ("Shift", TShift, "Increase or decrease tempo event values."),
            ("Thin", TThin, "Limit the density of Tempo events."),
            ("Elim-Dupes", TElimDupes, "Eliminate successive tempo events with equal values."),
            ("Tap-Tempo", TapTempo, "Re-meter and generate tempo map."),
        ],
    ),
];

fn page(app: &App) -> &'static [Col] {
    if app.xform.page == 0 {
        &NORMAL
    } else {
        &MIDITEMPO
    }
}

fn current(app: &App) -> Option<(&'static str, XfId, &'static str)> {
    let cols = page(app);
    cols.get(app.xform.col).and_then(|c| c.1.get(app.xform.row)).copied()
}

pub fn name_of(id: XfId) -> &'static str {
    NORMAL.iter().chain(MIDITEMPO.iter()).flat_map(|c| c.1.iter()).find(|x| x.1 == id).map(|x| x.0).unwrap_or("?")
}

// ---------------------------------------------------------------- window

pub fn draw(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 2..74, y = 4..17.
    let cols = page(app);
    let (x0, y0, w, h) = (2u16, 4u16, 73u16, 14u16);
    let title = if app.xform.page == 0 { " NORMAL TRANSFORMS " } else { "MIDI/TEMPO TRANSFORMS" };
    p.window(x0, y0, w, h, title);
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let xs = [4u16, 17, 32, 49, 61];
    for (ci, (head, items)) in cols.iter().enumerate() {
        let x = xs[ci];
        p.put(x, y0 + 2, head, lab);
        for (ri, (name, ..)) in items.iter().enumerate() {
            let st = if ci == app.xform.col && ri == app.xform.row { p.st(f::SEL_TEXT) } else { text };
            p.put(x, y0 + 4 + ri as u16, name, st);
        }
    }
    let hint = if app.xform.page == 0 { "(PgDn for MIDI/Tempo Transforms)" } else { "(PgUp for Normal Transforms)" };
    let inner = w - 2;
    p.put(x0 + 1 + (inner + 1 - hint.len() as u16) / 2, y0 + 12, hint, text);
    let desc = current(app).map(|c| c.2).unwrap_or("");
    p.screen_menu("Transforms Menu", "KEYSIG  SUPER_QUANTIZE", desc);
}

pub fn open(app: &mut App) {
    app.window = Some(WindowId::Xforms);
}

pub fn key(app: &mut App, k: KeyEvent) {
    let ncols = page(app).len();
    let clamp_row = |app: &mut App| {
        let n = page(app)[app.xform.col].1.len();
        app.xform.row = app.xform.row.min(n - 1);
    };
    match k.code {
        KeyCode::Esc => app.window = None,
        KeyCode::PageDown => {
            app.xform.page = 1;
            app.xform.col = app.xform.col.min(3);
            clamp_row(app);
        }
        KeyCode::PageUp => {
            app.xform.page = 0;
            clamp_row(app);
        }
        KeyCode::Left => {
            app.xform.col = (app.xform.col + ncols - 1) % ncols;
            clamp_row(app);
        }
        KeyCode::Right => {
            app.xform.col = (app.xform.col + 1) % ncols;
            clamp_row(app);
        }
        KeyCode::Up => {
            let n = page(app)[app.xform.col].1.len();
            app.xform.row = (app.xform.row + n - 1) % n;
        }
        KeyCode::Down => {
            let n = page(app)[app.xform.col].1.len();
            app.xform.row = (app.xform.row + 1) % n;
        }
        KeyCode::Enter => {
            if let Some((_, id, _)) = current(app) {
                app.window = None;
                app.xform.chosen = Some(id);
                if id == TrackReBar {
                    // No range: the whole current track (original 4.11).
                    let t = app.cur_track;
                    let n = app.song.tracks[t].measures.len().max(1);
                    return run_on_range(app, spg_core::measures::Rect { t0: t, t1: t, b0: 0, b1: n - 1 });
                }
                // Splits and Merge work on one track (bars only); Range ReBar takes a block range.
                let single = matches!(id, SplitPitch | SplitQuant | SplitVel | SplitDur | SplitMod | Merge);
                app.view.sel = Some(Selection { op: if single { SelOp::XformSingle } else { SelOp::Xform }, anchor: (app.cur_track, app.view.bar), source: None, typed: None });
            }
        }
        KeyCode::Char('k') | KeyCode::Char('K') => app.window = Some(WindowId::KeySig),
        KeyCode::Char('s') | KeyCode::Char('S') => {
            app.xform.sq_ready = true;
            app.window = Some(WindowId::SuperQuant)
        }
        _ => {}
    }
}

/// S / E in range selection: start / end inside the first / last bar, typed as 1-based
/// quarters:clicks ("1:1" is the bar's first click, "4:192" the last click of beat 4;
/// manual p.97, wording from 4.11).
pub fn ask_offset(app: &mut App, start: bool) {
    let ppq = app.song.ppq as Tick;
    // Stored 0-based; the end is exclusive.
    let cur = if start { app.xform.start.unwrap_or(0) } else { app.xform.end.unwrap_or(4 * ppq) - 1 };
    let text = if start { "Enter start time : " } else { "Enter end time : " };
    app.ask_text(text, &format!("{}:{}", cur / ppq + 1, cur % ppq + 1), 9, move |a, s| {
        let ppq = a.song.ppq as Tick;
        let v = s.split_once(':').and_then(|(q, c)| Some((q.trim().parse::<Tick>().ok()?, c.trim().parse::<Tick>().ok()?)));
        match v {
            Some((q, c)) if q >= 1 && (1..=ppq).contains(&c) => {
                let t = (q - 1) * ppq + (c - 1);
                if start {
                    a.xform.start = (t > 0).then_some(t);
                } else {
                    a.xform.end = Some(t + 1);
                }
            }
            _ => a.msg(format!("Format is quarters:clicks.  {ppq} clicks = 1 quarter note.")),
        }
    });
    app.hint(format!("Format is quarters:clicks.  {ppq} clicks = 1 quarter note."));
}

/// The range line's times: "1:1:1" (bar:beat:click) and "last click of 1" (original 4.11).
pub fn range_times(app: &App, r: spg_core::measures::Rect) -> (String, String) {
    let ppq = app.song.ppq as Tick;
    let at = |bar: usize, off: Tick| format!("{}:{}:{}", bar + 1, off / ppq + 1, off % ppq + 1);
    let start = at(r.b0, app.xform.start.unwrap_or(0));
    let end = match app.xform.end {
        Some(e) => at(r.b1, e - 1),
        None => format!("last click of {}", r.b1 + 1),
    };
    (start, end)
}


// ---------------------------------------------------------------- prompt chain
//
// Wording, defaults and ranges from the original 4.11 (captured in DOSBox; the texts
// are also in its SPG_411.OV1 overlay).

#[derive(Clone)]
enum P {
    /// "Enter {name}:" with the range on the second line; out of range: "Re-enter {name}:".
    Num(&'static str, i64, i64, i64),
    /// Same, with the range of the chosen MIDI event's values (the value before it).
    ClassNum(&'static str, i64),
    /// "amount to shift events": ± the span of the chosen MIDI event's values.
    ClassShift,
    /// Full prompt text and default (quarters:clicks).
    Qc(&'static str, Tick),
    Note(&'static str, u8),
    /// "Enter fractional scaling value (n/n) :", typed as n then /n.
    Ratio,
    /// The question without "? (y/n)".
    YesNo(&'static str),
    Unit,
    /// Prompt text, offer M-All.
    Class(&'static str, bool),
    /// Prompt text, track must be empty.
    Track(&'static str, bool),
    Ts,
    /// Octaves, semitones and ↑ Up / ↓ Down on one line.
    Transpose,
}

#[derive(Clone, Copy, Debug)]
enum V {
    N(i64),
    T(Tick),
    R(u32, u32),
    B(bool),
    U(Unit),
    S(EvSel),
    Ts(spg_core::TimeSig),
}

type Done = Box<dyn FnOnce(&mut App, Vec<V>)>;
type NumFn = Box<dyn FnOnce(&mut App, i64)>;

/// The original's number prompt: "Enter %s: " / "Re-enter %s: " (Value out of range.).
fn ask_num(app: &mut App, name: &'static str, lo: i64, hi: i64, def: i64, memo: String, retry: bool, f: NumFn) {
    let text = if retry { format!("Re-enter {name}:") } else { format!("Enter {name}:") };
    let m = memo.clone();
    app.ask_number(text, &memo, def, -99999, 99999, move |a, n| {
        if n < lo || n > hi {
            ask_num(a, name, lo, hi, def, m, true, f)
        } else {
            f(a, n)
        }
    });
    if retry {
        app.hint("Value out of range.");
    } else {
        app.hint(format!("Enter a number from {lo} to {hi}.  Press ESC to CANCEL."));
    }
}

/// "Enter fractional scaling value (n/n) : n", then "… : n/n".
fn ask_ratio(app: &mut App, key: String, f: Box<dyn FnOnce(&mut App, u32, u32)>) {
    const T: &str = "Enter fractional scaling value (n/n) : ";
    const H: &str = "Express ratio of new to original for compression/expansion.  ESC to leave.";
    let (n0, o0) = app.memos.get(&key).and_then(|s| s.split_once('/').map(|(a, b)| (a.to_string(), b.to_string()))).unwrap_or(("1".into(), "1".into()));
    app.ask_number(T, "", n0.parse().unwrap_or(1), 1, 4000, move |a, n| {
        a.ask_number(format!("{T}{n}/"), "", o0.parse().unwrap_or(1), 1, 4000, move |a, o| {
            a.memos.insert(key, format!("{n}/{o}"));
            f(a, n as u32, o as u32)
        });
        a.hint(H);
    });
    app.hint(H);
}

/// Value range of a MIDI event selection (for its value prompts).
fn sel_range(s: Option<&V>) -> (i64, i64) {
    match s {
        Some(V::S(sel)) if !sel.all => {
            let (lo, hi) = sel.class.value_range();
            (lo as i64, hi as i64)
        }
        _ => (0, 127),
    }
}

fn chain(app: &mut App, tag: &'static str, mut params: Vec<P>, mut vals: Vec<V>, done: Done) {
    if params.is_empty() {
        return done(app, vals);
    }
    let p = params.remove(0);
    let memo = move |label: &str| format!("{tag}:{label}");
    macro_rules! next {
        ($a:expr, $v:expr) => {{
            vals.push($v);
            chain($a, tag, params, vals, done)
        }};
    }
    let ppq = app.song.ppq;
    match p {
        P::Num(name, lo, hi, def) => ask_num(app, name, lo, hi, def, memo(name), false, Box::new(move |a, n| next!(a, V::N(n)))),
        P::ClassNum(name, def) => {
            let (lo, hi) = sel_range(vals.last());
            ask_num(app, name, lo, hi, def.clamp(lo, hi), memo(name), false, Box::new(move |a, n| next!(a, V::N(n))))
        }
        P::ClassShift => {
            let (lo, hi) = sel_range(vals.last());
            let span = hi - lo;
            ask_num(app, "amount to shift events", -span, span, 0, memo("shift"), false, Box::new(move |a, n| next!(a, V::N(n))))
        }
        P::Qc(text, def) => {
            let key = memo(text);
            let init = app.memos.get(&key).cloned().unwrap_or_else(|| fmt_signed_qc(def, ppq));
            app.ask_text(text, &init, 10, move |a, s| match parse_quarters_clicks(&s, a.song.ppq) {
                Some(v) => {
                    a.memos.insert(key, s.trim().to_string());
                    next!(a, V::T(v))
                }
                None => a.msg(format!("Format is quarters:clicks.  {} clicks = 1 quarter note.", a.song.ppq)),
            });
            app.hint(format!("Format is quarters:clicks.  {ppq} clicks = 1 quarter note."));
        }
        P::Note(text, def) => {
            let key = memo(text);
            // "C  5", "G 10": the octave right-aligned in two columns.
            let init = app.memos.get(&key).cloned().unwrap_or_else(|| format!("{:<2}{:>2}", SHARP_NAMES[def as usize % 12], spg_core::time::note_octave(def)));
            app.ask_text(text, &init, 6, move |a, s| match parse_note(&s) {
                Some(n) => {
                    a.memos.insert(key, s.trim().to_string());
                    next!(a, V::N(n as i64))
                }
                None => a.msg(" Format is pitch, octave"),
            });
            app.hint(" Format is pitch, octave");
        }
        P::Ratio => ask_ratio(app, memo("ratio"), Box::new(move |a, n, o| next!(a, V::R(n, o)))),
        P::YesNo(q) => {
            app.ask_choice(format!("{q}? (y/n)"), &["Yes", "No"], move |a, i| next!(a, V::B(i == 0)));
            app.hint("Press 'Y', 'N', Esc or Enter");
            app.on_bad("Please enter 'Y' or 'N'");
        }
        P::Unit => {
            let cur = app.cfg.units;
            crate::edit::units_prompt(app, cur, move |a, u| next!(a, V::U(u)));
        }
        P::Class(text, all) => {
            const CLASSES: [EventClass; 5] = [EventClass::Bender, EventClass::KeyAftertouch, EventClass::Controller, EventClass::Program, EventClass::Aftertouch];
            let mut names = vec!["Bender", "Key Aftertouch", "Controller", "Program change", "Aftertouch"];
            if all {
                names.push("M-All");
            }
            let line2 = names.join(", ");
            app.ask_choice(text, &names, move |a, i| {
                if i == 5 {
                    return next!(a, V::S(EvSel { class: EventClass::Controller, ctl: 0, all: true }));
                }
                let class = CLASSES[i];
                if class == EventClass::Controller {
                    let key = format!("{tag}:ctl");
                    let def = a.memos.get(&key).and_then(|s| s.parse().ok()).unwrap_or(0);
                    a.ask_number("Enter controller number to use:", &key, def, 0, 127, move |a, n| next!(a, V::S(EvSel::new(class, n as u8))));
                    a.hint("Press Esc to cancel");
                } else {
                    next!(a, V::S(EvSel::new(class, 0)))
                }
            });
            app.select(2);
            app.hint(line2);
        }
        P::Track(text, empty) => {
            let def = app.cur_track as i64 + 1;
            ask_track(app, text, def, empty, false, Box::new(move |a, t| next!(a, V::N(t))));
        }
        P::Ts => {
            // Starts at 4/4 whatever the song's meter (original 4.11); then the last answer.
            app.ask_number("Enter time signature (n/n) : ", &memo("tsn"), 4, 1, 99, move |a, n| {
                a.ask_number(format!("Enter time signature (n/n) : {n}/"), &memo("tsd"), 4, 1, 64, move |a, d| {
                    match crate::view::parse_ts(&format!("{n}/{d}"), a.song.ppq) {
                        Some(ts) => next!(a, V::Ts(ts)),
                        None => a.msg("Invalid time signature"),
                    }
                });
                a.hint("Press ◄─┘ to use current value, or press ESC to leave");
            });
            app.hint("Press ◄─┘ to use current value, or ESC to leave.");
        }
        P::Transpose => {
            const T: &str = "Number of octaves to transpose :";
            const H: &str = "Press ESC to avoid making a change";
            // A typed value leaves one more space after it than the default does (4.11).
            let def = move |a: &App, k: &str| a.memos.get(&memo(k)).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
            let d_oct = def(app, "oct");
            app.ask_number(T, &memo("oct"), 0, 0, 10, move |a, o| {
                let t2 = format!("{T}  {o}{} semitones :", if o != d_oct { " " } else { "" });
                let d_semi = def(a, "semi");
                a.ask_number(t2.clone(), &memo("semi"), 0, 0, 11, move |a, st| {
                    let gap = if st != d_semi { "     " } else { "    " };
                    a.ask_choice(format!("{t2}  {st}{gap}↑ Up or ↓ Down :"), &["Up", "Down"], move |a, i| {
                        let semis = o * 12 + st;
                        next!(a, V::N(if i == 0 { semis } else { -semis }))
                    });
                    a.hotkeys(&[('↑', false), ('↓', false)]);
                    if let Some(p) = a.prompt.as_mut() {
                        p.quiet = true;
                    }
                    a.hint(H);
                });
                a.hint(H);
            });
            app.hint(H);
        }
    }
}

/// "Enter destination track for split 1"; a track with notes: "Please re-enter
/// destination track :" / "Track must be empty." (original 4.11).
fn ask_track(app: &mut App, text: &'static str, def: i64, empty: bool, retry: bool, f: NumFn) {
    let n = app.song.tracks.len() as i64;
    let t = if retry { "Please re-enter destination track :".to_string() } else { text.to_string() };
    app.ask_number(t, "", def, 1, n, move |a, v| {
        let t = (v - 1) as usize;
        if empty && a.song.tracks[t].is_recorded() {
            return ask_track(a, text, v, empty, true, f);
        }
        f(a, t as i64)
    });
    app.hint(if retry { "Track must be empty." } else { "Press ESC to avoid making a change" });
}

fn fmt_signed_qc(v: Tick, ppq: u16) -> String {
    let s = fmt_quarters_clicks(v.abs(), ppq);
    if v < 0 {
        format!("-{s}")
    } else {
        s
    }
}

fn params(id: XfId, app: &App) -> Vec<P> {
    let q = app.song.ppq as Tick;
    match id {
        Quantize | QuantDur => vec![P::Unit, P::Num("percent correction", 10, 100, 100)],
        SuperQuant => vec![],
        SetDur => vec![P::Qc("Enter new note duration:", q / 4)],
        AdjustDur => vec![P::Qc("Enter change in duration:", 0)],
        Retrograde => vec![P::YesNo("Do you want to reverse the start times only")],
        Offset => vec![P::Qc("Enter amount to delay events : ", 0), P::YesNo("Do you want to offset the midi too")],
        CompEx => vec![P::Ratio, P::YesNo("Do you want to compex the note durations"), P::YesNo("Do you want to compex the midi too")],
        Transpose | HarmXsp => vec![P::Transpose],
        Inversion => vec![P::Note("Enter pitch axis for inversion", 60)],
        HarmInv => vec![P::Note("Enter pitch axis for harmonic inversion", 60)],
        MapPitch => vec![P::Note("Enter pitch to map from.", 60), P::Note("Enter pitch to map to", 60)],
        VelSet => vec![P::Num("note-on velocity", 1, 127, 64)],
        VelAdjust => vec![P::Num("change in note-on velocity", -126, 127, 0)],
        Crescendo => vec![P::Num("start velocity", -127, 127, 1), P::Num("end velocity", -127, 127, 1), P::YesNo("Do you want to keep the relative velocities")],
        SetNoteOff => vec![P::Num("release velocity", 0, 127, 64)],
        AdjustNoteOff => vec![P::Num("change in release velocity", -127, 127, 0)],
        VelCompEx => vec![P::Ratio],
        SplitPitch => vec![SPLIT_DEST, P::Note("Enter LOW pitch cutoff", 60), P::Note("Enter HIGH pitch cutoff", 127)],
        SplitQuant => vec![SPLIT_DEST, P::Unit, P::Num("percentage tolerance", 0, 50, 0)],
        SplitVel => vec![SPLIT_DEST, P::Num("LOW cutoff velocity", 1, 127, 1), P::Num("HIGH cutoff velocity", 1, 127, 127)],
        SplitDur => vec![SPLIT_DEST, P::Qc("Enter cutoff duration:", q / 4)],
        SplitMod => vec![SPLIT_DEST, P::Num("first note", 1, 32000, 1), P::Num("modulus", 1, 32000, 1)],
        RandPitch | RandVel | RandDur | RandStart => vec![P::Num("degree of randomness", 1, 100, 10)],
        Merge => vec![P::Track("Enter source track for merge", false)],
        TrackReBar => vec![P::Track("Enter time signature source track", false)],
        RangeReBar => vec![P::Ts],
        MRetrograde => vec![P::Class("MIDI event to retrograde : ", true)],
        MInvert => vec![P::Class("MIDI event to invert : ", true)],
        ElimDupes => vec![P::Class("Eliminate duplicates of which MIDI event : ", false)],
        MOffset => vec![P::Class("MIDI event to offset : ", true), P::Qc("Enter amount to delay events : ", 0)],
        MCompEx => vec![P::Class("MIDI event to compex : ", true), P::Ratio],
        MScale => vec![P::Class("MIDI event to scale : ", true), P::Ratio],
        MShift => vec![P::Class("MIDI event to shift : ", true), P::ClassShift],
        MMap => vec![P::Class("MIDI event to map from : ", false), P::Class("MIDI event to map to : ", false)],
        MapPrograms => vec![P::Num("program number to remap", 0, 127, 0), P::Num("program number to map to", 0, 127, 0)],
        Fill => vec![
            P::Class("MIDI event to fill : ", false),
            P::ClassNum("starting value", 0),
            P::ClassNum("ending value", 0),
            P::Num("number of events per beat to insert", 1, 192, 8),
            P::Num("curvature value (+/- 100)", -100, 100, 0),
        ],
        MCrescendo => vec![P::Num("start volume", 0, 127, 64), P::Num("end volume", 0, 127, 64)],
        Thin => vec![P::Class("MIDI event to thin : ", true), P::Num("maximum number of events per beat", 0, 192, 8)],
        Accelerando => vec![
            P::Num("starting value", 16, 255, 120),
            P::Num("ending value", 16, 255, 120),
            P::Num("number of tempos per beat to insert", 1, 192, 8),
            P::Num("curvature value (+/- 100)", -100, 100, 0),
        ],
        TScale => vec![P::Ratio],
        TShift => vec![P::Num("amount to shift events", -239, 239, 0)],
        TThin => vec![P::Num("maximum number of tempos per beat", 0, 192, 8)],
        TElimDupes => vec![],
        TapTempo => vec![P::Track("Enter tap reference track", false)],
    }
}

const SPLIT_DEST: P = P::Track("Enter destination track for split", true);

fn build(id: XfId, v: &[V], app: &App) -> Option<Xf> {
    let n = |i: usize| match v.get(i) {
        Some(V::N(x)) => *x,
        _ => 0,
    };
    let t = |i: usize| match v.get(i) {
        Some(V::T(x)) => *x,
        _ => 0,
    };
    let b = |i: usize| matches!(v.get(i), Some(V::B(true)));
    let r = |i: usize| match v.get(i) {
        Some(V::R(a, b)) => (*a, *b),
        _ => (1, 1),
    };
    let u = |i: usize| match v.get(i) {
        Some(V::U(x)) => x.clicks(app.song.ppq),
        _ => app.song.ppq as Tick / 4,
    };
    let s = |i: usize| match v.get(i) {
        Some(V::S(x)) => *x,
        _ => EvSel::new(EventClass::Controller, 7),
    };
    let tempo = EvSel::new(EventClass::Tempo, 0);
    let pct = |x: i64| x.clamp(0, 100) as u8;
    Some(match id {
        Quantize => Xf::Quantize { unit: u(0), pct: pct(n(1)) },
        SuperQuant => Xf::SuperQuantize(app.cfg.super_quant),
        QuantDur => Xf::QuantDur { unit: u(0), pct: pct(n(1)) },
        SetDur => Xf::SetDur(t(0).abs()),
        AdjustDur => Xf::AdjustDur(t(0)),
        Retrograde => Xf::Retrograde { start_only: b(0) },
        Offset => Xf::Offset { amount: t(0), midi_too: b(1) },
        CompEx => Xf::CompEx { n: r(0).0, o: r(0).1, durs: b(1), midi: b(2) },
        Transpose | HarmXsp => {
            let semis = n(0) as i32;
            if id == Transpose {
                Xf::Transpose(semis)
            } else {
                Xf::HarmXsp(semis)
            }
        }
        Inversion => Xf::Inversion(n(0) as u8),
        HarmInv => Xf::HarmInv(n(0) as u8),
        MapPitch => Xf::MapPitch { from: n(0) as u8, to: n(1) as u8 },
        VelSet => Xf::VelSet(n(0) as u8),
        VelAdjust => Xf::VelAdjust(n(0) as i32),
        Crescendo => Xf::Crescendo { start: n(0) as i32, end: n(1) as i32, relative: b(2) },
        SetNoteOff => Xf::OffSet(n(0) as u8),
        AdjustNoteOff => Xf::OffAdjust(n(0) as i32),
        VelCompEx => Xf::VelCompEx { n: r(0).0, o: r(0).1 },
        SplitPitch => Xf::SplitPitch { dest: n(0) as usize, lo: n(1) as u8, hi: n(2) as u8 },
        SplitQuant => Xf::SplitQuant { dest: n(0) as usize, unit: u(1), tol: pct(n(2)) },
        SplitVel => Xf::SplitVel { dest: n(0) as usize, lo: n(1) as u8, hi: n(2) as u8 },
        SplitDur => Xf::SplitDur { dest: n(0) as usize, cutoff: t(1).abs() },
        SplitMod => Xf::SplitMod { dest: n(0) as usize, first: n(1) as usize, n: n(2) as usize },
        RandPitch => Xf::RandPitch(pct(n(0))),
        RandVel => Xf::RandVel(pct(n(0))),
        RandDur => Xf::RandDur(pct(n(0))),
        // 4.11 asks only the degree (the manual's second Start Time prompt is gone).
        RandStart => Xf::RandStart { degree: pct(n(0)), max: app.song.ppq as Tick / 8 },
        Merge => Xf::Merge { source: n(0) as usize },
        TrackReBar => Xf::TrackReBar { source: n(0) as usize },
        RangeReBar => match v.first() {
            Some(V::Ts(ts)) => Xf::RangeReBar(*ts),
            _ => return None,
        },
        MRetrograde => Xf::MRetrograde(s(0)),
        MOffset => Xf::MOffset(s(0), t(1)),
        MCompEx => Xf::MCompEx(s(0), r(1).0, r(1).1),
        MScale => Xf::MScale(s(0), r(1).0, r(1).1),
        MShift => Xf::MShift(s(0), n(1) as i32),
        MInvert => Xf::MInvert(s(0)),
        MMap => Xf::MMap { from: s(0), to: s(1) },
        MapPrograms => Xf::MapPrograms { from: n(0) as u8, to: n(1) as u8 },
        Fill => Xf::Fill { sel: s(0), start: n(1) as i32, end: n(2) as i32, per_beat: n(3) as u32, curve: n(4) as i32 },
        MCrescendo => Xf::Fill { sel: EvSel::new(EventClass::Controller, 7), start: n(0) as i32, end: n(1) as i32, per_beat: 8, curve: 0 },
        Thin => Xf::Thin(s(0), n(1) as u32),
        ElimDupes => Xf::ElimDupes(s(0)),
        Accelerando => Xf::Fill { sel: tempo, start: n(0) as i32, end: n(1) as i32, per_beat: n(2) as u32, curve: n(3) as i32 },
        TScale => Xf::MScale(tempo, r(0).0, r(0).1),
        TShift => Xf::MShift(tempo, n(0) as i32),
        TThin => Xf::Thin(tempo, n(0) as u32),
        TElimDupes => Xf::ElimDupes(tempo),
        TapTempo => Xf::TapTempo { reference: n(0) as usize },
    })
}

/// Called when the range is accepted in the View screen.
pub fn run_on_range(app: &mut App, rect: spg_core::measures::Rect) {
    let Some(id) = app.xform.chosen else { return };
    if app.is_running() {
        return app.msg("Stop playback first");
    }
    if id == SuperQuant && !app.xform.sq_ready {
        // The range stays up with the message (original 4.11).
        return app.msg("Quantize parameters not set up in SUPER-QUANTIZE window.");
    }
    app.xform.chosen = None;
    app.xform.running = Some(id);
    let r = XRange { t0: rect.t0, t1: rect.t1, b0: rect.b0, b1: rect.b1, start: app.xform.start, end: app.xform.end };
    app.xform.last_range = Some(r);
    let ps = params(id, app);
    let tag = name_of(id);
    chain(
        app,
        tag,
        ps,
        vec![],
        Box::new(move |a, vals| {
            a.xform.running = None;
            let Some(xf) = build(id, &vals, a) else { return };
            // Tempo transforms act on the tempo track when it is in the range or as fallback.
            a.checkpoint();
            let msg = apply(&mut a.song, r, &xf, &mut Rng::from_time());
            a.sync();
            a.msg(format!("{}: {msg}", name_of(id)));
        }),
    );
}

// ---------------------------------------------------------------- KEYSIG window

pub fn draw_keysig(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: single-line box x = 12..32, y = 4..18.
    let (x0, y0, w, h) = (12u16, 4u16, 21u16, 15u16);
    p.window_single(x0, y0, w, h, "KEYSIG");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    p.put(14, y0 + 1, "ROOTS", lab);
    p.put(21, y0 + 1, "MODES", lab);
    let names = if app.xform.ks_flats { FLAT_NAMES } else { SHARP_NAMES };
    let ks = app.song.keysig;
    for (i, n) in names.iter().enumerate() {
        let st = if app.xform.ks_col == 0 && app.xform.ks_root == i || (app.xform.ks_col != 0 && ks.root as usize == i) { p.st(f::SEL_TEXT) } else { text };
        p.put(14, y0 + 2 + i as u16, n, st);
    }
    for (i, m) in Mode::ALL.iter().enumerate() {
        let st = if app.xform.ks_col == 1 && app.xform.ks_mode == i { p.st(f::SEL_TEXT) } else { text };
        p.put(21, y0 + 2 + i as u16, m.name(), st);
    }
    p.screen_menu("Keysig Selection Menu", "Accidentals", "");
}

pub fn keysig_key(app: &mut App, k: KeyEvent) {
    let x = &mut app.xform;
    match k.code {
        KeyCode::Esc => app.window = Some(WindowId::Xforms),
        KeyCode::Left | KeyCode::Right => x.ks_col ^= 1,
        KeyCode::Up => {
            if x.ks_col == 0 {
                x.ks_root = (x.ks_root + 11) % 12
            } else {
                x.ks_mode = (x.ks_mode + 6) % 7
            }
        }
        KeyCode::Down => {
            if x.ks_col == 0 {
                x.ks_root = (x.ks_root + 1) % 12
            } else {
                x.ks_mode = (x.ks_mode + 1) % 7
            }
        }
        KeyCode::Enter => {
            if x.ks_col == 0 {
                app.song.keysig.root = x.ks_root as u8;
                x.ks_col = 1;
            } else {
                app.song.keysig.mode = Mode::ALL[x.ks_mode];
                let ks: KeySig = app.song.keysig;
                app.dirty = true;
                let names = if app.xform.ks_flats { FLAT_NAMES } else { SHARP_NAMES };
                app.msg(format!("Key signature: {} {}", names[ks.root as usize], ks.mode.name()));
                app.window = Some(WindowId::Xforms);
            }
        }
        KeyCode::Char('a') | KeyCode::Char('A') => x.ks_flats = !x.ks_flats,
        _ => {}
    }
}

// ---------------------------------------------------------------- SUPER QUANTIZE window

const SQ_UNITS: [Unit; 10] = [Unit::N4, Unit::N4T, Unit::N8, Unit::N8T, Unit::N16, Unit::N16T, Unit::N32, Unit::N32T, Unit::N64, Unit::N64T];

pub fn draw_superq(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 4..53, y = 4..15.
    let sq = &app.cfg.super_quant;
    let (x0, y0, w, h) = (4u16, 4u16, 50u16, 12u16);
    p.window(x0, y0, w, h, "SUPER QUANTIZE");
    let t = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let r = |s: String, end: u16| (end + 1 - s.chars().count() as u16, s);
    let rows: [(&str, u16, (u16, String), &str, (u16, String)); 3] = [
        ("Interval", 6, r(sq.interval.label().to_string(), 24), "Preserve duration", r(if sq.preserve_dur { "YES".into() } else { "NO".into() }, 50)),
        ("Swing", 8, r(format!("{}%", sq.swing), 24), "Sensitivity", r(format!("{}%", sq.sensitivity), 50)),
        ("Grid offset", 10, r(sq.offset.to_string(), 24), "Sens mode", r(if sq.outside { "OUTSIDE".into() } else { "NORMAL".into() }, 50)),
    ];
    for (l1, y, (vx1, v1), l2, (vx2, v2)) in rows.iter() {
        p.put(6, *y, l1, lab);
        p.put(*vx1, *y, v1, t);
        p.put(30, *y, l2, lab);
        p.put(*vx2, *y, v2, t);
    }
    p.put(6, 12, "Quant Strength", lab);
    let (sx, sv) = r(format!("{}%", sq.strength), 24);
    p.put(sx, 12, &sv, t);
    p.put(13, 14, "Tuples", lab);
    p.put(20, 14, &crate::ui::rpad(&sq.tuple_n.to_string(), 2), t);
    p.put(23, 14, "in the space of", lab);
    p.put(39, 14, &crate::ui::rpad(&sq.tuple_m.to_string(), 2), t);
    p.screen_menu("Super Quantize Menu", "Interval Mode Offset PresDur Q-Strength Reset Sensitivity Tuples", "XSwing");
}

pub fn superq_key(app: &mut App, k: KeyEvent) {
    let KeyCode::Char(c) = k.code else {
        if k.code == KeyCode::Esc {
            app.window = Some(WindowId::Xforms);
        }
        return;
    };
    let sq = app.cfg.super_quant;
    let h = "Press ESC to avoid making a change";
    match c.to_ascii_uppercase() {
        '+' | '=' | '-' | '_' => {
            let d = if c == '-' || c == '_' { -1 } else { 1 };
            let i = SQ_UNITS.iter().position(|u| *u == sq.interval).unwrap_or(4) as i32;
            app.cfg.super_quant.interval = SQ_UNITS[((i + d).rem_euclid(10)) as usize];
        }
        'I' => {
            // 4.11: "Enter interval value :" with the value chosen by + - in the window.
            let labels: Vec<&str> = SQ_UNITS.iter().map(|u| u.label()).collect();
            app.ask_choice("Enter interval value :", &labels, |a, i| a.cfg.super_quant.interval = SQ_UNITS[i]);
            let cur = SQ_UNITS.iter().position(|u| *u == sq.interval).unwrap_or(4);
            app.select(cur);
            app.hint("Press ESC to leave unchanged.");
            if let Some(p) = app.prompt.as_mut() {
                p.quiet = true;
            }
        }
        'M' => app.cfg.super_quant.outside = !sq.outside,
        'P' => app.cfg.super_quant.preserve_dur = !sq.preserve_dur,
        'R' => app.cfg.super_quant = SuperQuant::default(),
        'O' => {
            app.ask_number("Enter grid offset (-9999 to 9999):", "", sq.offset, -9999, 9999, |a, v| a.cfg.super_quant.offset = v);
            app.hint(h);
        }
        'Q' => {
            app.ask_number("Enter quantize strength (0 to 100):", "", sq.strength as i64, 0, 100, |a, v| a.cfg.super_quant.strength = v as u8);
            app.hint(h);
        }
        'S' => {
            app.ask_number("Enter sensitivity percentage (0 to 100):", "", sq.sensitivity as i64, 0, 100, |a, v| a.cfg.super_quant.sensitivity = v as u8);
            app.hint(h);
        }
        'X' => {
            app.ask_number("Enter swing percentage (0 to 99):", "", sq.swing as i64, 0, 99, |a, v| a.cfg.super_quant.swing = v as u8);
            app.hint(h);
        }
        'T' => {
            const T: &str = "Enter tuples (m in the space of n) : ";
            app.ask_number(T, "", sq.tuple_n as i64, 1, 99, |a, n| {
                let m = a.cfg.super_quant.tuple_m as i64;
                a.ask_number(format!("{T}{n} in the space of  "), "", m, 1, 99, move |a, m| {
                    a.cfg.super_quant.tuple_n = n as u16;
                    a.cfg.super_quant.tuple_m = m as u16;
                });
                a.hint("Press ◄─┘ to use current value, or press ESC to leave");
            });
            app.hint("Press ◄─┘ to use current value, or ESC to leave.");
        }
        _ => {}
    }
}
