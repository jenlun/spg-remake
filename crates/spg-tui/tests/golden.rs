//! Compare rendered screens with screens captured from the original SpG 4.11
//! (references/golden/*.txt, made with tools/dosbox; not in git). Skips if absent.

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use spg_tui::app::App;
use spg_tui::config::Config;
use std::path::Path;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references")
}

fn minuet_app() -> Option<App> {
    let d = std::fs::read(root().join("spg_411/MINUETG.SNG")).ok()?;
    let mut cfg = Config::default();
    cfg.accidentals = 1;
    let engine = spg_engine::start(spg_midi::PortConfig { outputs: vec![], inputs: vec![] }, cfg.engine.clone());
    let mut app = App::new(cfg, engine);
    app.song = spg_io::sng::import(&d, 64).ok()?;
    app.song.name = "minuetg".into();
    app.sync();
    Some(app)
}

fn render(app: &App) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(80, 25)).unwrap();
    term.draw(|f| spg_tui::draw(app, f)).unwrap();
    let buf = term.backend().buffer().clone();
    (0..25).map(|y| (0..80).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>().trim_end().to_string()).collect()
}

/// Lines that differ (ignoring trailing spaces); `skip` = line numbers to ignore.
fn diff(name: &str, ours: &[String], skip: &[usize]) -> Vec<(usize, String, String)> {
    let Ok(g) = std::fs::read_to_string(root().join("golden").join(format!("{name}.txt"))) else { return vec![] };
    let gl: Vec<String> = g.lines().map(|l| l.trim_end().to_string()).collect();
    let mut out = vec![];
    for (i, gline) in gl.iter().enumerate().take(25) {
        if skip.contains(&i) {
            continue;
        }
        let o = ours.get(i).cloned().unwrap_or_default();
        if &o != gline {
            out.push((i, gline.clone(), o));
        }
    }
    out
}

fn report(name: &str, d: &[(usize, String, String)]) {
    for (i, g, o) in d {
        println!("{name} line {i}:\n  orig: {g}\n  ours: {o}");
    }
}

#[test]
fn golden_main() {
    let Some(app) = minuet_app() else { return };
    let ours = render(&app);
    // Line 1 holds Mem (buffers are not imported yet).
    let d = diff("main_main_menu", &ours, &[1]);
    report("main", &d);
    assert!(d.is_empty(), "{} lines differ", d.len());
}

#[test]
fn golden_view_and_block() {
    let Some(mut app) = minuet_app() else { return };
    app.push_screen(spg_tui::app::ScreenId::View);
    let d = diff("view_view_menu", &render(&app), &[1]);
    report("view", &d);
    app.view.block = true;
    let d2 = diff("block_block_moves_menu", &render(&app), &[]);
    report("block", &d2);
    assert!(d.is_empty() && d2.is_empty(), "{} + {} lines differ", d.len(), d2.len());
}

#[test]
fn golden_edit_screens() {
    use spg_tui::edit::Sub;
    let Some(mut app) = minuet_app() else { return };
    spg_tui::edit::open(&mut app, 0);
    // The capture had the cursor on beat 2 of bar 1 (pitch d6), highlighting the note at 189.
    spg_tui::edit::set_cursor(&mut app, 192, 74);
    let mut bad = 0;
    for (sub, name) in [(Sub::Edit, "edit_edit_menu"), (Sub::Note, "note_edit_note_menu"), (Sub::Step, "step_record_step_record_menu"), (Sub::Midi, "midi_edit_midi_menu")] {
        spg_tui::edit::set_sub(&mut app, sub);
        let d = diff(name, &render(&app), &[]); // Edit screens: Mem is the track's, as in the original
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

fn t2_app() -> App {
    let d = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../spg-io/tests/fixtures/T2.SNG")).unwrap();
    let mut cfg = Config::default();
    cfg.accidentals = 1;
    let engine = spg_engine::start(spg_midi::PortConfig { outputs: vec![], inputs: vec![] }, cfg.engine.clone());
    let mut app = App::new(cfg, engine);
    app.song = spg_io::sng::import(&d, 64).unwrap();
    app.song.name = "t2".into();
    app.sync();
    app
}

#[test]
fn golden_windows() {
    use spg_tui::app::{ScreenId, WindowId};
    let mut bad = 0;
    if let Some(mut app) = minuet_app() {
        app.window = Some(WindowId::Options);
        let d = diff("main_options", &render(&app), &[1]);
        report("options", &d);
        bad += d.len();
        app.window = Some(WindowId::Help);
        let d = diff("key_help_", &render(&app), &[12, 18, 24]);
        report("help", &d);
        bad += d.len();
    }
    let mut app = t2_app();
    for (w, name, skip) in [
        // Row 8: PRINTER is PDF / PRINTER here (the original's LPT1..COM2 can't work).
        (WindowId::Config, "main_configuration", vec![1, 8, 10, 11, 12, 13, 14, 15]),
        // Real Time out (line 8) stays OFF by default here on purpose.
        (WindowId::Sync, "main_sync", vec![1, 8]),
        (WindowId::PlayRange, "main_play_range", vec![1]),
        (WindowId::PunchIn, "main_punch-in", vec![1]),
        (WindowId::BarNumber, "main_bar_number_window_menu", vec![1]),
    ] {
        app.window = Some(w);
        let d = diff(name, &render(&app), &skip);
        report(name, &d);
        bad += d.len();
    }
    app.window = None;
    app.push_screen(ScreenId::View);
    for (w, page, name) in [
        (WindowId::Xforms, 1, "view_miditempo_transforms"),
        (WindowId::Tempo, 0, "view_tempo_track_menu"),
    ] {
        app.xform.page = page;
        app.window = Some(w);
        let d = diff(name, &render(&app), &[1]);
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

#[test]
fn golden_global_windows() {
    use spg_tui::app::{ScreenId, WindowId};
    let Some(mut app) = minuet_app() else { return };
    let mut bad = 0;
    for (w, name) in [
        (WindowId::DisplaySetup, "main_display_setup"),
        (WindowId::Ddl, "main_ddl_calculator"),
        (WindowId::Metronome, "main_midi_metronome_menu"),
        (WindowId::Thru, "main_midi_thru_status"),
        (WindowId::Qwerty, "main_qwerty_synth_menu"),
        (WindowId::Markers, "main_markers_menu"),
    ] {
        app.window = Some(w);
        let d = diff(name, &render(&app), &[1]);
        report(name, &d);
        bad += d.len();
    }
    app.window = None;
    app.push_screen(ScreenId::View);
    for (w, name) in [(WindowId::Xforms, "view_transforms_menu"), (WindowId::SuperQuant, "view_super_quantize")] {
        app.xform.page = 0;
        app.window = Some(w);
        let d = diff(name, &render(&app), &[1]);
        report(name, &d);
        bad += d.len();
    }
    app.window = None;
    app.pop_screen();
    app.push_screen(ScreenId::Files);
    // Directory listing, dates and the DOS path differ on a Mac.
    let d = diff("files_files_menu", &render(&app), &(1..21).filter(|&l| l != 4).collect::<Vec<_>>());
    report("files", &d);
    bad += d.len();
    assert_eq!(bad, 0);
}

#[test]
fn golden_markers_filled() {
    use spg_tui::app::WindowId;
    let Ok(d) = std::fs::read(root().join("sng_probe/M3.SNG")) else { return };
    let Some(mut app) = minuet_app() else { return };
    app.song = spg_io::sng::import(&d, 64).unwrap();
    app.song.name = "minuetg".into();
    app.sync();
    app.marker_sel = 1;
    app.window = Some(WindowId::Markers);
    let d = diff("main_markers_filled", &render(&app), &[1]);
    report("markers_filled", &d);
    assert_eq!(d.len(), 0);
}

#[test]
fn golden_notepad() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers as M};
    use spg_tui::app::ScreenId;
    let Ok(d) = std::fs::read(root().join("sng_probe/M5.SNG")) else { return };
    let Some(mut app) = minuet_app() else { return };
    app.song = spg_io::sng::import(&d, 64).unwrap();
    app.sync();
    app.handle_key(KeyEvent::new(KeyCode::F(7), M::NONE));
    assert_eq!(app.screen(), ScreenId::Notepad);
    let d = diff("notepad_overwrite", &render(&app), &[]);
    report("notepad_overwrite", &d);
    assert_eq!(d.len(), 0);
    for k in [KeyCode::Right, KeyCode::Right, KeyCode::Right, KeyCode::Down, KeyCode::Insert] {
        app.handle_key(KeyEvent::new(k, M::NONE));
    }
    let d = diff("notepad_insert", &render(&app), &[]);
    report("notepad_insert", &d);
    assert_eq!(d.len(), 0);
}

/// Main screen prompts (layout, wording, default answer and help line).
#[test]
fn golden_main_prompts() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers as M};
    let cases: [(&str, KeyCode, M); 6] = [
        ("main_prompt_tempo", KeyCode::Char('t'), M::NONE),
        ("main_prompt_delete", KeyCode::Char('d'), M::NONE),
        ("main_prompt_quit", KeyCode::Char('q'), M::NONE),
        ("main_prompt_channel", KeyCode::Char('c'), M::CONTROL),
        ("main_prompt_name", KeyCode::Char('n'), M::NONE),
        ("main_prompt_goto", KeyCode::Char('g'), M::CONTROL),
    ];
    let mut bad = 0;
    for (name, code, m) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.handle_key(KeyEvent::new(code, m));
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// View screen prompts, replaying the key sequences used for the captures.
#[test]
fn golden_view_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let ch = |c| K::Char(c);
    let cases: Vec<(&str, Vec<K>)> = vec![
        ("view_prompt_range", vec![ch('c'), ch('+'), ch('+')]),
        ("view_prompt_into", vec![ch('c'), ch('+'), ch('+'), K::Enter]),
        // Captured after "c + + Enter Esc": the cursor stays on bar 3.
        ("view_prompt_insert", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('i')]),
        ("view_prompt_repeat", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('i'), K::Enter]),
        ("view_prompt_replace", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('r')]),
        ("view_prompt_destroy", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Enter, ch('r'), K::Enter, ch('+'), K::Enter]),
        ("view_prompt_add", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('a')]),
        ("view_prompt_addts", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('a'), K::Enter]),
        ("view_prompt_goto", vec![ch('c'), ch('+'), ch('+'), K::Enter, K::Esc, ch('g')]),
    ];
    let mut bad = 0;
    for (name, keys) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        for k in keys {
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Block Moves: range prompt, destination, repeat count, verify and Status window.
#[test]
fn golden_block_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let ch = |c| K::Char(c);
    let cases: Vec<(&str, Vec<K>)> = vec![
        ("block_copy_range", vec![ch('c'), K::Down, K::Right]),
        ("block_copy_dest", vec![ch('c'), K::Down, K::Right, K::Enter]),
        ("block_copy_dest2", vec![ch('c'), K::Down, K::Right, K::Enter, K::Down]),
        ("block_copy_repeat", vec![ch('c'), K::Down, K::Right, K::Enter, K::Down, K::Enter]),
        ("block_copy_verify", vec![ch('c'), K::Down, K::Right, K::Enter, K::Down, K::Enter, K::Enter]),
        ("block_delete_verify", vec![ch('d'), K::Down, K::Right, K::Enter]),
        ("block_insert_verify", vec![ch('i'), K::Down, K::Right, K::Enter]),
    ];
    let mut bad = 0;
    for (name, keys) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        app.handle_key(KeyEvent::new(ch('b'), M::NONE));
        for k in keys {
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &[]);
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Group / Arrange prompts and messages.
#[test]
fn golden_group_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let ch = |c| K::Char(c);
    let cases: Vec<(&str, Vec<K>)> = vec![
        ("group_prompt_assign", vec![ch('a')]),
        ("group_prompt_backup", vec![ch('b')]),
        ("group_prompt_reenter", vec![ch('b'), K::Enter]),
        ("group_prompt_gsort", vec![ch('g')]),
        ("group_prompt_mute", vec![ch('m')]),
        ("group_prompt_rename2", vec![ch('r'), ch('x')]),
        ("group_msg_close", vec![ch('c')]),
    ];
    let mut bad = 0;
    for (name, keys) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.handle_key(KeyEvent::new(ch('g'), M::NONE));
        for k in keys {
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Edit screen prompts (fresh Edit screen on bar 1, as entered from View).
#[test]
fn golden_edit_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let ch = |c| K::Char(c);
    let cases: Vec<(&str, Vec<K>)> = vec![
        ("edit_prompt_add", vec![ch('a')]),
        ("edit_prompt_add2", vec![ch('a'), K::Enter]),
        ("edit_prompt_addts", vec![ch('a'), K::Enter, K::Enter]),
        ("edit_prompt_copy", vec![ch('c')]),
        ("edit_prompt_copy2", vec![ch('c'), K::Enter]),
        ("edit_prompt_into", vec![ch('c'), K::Enter, K::Enter]),
        ("edit_prompt_goto", vec![ch('g')]),
        ("edit_prompt_buffer", vec![ch('i')]),
        ("edit_prompt_repeat", vec![ch('i'), K::Enter]),
        ("edit_prompt_insert", vec![ch('i'), K::Enter, K::Enter]),
        ("edit_prompt_destroy", vec![ch('r'), K::Enter, K::Enter]),
        ("edit_prompt_track", vec![ch('t')]),
        ("edit_prompt_units", vec![ch('u')]),
    ];
    let mut bad = 0;
    for (name, keys) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        app.handle_key(KeyEvent::new(ch('e'), M::NONE));
        for k in keys {
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        // "Into Buffer?" shows the song's Mem, which the capture harness lowers (as on Main).
        let skip: &[usize] = if name == "edit_prompt_into" { &[1] } else { &[] };
        let d = diff(name, &render(&app), skip); // Edit screens: Mem is the track's, as in the original
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

#[test]
fn golden_note_step_midi_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let ch = |c| (K::Char(c), M::NONE);
    let ctl = |c| (K::Char(c), M::CONTROL);
    let k = |c| (c, M::NONE);
    // Keys after entering Edit from View (as captured from SpG 4.11).
    let cases: Vec<(&str, Vec<(K, M)>)> = vec![
        ("note_prompt_durations", vec![ch('n'), k(K::Tab), ch('d')]),
        ("note_prompt_durlen", vec![ch('n'), k(K::Tab), ch('d'), ctl('w')]),
        ("note_prompt_badkey", vec![ch('n'), k(K::Tab), ch('d'), ch('w')]),
        ("note_msg_hitpoint", vec![ch('n'), k(K::Tab), ch('h')]),
        ("step_prompt_artic", vec![ch('k'), ch('a')]),
        ("step_prompt_vel", vec![ch('k'), ch('v')]),
        ("step_prompt_vel2", vec![ch('k'), ch('v'), ch('n')]),
        ("step_prompt_off", vec![ch('k'), ch('o')]),
        ("step_prompt_off2", vec![ch('k'), ch('o'), ch('n')]),
        ("step_prompt_mode", vec![ch('k'), ch('m')]),
        ("step_prompt_mode_bad", vec![ch('k'), ch('m'), ch('m')]),
        ("step_prompt_durlen_q", vec![ch('k'), ch('d'), ctl('q')]),
        ("step_prompt_vel_bad", vec![ch('n'), k(K::Tab), k(K::Esc), ch('k'), k(K::Up), ch('v'), k(K::Tab)]),
        ("midi_prompt_line", vec![ch('m'), ch('m')]),
        ("midi_msg_type", vec![ch('m'), ch('t')]),
        ("midi_msg_pitch", vec![ch('m'), ch('p')]),
        ("midi_msg_hitpoint", vec![ch('m'), ch('h')]),
        ("midi_start_help", vec![ch('m'), ch('c'), k(K::Insert), ch('s'), ch('+')]),
    ];
    let mut bad = 0;
    for (name, keys) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        app.handle_key(KeyEvent::new(ch('e').0, M::NONE));
        // The captures had the cursor on beat 2 of bar 1 (pitch d6), as in golden_edit_menus.
        spg_tui::edit::set_cursor(&mut app, 192, 74);
        for (c, m) in keys {
            app.handle_key(KeyEvent::new(c, m));
            render(&app); // the UI draws after every key (Edit's Mem is kept per bar)
        }
        let d = diff(name, &render(&app), &[]); // Edit screens: Mem is the track's, as in the original
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Transforms: every transform's range line and questions with their defaults, from
/// SpG 4.11. Golden `xf_{page}{col}{row}_{k}`: choose the transform, then Enter k times.
#[test]
fn golden_transform_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/golden");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut names: Vec<String> = rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.starts_with("xf_") && n.ends_with(".txt")).map(|n| n.trim_end_matches(".txt").to_string()).collect();
    names.sort();
    let mut bad = 0;
    for name in names {
        let d: Vec<usize> = name[3..6].chars().map(|c| c.to_digit(10).unwrap() as usize).collect();
        let k: usize = name[7..].parse().unwrap();
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        let mut press = |code: K| app.handle_key(KeyEvent::new(code, M::NONE));
        press(K::Char('x'));
        if d[0] == 1 {
            press(K::PageDown);
        }
        (0..d[1]).for_each(|_| press(K::Right));
        (0..d[2]).for_each(|_| press(K::Down));
        (0..=k).for_each(|_| press(K::Enter));
        let diff = diff(&name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(&name, &diff);
        bad += diff.len();
    }
    assert_eq!(bad, 0);
}

/// Transforms with typed answers, the S/E range offsets and the Super Quantize window's
/// prompts (SpG 4.11). Keys after entering View.
#[test]
fn golden_transform_typed() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let keys = |s: &str| -> Vec<K> {
        s.split(' ')
            .map(|t| match t {
                "E" => K::Enter,
                "R" => K::Right,
                "D" => K::Down,
                c => K::Char(c.chars().next().unwrap()),
            })
            .collect()
    };
    let cases = [
        ("xr_start", "x E s"),
        ("xr_end", "x E s E e"),
        ("xr_range_end", "x E s E e E"),
        ("xr_range_both", "x E s E e E s 1 : 9 6 E"),
        ("sq_prompt_interval", "x s i"),
        ("sq_prompt_offset", "x s o"),
        ("sq_prompt_strength", "x s q"),
        ("sq_prompt_sens", "x s s"),
        ("sq_prompt_swing", "x s x"),
        ("sq_prompt_tuples", "x s t"),
        ("sq_prompt_tuples2", "x s t E"),
        ("xr_xsp_typed", "x R E E 1 E 2"),
        ("xr_xsp_updown", "x R E E 1 E 2 E"),
        ("xr_ratio_typed", "x D D D D D D D E E 3 E"),
        ("xr_split_low", "x R R R E E 4 E"),
        ("xr_split_high", "x R R R E E 4 E E"),
        ("xr_splitq_tol", "x R R R D E E 4 E E"),
        ("xr_splitv_high", "x R R R D D E E 4 E E"),
        ("xr_splitd", "x R R R D D D E E 4 E"),
        ("xr_splitm_first", "x R R R D D D D E E 4 E"),
        ("xr_splitm", "x R R R D D D D E E 4 E E"),
        ("xr_trb_typed", "x R R R R D D D D D E 2"),
    ];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        for k in keys(ks) {
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Files screen prompts (SpG 4.11). The captures list the DOSBox song folder, so only
/// the two menu lines are compared; a test folder holds ACIIIID.SNG (highlighted, as in
/// the capture) and MINUETG.SNG.
#[test]
fn golden_files_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    use spg_tui::files::FileMode;
    let dir = std::env::temp_dir().join(format!("spg_files_golden_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join("ACIIIID.SNG"), b"x").unwrap();
    std::fs::write(dir.join("minuetg.SNG"), b"x").unwrap();
    std::fs::write(dir.join("ACIIIID.MID"), b"x").unwrap();
    let cases: [(&str, bool, &str); 18] = [
        ("files_prompt_buffers", false, "b"),
        ("files_prompt_buffers_bad", false, "b x"),
        ("files_prompt_mkdir", false, "c"),
        ("files_prompt_delete", false, "d"),
        ("files_prompt_ext", false, "e"),
        ("files_prompt_quick", false, "q"),
        ("files_prompt_quick_m", false, "q m"),
        ("files_prompt_rename", false, "r"),
        ("files_prompt_save", false, "s"),
        ("files_prompt_overwrite", false, "s E"),
        ("files_prompt_savemid", true, "s"),
        ("files_prompt_type", true, "s E"),
        ("files_prompt_scope", true, "s E 1"),
        ("files_prompt_vars", true, "s E 1 a"),
        ("files_prompt_verbose", true, "s E 1 a u"),
        ("files_prompt_load", false, "l"),
        ("files_msg_allprint", false, "a"),
        ("files_msg_vmp", false, "v"),
    ];
    let skip: Vec<usize> = (0..22).chain([24]).collect();
    let mut bad = 0;
    for (name, mid, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.files.dir = dir.clone();
        app.files.mode = if mid { FileMode::Mid } else { FileMode::Sng };
        let cfg = app.cfg.clone();
        app.files.refresh(&cfg);
        app.files.sel = app.files.entries.iter().position(|e| e.name.starts_with("ACIIIID")).unwrap();
        app.push_screen(spg_tui::app::ScreenId::Files);
        for t in ks.split(' ') {
            let k = if t == "E" { K::Enter } else { K::Char(t.chars().next().unwrap()) };
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &skip);
        report(name, &d);
        bad += d.len();
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(bad, 0);
}

/// Prompts of the pop-up windows (Options, DDL, Metronome, Sync, Play Range,
/// Punch-In, Markers, Tempo Track), SpG 4.11. Keys from the Main screen.
#[test]
fn golden_window_prompts() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let tw = "F3 t 4 E Esc v t";
    let cases: Vec<(&str, String)> = vec![
        ("win_opt_leadin", "F3 l".into()),
        ("win_opt_ts", "F3 d".into()),
        ("win_opt_ts2", "F3 d E".into()),
        ("win_opt_fixed", "F3 f".into()),
        ("win_opt_tempotrk", "F3 t".into()),
        ("win_opt_inchan", "F3 i".into()),
        ("win_opt_veloff", "F3 v".into()),
        ("win_ddl_tempo", "sF10 t".into()),
        ("win_met_channel", "sF2 c".into()),
        ("win_met_freq", "sF2 f".into()),
        ("win_met_dur", "sF2 d".into()),
        ("win_met_note", "sF2 n".into()),
        ("win_met_vel", "sF2 v".into()),
        ("win_sync_ppq", "F6 Down +".into()),
        ("win_sync_gen", "F6 g".into()),
        ("win_pr_start", "F5 s".into()),
        ("win_pr_end", "F5 e".into()),
        ("win_punch_in", "p i".into()),
        ("win_punch_out", "p o".into()),
        ("win_mk_name", "sF4 n".into()),
        ("win_mk_pos", "sF4 p".into()),
        ("win_mk_smpte", "sF4 s".into()),
        ("win_mk_delete", "sF4 d".into()),
        ("win_tw_add", format!("{tw} a")),
        ("win_tw_add2", format!("{tw} a E")),
        ("win_tw_ins", format!("{tw} i")),
        ("win_tw_goto", format!("{tw} g")),
    ];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        for t in ks.split(' ') {
            let (code, m) = match t {
                "E" => (K::Enter, M::NONE),
                "Esc" => (K::Esc, M::NONE),
                "Down" => (K::Down, M::NONE),
                _ if t.starts_with("sF") => (K::F(t[2..].parse().unwrap()), M::SHIFT),
                _ if t.starts_with('F') && t.len() > 1 => (K::F(t[1..].parse().unwrap()), M::NONE),
                _ => (K::Char(t.chars().next().unwrap()), M::NONE),
            };
            app.handle_key(KeyEvent::new(code, m));
        }
        // Sync: Real Time out (8) stays OFF here on purpose; Sync Out port, Max dropout and
        // Pre-Roll (9, 15, 19) came from the captured session.
        let skip: &[usize] = if name.starts_with("win_sync") { &[1, 8, 9, 15, 19] } else { &[1] };
        let d = diff(name, &render(&app), skip);
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Setup (XSETUP) and the MIDI Data Analyzer screens (SpG 4.11, no MIDI coming in).
#[test]
fn golden_analyzer() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let cases = [
        ("an_setup", "x"),
        ("an_grid", "x m"),
        ("an_formatted", "x m d"),
        ("an_bulk", "x m d d"),
        ("an_history", "x m h"),
        ("an_timecode", "x m m"),
        ("an_clock_off", "x m c"),
        ("an_timecode_frames_off", "x m m f"),
        ("an_strings", "x m !"),
        ("an_strings_invalid", "x m ! z z E"),
        ("an_panic", "x m p"),
        ("an_transmit_empty", "x m t"),
        ("an_timecode_test", "x m m t"),
    ];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        for t in ks.split(' ') {
            let k = if t == "E" { K::Enter } else { K::Char(t.chars().next().unwrap()) };
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        // Setup's Mem counts the Librarian's memory too.
        let skip: &[usize] = if name == "an_setup" { &[1] } else { &[] };
        let d = diff(name, &render(&app), skip);
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// The Librarian (SpG 4.11): Setup with the Instrument window, Bank Arranger, Options,
/// prompts and messages. INSTMENT.LIB from references/installed.
#[test]
fn golden_librarian() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let cases = [
        ("lib_inst_window", "x i"),
        ("lib_inst_quickfind", "x i y"),
        ("lib_setup_assigned", "x i y E"),
        ("lib_arranger", "x i y E a"),
        ("lib_options", "x i y E a o"),
        ("lib_delete", "x i y E d"),
        ("lib_msg_bank", "x i y E b"),
        ("lib_msg_prog", "x i y E p"),
        ("lib_msg_nobank", "x i y E a b"),
        ("lib_upload_error", "x i y E a r"),
    ];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.cfg.help_path = root().join("installed").to_string_lossy().to_string();
        if !root().join("installed/INSTMENT.LIB").exists() {
            return;
        }
        for t in ks.split(' ') {
            let k = if t == "E" { K::Enter } else { K::Char(t.chars().next().unwrap()) };
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        if name == "lib_upload_error" {
            // Nothing answers: the upload fails after a few seconds.
            if let Some(r) = app.lib.recv.as_mut() {
                r.last -= std::time::Duration::from_secs(5);
            }
            spg_tui::librarian::tick(&mut app);
        }
        // The Librarian's Mem counts its own memory too.
        let d = diff(name, &render(&app), &[1]);
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Time Units prompt (typing, + - round the list, ] [ to the ends, re-enter) and Start /
/// Length stepping on the Unit grid, from Note Edit (SpG 4.11).
#[test]
fn golden_units_and_grid_steps() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let cases = [
        ("units_typed_8", "u 8"),
        ("units_typed_16t", "u 1 6 t"),
        ("units_retype", "u 3 E"),
        ("units_plus", "u +"),
        ("units_plus_wrap", "u + + + + +"),
        ("units_minus", "u -"),
        ("units_rbr", "u ]"),
        ("units_lbr", "u ["),
        ("note_start_plus", "s +"),
        ("note_length_plus", "l +"),
    ];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        app.push_screen(spg_tui::app::ScreenId::View);
        app.handle_key(KeyEvent::new(K::Char('e'), M::NONE));
        spg_tui::edit::set_cursor(&mut app, 192, 74);
        app.handle_key(KeyEvent::new(K::Char('n'), M::NONE));
        for t in ks.split(' ') {
            let k = if t == "E" { K::Enter } else { K::Char(t.chars().next().unwrap()) };
            app.handle_key(KeyEvent::new(k, M::NONE));
            render(&app);
        }
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}

/// Main screen Quant column: typed QUANTIZE values and ] (SpG 4.11).
#[test]
fn golden_main_quant() {
    use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
    let cases = [("quant_typed_16", "1 6"), ("quant_typed_8t", "8 t"), ("quant_retype", "3 E"), ("quant_set_16", "1 6 E"), ("quant_rbr", "]")];
    let mut bad = 0;
    for (name, ks) in cases {
        let Some(mut app) = minuet_app() else { return };
        for _ in 0..6 {
            app.handle_key(KeyEvent::new(K::Right, M::NONE));
        }
        for t in ks.split(' ') {
            let k = if t == "E" { K::Enter } else { K::Char(t.chars().next().unwrap()) };
            app.handle_key(KeyEvent::new(k, M::NONE));
        }
        let d = diff(name, &render(&app), &[1]); // Mem: the capture harness takes memory
        report(name, &d);
        bad += d.len();
    }
    assert_eq!(bad, 0);
}
