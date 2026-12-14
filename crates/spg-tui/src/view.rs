//! View Screen + Block Moves (manual pp. 59–68).

use crate::app::{App, MarkerDisplay, ScreenId, WindowId};
use crate::theme::f;
use crate::ui::{pad, rpad, Painter};
use crate::{main_screen, status, windows};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use spg_core::measures::{self as ms, Rect};
use spg_core::{TimeSig, TEMP_BUFFER};
use spg_engine::Transport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelOp {
    Copy,
    Delete,
    Zap,
    BCopy,
    BDelete,
    BZap,
    BInsert,
    BReplace,
    /// Transform range (tracks × bars).
    Xform,
    /// Transform that uses only one track (Split, Merge, ReBar, Tap-Tempo).
    XformSingle,
}

impl SelOp {
    fn name(&self) -> &'static str {
        match self {
            SelOp::Copy | SelOp::BCopy => "COPY",
            SelOp::Delete | SelOp::BDelete => "DELETE",
            SelOp::Zap | SelOp::BZap => "ZAP",
            SelOp::BInsert => "INSERT",
            SelOp::BReplace => "REPLACE",
            SelOp::Xform | SelOp::XformSingle => "TRANSFORM",
        }
    }
    fn is_block(&self) -> bool {
        !matches!(self, SelOp::Copy | SelOp::Delete | SelOp::Zap | SelOp::XformSingle)
    }
    /// Needs a target position after the source range.
    fn needs_target(&self) -> bool {
        matches!(self, SelOp::BCopy | SelOp::BReplace)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub op: SelOp,
    pub anchor: (usize, usize),
    /// Source rectangle once chosen (target stage).
    pub source: Option<Rect>,
    /// Last Bar typed as digits in the range prompt (Copy / Delete / Zap).
    pub typed: Option<usize>,
}

#[derive(Default)]
pub struct ViewState {
    pub bar: usize,
    pub left: usize,
    pub top: usize,
    pub width: bool,
    pub block: bool,
    pub sel: Option<Selection>,
    pub last_range: Option<Rect>,
    /// Block command in progress, shown in the status area (original's Status window).
    pub blk: Option<BlockStatus>,
}

#[derive(Clone, Copy, Debug)]
pub struct BlockStatus {
    pub op: SelOp,
    pub src: Option<Rect>,
    pub dest: Option<(usize, usize)>,
    pub count: Option<usize>,
}

const MENU1: &str = "Add Copy Delete Goto-bar Insert Loop Mute Name Replace Solo Width";
const MENU2: &str = "Zap BLOCK EDIT FILES H_MULTI OPTIONS PUNCH-IN TEMPO XFORMS";
const BLOCK1: &str = "Copy Delete Goto-bar Insert Replace Zap";

/// x of the first bar column and the number of bar columns.
/// First bar column and number of bar columns. The column after the last one (x=78)
/// holds the "continues" arrow, as in SpG.
fn grid_geom(app: &App, w: u16) -> (u16, usize) {
    let x = if app.view.width { 5 } else { 42 };
    (x, (w - 2 - x) as usize)
}

pub fn rows(h: u16) -> usize {
    (h.saturating_sub(9)) as usize
}

fn term_size() -> (u16, u16) {
    { let (w, h) = crate::ui::screen_size(); (w.min(80), h.max(25)) }
}

/// Current selection rectangle (source stage) given the cursor.
fn sel_rect(app: &App) -> Option<Rect> {
    let s = app.view.sel?;
    if s.source.is_some() {
        return s.source;
    }
    let cur = (app.cur_track, app.view.bar);
    let r = Rect::from_corners(s.anchor, cur);
    Some(if s.op.is_block() { r } else { Rect { t0: s.anchor.0, t1: s.anchor.0, ..r } })
}

pub fn draw(app: &App, p: &mut Painter) {
    // While a transform's range or questions are on, the menu box carries its name.
    let xf = app.xform.chosen.filter(|_| app.view.sel.is_some()).or(app.xform.running.filter(|_| app.prompt.is_some()));
    let title = if app.hmulti.is_some() {
        "Multi Channel Rec Menu"
    } else if let Some(id) = xf {
        crate::xforms::name_of(id)
    } else if app.view.block {
        "Block Moves Menu"
    } else {
        "View Menu"
    };
    let (top, bottom) = p.frame(if app.view.block { "Block" } else { "View" }, title);
    if !app.view.block {
        // The Block Moves screen has an empty status area (original).
        status::draw(app, p);
    } else if let Some(bs) = app.view.blk.filter(|_| app.view.sel.is_some() || app.prompt.is_some()) {
        draw_block_status(p, &bs);
    }
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let b = p.st(f::BORDER);
    let (gx, ncols) = grid_geom(app, p.w());
    let nrows = (bottom - top - 1) as usize;
    // Header
    if !app.view.width {
        p.put(1, top, "Trk Name                Pt Ch Gp Prg", lab);
        for y in top..bottom {
            p.put(37, y, "│", b);
        }
    }
    let ruler = header_ruler(app, ncols);
    p.put(gx, top, &ruler, lab);
    p.put(gx - 3, top, "Bars→", lab);
    // Playback follows the cursor bar on the current track.
    let cursor_bar = play_bar(app).unwrap_or(app.view.bar);
    let sel = sel_rect(app);
    let block_tracks = app.hmulti.as_ref().map(|h| h.block(app.cur_track));
    for r in 0..nrows {
        let t = app.view.top + r;
        if t >= app.song.tracks.len() {
            break;
        }
        let y = top + 1 + r as u16;
        let tr = &app.song.tracks[t];
        let is_cur = t == app.cur_track;
        let in_block = block_tracks.as_ref().map(|b| b.contains(&t)).unwrap_or(false);
        let num_style = if is_cur || in_block { p.st(f::SEL_TEXT) } else { text };
        if !app.view.width {
            let num = if app.song.tempo_track == Some(t) { "  T".to_string() } else { rpad(&(t + 1).to_string(), 3) };
            p.put(1, y, &num, num_style);
            p.put(5, y, &pad(&tr.display_name(), 20), text);
            p.put(25, y, &rpad(&tr.port.to_string(), 2), text);
            p.put(28, y, &rpad(&tr.channel.to_string(), 2), text);
            p.put(31, y, &rpad(&tr.group.map(|c| c.to_string()).unwrap_or_else(|| ".".into()), 2), text);
            let prg = tr.program.map(|p| rpad(&p.to_string(), 3)).unwrap_or_else(|| " . ".into());
            p.put(34, y, &prg, text);
        }
        p.put(gx - 4, y, &rpad(&(t + 1).to_string(), 3), num_style);
        let n = tr.measures.len();
        // A bar counts as holding data when an event starts in it or a note sustains into it
        // (SpG stores the continuation of tied notes in that bar).
        let mut covered = vec![false; n];
        let starts = tr.measure_starts(app.song.ppq);
        for (i, m) in tr.measures.iter().enumerate() {
            for e in &m.events {
                covered[i] = true;
                if let spg_core::EventKind::Note { dur, .. } = e.kind {
                    let end = starts[i] + e.start + dur;
                    let mut j = i + 1;
                    while j < n && starts[j] < end {
                        covered[j] = true;
                        j += 1;
                    }
                }
            }
        }
        for c in 0..ncols {
            let bar = app.view.left + c;
            let ind = (bar + 1) % 8 == 0;
            let ch = if tr.muted && app.song.solo.is_none() {
                if bar == 0 {
                    'M'
                } else if ind {
                    '∙'
                } else {
                    '·'
                }
            } else if bar < n {
                if covered[bar] {
                    '■'
                } else {
                    '-'
                }
            } else if tr.looped && bar == n && n > 0 {
                'L'
            } else if ind {
                '∙'
            } else {
                '·'
            };
            let mut style = if ind { p.st(f::IND_BARS) } else { p.st(f::BARS) };
            if sel.map(|r| r.contains(t, bar)).unwrap_or(false) {
                style = p.st(f::SEL_BARS);
            }
            if is_cur && bar == cursor_bar && app.window.is_none() {
                style = p.st(f::SEL_BARS);
            }
            p.put(gx + c as u16, y, &ch.to_string(), style);
        }
        if n > app.view.left + ncols {
            p.put(gx + ncols as u16, y, "→", p.st(f::BARS));
        }
    }
    // Menu area
    if app.hmulti.is_some() {
        windows::draw_hmulti_menu(app, p);
    } else if let Some(s) = app.view.sel {
        let r = sel_rect(app).unwrap();
        let acc = p.st(f::ACNT_TEXT);
        if matches!(s.op, SelOp::Copy | SelOp::Delete | SelOp::Zap) {
            // The original's range prompt: First Bar is where the command started,
            // Last Bar follows the cursor (or the digits typed).
            let last = s.typed.map(|n| n.to_string()).unwrap_or_else(|| (app.view.bar + 1).to_string());
            let first = format!("First Bar :  {}", s.anchor.1 + 1);
            let text = p.st(f::TEXT);
            p.menu_text(&format!("{first:<19}Last Bar :  "), "Use + - [ ] ← → HOME END or enter Bar number directly. Press ESC to leave.", text);
            let h = p.h();
            p.put(2 + 13, h - 3, &(s.anchor.1 + 1).to_string(), acc);
            p.put(2 + 31, h - 3, &last, acc);
            return draw_tempo_win(app, p, bottom);
        }
        if matches!(s.op, SelOp::Xform | SelOp::XformSingle) && app.xform.chosen != Some(crate::xforms::XfId::RangeReBar) {
            // The original's transform range line (Track Range only for multi-track ones).
            let text = p.st(f::TEXT);
            let h = p.h();
            let (start, end) = crate::xforms::range_times(app, r);
            if s.op == SelOp::Xform {
                p.menu_text("", "←→↑↓: select tracks & bars.  'S' Start time.  'E' End time.  ESC Cancel.", text);
                p.put(2, h - 3, "Track Range :", text);
                p.put(17, h - 3, &(r.t0 + 1).to_string(), acc);
                p.put(21, h - 3, "-", text);
                p.put(24, h - 3, &(r.t1 + 1).to_string(), acc);
                p.put(28, h - 3, "Time Range :", text);
                p.put(42, h - 3, &start, acc);
                p.put(56, h - 3, "-", text);
                p.put(59, h - 3, &end, acc);
            } else {
                p.menu_text("", "←→: select bars.  'S' Start time.  'E' End time.  ESC Cancel.", text);
                p.put(2, h - 3, "Time Range :", text);
                p.put(16, h - 3, &start, acc);
                p.put(30, h - 3, "-", text);
                p.put(33, h - 3, &end, acc);
            }
            return draw_tempo_win(app, p, bottom);
        }
        if matches!(s.op, SelOp::BCopy | SelOp::BDelete | SelOp::BZap | SelOp::BInsert | SelOp::BReplace | SelOp::Xform) {
            // Four-field range prompt; in the destination stage it shows the box at the
            // destination.
            let text = p.st(f::TEXT);
            let h = p.h();
            let hint = if s.source.is_some() {
                "Move the selected tracks and measures to desired destination.  ESC to leave."
            } else {
                "Use cursor keys to select tracks and measures in range.   ESC to leave."
            };
            p.menu_text("", hint, text);
            let rr = match s.source {
                Some(src) => Rect { t0: app.cur_track, t1: app.cur_track + (src.t1 - src.t0), b0: app.view.bar, b1: app.view.bar + (src.b1 - src.b0) },
                None => r,
            };
            for (x, label, v) in [(2, "First Track :", rr.t0), (21, "Last Track :", rr.t1), (39, "First Bar :", rr.b0), (59, "Last Bar :", rr.b1)] {
                p.put(x, h - 3, label, text);
                p.put(x + label.len() as u16 + 2, h - 3, &(v + 1).to_string(), acc);
            }
            return draw_tempo_win(app, p, bottom);
        }
        let l1 = if s.source.is_some() {
            format!("{}: move cursor to the target (upper left) and press [Enter]", s.op.name())
        } else {
            format!(
                "{}: Bar {} Trk {}  to  Bar {} Trk {}   [Enter] accept  R reset  K keep  [Esc] abort",
                s.op.name(),
                r.b0 + 1,
                r.t0 + 1,
                r.b1 + 1,
                r.t1 + 1
            )
        };
        let l2 = "Use cursor keys to define the range".to_string();
        p.menu_text(&l1, &l2, acc);
    } else if app.view.block {
        p.menu(BLOCK1, "");
    } else {
        p.menu(MENU1, MENU2);
    }
    draw_tempo_win(app, p, bottom);
}

/// The original's Status window for Block commands (status area rows 1-2).
fn draw_block_status(p: &mut Painter, bs: &BlockStatus) {
    let t = p.st(f::TEXT);
    p.put(2, 1, &format!("{}:", bs.op.name()), t);
    let Some(r) = bs.src else { return };
    p.put(19, 1, &format!("First track: {}", r.t0 + 1), t);
    p.put(37, 1, &format!("Last track: {}", r.t1 + 1), t);
    if bs.op == SelOp::BInsert {
        p.put(2, 2, &format!("Insert bar:{}", r.b0 + 1), t);
        p.put(54, 2, &format!("Insert count: {}", r.nbars()), t);
        return;
    }
    p.put(2, 2, &format!("Start bar: {}", r.b0 + 1), t);
    p.put(19, 2, &format!("End bar: {}", r.b1 + 1), t);
    if let Some((dt, db)) = bs.dest {
        p.put(54, 1, &format!("Dest track:     {}", dt + 1), t);
        p.put(37, 2, &format!("Dest bar: {}", db + 1), t);
    }
    if let Some(n) = bs.count {
        p.put(54, 2, &format!("Insert count: {n}"), t);
    }
}

fn draw_tempo_win(app: &App, p: &mut Painter, bottom: u16) {
    if app.window == Some(WindowId::Tempo) {
        crate::tempo_win::draw(app, p, bottom);
    }
}

fn header_ruler(app: &App, ncols: usize) -> String {
    let mut line: Vec<char> = vec![' '; ncols];
    let show_bars = app.marker_display != MarkerDisplay::Markers;
    if show_bars {
        let mut c = 0;
        while c < ncols {
            let bar = app.view.left + c + 1;
            if bar % 8 == 0 {
                let label: Vec<char> = format!("↓{bar}").chars().collect();
                for (i, ch) in label.iter().enumerate() {
                    if c + i < ncols {
                        line[c + i] = *ch;
                    }
                }
            }
            c += 1;
        }
    }
    if app.marker_display != MarkerDisplay::Bars {
        for (i, m) in app.song.markers.iter().enumerate() {
            let Some(m) = m else { continue };
            let Some((bar, _)) = app.song.tracks[app.ruler_or_current()].measure_at(m.pos, app.song.ppq) else { continue };
            if bar < app.view.left || bar >= app.view.left + ncols {
                continue;
            }
            let c = bar - app.view.left;
            let label: Vec<char> = if app.marker_display == MarkerDisplay::Markers {
                format!("[{}]{}", (i + 1) % 10, m.name).chars().collect()
            } else {
                format!("[{}]", (i + 1) % 10).chars().collect()
            };
            for (j, ch) in label.iter().enumerate() {
                if c + j < ncols {
                    line[c + j] = *ch;
                }
            }
        }
    }
    line.into_iter().collect()
}

/// The bar being played on the current track, counting on in the default meter
/// past the track's end (an empty or short track still shows the position).
pub(crate) fn play_bar(app: &App) -> Option<usize> {
    let st = app.engine.status();
    if st.transport == Transport::Stopped {
        return None;
    }
    let t = st.tick.max(0);
    let ppq = app.song.ppq;
    let tr = &app.song.tracks[app.cur_track];
    if let Some((i, _)) = tr.measure_at(t, ppq) {
        return Some(i);
    }
    let past = (t - tr.length(ppq)) / app.song.default_ts.bar_len(ppq);
    Some(tr.measures.len() + past as usize)
}

/// While playing, page the bar grid so the played bar stays on screen.
pub fn follow_play(app: &mut App) {
    let Some(b) = play_bar(app) else { return };
    let (_, ncols) = grid_geom(app, term_size().0);
    if b < app.view.left || b >= app.view.left + ncols {
        app.view.left = b;
    }
}

fn ensure_visible(app: &mut App) {
    let (w, h) = term_size();
    let (_, ncols) = grid_geom(app, w);
    let nrows = rows(h);
    let b = app.view.bar;
    if b < app.view.left {
        app.view.left = b;
    } else if b >= app.view.left + ncols {
        app.view.left = b + 1 - ncols;
    }
    let t = app.cur_track;
    if t < app.view.top {
        app.view.top = t;
    } else if t >= app.view.top + nrows {
        app.view.top = t + 1 - nrows;
    }
}

fn set_track(app: &mut App, t: isize) {
    let n = app.song.tracks.len() as isize;
    app.set_current_track(t.clamp(0, n - 1) as usize);
    ensure_visible(app);
}

fn set_bar(app: &mut App, b: isize) {
    app.view.bar = b.clamp(0, 9998) as usize;
    let tr = app.cur_track;
    app.position = app.song.bar_start_on_track(tr, app.view.bar);
    ensure_visible(app);
}

/// Jump to a marker (Shift+digit).
fn jump_marker(app: &mut App, n: usize) {
    if let Some(Some(m)) = app.song.markers.get(n) {
        let pos = m.pos;
        let ruler = app.ruler_or_current();
        let bar = app.song.tracks[ruler].measure_at(pos, app.song.ppq).map(|(i, _)| i).unwrap_or(0);
        set_bar(app, bar as isize);
    } else {
        app.msg(format!("Marker {} is not set", (n + 1) % 10));
    }
}

pub fn key(app: &mut App, k: KeyEvent) {
    // A transform's questions are over (answered or Esc).
    app.xform.running = None;
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    if app.hmulti.is_some() && windows::hmulti_key(app, k, app.view.bar) {
        return;
    }
    let (w, h) = term_size();
    let (_, ncols) = grid_geom(app, w);
    let nrows = rows(h) as isize;
    let bar = app.view.bar as isize;
    let cur = app.cur_track as isize;
    // Cursor movement (also while defining ranges).
    match k.code {
        KeyCode::Up => return set_track(app, cur - 1),
        KeyCode::Down => return set_track(app, cur + 1),
        KeyCode::Left if ctrl => return set_bar(app, bar - 8),
        KeyCode::Right if ctrl => return set_bar(app, bar + 8),
        KeyCode::Left => return set_bar(app, bar - 1),
        KeyCode::Right => return set_bar(app, bar + 1),
        KeyCode::Home if ctrl => return set_bar(app, 0),
        KeyCode::End if ctrl => {
            let n = app.song.tracks[app.cur_track].measures.len() as isize;
            return set_bar(app, (n - 1).max(0));
        }
        KeyCode::Home => {
            app.view.left = app.view.left.saturating_sub(ncols);
            return set_bar(app, bar - ncols as isize);
        }
        KeyCode::End => {
            app.view.left += ncols;
            return set_bar(app, bar + ncols as isize);
        }
        KeyCode::PageUp if ctrl => return set_track(app, 0),
        KeyCode::PageDown if ctrl => return set_track(app, app.song.tracks.len() as isize - 1),
        KeyCode::PageUp => return set_track(app, cur - nrows),
        KeyCode::PageDown => return set_track(app, cur + nrows),
        KeyCode::Tab | KeyCode::BackTab => {
            let back = k.code == KeyCode::BackTab || shift;
            let n = app.song.tracks.len();
            let mut i = app.cur_track;
            for _ in 0..n {
                i = if back { (i + n - 1) % n } else { (i + 1) % n };
                if app.song.tracks[i].is_recorded() {
                    return set_track(app, i as isize);
                }
            }
            return;
        }
        _ => {}
    }
    // Shift+digit: markers (US layout shifted digits too).
    if let KeyCode::Char(c) = k.code {
        if let Some(i) = "!@#$%^&*()".find(c).or_else(|| if shift && c.is_ascii_digit() { c.to_digit(10).map(|d| ((d + 9) % 10) as usize) } else { None }) {
            return jump_marker(app, i);
        }
    }
    if app.view.sel.is_some() {
        return sel_key(app, k);
    }
    if app.view.block {
        return block_key(app, k);
    }
    match k.code {
        KeyCode::Esc => app.pop_screen(),
        KeyCode::Char(' ') => {
            let b = app.view.bar;
            app.toggle_play(b, false);
        }
        KeyCode::Insert => edit_bar(app, |a| ms::ins_key(&mut a.song, a.cur_track, a.view.bar)),
        KeyCode::Char('n') if ctrl => edit_bar(app, |a| ms::ins_key(&mut a.song, a.cur_track, a.view.bar)),
        KeyCode::Delete => edit_bar(app, |a| ms::del_key(&mut a.song.tracks[a.cur_track], a.view.bar)),
        KeyCode::Backspace => {
            if app.view.bar > 0 {
                edit_bar(app, |a| ms::del_key(&mut a.song.tracks[a.cur_track], a.view.bar - 1));
                set_bar(app, bar - 1);
            }
        }
        KeyCode::Char(c) if ctrl => match c {
            'r' => {
                if !app.is_running() {
                    app.rec_armed = !app.rec_armed;
                    if app.rec_armed {
                        app.msg(format!("Record armed from bar {} — press [Spacebar]", app.view.bar + 1));
                    }
                }
            }
            'b' | 'j' | 'c' | 'o' | 'p' | 'g' => main_screen::ctrl_key(app, c),
            _ => {}
        },
        KeyCode::Char(c) => command(app, c.to_ascii_uppercase()),
        _ => {}
    }
}

fn edit_bar(app: &mut App, f: impl FnOnce(&mut App)) {
    if app.is_running() {
        return app.msg("Stop playback first");
    }
    app.checkpoint();
    f(app);
    app.sync();
}

/// The original's buffer prompt ("Into Buffer? Temp", "Buffer to INSERT :  Temp"):
/// + - step through Temp, 0..9; T or a digit picks one.
/// The original's Replace confirmation (View and Edit).
pub(crate) fn destroy_lines(bar: usize, nbars: usize, copies: usize, b: usize) -> (String, String) {
    let what = if nbars == 1 { format!("Bar {} ", bar + 1) } else { format!("Bar {} through Bar {}", bar + 1, bar + nbars) };
    let copies = format!("it with {copies} {} of {}.", if copies == 1 { "copy" } else { "copies" }, buffer_label(b));
    (format!("About to destroy {what} in current Track, and replace"), format!("{copies:<39}Press '◄─┘' to continue, Esc to exit."))
}

/// "Temp Buffer" / "Buffer 3".
pub(crate) fn buffer_label(b: usize) -> String {
    if b == TEMP_BUFFER {
        "Temp Buffer".to_string()
    } else {
        format!("Buffer {b}")
    }
}

pub(crate) fn ask_buffer(app: &mut App, text: &str, f: impl FnOnce(&mut App, usize) + 'static) {
    let opts = ["Temp", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    app.ask_choice(text, &opts, move |a, i| f(a, if i == 0 { TEMP_BUFFER } else { i - 1 }));
    app.hint(" ");
}

fn buffer_name(b: usize) -> String {
    if b == TEMP_BUFFER {
        "Temp".into()
    } else {
        b.to_string()
    }
}

fn start_sel(app: &mut App, op: SelOp) {
    if matches!(op, SelOp::BCopy | SelOp::BDelete | SelOp::BZap | SelOp::BInsert | SelOp::BReplace) {
        app.view.blk = Some(BlockStatus { op, src: None, dest: None, count: None });
    }
    app.view.sel = Some(Selection { op, anchor: (app.cur_track, app.view.bar), source: None, typed: None });
}

fn command(app: &mut App, c: char) {
    let t = app.cur_track;
    match c {
        'A' => {
            let cur = ms::ts_at(&app.song, t, app.view.bar);
            app.ask_number("How many Bar(s) to insert?         ", "", 1, 1, 999, move |a, n| {
                a.ask_text(format!("DEFAULT Time Signature is {cur}.  Select New Time Signature?"), "", 5, move |a, s| {
                    let ts = if s.trim().is_empty() {
                        cur
                    } else {
                        let Some(ts) = parse_ts(&s, a.song.ppq) else { return a.msg("Invalid time signature") };
                        ts
                    };
                    a.checkpoint();
                    let (t, b) = (a.cur_track, a.view.bar);
                    let pts = ms::ts_at(&a.song, t, b);
                    ms::add_blank(&mut a.song.tracks[t], b, n as usize, ts, pts);
                    a.sync();
                });
                a.hint("Press ◄─┘ to use current value, or enter number ( ESC to leave)");
            });
            app.hint(" ");
        }
        'C' => start_sel(app, SelOp::Copy),
        'D' => start_sel(app, SelOp::Delete),
        'Z' => start_sel(app, SelOp::Zap),
        'G' => goto_bar(app),
        'I' => ask_buffer(app, "Buffer to INSERT :", |a, b| {
            a.ask_number("Repeat Buffer how many times : ", "", 1, 1, 999, move |a, n| {
                if a.song.buffers[b].as_ref().map(|v| v.is_empty()).unwrap_or(true) {
                    return a.msg(format!("Buffer {} is empty", buffer_name(b)));
                }
                a.checkpoint();
                let (t, bar) = (a.cur_track, a.view.bar);
                let bars = a.song.buffers[b].clone().unwrap_or_default();
                let pts = ms::ts_at(&a.song, t, bar);
                ms::insert_bars(&mut a.song.tracks[t], bar, &bars, n as usize, pts);
                a.sync();
            });
            a.hint("Use + - [ ] or enter number directly. Press ESC to leave.");
        }),
        'R' => ask_buffer(app, "Buffer to REPLACE :", |a, b| {
            a.ask_number("Repeat Buffer how many times : ", "", 1, 1, 999, move |a, n| {
                let Some(buf_bars) = a.song.buffers[b].clone().filter(|v| !v.is_empty()) else {
                    return a.msg(format!("Buffer {} is empty", buffer_name(b)));
                };
                let n = n as usize;
                let bars: Vec<_> = (0..n).flat_map(|_| buf_bars.iter().cloned()).collect();
                let (t, bar) = (a.cur_track, a.view.bar);
                let (l1, l2) = destroy_lines(bar, bars.len(), n, b);
                a.confirm_text(
                    l1,
                    l2,
                    move |a| {
                        a.checkpoint();
                        let pts = ms::ts_at(&a.song, t, bar);
                        ms::replace_bars(&mut a.song.tracks[t], bar, &bars, pts);
                        a.sync();
                    },
                );
            });
            a.hint("Use + - [ ] or enter number directly. Press ESC to leave.");
        }),
        'L' | 'M' | 'N' | 'S' => main_screen::command(app, c),
        'W' => app.view.width = !app.view.width,
        'B' => app.view.block = true,
        'E' => {
            let b = app.view.bar;
            crate::edit::open(app, b)
        }
        'X' => crate::xforms::open(app),
        'F' => app.push_screen(ScreenId::Files),
        'H' => windows::enter_hmulti(app),
        'O' => app.window = Some(WindowId::Options),
        'P' => {
            windows::punch_defaults(app);
            app.window = Some(WindowId::PunchIn)
        }
        'T' => crate::tempo_win::open(app),
        _ => {}
    }
}

pub fn parse_ts(s: &str, ppq: u16) -> Option<TimeSig> {
    let (n, d) = s.trim().split_once('/')?;
    let ts = TimeSig::new(n.trim().parse().ok()?, d.trim().parse().ok()?);
    ts.is_valid(ppq).then_some(ts)
}

pub fn goto_bar(app: &mut App) {
    let cur = app.view.bar as i64 + 1;
    app.ask_number("Enter BAR number to goto :", "", cur, 1, 9999, |a, n| {
        a.view.bar = (n - 1) as usize;
        // "Entering the current measure centres it on screen."
        let (w, _) = term_size();
        let (_, ncols) = grid_geom(a, w);
        a.view.left = a.view.bar.saturating_sub(ncols / 2);
        ensure_visible(a);
    });
    app.hint("Press ESC to avoid making a change");
}

fn block_key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc => app.view.block = false,
        KeyCode::Char(' ') => {
            let b = app.view.bar;
            app.toggle_play(b, false);
        }
        KeyCode::Char(c) => match c.to_ascii_uppercase() {
            'C' => start_sel(app, SelOp::BCopy),
            'D' => start_sel(app, SelOp::BDelete),
            'Z' => start_sel(app, SelOp::BZap),
            'I' => start_sel(app, SelOp::BInsert),
            'R' => start_sel(app, SelOp::BReplace),
            'G' => goto_bar(app),
            _ => {}
        },
        _ => {}
    }
}

fn sel_key(app: &mut App, k: KeyEvent) {
    let Some(mut s) = app.view.sel else { return };
    match k.code {
        KeyCode::Esc => {
            app.view.sel = None;
            app.xform.chosen = None;
            app.msg("Command aborted");
        }
        KeyCode::Char(c) if matches!(s.op, SelOp::Copy | SelOp::Delete | SelOp::Zap) && c.is_ascii_digit() => {
            let n = s.typed.unwrap_or(0) * 10 + c.to_digit(10).unwrap_or(0) as usize;
            s.typed = Some(n.min(9999));
            app.view.sel = Some(s);
        }
        KeyCode::Char(c @ ('+' | '-' | '[' | ']')) if matches!(s.op, SelOp::Copy | SelOp::Delete | SelOp::Zap) => {
            let d: isize = match c {
                '+' => 1,
                '-' => -1,
                ']' => 8,
                _ => -8,
            };
            s.typed = None;
            app.view.sel = Some(s);
            set_bar(app, (app.view.bar as isize + d).max(s.anchor.1 as isize));
        }
        KeyCode::Char(c @ ('s' | 'S' | 'e' | 'E')) if matches!(s.op, SelOp::Xform | SelOp::XformSingle) => {
            crate::xforms::ask_offset(app, c.eq_ignore_ascii_case(&'s'));
        }
        KeyCode::Char('r') | KeyCode::Char('R') if s.source.is_none() => {
            s.anchor = (app.cur_track, app.view.bar);
            app.view.sel = Some(s);
        }
        KeyCode::Char('k') | KeyCode::Char('K') if s.source.is_none() => {
            if let Some(r) = app.view.last_range {
                s.anchor = (r.t0, r.b0);
                app.set_current_track(r.t1);
                app.view.bar = r.b1;
                app.view.sel = Some(s);
                ensure_visible(app);
            }
        }
        KeyCode::Enter => {
            if let Some(n) = s.typed.take() {
                app.view.sel = Some(s);
                set_bar(app, (n.max(1) - 1).max(s.anchor.1) as isize);
            }
            if s.source.is_none() {
                let r = sel_rect(app).unwrap();
                app.view.last_range = Some(r);
                if let Some(bs) = &mut app.view.blk {
                    bs.src = Some(r);
                }
                if s.op.needs_target() {
                    s.source = Some(r);
                    app.view.sel = Some(s);
                    // The destination box starts right after the source.
                    app.set_current_track(r.t0);
                    set_bar(app, r.b1 as isize + 1);
                    return;
                }
                app.view.sel = None;
                if matches!(s.op, SelOp::Xform | SelOp::XformSingle) {
                    crate::xforms::run_on_range(app, r);
                    // Not started (e.g. Super Quantize not set up): the range stays up.
                    if app.xform.chosen.is_some() && app.prompt.is_none() {
                        app.view.sel = Some(s);
                    }
                    return;
                }
                execute_range(app, s.op, r);
            } else {
                let src = s.source.unwrap();
                let (dt, db) = (app.cur_track, app.view.bar);
                app.view.sel = None;
                if let Some(bs) = &mut app.view.blk {
                    bs.dest = Some((dt, db));
                }
                execute_target(app, s.op, src, dt, db);
            }
        }
        _ => {}
    }
}

fn execute_range(app: &mut App, op: SelOp, r: Rect) {
    let t = r.t0;
    match op {
        SelOp::Copy | SelOp::Delete | SelOp::Zap => ask_buffer(app, "Into Buffer?", move |a, b| {
            a.checkpoint();
            let tr = &mut a.song.tracks[t];
            let bars = match op {
                SelOp::Copy => ms::copy_bars(tr, r.b0, r.b1),
                SelOp::Delete => ms::delete_bars(tr, r.b0, r.b1),
                _ => ms::zap_bars(tr, r.b0, r.b1),
            };
            a.msg(format!("Buffer {}: {} bar(s)", buffer_name(b), bars.len()));
            a.song.buffers[b] = Some(bars);
            a.sync();
            // The original returns the cursor to the first bar of the range.
            set_bar(a, r.b0 as isize);
        }),
        SelOp::BDelete | SelOp::BZap => {
            verify(app, move |a| {
                a.checkpoint();
                if op == SelOp::BDelete {
                    ms::block_delete(&mut a.song, r)
                } else {
                    ms::block_zap(&mut a.song, r)
                }
                a.sync();
            });
        }
        SelOp::BInsert => {
            let ts = a_ts(app, r);
            verify(app, move |a| {
                a.checkpoint();
                ms::block_insert(&mut a.song, r, ts);
                a.sync();
            });
        }
        _ => {}
    }
}

/// Insert meter: from the Options time-signature source (manual p.66).
fn a_ts(app: &App, r: Rect) -> TimeSig {
    let ruler = app.song.ruler_track(app.cur_track);
    ruler.map(|t| ms::ts_at(&app.song, t, r.b0)).unwrap_or(app.song.default_ts)
}

/// The original's last step of every Block command.
fn verify(app: &mut App, f: impl FnOnce(&mut App) + 'static) {
    app.confirm("Verify that all the data in the Status window is correct.   ", f);
    app.hint("Remember that this will cause permanent changes in many tracks!");
}

fn execute_target(app: &mut App, op: SelOp, src: Rect, dt: usize, db: usize) {
    // Copy and Replace both ask how many times (the original says "Insert" for both).
    app.ask_number("Repeat Insert how many times : ", "", 1, 1, 999, move |a, n| {
        if let Some(bs) = &mut a.view.blk {
            bs.count = Some(n as usize);
        }
        verify(a, move |a| {
            a.checkpoint();
            if op == SelOp::BCopy {
                ms::block_copy(&mut a.song, src, dt, db, n as usize);
            } else {
                for i in 0..n as usize {
                    ms::block_replace(&mut a.song, src, dt, db + i * src.nbars());
                }
            }
            a.sync();
        });
    });
    app.hint("Use + - [ ] or enter number directly. Press ESC to leave.");
}
