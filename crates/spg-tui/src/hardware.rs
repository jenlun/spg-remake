//! Hardware Configuration window ([F3] then H). In SpG it showed the VAPI driver and
//! interface; here it shows CoreMIDI endpoints and lets you map SpG ports to them.

use crate::app::App;
use crate::theme::f;
use crate::ui::{pad, Painter};
use crossterm::event::{KeyCode, KeyEvent};
use spg_midi::{list_destinations, list_sources, InAssign, OutAssign, PortConfig, MAX_PORTS};

#[derive(Default)]
pub struct HwState {
    pub sel: usize,
    pub cfg: Option<PortConfig>,
    pub dests: Vec<OutAssign>,
    pub srcs: Vec<InAssign>,
}

const NUM_INPUTS: usize = 2;

impl HwState {
    pub fn load(&mut self, ports: Option<PortConfig>) {
        let mut c = ports.unwrap_or_default();
        c.outputs.resize(MAX_PORTS, OutAssign::None);
        c.inputs.resize(NUM_INPUTS, InAssign::None);
        self.cfg = Some(c);
        self.refresh_lists();
    }
    fn refresh_lists(&mut self) {
        self.dests = std::iter::once(OutAssign::None)
            .chain(std::iter::once(OutAssign::Virtual))
            .chain(list_destinations().into_iter().map(|e| OutAssign::Endpoint { name: e.name, unique_id: e.unique_id }))
            .collect();
        self.srcs = [InAssign::None, InAssign::AllSources, InAssign::Virtual]
            .into_iter()
            .chain(list_sources().into_iter().map(|e| InAssign::Endpoint { name: e.name, unique_id: e.unique_id }))
            .collect();
    }
}

pub fn draw(app: &App, p: &mut Painter) {
    let (x0, y0, w, h) = (2u16, 4u16, 76u16, 19u16);
    let (ix, iy) = p.window(x0, y0, w, h, "Hardware Configuration");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let st = &app.hw;
    let Some(cfg) = &st.cfg else { return };
    let status = app.engine.status();
    p.put(ix + 1, iy, "Driver: CoreMIDI (macOS)", text);
    let n_dest = st.dests.len().saturating_sub(2);
    let n_src = st.srcs.len().saturating_sub(3);
    p.put(ix + 38, iy, &format!("Destinations: {n_dest}   Sources: {n_src}"), text);
    p.put(ix + 1, iy + 2, "MIDI output ports", lab);
    // Two columns of 8 ports. ◆ = endpoint present, o = missing.
    for (i, o) in cfg.outputs.iter().enumerate() {
        let (cx, y) = (ix + 1 + (i / 8) as u16 * 37, iy + 3 + (i % 8) as u16);
        let active = status.ports_active.get(i).copied().unwrap_or(false);
        let mark = if *o == OutAssign::None { ' ' } else if active { '◆' } else { 'o' };
        p.put(cx, y, &format!("{:>2}{}", i + 1, mark), text);
        let style = if st.sel == i { p.st(f::SEL_TEXT) } else { text };
        p.put(cx + 4, y, &pad(&o.label(), 32), style);
    }
    p.put(ix + 1, iy + 12, "MIDI inputs", lab);
    for (i, inp) in cfg.inputs.iter().enumerate() {
        let y = iy + 13 + i as u16;
        p.put(ix + 2, y, &format!("In {}", i + 1), text);
        let style = if st.sel == MAX_PORTS + i { p.st(f::SEL_TEXT) } else { text };
        p.put(ix + 10, y, &pad(&inp.label(), 44), style);
    }
    if let Some(e) = &status.last_error {
        let fl = p.st(f::FLASH);
        p.put(ix + 1, iy + 15, e, fl);
    }
    p.window_rule(x0, y0 + h - 3, w, "Hardware Configuration Menu");
    p.put(ix + 1, y0 + h - 2, "↑↓ select   + - change   Refresh   Save   [Esc] apply & close", text);
}

pub fn key(app: &mut App, k: KeyEvent) {
    let total = MAX_PORTS + NUM_INPUTS;
    match k.code {
        KeyCode::Up => app.hw.sel = (app.hw.sel + total - 1) % total,
        KeyCode::Down => app.hw.sel = (app.hw.sel + 1) % total,
        KeyCode::Right if app.hw.sel < 8 => app.hw.sel += 8,
        KeyCode::Left if (8..MAX_PORTS).contains(&app.hw.sel) => app.hw.sel -= 8,
        KeyCode::Char(c) if "+=-_ ".contains(c) => {
            let d: i32 = if c == '-' || c == '_' { -1 } else { 1 };
            let st = &mut app.hw;
            let sel = st.sel;
            let Some(cfg) = st.cfg.as_mut() else { return };
            if sel < MAX_PORTS {
                let cur = st.dests.iter().position(|o| *o == cfg.outputs[sel]).unwrap_or(0) as i32;
                let n = st.dests.len() as i32;
                cfg.outputs[sel] = st.dests[((cur + d).rem_euclid(n)) as usize].clone();
            } else {
                let i = sel - MAX_PORTS;
                let cur = st.srcs.iter().position(|o| *o == cfg.inputs[i]).unwrap_or(0) as i32;
                let n = st.srcs.len() as i32;
                cfg.inputs[i] = st.srcs[((cur + d).rem_euclid(n)) as usize].clone();
            }
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            app.hw.refresh_lists();
            app.engine.send(spg_engine::Cmd::RefreshPorts);
        }
        KeyCode::Char('s') | KeyCode::Char('S') => {
            apply(app);
            app.save_cfg();
        }
        KeyCode::Esc | KeyCode::Enter => {
            apply(app);
            app.window = None;
        }
        _ => {}
    }
}

fn apply(app: &mut App) {
    if let Some(mut c) = app.hw.cfg.clone() {
        // Trim trailing unassigned outputs so the port count matches what is used.
        while c.outputs.len() > 1 && c.outputs.last() == Some(&OutAssign::None) {
            c.outputs.pop();
        }
        app.cfg.ports = Some(c.clone());
        app.engine.send(spg_engine::Cmd::SetPorts(c));
    }
}
