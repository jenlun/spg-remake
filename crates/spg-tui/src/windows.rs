//! Pop-up windows: Play Range [F5], Punch-In (P), Markers [Shift-F4], Bar Number [F8],
//! and the H_Multi menu (manual pp. 52, 146, 165–176).

use crate::app::{App, HMulti, MarkerDisplay, ScreenId};
use crate::theme::f;
use crate::ui::{pad, rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent};
use spg_core::model::{Marker, MarkerFollow};
use spg_core::render::tempo_map;
use spg_core::Tick;
use spg_engine::Transport;

/// The bar the user is "at": View cursor bar, else the stopped position on the ruler.
pub fn current_bar(app: &App) -> usize {
    match app.screen() {
        ScreenId::View | ScreenId::Edit => app.view.bar,
        _ => {
            let bb = app.song.bar_beat(app.position.max(0), app.cur_track);
            (bb.bar - 1).max(0) as usize
        }
    }
}

// ---------------- Play Range ----------------

pub fn draw_play_range(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 5..24, y = 11..16.
    let (x0, y0, w, h) = (5u16, 11u16, 20u16, 6u16);
    p.window(x0, y0, w, h, "PLAY RANGE");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let pr = &app.play_range;
    let rows = [
        ("Status", if pr.on { "ON".to_string() } else { "OFF".to_string() }),
        ("Start Bar", (pr.start + 1).to_string()),
        ("End   Bar", (pr.end + 1).to_string()),
        ("Loop", if pr.looped { "ON".to_string() } else { "OFF".to_string() }),
    ];
    for (i, (l, v)) in rows.iter().enumerate() {
        p.put(8, y0 + 1 + i as u16, l, lab);
        p.put(18, y0 + 1 + i as u16, &rpad(v, 4), text);
    }
    p.screen_menu("Play Range Menu", "Current-bar End Loop On/Off Start", "");
}

pub fn play_range_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'C' => {
                let b = current_bar(app);
                app.play_range.start = b;
                app.play_range.end = b;
            }
            'S' => {
                let cur = app.play_range.start as i64 + 1;
                app.ask_number("Enter bar number to begin playback at :", "", cur, 1, 9999, |a, n| {
                    a.play_range.start = (n - 1) as usize;
                    a.play_range.end = a.play_range.end.max(a.play_range.start);
                });
                app.hint("Press ESC to avoid making a change");
            }
            'E' => {
                let cur = app.play_range.end as i64 + 1;
                app.ask_number("Enter bar number to end playback at :", "", cur, 1, 9999, |a, n| {
                    a.play_range.end = (n - 1) as usize;
                    a.play_range.start = a.play_range.start.min(a.play_range.end);
                });
                app.hint("Press ESC to avoid making a change");
            }
            'L' => app.play_range.looped = !app.play_range.looped,
            'O' => app.play_range.on = !app.play_range.on,
            _ => {}
        },
        _ => {}
    }
}

// ---------------- Punch-In ----------------

pub fn punch_defaults(app: &mut App) {
    if app.punch.in_bar == 0 && app.punch.out_bar == 0 {
        let b = current_bar(app);
        app.punch.in_bar = b;
        app.punch.out_bar = b;
    }
}

pub fn draw_punch(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 26..47, y = 8..12.
    let (x0, y0, w, h) = (28u16, 8u16, 22u16, 5u16);
    p.window(x0, y0, w, h, "PUNCH-IN");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let pu = &app.punch;
    let take = if pu.old.is_some() && pu.showing_new { "NEW" } else { "OLD" };
    let rows = [("Punch-in  Bar", (pu.in_bar + 1).to_string()), ("Punch-out Bar", (pu.out_bar + 1).to_string()), ("Current Take", take.to_string())];
    for (i, (l, v)) in rows.iter().enumerate() {
        p.put(30, y0 + 1 + i as u16, l, lab);
        p.put(43, y0 + 1 + i as u16, &rpad(v, 5), text);
    }
    let l2 = if pu.armed { "REC armed — press [Spacebar] to record the punch" } else { "" };
    p.screen_menu("Punch-In Menu", "Current-bar In Keep Out Rec Swap-take", l2);
}

pub fn punch_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Char(' ') => {
            app.window = None;
            app.toggle_play(app.punch.in_bar, false);
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'C' => {
                let b = current_bar(app);
                app.punch.in_bar = b;
                app.punch.out_bar = b;
            }
            'I' => {
                let cur = app.punch.in_bar as i64 + 1;
                app.ask_number("Enter Punchin bar number :-  ", "", cur, 1, 9999, |a, n| {
                    a.punch.in_bar = (n - 1) as usize;
                    a.punch.out_bar = a.punch.out_bar.max(a.punch.in_bar);
                });
                app.hint("Press ESC to avoid making a change");
            }
            'O' => {
                let cur = app.punch.out_bar as i64 + 1;
                app.ask_number("Enter Punchout bar number :-  ", "", cur, 1, 9999, |a, n| {
                    a.punch.out_bar = (n - 1) as usize;
                    a.punch.in_bar = a.punch.in_bar.min(a.punch.out_bar);
                });
                app.hint("Press ESC to avoid making a change");
            }
            'R' => {
                let t = app.cur_track;
                // "You cannot punch into unrecorded bars."
                if app.punch.out_bar >= app.song.tracks[t].measures.len() {
                    return app.msg("Can't punch into unrecorded bars — record from the View screen");
                }
                if app.is_running() {
                    return;
                }
                app.punch.armed = !app.punch.armed;
                app.rec_armed = false;
            }
            'S' => {
                if let (Some(old), Some(new)) = (app.punch.old.clone(), app.punch.new.clone()) {
                    let t = app.punch.track;
                    app.punch.showing_new = !app.punch.showing_new;
                    app.song.tracks[t] = if app.punch.showing_new { new } else { old };
                    app.dirty = true;
                    app.sync();
                } else {
                    app.msg("No take to swap");
                }
            }
            'K' => {
                if app.punch.old.is_some() {
                    let which = if app.punch.showing_new { "NEW" } else { "OLD" };
                    app.punch.old = None;
                    app.punch.new = None;
                    app.msg(format!("{which} take kept"));
                }
            }
            _ => {}
        },
        _ => {}
    }
}

// ---------------- Markers ----------------

pub fn fmt_smpte(secs: f64) -> String {
    let fps = 30.0;
    let total_frames = secs.max(0.0) * fps;
    let f = total_frames.floor();
    let sub = ((total_frames - f) * 100.0).floor() as u64;
    let f = f as u64;
    let (h, m, s, fr) = (f / (3600 * 30), (f / (60 * 30)) % 60, (f / 30) % 60, f % 30);
    format!("{h:02}:{m:02}:{s:02}:{fr:02}:{sub:02}")
}

fn parse_smpte(s: &str) -> Option<f64> {
    let v: Vec<f64> = s.split(':').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let mut parts = [0.0; 5];
    for (i, x) in v.iter().enumerate().take(5) {
        parts[i] = *x;
    }
    Some(parts[0] * 3600.0 + parts[1] * 60.0 + parts[2] + (parts[3] + parts[4] / 100.0) / 30.0)
}

fn fmt_pos(app: &App, t: Tick) -> String {
    let bb = app.song.bar_beat(t, app.ruler_or_current());
    // Clicks count from 1, as in the original ("1:01:001" = song start).
    format!("{}:{:02}:{:03}", bb.bar, bb.beat, bb.click + 1)
}

fn parse_pos(app: &App, s: &str) -> Option<Tick> {
    let v: Vec<i64> = s.split(':').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let bar = (*v.first()? - 1).max(0) as usize;
    let beat = (v.get(1).copied().unwrap_or(1) - 1).max(0);
    let click = (v.get(2).copied().unwrap_or(1) - 1).max(0);
    let ruler = app.ruler_or_current();
    let start = app.song.bar_start_on_track(ruler, bar);
    let ts = spg_core::measures::ts_at(&app.song, ruler, bar);
    Some(start + beat * ts.beat_len(app.song.ppq) + click)
}

pub fn draw_markers(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: x = 4..69, y = 4..19.
    let (x0, y0, w, h) = (4u16, 4u16, 66u16, 16u16);
    p.window(x0, y0, w, h, "Markers");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    p.put(18, 6, "Name", lab);
    p.put(34, 6, "Position", lab);
    p.put(50, 6, "SMPTE", lab);
    p.put(62, 6, "Follow", lab);
    for i in 0..10 {
        let y = 7 + i as u16;
        let style = if i == app.marker_sel { p.st(f::SEL_TEXT) } else { text };
        p.put(7, y, &rpad(&(i + 1).to_string(), 2), lab);
        let line = match &app.song.markers[i] {
            // Name at x 10, position ending at 43, SMPTE at 46, follow at 62.
            Some(m) => format!(
                "{}{}  {}  {}",
                pad(&m.name, 24),
                rpad(&fmt_pos(app, m.pos), 10),
                fmt_smpte(m.secs),
                if m.follow == MarkerFollow::Bars { "BARS" } else { "SMPTE" }
            ),
            None => String::new(),
        };
        p.put(10, y, &pad(&line, 58), style);
    }
    let disp = match app.marker_display {
        MarkerDisplay::Bars => "BARS",
        MarkerDisplay::Markers => "MARKERS",
        MarkerDisplay::Both => "BOTH",
    };
    p.put(15, 18, "View display:", lab);
    p.put(29, 18, disp, text);
    p.screen_menu("Markers Menu", "Current-time Delete Follow Mark-sort Name Position Recalculate SMPTE", "View-display");
}

fn marker_mut(app: &mut App) -> &mut Marker {
    let i = app.marker_sel;
    app.song.markers[i].get_or_insert_with(Marker::default)
}

pub fn recalc_markers(app: &mut App) {
    let map = tempo_map(&app.song);
    for m in app.song.markers.iter_mut().flatten() {
        match m.follow {
            MarkerFollow::Bars => m.secs = map.tick_to_secs(m.pos),
            MarkerFollow::Smpte => m.pos = map.secs_to_tick(m.secs).round() as Tick,
        }
    }
}

pub fn markers_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Up => app.marker_sel = (app.marker_sel + 9) % 10,
        KeyCode::Down => app.marker_sel = (app.marker_sel + 1) % 10,
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'N' => {
                let cur = app.song.markers[app.marker_sel].as_ref().map(|m| m.name.clone()).unwrap_or_default();
                let _ = cur;
                app.ask_text("Enter name for current marker (up to 20 characters):", "", 20, |a, s| {
                    if s.is_empty() {
                        return;
                    }
                    a.checkpoint();
                    marker_mut(a).name = s;
                    recalc_markers(a);
                });
                app.hint("Press ESC to avoid making a change");
            }
            'P' => {
                let cur = app.song.markers[app.marker_sel].as_ref().map(|m| fmt_pos(app, m.pos)).unwrap_or_else(|| "1:01:001".into());
                app.ask_text("Input position (bars:quarters:clicks):", &cur, 14, |a, s| match parse_pos(a, &s) {
                    Some(t) => {
                        a.checkpoint();
                        let m = marker_mut(a);
                        m.pos = t;
                        m.follow = MarkerFollow::Bars;
                        recalc_markers(a);
                    }
                    None => a.msg("Format is bar:beat:click"),
                });
                app.hint(" ");
            }
            'S' => {
                let cur = app.song.markers[app.marker_sel].as_ref().map(|m| fmt_smpte(m.secs)).unwrap_or_else(|| "00:00:00:00:00".into());
                app.ask_text("Enter SMPTE offset for start of song : ", &cur, 14, |a, s| match parse_smpte(&s) {
                    Some(secs) => {
                        a.checkpoint();
                        let m = marker_mut(a);
                        m.secs = secs;
                        m.follow = MarkerFollow::Smpte;
                        recalc_markers(a);
                    }
                    None => a.msg("Format is hh:mm:ss:ff:sub"),
                });
                app.hint("Use → ← + - [ ], or enter number directly.  ◄─┘ to end, ESC to exit.");
            }
            'F' => {
                if let Some(m) = app.song.markers[app.marker_sel].as_mut() {
                    m.follow = if m.follow == MarkerFollow::Bars { MarkerFollow::Smpte } else { MarkerFollow::Bars };
                    app.dirty = true;
                }
            }
            'R' => recalc_markers(app),
            'D' => {
                // "Do you wish to delete marker 1 ? No" / "Enter A to delete ALL markers" (4.11).
                app.ask_choice(format!("Do you wish to delete marker {} ?", app.marker_sel + 1), &["Yes", "No", "All"], |a, i| {
                    if i == 1 {
                        return;
                    }
                    a.checkpoint();
                    if i == 0 {
                        let s = a.marker_sel;
                        a.song.markers[s] = None;
                    } else {
                        a.song.markers.iter_mut().for_each(|m| *m = None);
                    }
                });
                app.select(1);
                app.hint("Enter A to delete ALL markers");
            }
            'M' => {
                app.checkpoint();
                let mut ms: Vec<Marker> = app.song.markers.iter().flatten().cloned().collect();
                ms.sort_by_key(|m| m.pos);
                app.song.markers = ms.into_iter().map(Some).chain(std::iter::repeat(None)).take(10).collect();
            }
            'C' => {
                let st = app.engine.status();
                let t = if st.transport != Transport::Stopped {
                    st.tick
                } else {
                    let ruler = app.ruler_or_current();
                    app.song.bar_start_on_track(ruler, current_bar(app))
                };
                app.checkpoint();
                let m = marker_mut(app);
                m.pos = t.max(0);
                m.follow = MarkerFollow::Bars;
                recalc_markers(app);
            }
            'V' => {
                app.marker_display = match app.marker_display {
                    MarkerDisplay::Bars => MarkerDisplay::Markers,
                    MarkerDisplay::Markers => MarkerDisplay::Both,
                    MarkerDisplay::Both => MarkerDisplay::Bars,
                }
            }
            _ => {}
        },
        _ => {}
    }
}

// ---------------- Bar Number [F8] ----------------

/// 7-segment digits like the original Bar Number window: 10 wide, 9 tall.
fn seg_digit(d: u8) -> [bool; 7] {
    // a b c d e f g
    match d {
        0 => [true, true, true, true, true, true, false],
        1 => [false, true, true, false, false, false, false],
        2 => [true, true, false, true, true, false, true],
        3 => [true, true, true, true, false, false, true],
        4 => [false, true, true, false, false, true, true],
        5 => [true, false, true, true, false, true, true],
        6 => [true, false, true, true, true, true, true],
        7 => [true, true, true, false, false, false, false],
        8 => [true; 7],
        _ => [true, true, true, true, false, true, true],
    }
}

pub(crate) fn draw_big_digit(p: &mut Painter, x: u16, y: u16, d: u8, st: ratatui::style::Style) {
    let [a, b, c, dd, e, f, g] = seg_digit(d);
    let (w, h) = (10u16, 9u16);
    let row = |p: &mut Painter, yy: u16| p.put(x, y + yy, &"█".repeat(w as usize), st);
    if a {
        row(p, 0);
    }
    if g {
        row(p, 4);
    }
    if dd {
        row(p, h - 1);
    }
    for yy in 0..h {
        let upper = yy <= 4;
        let lower = yy >= 4;
        if (f && upper) || (e && lower) {
            p.put(x, y + yy, "█", st);
        }
        if (b && upper) || (c && lower) {
            p.put(x + w - 1, y + yy, "█", st);
        }
    }
}

pub fn draw_barnum(app: &App, p: &mut Painter) {
    // Layout from SpG 4.11: single-line box x = 2..77, y = 4..19, digits 9 rows tall.
    let (x0, y0, w, h) = (2u16, 4u16, 76u16, 15u16);
    p.window_single_at(x0, y0, w, h, "CURRENT BAR", 32);
    let st = app.engine.status();
    let running = st.transport != Transport::Stopped;
    let tick = if running { st.tick } else { app.position };
    let bb = app.song.bar_beat(tick.max(0), app.cur_track);
    // Stopped at a bar start the original shows beat 0 (as in the status "1:0").
    let beat = if !running && bb.beat == 1 && bb.click == 0 { 0 } else { bb.beat };
    let (show_bars, show_beats, show_smpte) = app.barnum;
    let big = p.st(f::LABELS);
    let top = y0 + 2;
    if show_bars {
        let digits: Vec<u8> = bb.bar.to_string().bytes().map(|c| c - b'0').collect();
        let n = digits.len() as u16;
        for (i, d) in digits.iter().enumerate() {
            let x = 39 - (n - 1 - i as u16) * 11;
            draw_big_digit(p, x, top, *d, big);
        }
    }
    if show_bars && show_beats {
        p.put(60, top + 2, "█", big);
        p.put(60, top + 6, "█", big);
    }
    if show_beats {
        draw_big_digit(p, 65, top, (beat % 10) as u8, big);
    }
    if show_smpte {
        let secs = tempo_map(&app.song).tick_to_secs(tick.max(0));
        let t = p.st(f::TEXT);
        p.put(30, y0 + 12, &fmt_smpte(secs), t);
    }
    p.screen_menu("Bar Number Window Menu", "Beats Measures Smpte", "");
}

pub fn barnum_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => app.window = None,
        KeyCode::Char(' ') => {
            let b = current_bar(app);
            app.toggle_play(b, false)
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'B' => app.barnum.1 = !app.barnum.1,
            'M' => app.barnum.0 = !app.barnum.0,
            'S' => app.barnum.2 = !app.barnum.2,
            _ => {}
        },
        _ => {}
    }
}

// ---------------- H_Multi ----------------

pub fn enter_hmulti(app: &mut App) {
    if app.is_running() {
        return;
    }
    app.hmulti = Some(HMulti { anchor: app.cur_track, fixed: false });
    app.msg("Multi-track record: ↑↓ select tracks, F Fix/Float, [Spacebar] record, [Esc] exit");
}

pub fn draw_hmulti_menu(app: &App, p: &mut Painter) {
    // Status lines show the block and mode (see status.rs); the menu is just Fix/Float.
    let _ = app;
    p.menu("Fix/Float", "");
}

/// Handles H_Multi keys; returns true if consumed.
pub fn hmulti_key(app: &mut App, k: KeyEvent, from_bar: usize) -> bool {
    match k.code {
        KeyCode::Esc => {
            if !app.is_running() {
                app.hmulti = None;
                app.rec_armed = false;
            }
            true
        }
        KeyCode::Char('f') | KeyCode::Char('F') => {
            if let Some(h) = app.hmulti.as_mut() {
                h.fixed = !h.fixed;
            }
            true
        }
        KeyCode::Char(' ') => {
            if app.is_running() {
                app.toggle_play(0, false);
                return true;
            }
            let h = app.hmulti.as_ref().unwrap();
            let block = h.block(app.cur_track);
            if h.fixed {
                let mut chans: Vec<u8> = block.iter().map(|&t| app.song.tracks[t].channel).collect();
                chans.sort();
                chans.dedup();
                if chans.len() != block.len() {
                    app.msg("Fixed mode needs a different channel on every track in the block");
                    return true;
                }
            }
            if block.len() > 16 {
                app.msg("At most 16 tracks");
                return true;
            }
            app.rec_armed = true;
            app.toggle_play(from_bar, from_bar == 0);
            true
        }
        _ => false,
    }
}
