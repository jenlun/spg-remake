//! Render a screen as the window would draw it: `screenshot OUT.ppm [keys] [scale] [rows] [SONG]`.
use ratatui::{backend::TestBackend, Terminal};
use spg_gui::render;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let out = a.first().cloned().unwrap_or_else(|| "shot.ppm".into());
    let keys = a.get(1).cloned().unwrap_or_default();
    let scale: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let rows: u16 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(25);
    std::env::set_var("SPG_PORT_SUFFIX", " shot");
    let cfg = spg_tui::config::Config::default();
    let engine = spg_engine::start(cfg.ports.clone().unwrap_or_default(), cfg.engine.clone());
    let mut app = spg_tui::app::App::new(cfg, engine);
    spg_tui::ui::set_screen_size(80, rows);
    if let Some(song) = a.get(4) {
        spg_tui::startup::load_initial(&mut app, std::path::Path::new(song));
    }
    for c in keys.chars() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let code = match c { '\n' => KeyCode::Enter, '`' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }
    let mut term = Terminal::new(TestBackend::new(80, rows))?;
    term.draw(|f| spg_tui::draw(&app, f))?;
    let mut g = render::Glyphs::new(scale);
    let (w, h) = (80 * 8 * scale, rows as usize * 16 * scale);
    let mut px = vec![0u32; w * h];
    render::draw(term.backend().buffer(), &mut g, &mut px, w, 0, 0, true, None);
    let mut data = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in px {
        data.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
    }
    std::fs::write(&out, data)?;
    Ok(())
}
