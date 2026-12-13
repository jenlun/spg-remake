//! Tempo Track Window (T from View, manual pp. 68–70).

use crate::app::{App, WindowId};
use crate::theme::f;
use crate::ui::Painter;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_core::measures as ms;

const MENU: &str = "Add Delete Goto-bar Insert Loop On-Off Remove";

/// Open the window (original: needs a tempo track chosen in Options → Tempo-trk).
pub fn open(app: &mut App) {
    if app.song.tempo_track.is_none() {
        return app.msg("No tempo track has been selected");
    }
    app.window = Some(WindowId::Tempo);
}

fn track(app: &App) -> usize {
    app.song.tempo_track.unwrap_or(0)
}

/// Single-line box over the View grid (x = 38..78), just below the cursor track.
pub fn draw(app: &App, p: &mut Painter, bottom: u16) {
    let t = track(app);
    let tr = &app.song.tracks[t];
    let cur_row = 5 + app.cur_track.saturating_sub(app.view.top) as u16;
    let y0 = (cur_row + 3).min(bottom - 4);
    let (x0, w, h) = (38u16, 41u16, 4u16);
    p.window_single(x0, y0, w, h, &format!("TEMPO TRACK (track {})", t + 1));
    let ncols = 36usize;
    let bar = app.view.bar;
    let left = app.view.left;
    for c in 0..ncols {
        let b = left + c;
        let ind = (b + 1) % 8 == 0;
        let ch = if b < tr.measures.len() {
            if tr.measures[b].events.iter().any(|e| matches!(e.kind, spg_core::EventKind::Tempo(_))) {
                '■'
            } else {
                '-'
            }
        } else if tr.looped && b == tr.measures.len() && b > 0 {
            'L'
        } else if ind {
            '∙'
        } else {
            '·'
        };
        let style = if b == bar { p.st(f::SEL_BARS) } else if ind { p.st(f::IND_BARS) } else { p.st(f::BARS) };
        p.put(42 + c as u16, y0 + 1, &ch.to_string(), style);
    }
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let tempo = ms::tempo_in_effect(&app.song, tr, bar);
    let ts = ms::ts_at(&app.song, t, bar);
    p.put(42, y0 + 2, if app.song.tempo_track_on { "ON" } else { "OFF" }, text);
    p.put(48, y0 + 2, "Tempo", lab);
    p.put(54, y0 + 2, &tempo.to_string(), text);
    p.put(60, y0 + 2, "Bar", lab);
    p.put(64, y0 + 2, &format!("{}  ({ts})", bar + 1), text);
    p.screen_menu("Tempo Track Menu", MENU, "");
}

pub fn key(app: &mut App, k: KeyEvent) {
    let t = track(app);
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let bar = app.view.bar;
    let edit = |app: &mut App, f: &dyn Fn(&mut App)| {
        if app.is_running() {
            return app.msg("Stop playback first");
        }
        app.checkpoint();
        f(app);
        app.sync();
    };
    match k.code {
        KeyCode::Esc => app.window = None,
        KeyCode::Left if ctrl => app.view.bar = bar.saturating_sub(8),
        KeyCode::Right if ctrl => app.view.bar = bar + 8,
        KeyCode::Left => app.view.bar = bar.saturating_sub(1),
        KeyCode::Right => app.view.bar = bar + 1,
        KeyCode::Home => app.view.bar = 0,
        KeyCode::End => app.view.bar = app.song.tracks[t].measures.len().saturating_sub(1),
        KeyCode::Char(' ') => app.toggle_play(bar, false),
        KeyCode::Insert => edit(app, &|a| ms::ins_key(&mut a.song, t, a.view.bar)),
        KeyCode::Char('n') if ctrl => edit(app, &|a| ms::ins_key(&mut a.song, t, a.view.bar)),
        KeyCode::Delete => edit(app, &|a| ms::del_key(&mut a.song.tracks[t], a.view.bar)),
        KeyCode::Backspace if bar > 0 => {
            edit(app, &|a| ms::del_key(&mut a.song.tracks[t], a.view.bar - 1));
            app.view.bar -= 1;
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'A' => {
                // As View's Add (original 4.11): the count, then the time signature.
                let cur = ms::ts_at(&app.song, t, bar);
                app.ask_number("How many Bar(s) to insert?         ", "", 1, 1, 999, move |a, n| {
                    a.ask_text(format!("DEFAULT Time Signature is {cur}.  Select New Time Signature?"), "", 5, move |a, s| {
                        let ts = if s.trim().is_empty() {
                            cur
                        } else {
                            let Some(ts) = crate::view::parse_ts(&s, a.song.ppq) else { return a.msg("Invalid time signature") };
                            ts
                        };
                        a.checkpoint();
                        let b = a.view.bar;
                        let pts = ms::ts_at(&a.song, t, b);
                        ms::add_blank(&mut a.song.tracks[t], b, n as usize, ts, pts);
                        a.sync();
                    });
                    a.hint("Press ◄─┘ to use current value, or enter number ( ESC to leave)");
                });
                app.hint(" ");
            }
            'D' => {
                app.checkpoint();
                if ms::delete_tempo_at_bar(&mut app.song.tracks[t], bar) {
                    app.sync();
                } else {
                    app.msg("No tempo change at this bar");
                }
            }
            'G' => crate::view::goto_bar(app),
            'I' => {
                let cur = ms::tempo_in_effect(&app.song, &app.song.tracks[t], bar) as i64;
                // The original makes the bar first (an empty tempo track shows it as '-').
                if app.song.tracks[t].measures.len() <= bar {
                    let ts = ms::ts_at(&app.song, t, bar);
                    app.checkpoint();
                    spg_core::edit::ensure_bar(&mut app.song.tracks[t], bar, ts);
                    app.sync();
                }
                app.ask_number("Enter Tempo value : ", "", cur, 16, 255, move |a, n| {
                    a.checkpoint();
                    ms::set_tempo_at_bar(&mut a.song, t, bar, n as u16);
                    a.sync();
                });
                app.hint("Tempo must be between 16 and 255. Press ESC to leave");
            }
            'L' => {
                app.checkpoint();
                app.song.tracks[t].looped = !app.song.tracks[t].looped;
                app.sync();
            }
            'O' => {
                app.song.tempo_track_on = !app.song.tempo_track_on;
                app.dirty = true;
                app.sync();
            }
            'R' => app.confirm("Remove ALL tempo changes? (Y/N)", move |a| {
                a.checkpoint();
                ms::remove_all_tempos(&mut a.song.tracks[t]);
                a.sync();
            }),
            _ => {}
        },
        _ => {}
    }
}
