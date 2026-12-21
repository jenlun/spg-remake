//! Sequencer Plus Gold remake — terminal UI.

pub mod analyzer;
pub mod app;
pub mod config;
pub mod edit;
pub mod files;
pub mod globals;
pub mod help;
pub mod librarian;
pub mod hardware;
pub mod main_screen;
pub mod mouse;
pub mod notepad;
pub mod options;
pub mod setup;
pub mod splash;
pub mod startup;
pub mod status;
pub mod tempo_win;
pub mod theme;
pub mod ui;
pub mod update;
pub mod view;
pub mod windows;
pub mod xforms;

use app::{App, PromptKind, ScreenId, WindowId};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::{execute, terminal};
use ratatui::backend::CrosstermBackend;
use ratatui::{Frame, Terminal};
use std::io::stdout;
use std::time::Duration;
use theme::f;
use ui::Painter;

pub fn draw(app: &App, frame: &mut Frame) {
    let full = frame.area();
    let theme = app.cfg.theme.clone();
    if full.width >= ui::WIDTH && full.height >= 25 {
        if let Some((x, y)) = prompt_cursor(app, full.height) {
            frame.set_cursor_position((full.x + (full.width - ui::WIDTH) / 2 + x, full.y + y));
        }
    }
    if app.prompt.is_none() && app.screen() == ScreenId::Notepad && app.window.is_none() && app.help_sel.is_none() && full.width >= ui::WIDTH && full.height >= 25 {
        let (x, y) = notepad::cursor(app);
        frame.set_cursor_position((full.x + (full.width - ui::WIDTH) / 2 + x, full.y + y));
    }
    if app.prompt.is_none() && app.window.is_none() && full.width >= ui::WIDTH && full.height >= 25 {
        if let Some((x, y)) = analyzer::cursor(app) {
            frame.set_cursor_position((full.x + (full.width - ui::WIDTH) / 2 + x, full.y + y));
        }
    }
    let buf = frame.buffer_mut();
    if full.width < ui::WIDTH || full.height < 25 {
        let mut p = Painter::new(buf, full, &theme);
        let t = p.st(f::TEXT);
        p.put(0, 0, "Sequencer Plus needs a terminal of at least 80x25.", t);
        return;
    }
    let mut p = Painter::new(buf, full, &theme);
    if app.splash.is_some() {
        splash::draw(app, &mut p);
        return draw_prompt(app, &mut p);
    }
    match app.screen() {
        ScreenId::Main => main_screen::draw(app, &mut p),
        ScreenId::View => view::draw(app, &mut p),
        ScreenId::Edit => edit::draw(app, &mut p),
        ScreenId::Notepad => notepad::draw(app, &mut p),
        ScreenId::Files => files::draw(app, &mut p),
        ScreenId::Setup => setup::draw(app, &mut p),
        ScreenId::Analyzer => analyzer::draw(app, &mut p),
        ScreenId::Arranger => librarian::draw_arranger(app, &mut p),
    }
    if app.window == Some(WindowId::Help) {
        return options::draw_help(&mut p);
    }
    match app.window {
        Some(WindowId::Help) => {}
        Some(WindowId::Options) => options::draw(app, &mut p),
        Some(WindowId::Hardware) => hardware::draw(app, &mut p),
        Some(WindowId::PlayRange) => windows::draw_play_range(app, &mut p),
        Some(WindowId::PunchIn) => windows::draw_punch(app, &mut p),
        Some(WindowId::Markers) => windows::draw_markers(app, &mut p),
        Some(WindowId::BarNumber) => windows::draw_barnum(app, &mut p),
        Some(WindowId::Xforms) => xforms::draw(app, &mut p),
        Some(WindowId::KeySig) => xforms::draw_keysig(app, &mut p),
        Some(WindowId::SuperQuant) => {
            // Opened from the Transforms window, which stays visible underneath.
            xforms::draw(app, &mut p);
            xforms::draw_superq(app, &mut p)
        }
        Some(WindowId::Config) => globals::draw_config(app, &mut p),
        Some(WindowId::DisplaySetup) => globals::draw_display(app, &mut p),
        Some(WindowId::Ddl) => globals::draw_ddl(app, &mut p),
        Some(WindowId::Metronome) => globals::draw_metronome(app, &mut p),
        Some(WindowId::Thru) => globals::draw_thru(app, &mut p),
        Some(WindowId::Sync) => globals::draw_sync(app, &mut p),
        Some(WindowId::Qwerty) => globals::draw_qwerty(app, &mut p),
        Some(WindowId::ProgName) => librarian::draw_prog_window(app, &mut p),
        Some(WindowId::Tempo) | None => {}
    }
    draw_prompt(app, &mut p);
}

/// The question with the gap before the value: two spaces after a colon, one after
/// other text, none when the text already ends in a space.
fn prompt_prefix(t: &str) -> String {
    // A text ending in '/' is the first half of an n/n answer typed in two parts.
    let sep = if t.is_empty() || t.ends_with(' ') || t.ends_with('/') {
        ""
    } else if t.ends_with(':') {
        "  "
    } else {
        " "
    };
    format!("{t}{sep}")
}

/// Where the terminal cursor goes while typing into a prompt (the original shows its
/// hardware cursor after the input), relative to the 80-column canvas of height `h`.
fn prompt_cursor(app: &App, h: u16) -> Option<(u16, u16)> {
    let pr = app.prompt.as_ref()?;
    matches!(pr.kind, PromptKind::Text { .. } | PromptKind::Number { .. })
        .then(|| (2 + (prompt_prefix(&pr.text).chars().count() + pr.input.chars().count()) as u16, h - 3))
}

fn draw_prompt(app: &App, p: &mut Painter) {
    let acc = p.st(f::ACNT_TEXT);
    if let Some(pr) = &app.prompt {
        // Layout of the original's prompts: the question, then the value or current
        // answer in bright; the second line is a help line.
        let text_st = p.st(f::TEXT);
        let h = p.h();
        p.menu_text("", "", text_st);
        let (value, line2) = match &pr.kind {
            PromptKind::Text { .. } => (pr.input.clone(), "Press ESC to avoid making a change".to_string()),
            PromptKind::Number { .. } => (pr.input.clone(), "Press +,-,[,] for small or large increments. ESC to leave unchanged.".to_string()),
            PromptKind::Choice { options, sel } => {
                let desc = pr.descs.get(*sel).cloned();
                if pr.text.is_empty() {
                    // Options in a row, the selected one highlighted; its description below.
                    let mut x = 2u16;
                    for (i, o) in options.iter().enumerate() {
                        let st = if i == *sel { p.st(f::SEL_TEXT) } else { text_st };
                        p.put(x, h - 3, o, st);
                        x += o.chars().count() as u16 + 4;
                    }
                    let l2 = if pr.hint.is_empty() { desc.unwrap_or_default() } else { pr.hint.clone() };
                    p.put(2, h - 2, &l2, text_st);
                    return;
                }
                // A value being typed replaces the shown option, one space after the text.
                if let Some(t) = &pr.typed {
                    let text_st = p.st(f::TEXT);
                    let l1 = format!("{} ", pr.text);
                    p.put(2, h - 3, &l1, text_st);
                    p.put(2 + l1.chars().count() as u16, h - 3, t, acc);
                    let l2 = if pr.hint.is_empty() { String::new() } else { pr.hint.clone() };
                    p.put(2, h - 2, &l2.chars().take(p.w() as usize - 3).collect::<String>(), text_st);
                    return;
                }
                let others = if options.len() > 2 { options.join("  ") } else { String::new() };
                let ans = if pr.quiet { String::new() } else { options.get(*sel).cloned().unwrap_or_default() };
                (ans, desc.unwrap_or(others))
            }
        };
        let l1 = prompt_prefix(&pr.text);
        p.put(2, h - 3, &l1, text_st);
        let x = 2 + l1.chars().count() as u16;
        p.put(x, h - 3, &value, acc);
        let l2 = if pr.hint.is_empty() { line2 } else { pr.hint.clone() };
        // Long help lines are cut at the frame (original 4.11).
        let l2: String = l2.chars().take(p.w() as usize - 3).collect();
        p.put(2, h - 2, &l2, text_st);
    } else if let (Some(i), Some((l1, l2, items))) = (app.help_sel, help::current_menu(app)) {
        // Menu help: the line holding the item, highlighted, and its description.
        let item = items.get(i).map(|x| x.0).unwrap_or("");
        let on_first = l1.split_whitespace().any(|w| w == item);
        let line = if on_first { l1 } else { l2 };
        let norm = line.split_whitespace().collect::<Vec<_>>().join("  ");
        let text = help::text(app, i);
        let h = p.h();
        p.menu(&norm, "");
        let t = p.st(f::TEXT);
        p.put(2, h - 2, &text, t);
        let mut x = 2u16;
        for wd in norm.split("  ") {
            if wd == item {
                let sel = p.st(f::SEL_TEXT);
                p.put(x, h - 3, wd, sel);
            }
            x += wd.chars().count() as u16 + 2;
        }
    } else if app.transport() == spg_engine::Transport::WaitingSync {
        p.menu_text("Waiting for external sync", "Press any key to stop waiting", acc);
    } else if let Some((m, _)) = &app.message {
        let h = p.h();
        let w = p.w();
        let text = p.st(f::TEXT);
        p.fill(1, h - 2, w - 2, 1, text);
        let fl = p.st(f::FLASH);
        p.put(2, h - 2, m, fl);
    }
}

/// Run the UI until the user quits.
pub fn run(mut app: App) -> anyhow::Result<()> {
    terminal::enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, terminal::EnterAlternateScreen, crossterm::cursor::Hide)?;
    let mouse = app.cfg.mouse;
    if mouse {
        execute!(out, EnableMouseCapture)?;
    }
    let enhanced = terminal::supports_keyboard_enhancement().unwrap_or(false);
    if enhanced {
        execute!(out, PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES))?;
    }
    let backend = CrosstermBackend::new(out);
    let mut term = Terminal::new(backend)?;
    let result = (|| -> anyhow::Result<()> {
        while !app.quit {
            app.tick();
            term.draw(|f| draw(&app, f))?;
            if event::poll(Duration::from_millis(30))? {
                match event::read()? {
                    Event::Key(k) if k.kind != KeyEventKind::Release => app.handle_key(k),
                    Event::Mouse(m) => mouse::handle(&mut app, m),
                    _ => {}
                }
            }
        }
        Ok(())
    })();
    let mut out = stdout();
    if enhanced {
        let _ = execute!(out, PopKeyboardEnhancementFlags);
    }
    if mouse {
        let _ = execute!(out, DisableMouseCapture);
    }
    let _ = execute!(out, terminal::LeaveAlternateScreen, crossterm::cursor::Show);
    let _ = terminal::disable_raw_mode();
    result
}
