//! SPG Remake in its own window: the same screens as the terminal, drawn with the IBM VGA
//! font, with every key (Shift-F, Option, Ins) delivered directly.

pub mod keys;
pub mod render;

use crossterm::event::{MouseButton as MB, MouseEvent, MouseEventKind};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use spg_tui::app::App;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState};
use winit::window::{Fullscreen, Window, WindowId};

const TICK: Duration = Duration::from_millis(20);

struct Gui {
    app: App,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    term: Terminal<TestBackend>,
    glyphs: render::Glyphs,
    /// Pixel size, cell scale, rows, offsets.
    size: (usize, usize),
    lay: (usize, u16, usize, usize),
    shown: Option<Buffer>,
    blink_on: bool,
    blink_at: Instant,
    mods: ModifiersState,
    pointer: Option<(u16, u16)>,
    held: Option<MB>,
    wheel: f64,
}

/// Run the UI in a window until the user quits.
pub fn run(app: App) -> anyhow::Result<()> {
    let mut b = EventLoop::builder();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        // No default menu: its Quit would bypass SPG's own quit prompt (Cmd-Q asks).
        b.with_default_menu(false);
    }
    let event_loop = b.build()?;
    spg_tui::ui::set_screen_size(80, 25);
    let mut gui = Gui {
        app,
        window: None,
        surface: None,
        term: Terminal::new(TestBackend::new(80, 25))?,
        glyphs: render::Glyphs::new(2),
        size: (0, 0),
        lay: (2, 25, 0, 0),
        shown: None,
        blink_on: true,
        blink_at: Instant::now(),
        mods: ModifiersState::empty(),
        pointer: None,
        held: None,
        wheel: 0.0,
    };
    event_loop.run_app(&mut gui)?;
    Ok(())
}

impl Gui {
    fn resize(&mut self, w: usize, h: usize) {
        if w == 0 || h == 0 {
            return;
        }
        self.size = (w, h);
        self.lay = render::layout(w, h);
        self.glyphs.set_scale(self.lay.0);
        spg_tui::ui::set_screen_size(80, self.lay.1);
        self.term.backend_mut().resize(80, self.lay.1);
        if let Some(s) = self.surface.as_mut() {
            let _ = s.resize(NonZeroU32::new(w as u32).unwrap(), NonZeroU32::new(h as u32).unwrap());
        }
        self.shown = None;
    }

    /// Draw the UI into the cell buffer; ask for a repaint when it changed.
    fn update(&mut self) {
        let app = &self.app;
        let _ = self.term.draw(|f| spg_tui::draw(app, f));
        let now = self.term.backend().buffer().clone();
        if self.shown.as_ref() != Some(&now) {
            self.shown = Some(now);
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }

    fn paint(&mut self) {
        let (w, h) = self.size;
        let Some(surface) = self.surface.as_mut() else { return };
        let Ok(mut out) = surface.buffer_mut() else { return };
        if out.len() != w * h {
            return;
        }
        out.fill(0);
        let be = self.term.backend();
        let cursor = be.cursor_visible().then(|| {
            let p = be.cursor_position();
            (p.x, p.y)
        });
        let (_, _, ox, oy) = self.lay;
        render::draw(be.buffer(), &mut self.glyphs, &mut out, w, ox, oy, self.blink_on, cursor);
        let _ = out.present();
    }

    fn cell_at(&self, p: PhysicalPosition<f64>) -> Option<(u16, u16)> {
        let (s, rows, ox, oy) = self.lay;
        let (x, y) = (p.x - ox as f64, p.y - oy as f64);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (c, r) = ((x as usize) / (render::CELL_W * s), (y as usize) / (render::CELL_H * s));
        (c < 80 && r < rows as usize).then_some((c as u16, r as u16))
    }

    fn mouse(&mut self, kind: MouseEventKind) {
        let Some((column, row)) = self.pointer else { return };
        if !self.app.cfg.mouse {
            return;
        }
        let modifiers = keys::mods(self.mods);
        spg_tui::mouse::handle(&mut self.app, MouseEvent { kind, column, row, modifiers });
    }

    fn quit_request(&mut self) {
        if self.app.prompt.is_none() {
            self.app.ask_quit();
        }
    }
}

impl ApplicationHandler for Gui {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("SPG Remake")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0));
        let window = match el.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                eprintln!("can't open a window: {e}");
                return el.exit();
            }
        };
        let ctx = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("softbuffer surface"));
        let size = window.inner_size();
        self.window = Some(window);
        self.resize(size.width as usize, size.height as usize);
        self.update();
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.quit_request(),
            WindowEvent::Resized(s) => self.resize(s.width as usize, s.height as usize),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(w) = &self.window {
                    let s = w.inner_size();
                    self.resize(s.width as usize, s.height as usize);
                }
            }
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                #[cfg(target_os = "macos")]
                let plain = {
                    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
                    event.key_without_modifiers()
                };
                #[cfg(not(target_os = "macos"))]
                let plain = event.logical_key.clone();
                if self.mods.super_key() {
                    // Cmd keys are the Mac's, not SpG's.
                    match &plain {
                        Key::Character(c) if c.as_str() == "q" || c.as_str() == "w" => self.quit_request(),
                        Key::Character(c) if c.as_str() == "m" => {
                            if let Some(w) = &self.window {
                                w.set_minimized(true);
                            }
                        }
                        Key::Character(c) if c.as_str() == "f" && self.mods.control_key() => {
                            if let Some(w) = &self.window {
                                w.set_fullscreen(if w.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) });
                            }
                        }
                        _ => {}
                    }
                } else if let Some(k) = keys::map(&event.logical_key, &plain, self.mods) {
                    self.app.handle_key(k);
                }
                self.update();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let c = self.cell_at(position);
                if c != self.pointer {
                    self.pointer = c;
                    match self.held {
                        Some(b) => self.mouse(MouseEventKind::Drag(b)),
                        None => self.mouse(MouseEventKind::Moved),
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => self.pointer = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => MB::Left,
                    MouseButton::Right => MB::Right,
                    MouseButton::Middle => MB::Middle,
                    _ => return,
                };
                match state {
                    ElementState::Pressed => {
                        self.held = Some(b);
                        self.mouse(MouseEventKind::Down(b));
                    }
                    ElementState::Released => {
                        self.held = None;
                        self.mouse(MouseEventKind::Up(b));
                    }
                }
                self.update();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => {
                        self.wheel += p.y / (render::CELL_H * self.lay.0) as f64;
                        let n = self.wheel.trunc();
                        self.wheel -= n;
                        n
                    }
                };
                for _ in 0..lines.abs() as usize {
                    self.mouse(if lines > 0.0 { MouseEventKind::ScrollUp } else { MouseEventKind::ScrollDown });
                }
                self.update();
            }
            _ => {}
        }
        if self.app.quit {
            el.exit();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.app.tick();
        if self.app.quit {
            return el.exit();
        }
        if self.blink_at.elapsed() >= Duration::from_millis(400) {
            self.blink_at = Instant::now();
            self.blink_on = !self.blink_on;
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        self.update();
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
    }
}
