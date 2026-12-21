//! Title screen at start. Its layout follows SpG 4.11's (references/golden/_.txt): a
//! double frame, a striped block logo on the left and a right-aligned text block at the
//! bottom right. The logo and the text are our own, not Voyetra's. The update question
//! (update.rs) is asked in the two bottom rows.

use crate::app::App;
use crate::theme::f;
use crate::ui::Painter;
use crate::update::{self, State};
use std::time::{Duration, Instant};

/// "SPG" in block letters; '#' is drawn striped (█ on even rows, ▐ on odd rows, like the
/// original's logo), each row shifted one column left of the one above (slanted).
const LOGO: [&str; 11] = [
    " ##########   ###########     ##########",
    "############  ############   ############",
    "####          ####     ####  ####",
    "####          ####     ####  ####",
    "###########   ############   ####   #####",
    " ###########  ###########    ####   #####",
    "        ####  ####           ####    ####",
    "        ####  ####           ####    ####",
    "############  ####           ############",
    "###########   ####            ##########",
    "",
];

/// How long the title stays up when nothing is asked (the original showed it while loading).
const SHOW: Duration = Duration::from_millis(2500);
/// Longest wait for the update check before the title closes anyway.
const CHECK_WAIT: Duration = Duration::from_secs(9);

pub struct Splash {
    pub since: Instant,
    /// Yes was answered: the install runs, its result is shown here.
    pub installing: bool,
}

impl Splash {
    pub fn new() -> Self {
        Splash { since: Instant::now(), installing: false }
    }
}

impl Default for Splash {
    fn default() -> Self {
        Self::new()
    }
}

pub fn text_lines() -> Vec<String> {
    vec![
        "S P G   R E M A K E".into(),
        "An unofficial remake of Voyetra Sequencer Plus Gold 4.11".into(),
        format!("Version {}", env!("CARGO_PKG_VERSION")),
        "Copyright (c) 2026 Jens Lundberg.  MIT licence.".into(),
        "Not affiliated with Voyetra Technologies.".into(),
        "github.com/jenlun/spg-remake".into(),
    ]
}

pub fn draw(app: &App, p: &mut Painter) {
    let (w, h) = (p.w(), p.h());
    let text = p.st(f::TEXT);
    let border = p.st(f::BORDER);
    p.fill(0, 0, w, h, text);
    p.hrule(0, '╔', '═', '╗', None);
    for y in 1..h - 1 {
        p.put(0, y, "║", border);
        p.put(w - 1, y, "║", border);
    }
    p.hrule(h - 1, '╚', '═', '╝', None);
    // Taller windows: keep the picture centred above the two bottom rows.
    let dy = (h - 25) / 2;
    let logo = p.st(f::LABELS);
    let rows = LOGO.len() as u16;
    let span = LOGO.iter().map(|l| l.len() as u16).max().unwrap_or(0) + rows - 1;
    let left = (w - span) / 2;
    for (r, line) in LOGO.iter().enumerate() {
        let y = 2 + dy + r as u16;
        let x0 = left + (rows - 1 - r as u16);
        let ch = if r % 2 == 0 { '█' } else { '▐' };
        for (i, c) in line.chars().enumerate() {
            if c == '#' {
                p.put(x0 + i as u16, y, &ch.to_string(), logo);
            }
        }
    }
    let lines = text_lines();
    let head = p.st(f::HEADINGS);
    for (i, l) in lines.iter().enumerate() {
        let y = 15 + dy + i as u16;
        // Right-aligned two columns inside the frame, as in the original.
        let x = 77 - l.chars().count() as u16;
        p.put(x, y, l, if i == 0 { head } else { text });
    }
    if app.prompt.is_none() {
        if let Some(s) = status_line(app) {
            p.put(2, h - 3, &s, text);
        }
    }
}

fn status_line(app: &App) -> Option<String> {
    match app.updater.as_ref()?.state() {
        State::Checking => Some("Checking for updates...".into()),
        State::Installing(m) => Some(m),
        State::Installed(_) => Some("Starting the new version...".into()),
        _ => None,
    }
}

/// Called from App::tick while the title is up (and after, for a late check result).
pub fn tick(app: &mut App) {
    let state = app.updater.as_ref().map(|u| u.state());
    match &state {
        Some(State::Installed(bundle)) => {
            update::relaunch(bundle);
            app.quit = true;
            return;
        }
        Some(State::Available(r)) if !app.update_offered => {
            app.update_offered = true;
            if app.splash.is_some() {
                let rel = r.clone();
                app.ask_choice(format!("SPG Remake {} is available. Update now?", r.version), &["Yes", "No"], move |a, i| {
                    if i == 0 {
                        if let Some(s) = a.splash.as_mut() {
                            s.installing = true;
                        }
                        if let Some(u) = &a.updater {
                            u.install(rel);
                        }
                    } else {
                        a.splash = None;
                    }
                });
                app.hint(format!("Yes downloads and installs it, then restarts SPG Remake. This is {}.", env!("CARGO_PKG_VERSION")));
            } else {
                app.msg(format!("SPG Remake {} is available: it is offered when SPG Remake starts", r.version));
            }
        }
        Some(State::InstallFailed(e)) if app.splash.as_ref().map(|s| s.installing).unwrap_or(false) => {
            if let Some(s) = app.splash.as_mut() {
                s.installing = false;
            }
            let second = if e.starts_with("Can't write") {
                "The disk image is open: drag SPG Remake to Applications. Press any key."
            } else {
                "Press any key to continue."
            };
            app.any_key(format!("Update failed: {e}"), second, |a| a.splash = None);
        }
        _ => {}
    }
    let Some(s) = &app.splash else { return };
    if app.prompt.is_some() || s.installing {
        return;
    }
    let checking = matches!(state, Some(State::Checking)) && s.since.elapsed() < CHECK_WAIT;
    if s.since.elapsed() >= SHOW && !checking {
        app.splash = None;
    }
}

/// A key while the title is up (no prompt open): closes it, unless installing.
pub fn key(app: &mut App) {
    if !app.splash.as_ref().map(|s| s.installing).unwrap_or(false) {
        app.splash = None;
    }
}
