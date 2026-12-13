//! Notepad screen [F7] (manual pp. 143–145): one page of text saved with the song.
//!
//! Layout and behaviour from the original 4.11 (captured in DOSBox): no frame and no
//! menu. Row 0 is the status line (`Overwrite`/`Insert`, `Line nn  Col nn` in bright,
//! bar:beat at column 57); rows 1–23 are the page. The page always has 23 lines and
//! the cursor moves freely on it (Down stops at line 23). Enter on line 23 does
//! nothing; an insert-mode Enter splits the line and the lines below move down into
//! the nearest empty line, so text is never pushed off the page.

use crate::app::App;
use crate::files::FileMode;
use crate::theme::f;
use crate::ui::Painter;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Default)]
pub struct NotepadState {
    pub row: usize,
    pub col: usize,
    /// Insert mode (default is overwrite).
    pub insert: bool,
}

/// Text columns 1..=78.
const WIDTH: usize = 78;
/// The original's notepad is one page of 23 lines (the .SNG stores exactly 23).
pub const MAX_LINES: usize = 23;

/// Cut text to the notepad's 23 lines (used for loaded text files).
pub fn limit(text: &str) -> String {
    text.split('\n').take(MAX_LINES).collect::<Vec<_>>().join("\n")
}

/// The page: always 23 lines.
fn lines(app: &App) -> Vec<String> {
    let mut v: Vec<String> = app.song.notepad.split('\n').take(MAX_LINES).map(|s| s.to_string()).collect();
    v.resize(MAX_LINES, String::new());
    v
}

/// Store the page, dropping trailing empty lines.
fn store(app: &mut App, mut v: Vec<String>) {
    v.truncate(MAX_LINES);
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    app.song.notepad = v.join("\n");
    app.dirty = true;
}

/// Screen position of the text cursor (shown with the terminal's cursor, like the
/// original's hardware cursor), relative to the 80-column canvas.
pub fn cursor(app: &App) -> (u16, u16) {
    (1 + app.notepad.col as u16, 1 + app.notepad.row as u16)
}

pub fn draw(app: &App, p: &mut Painter) {
    let st = &app.notepad;
    let text = p.st(f::TEXT);
    let acnt = p.st(f::ACNT_TEXT);
    let h = p.h();
    p.fill(0, 0, p.w(), h, text);
    p.put(3, 0, if st.insert { "Insert" } else { "Overwrite" }, acnt);
    p.put(16, 0, &format!("Line {:>2}  Col {:>2}", st.row + 1, st.col + 1), acnt);
    p.put(57, 0, &crate::status::bar_beat(app), text);
    for (i, l) in lines(app).iter().enumerate() {
        p.put(1, 1 + i as u16, &l.chars().take(WIDTH).collect::<String>(), text);
    }
}

fn clamp(app: &mut App) {
    let st = &mut app.notepad;
    st.row = st.row.min(MAX_LINES - 1);
    st.col = st.col.min(WIDTH - 1);
}

fn put_str(app: &mut App, s: &str) {
    let mut ls = lines(app);
    let (r, c) = (app.notepad.row, app.notepad.col);
    let mut chars: Vec<char> = ls[r].chars().collect();
    while chars.len() < c {
        chars.push(' ');
    }
    for (i, ch) in s.chars().enumerate() {
        let at = c + i;
        if at >= WIDTH {
            break;
        }
        if app.notepad.insert || at >= chars.len() {
            chars.insert(at.min(chars.len()), ch);
        } else {
            chars[at] = ch;
        }
    }
    chars.truncate(WIDTH);
    ls[r] = chars.into_iter().collect();
    app.notepad.col = (c + s.chars().count()).min(WIDTH - 1);
    store(app, ls);
}

fn last_text_line(ls: &[String]) -> usize {
    ls.iter().rposition(|l| !l.trim().is_empty()).unwrap_or(0)
}

pub fn key(app: &mut App, k: KeyEvent) {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let mut ls = lines(app);
    let (r, c) = (app.notepad.row, app.notepad.col);
    match k.code {
        KeyCode::Esc => return app.pop_screen(),
        KeyCode::Up => app.notepad.row = r.saturating_sub(1),
        KeyCode::Down => app.notepad.row = r + 1,
        KeyCode::Left if ctrl => {
            let chars: Vec<char> = ls[r].chars().collect();
            let mut i = c.min(chars.len());
            while i > 0 && chars[i - 1] == ' ' {
                i -= 1;
            }
            while i > 0 && chars[i - 1] != ' ' {
                i -= 1;
            }
            app.notepad.col = i;
        }
        KeyCode::Right if ctrl => {
            let chars: Vec<char> = ls[r].chars().collect();
            let mut i = c;
            while i < chars.len() && chars[i] != ' ' {
                i += 1;
            }
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            app.notepad.col = i;
        }
        KeyCode::Left => app.notepad.col = c.saturating_sub(1),
        KeyCode::Right => app.notepad.col = c + 1,
        KeyCode::Home if ctrl => {
            app.notepad.row = 0;
            app.notepad.col = 0;
        }
        KeyCode::End if ctrl => {
            let last = last_text_line(&ls);
            app.notepad.row = last;
            app.notepad.col = ls[last].chars().count();
        }
        KeyCode::Home => app.notepad.col = 0,
        KeyCode::End => app.notepad.col = ls[r].chars().count(),
        KeyCode::PageUp if ctrl => app.notepad.row = 0,
        KeyCode::PageDown if ctrl => app.notepad.row = MAX_LINES - 1,
        KeyCode::PageUp => {
            app.notepad.row = r.saturating_sub(1);
            app.notepad.col = 0;
        }
        KeyCode::PageDown => {
            app.notepad.row = r + 1;
            app.notepad.col = 0;
        }
        KeyCode::Insert => app.notepad.insert = !app.notepad.insert,
        KeyCode::Tab => put_str(app, "     "),
        KeyCode::Enter => {
            if r + 1 >= MAX_LINES {
                return; // line 23: Enter does nothing
            }
            if app.notepad.insert {
                // The lines below move down into the nearest empty line; with no empty
                // line below there is no room and nothing happens.
                let Some(gap) = (r + 1..MAX_LINES).find(|&i| ls[i].trim().is_empty()) else { return };
                ls.remove(gap);
                let chars: Vec<char> = ls[r].chars().collect();
                let at = c.min(chars.len());
                let (a, b): (String, String) = (chars[..at].iter().collect(), chars[at..].iter().collect());
                ls[r] = a;
                ls.insert(r + 1, b);
                store(app, ls);
            }
            // Overwrite mode: Enter just moves to the next line (no word wrap).
            app.notepad.row = r + 1;
            app.notepad.col = 0;
        }
        KeyCode::Backspace => {
            if c > 0 {
                let mut chars: Vec<char> = ls[r].chars().collect();
                if c <= chars.len() {
                    chars.remove(c - 1);
                }
                ls[r] = chars.into_iter().collect();
                app.notepad.col = c - 1;
            } else if r > 0 {
                let line = ls.remove(r);
                app.notepad.row = r - 1;
                app.notepad.col = ls[r - 1].chars().count();
                ls[r - 1].push_str(&line);
                ls.push(String::new());
            }
            store(app, ls);
        }
        KeyCode::Delete => {
            let mut chars: Vec<char> = ls[r].chars().collect();
            if c < chars.len() {
                chars.remove(c);
                ls[r] = chars.into_iter().collect();
            } else if r + 1 < MAX_LINES {
                let next = ls.remove(r + 1);
                ls[r].push_str(&next);
                ls.push(String::new());
            }
            store(app, ls);
        }
        KeyCode::Char(ch) if ctrl => match ch {
            'y' => {
                ls.remove(r);
                ls.push(String::new());
                store(app, ls);
                app.notepad.col = 0;
            }
            'z' => {
                ls[r] = ls[r].chars().take(c).collect();
                store(app, ls);
            }
            't' => {
                let mut chars: Vec<char> = ls[r].chars().collect();
                let mut e = c;
                while e < chars.len() && chars[e] != ' ' {
                    e += 1;
                }
                while e < chars.len() && chars[e] == ' ' {
                    e += 1;
                }
                if c < chars.len() {
                    chars.drain(c..e);
                }
                ls[r] = chars.into_iter().collect();
                store(app, ls);
            }
            'b' => {
                let bb = crate::status::bar_beat(app);
                let bar = bb.split(':').next().unwrap_or("1").to_string();
                put_str(app, &format!("{bar} "));
            }
            'f' => {
                crate::files::open_for(app, FileMode::Txt, None);
            }
            _ => {}
        },
        KeyCode::Char(ch) => put_str(app, &ch.to_string()),
        _ => {}
    }
    clamp(app);
}
