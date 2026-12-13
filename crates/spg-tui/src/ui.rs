//! Character-cell painter reproducing SpG's screen frame (manual p.15, p.28).
//!
//! Layout on an 80-column canvas (height H >= 25):
//! row 0       ╔══ Name ══╗
//! row 1..2    status area
//! row 3       ╟──────────╢
//! row 4..H-5  work area
//! row H-4     ╟── X Menu ──╢
//! row H-3..H-2 menu lines (or prompt)
//! row H-1     ╚══════════╝

use crate::theme::{f, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

pub const WIDTH: u16 = 80;

pub struct Painter<'a> {
    pub buf: &'a mut Buffer,
    pub area: Rect,
    pub theme: &'a Theme,
}

impl<'a> Painter<'a> {
    pub fn new(buf: &'a mut Buffer, full: Rect, theme: &'a Theme) -> Self {
        let w = WIDTH.min(full.width);
        let x = full.x + (full.width.saturating_sub(w)) / 2;
        let h = full.height.max(1);
        Painter { buf, area: Rect::new(x, full.y, w, h), theme }
    }

    pub fn w(&self) -> u16 {
        self.area.width
    }
    pub fn h(&self) -> u16 {
        self.area.height
    }
    pub fn st(&self, field: usize) -> Style {
        self.theme.s(field)
    }

    pub fn fill(&mut self, x: u16, y: u16, w: u16, h: u16, style: Style) {
        for yy in y..y + h {
            for xx in x..x + w {
                if xx < self.area.width && yy < self.area.height {
                    let c = &mut self.buf[(self.area.x + xx, self.area.y + yy)];
                    c.set_symbol(" ");
                    c.set_style(style);
                }
            }
        }
    }

    /// Put a string at (x, y), clipped to the canvas.
    pub fn put(&mut self, x: u16, y: u16, s: &str, style: Style) {
        if y >= self.area.height {
            return;
        }
        let mut xx = x;
        for ch in s.chars() {
            if xx >= self.area.width {
                break;
            }
            let c = &mut self.buf[(self.area.x + xx, self.area.y + y)];
            c.set_char(ch);
            c.set_style(style);
            xx += 1;
        }
    }

    pub fn put_text(&mut self, x: u16, y: u16, s: &str) {
        let st = self.st(f::TEXT);
        self.put(x, y, s, st);
    }

    pub fn set_style(&mut self, x: u16, y: u16, w: u16, style: Style) {
        for xx in x..(x + w).min(self.area.width) {
            if y < self.area.height {
                self.buf[(self.area.x + xx, self.area.y + y)].set_style(style);
            }
        }
    }

    pub fn hrule(&mut self, y: u16, left: char, mid: char, right: char, title: Option<&str>) {
        let w = self.w();
        let st = self.st(f::BORDER);
        let mut line = String::new();
        line.push(left);
        for _ in 1..w - 1 {
            line.push(mid);
        }
        line.push(right);
        self.put(0, y, &line, st);
        if let Some(t) = title {
            let t = format!(" {t} ");
            // Same centring as the original (odd lengths round right).
            let x = (w + 1).saturating_sub(t.chars().count() as u16) / 2;
            let ls = self.st(f::LABELS);
            self.put(x, y, &t, ls);
        }
    }

    /// Draw the full-screen frame; returns (work_top, work_bottom_exclusive).
    pub fn frame(&mut self, name: &str, menu_title: &str) -> (u16, u16) {
        let h = self.h();
        let w = self.w();
        let text = self.st(f::TEXT);
        self.fill(0, 0, w, h, text);
        self.hrule(0, '╔', '═', '╗', Some(name));
        let b = self.st(f::BORDER);
        for y in 1..h - 1 {
            self.put(0, y, "║", b);
            self.put(w - 1, y, "║", b);
        }
        self.hrule(3, '╠', '═', '╣', None);
        self.hrule(h - 4, '╠', '═', '╣', Some(menu_title));
        self.hrule(h - 1, '╚', '═', '╝', None);
        (4, h - 4)
    }

    /// The two menu lines (commands Capitalized, screens UPPERCASE).
    pub fn menu(&mut self, line1: &str, line2: &str) {
        let h = self.h();
        let w = self.w();
        let st = self.st(f::TEXT);
        // Original spacing: items two spaces apart, starting in column 2.
        // Only lines of menu items (every word capitalised) get the two-space spacing;
        // help sentences in the second line are shown as they are.
        let norm = |l: &str| {
            let menu_like = l.split_whitespace().all(|w| !w.starts_with(|c: char| c.is_ascii_lowercase()));
            if !menu_like {
                return l.trim().to_string();
            }
            // Single spaces become two; wider gaps (as in the original's own texts) stay.
            let mut out = String::new();
            let mut gap = 0usize;
            for ch in l.trim().chars() {
                if ch == ' ' {
                    gap += 1;
                } else {
                    if gap > 0 {
                        out.push_str(&" ".repeat(gap.max(2)));
                    }
                    gap = 0;
                    out.push(ch);
                }
            }
            out
        };
        let (line1, line2) = (norm(line1), norm(line2));
        let (line1, line2) = (line1.as_str(), line2.as_str());
        self.fill(1, h - 3, w - 2, 2, st);
        self.put(2, h - 3, line1, st);
        self.put(2, h - 2, line2, st);
        // Accent first letters of each word for discoverability.
        let acc = self.st(f::ACNT_TEXT);
        for (y, line) in [(h - 3, line1), (h - 2, line2)] {
            let mut start = true;
            for (i, ch) in line.chars().enumerate() {
                if ch == ' ' {
                    start = true;
                } else if start {
                    self.put(2 + i as u16, y, &ch.to_string(), acc);
                    start = false;
                }
            }
        }
    }

    /// Menu-area message / prompt lines.
    pub fn menu_text(&mut self, line1: &str, line2: &str, style1: Style) {
        let h = self.h();
        let w = self.w();
        let text = self.st(f::TEXT);
        self.fill(1, h - 3, w - 2, 2, text);
        self.put(2, h - 3, line1, style1);
        self.put(2, h - 2, line2, text);
    }

    /// A window's own menu: replaces the screen menu area and its title (as in SpG).
    pub fn screen_menu(&mut self, title: &str, line1: &str, line2: &str) {
        let h = self.h();
        self.hrule(h - 4, '╠', '═', '╣', Some(title));
        self.menu(line1, line2);
    }

    /// Full-width single-line separator inside the work area (Note / Step / MIDI Edit).
    pub fn sep(&mut self, y: u16) {
        let w = self.w();
        let b = self.st(f::BORDER);
        self.put(1, y, &"─".repeat((w - 2) as usize), b);
    }

    /// Single-line box with the title embedded in the top line (┌───TITLE───┐).
    pub fn window_single(&mut self, x: u16, y: u16, w: u16, h: u16, title: &str) -> (u16, u16) {
        let inner = (w - 2) as usize;
        let left = (inner - title.chars().count().min(inner)) / 2;
        self.window_single_at(x, y, w, h, title, left)
    }

    /// As `window_single` with an explicit number of dashes before the title.
    pub fn window_single_at(&mut self, x: u16, y: u16, w: u16, h: u16, title: &str, left: usize) -> (u16, u16) {
        let text = self.st(f::TEXT);
        let b = self.st(f::BORDER);
        self.fill(x, y, w, h, text);
        let inner = (w - 2) as usize;
        let tl = title.chars().count().min(inner);
        let left = left.min(inner - tl);
        let top = format!("┌{}{}{}┐", "─".repeat(left), title, "─".repeat(inner - tl - left));
        self.put(x, y, &top, b);
        self.put(x, y + h - 1, &format!("└{}┘", "─".repeat(inner)), b);
        for yy in y + 1..y + h - 1 {
            self.put(x, yy, "│", b);
            self.put(x + w - 1, yy, "│", b);
        }
        let hs = self.st(f::HEADINGS);
        self.put(x + 1 + left as u16, y, title, hs);
        (x + 1, y + 1)
    }

    /// A pop-up window box with title. Returns inner rect origin (x, y).
    pub fn window(&mut self, x: u16, y: u16, w: u16, h: u16, title: &str) -> (u16, u16) {
        let text = self.st(f::TEXT);
        let b = self.st(f::BORDER);
        self.fill(x, y, w, h, text);
        // Double-line frame like the original windows (╔═ TITLE ═╗).
        let inner = (w - 2) as usize;
        self.put(x, y, &format!("╔{}╗", "═".repeat(inner)), b);
        self.put(x, y + h - 1, &format!("╚{}╝", "═".repeat(inner)), b);
        for yy in y + 1..y + h - 1 {
            self.put(x, yy, "║", b);
            self.put(x + w - 1, yy, "║", b);
        }
        let t = format!(" {title} ");
        let hs = self.st(f::HEADINGS);
        self.put(x + (w + 1).saturating_sub(t.chars().count() as u16) / 2, y, &t, hs);
        (x + 1, y + 1)
    }

    /// A separator inside a window with an optional title (├── Menu ──┤).
    pub fn window_rule(&mut self, x: u16, y: u16, w: u16, title: &str) {
        let b = self.st(f::BORDER);
        let mut s = String::from("├");
        for _ in 0..w - 2 {
            s.push('─');
        }
        s.push('┤');
        self.put(x, y, &s, b);
        if !title.is_empty() {
            let t = format!(" {title} ");
            let ls = self.st(f::LABELS);
            self.put(x + (w.saturating_sub(t.chars().count() as u16)) / 2, y, &t, ls);
        }
    }

    pub fn reverse(&self, field: usize) -> Style {
        self.st(field).add_modifier(Modifier::REVERSED)
    }
}

/// Pad/truncate to width (left aligned).
pub fn pad(s: &str, w: usize) -> String {
    let mut out: String = s.chars().take(w).collect();
    while out.chars().count() < w {
        out.push(' ');
    }
    out
}

/// Right-align in width.
pub fn rpad(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n >= w {
        s.chars().take(w).collect()
    } else {
        format!("{}{}", " ".repeat(w - n), s)
    }
}

static SCREEN_W: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
static SCREEN_H: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// Set the screen size in cells when SPG draws its own window (no terminal).
pub fn set_screen_size(w: u16, h: u16) {
    SCREEN_W.store(w, std::sync::atomic::Ordering::Relaxed);
    SCREEN_H.store(h, std::sync::atomic::Ordering::Relaxed);
}

/// The screen size in cells: the window's, else the terminal's, else 80x25.
pub fn screen_size() -> (u16, u16) {
    let w = SCREEN_W.load(std::sync::atomic::Ordering::Relaxed);
    if w > 0 {
        return (w, SCREEN_H.load(std::sync::atomic::Ordering::Relaxed));
    }
    crossterm::terminal::size().unwrap_or((80, 25))
}
