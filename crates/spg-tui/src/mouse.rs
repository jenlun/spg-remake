//! Mouse support (manual pp. 32–34): click to place the cursor or run a menu command,
//! double-click to go deeper (Main → View → Edit; in Edit insert/delete a note),
//! right button = [Esc], wheel scrolls, drag notes in the Edit screens.
//! Disabled with /nm (like SpG).

use crate::app::{App, ScreenId};
use crate::main_screen::FIELDS;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct MouseState {
    last_click: Option<(Instant, u16, u16)>,
    dragging: Option<MouseButton>,
}

fn key(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Translate terminal coordinates to the 80-column canvas.
fn canvas(col: u16, row: u16) -> (u16, u16) {
    let w = crate::ui::screen_size().0;
    (col.saturating_sub(w.saturating_sub(80) / 2), row)
}

/// Menu word at (x, y) in the menu area, if any.
fn menu_hit(app: &App, x: u16, y: u16) -> Option<char> {
    let h = crate::ui::screen_size().1.max(25);
    let (l1, l2, _) = crate::help::current_menu(app)?;
    let line = if y == h - 3 { l1 } else if y == h - 2 { l2 } else { return None };
    let mut cx = 2u16;
    for wd in line.split_whitespace() {
        let w = wd.chars().count() as u16;
        if x >= cx && x < cx + w {
            return Some(crate::help::item_key(wd));
        }
        cx += w + 2;
    }
    None
}

pub fn handle(app: &mut App, m: MouseEvent) {
    if app.splash.is_some() && app.prompt.is_none() {
        if let MouseEventKind::Down(_) = m.kind {
            crate::splash::key(app);
        }
        return;
    }
    let (x, y) = canvas(m.column, m.row);
    match m.kind {
        MouseEventKind::ScrollUp => key(app, KeyCode::Up),
        MouseEventKind::ScrollDown => key(app, KeyCode::Down),
        MouseEventKind::Down(MouseButton::Right) => {
            app.mouse.dragging = Some(MouseButton::Right);
            if app.screen() != ScreenId::Edit || crate::edit::mouse_cell(app, x, y).is_none() {
                key(app, KeyCode::Esc);
            }
        }
        MouseEventKind::Down(MouseButton::Left) => {
            app.mouse.dragging = Some(MouseButton::Left);
            let double = matches!(app.mouse.last_click, Some((t, lx, ly)) if t.elapsed() < Duration::from_millis(400) && lx == x && ly == y);
            app.mouse.last_click = Some((Instant::now(), x, y));
            if app.prompt.is_some() {
                return;
            }
            if app.window.is_none() {
                if let Some(c) = menu_hit(app, x, y) {
                    return key(app, KeyCode::Char(c));
                }
            }
            if app.window.is_some() {
                return;
            }
            match app.screen() {
                ScreenId::Main => {
                    if (5..21).contains(&y) {
                        let t = app.main.top + (y - 5) as usize;
                        if t < app.song.tracks.len() {
                            app.set_current_track(t);
                            if let Some(i) = FIELDS.iter().position(|(_, _, _, fx, w)| x >= *fx && x < *fx + *w as u16) {
                                app.main.col = i;
                            }
                            if double {
                                app.view.bar = 0;
                                app.push_screen(ScreenId::View);
                            }
                        }
                    }
                }
                ScreenId::View => {
                    if (5..21).contains(&y) && x >= 42 && x < 78 {
                        let t = app.view.top + (y - 5) as usize;
                        if t < app.song.tracks.len() {
                            app.set_current_track(t);
                            app.view.bar = app.view.left + (x - 42) as usize;
                            if double {
                                let b = app.view.bar;
                                crate::edit::open(app, b);
                            }
                        }
                    } else if (5..21).contains(&y) && x < 37 {
                        let t = app.view.top + (y - 5) as usize;
                        if t < app.song.tracks.len() {
                            app.set_current_track(t);
                        }
                    }
                }
                ScreenId::Edit => {
                    if double {
                        crate::edit::mouse_double(app, x, y);
                    } else {
                        crate::edit::mouse_click(app, x, y);
                    }
                }
                _ => {}
            }
        }
        MouseEventKind::Drag(b) => {
            if app.screen() == ScreenId::Edit && app.window.is_none() {
                crate::edit::mouse_drag(app, x, y, b == MouseButton::Right);
            }
        }
        MouseEventKind::Up(_) => {
            app.mouse.dragging = None;
            if app.screen() == ScreenId::Edit {
                crate::edit::mouse_up(app);
            }
        }
        _ => {}
    }
}
