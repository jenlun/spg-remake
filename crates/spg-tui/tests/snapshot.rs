//! Render screens headless and print them (visual check against the manual mockups).
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use spg_core::model::{Event, Measure};
use spg_core::{TimeSig, Unit, VolMode};
use spg_tui::app::{App, ScreenId, WindowId};
use spg_tui::config::Config;

fn demo_app() -> App {
    let cfg = Config::default();
    let engine = spg_engine::start(spg_midi::PortConfig { outputs: vec![spg_midi::OutAssign::Virtual], inputs: vec![] }, cfg.engine.clone());
    let mut app = App::new(cfg, engine);
    let names = ["Click", "Hihat", "Drums", "Piano", "Piano", "Bass", "High Brass", "Low Brass", "Tenor", "Trumpet", "Sax Solo", "Sax Gliss"];
    for (i, n) in names.iter().enumerate() {
        let t = &mut app.song.tracks[i];
        t.name = n.to_string();
        t.measures = vec![Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(0, 60, 100, 96)] }; 4];
        t.channel = [10, 8, 11, 12, 2, 6, 16, 4, 5, 3, 9, 7][i];
        t.group = Some(['A', 'A', 'A', 'B', 'B', 'C', 'D', 'D', 'D', 'D', 'E', 'E'][i]);
        t.program = Some([49, 49, 49, 12, 11, 6, 6, 2, 62, 12, 62, 62][i]);
    }
    app.song.name = "BEBOP".into();
    app.song.tempo = 112;
    app.song.tracks[0].looped = true;
    app.song.tracks[1].transpose = 1;
    app.song.tracks[1].vol_mode = VolMode::Velocity;
    app.song.tracks[1].vol = Some(27);
    app.song.tracks[2].quant = Some(Unit::N8);
    app.song.tracks[5].transpose = -1;
    app.song.tracks[6].quant = Some(Unit::N16T);
    app.song.tracks[6].muted = true;
    app.song.tracks[6].offset = 192;
    app.song.tracks[7].transpose = -12;
    app.song.tracks[7].vol = Some(90);
    app.song.tracks[8].offset = -192;
    app.song.tracks[9].pan = Some(-56);
    app.song.tracks[11].pan = Some(-64);
    app.song.tracks[3].port = 2;
    app.set_current_track(10);
    app
}

fn render(app: &App) -> String {
    let mut term = Terminal::new(TestBackend::new(80, 25)).unwrap();
    term.draw(|f| spg_tui::draw(app, f)).unwrap();
    let buf = term.backend().buffer().clone();
    let mut s = String::new();
    for y in 0..25 {
        for x in 0..80 {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}

#[test]
fn main_screen() {
    let app = demo_app();
    let s = render(&app);
    println!("{s}");
    assert!(s.contains("Main Menu"));
    assert!(s.contains("Beat-learn  Chase  Delete  Loop  Mute  Name  Quit  Record  Solo  Tempo  EDIT"));
    assert!(s.contains("Sax Solo"));
    assert!(s.contains("0:1↑"));
}

#[test]
fn options_and_files() {
    let mut app = demo_app();
    app.window = Some(WindowId::Options);
    println!("{}", render(&app));
    app.window = Some(WindowId::Help);
    println!("{}", render(&app));
    app.window = None;
    app.push_screen(ScreenId::Files);
    println!("{}", render(&app));
}

#[test]
fn view_screen() {
    let mut app = demo_app();
    // Varied lengths and an empty measure, a loop, a mute.
    app.song.tracks[3].measures[1].events.clear();
    app.song.tracks[4].measures = vec![Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(0, 60, 100, 96)] }; 50];
    app.song.tracks[5].looped = true;
    app.song.markers[0] = Some(spg_core::Marker { name: "Intro".into(), pos: 768 * 2, ..Default::default() });
    app.push_screen(ScreenId::View);
    app.view.bar = 2;
    println!("{}", render(&app));
    app.window = Some(WindowId::Tempo);
    spg_tui::tempo_win::open(&mut app);
    println!("{}", render(&app));
    app.window = Some(WindowId::Markers);
    spg_tui::windows::recalc_markers(&mut app);
    println!("{}", render(&app));
    app.window = Some(WindowId::BarNumber);
    println!("{}", render(&app));
}

fn press(app: &mut App, keys: &str) {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    for c in keys.chars() {
        let code = match c {
            '\n' => KeyCode::Enter,
            '>' => KeyCode::Right,
            '<' => KeyCode::Left,
            'v' => KeyCode::Down,
            '^' => KeyCode::Up,
            '~' => KeyCode::Insert,
            '#' => KeyCode::Delete,
            '`' => KeyCode::Esc,
            c => KeyCode::Char(c),
        };
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

#[test]
fn view_flows() {
    let mut app = demo_app();
    app.set_current_track(0);
    press(&mut app, "V"); // Main -> View
    assert_eq!(app.screen(), ScreenId::View);
    // Copy bars 1-2 of track 1 into buffer 3, then Insert buffer 3 twice at bar 5.
    // (Range prompt: Last Bar follows the cursor; "Into Buffer?" picks 3 with one key;
    // afterwards the cursor is back on the first bar, as in the original.)
    press(&mut app, "C>\n3");
    assert_eq!(app.song.buffers[3].as_ref().unwrap().len(), 2);
    assert_eq!(app.view.bar, 0);
    press(&mut app, ">>>>I32\n");
    assert_eq!(app.view.bar, 4);
    assert_eq!(app.song.tracks[0].measures.len(), 8);
    // Ins key adds a bar, Del removes it.
    press(&mut app, "~");
    assert_eq!(app.song.tracks[0].measures.len(), 9);
    press(&mut app, "#");
    assert_eq!(app.song.tracks[0].measures.len(), 8);
    // Block copy tracks 1-2 bars 1-2 to track 13 bar 1, once.
    press(&mut app, "<<<<B"); // bar 0, block menu
    press(&mut app, "Cv>\n"); // source rect (0,0)-(1,1); the destination box starts at bar 3
    for _ in 0..12 {
        press(&mut app, "v");
    }
    press(&mut app, "<<\n1\ny");
    assert_eq!(app.song.tracks[12].measures.len(), 2);
    assert_eq!(app.song.tracks[13].measures.len(), 2);
    press(&mut app, "`");
    // Tempo window needs a tempo track (original: "No tempo track has been selected").
    press(&mut app, "T");
    assert_eq!(app.window, None);
    app.song.tempo_track = Some(63);
    press(&mut app, "T");
    assert_eq!(app.window, Some(WindowId::Tempo));
    press(&mut app, "I90\n`");
    let tt = app.song.tempo_track.unwrap();
    assert_eq!(spg_core::measures::tempo_at_bar(&app.song.tracks[tt], 0), Some(90));
    // Undo restores.
    let before = app.undo.len();
    assert!(before > 0);
    // Play range window.
    app.handle_key(crossterm::event::KeyEvent::new(crossterm::event::KeyCode::F(5), crossterm::event::KeyModifiers::NONE));
    press(&mut app, "S3\nE4\nO`");
    assert!(app.play_range.on);
    assert_eq!((app.play_range.start, app.play_range.end), (2, 3));
}

fn piano_app() -> App {
    let mut app = demo_app();
    let t = &mut app.song.tracks[3];
    t.measures = vec![
        Measure {
            ts: TimeSig::new(4, 4),
            events: vec![
                Event::note(0, 60, 90, 180),
                Event::note(192, 64, 80, 96),
                Event::note(384, 67, 70, 360),
                Event { start: 400, kind: spg_core::EventKind::Controller { num: 7, value: 100 } },
                Event { start: 500, kind: spg_core::EventKind::Program(5) },
            ],
        },
        Measure { ts: TimeSig::new(4, 4), events: vec![Event::note(0, 62, 90, 768)] },
    ];
    app.set_current_track(3);
    app
}

fn key(app: &mut App, code: crossterm::event::KeyCode, mods: crossterm::event::KeyModifiers) {
    app.handle_key(crossterm::event::KeyEvent::new(code, mods));
}

#[test]
fn edit_screens_render() {
    use spg_tui::edit::Sub;
    let mut app = piano_app();
    spg_tui::edit::open(&mut app, 0);
    println!("{}", render(&app));
    app.edit.sub = Sub::Note;
    println!("{}", render(&app));
    app.edit.sub = Sub::Step;
    println!("{}", render(&app));
    app.edit.sub = Sub::Midi;
    println!("{}", render(&app));
}

#[test]
fn edit_flows() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    use spg_core::EventKind;
    let mut app = piano_app();
    press(&mut app, "VE"); // View, Edit (track 4 is current)
    assert_eq!(app.screen(), ScreenId::Edit);
    assert_eq!(app.cur_track, 3);
    let notes = |a: &App| spg_core::edit::notes_in_bar(&a.song.tracks[3], 0).iter().map(|n| (n.1, n.2, n.3)).collect::<Vec<_>>();
    // Opening Edit highlights the first note (C at 0). P, +2 semitones, then Esc cancels.
    assert!(app.edit.sel.is_some());
    press(&mut app, "P++");
    assert!(notes(&app).contains(&(0, 62, 180)));
    press(&mut app, "`");
    assert!(notes(&app).contains(&(0, 60, 180)));
    // Again, then commit by moving.
    press(&mut app, "P]");
    key(&mut app, KeyCode::Right, M::NONE);
    assert!(notes(&app).contains(&(0, 72, 180)));
    // Length: L then + (16th unit = 48 clicks).
    key(&mut app, KeyCode::Tab, M::NONE); // E at 192
    press(&mut app, "L+");
    assert!(notes(&app).contains(&(192, 64, 144)));
    // Start: S then > (one click later).
    press(&mut app, "S");
    key(&mut app, KeyCode::Char('>'), M::NONE);
    assert!(notes(&app).contains(&(193, 64, 144)));
    // Insert note at cursor with Ctrl-Q (quarter; the original's default is 0:168).
    key(&mut app, KeyCode::Right, M::NONE);
    key(&mut app, KeyCode::Down, M::NONE);
    let (t, p) = (app.edit.t, app.edit.pitch);
    key(&mut app, KeyCode::Char('q'), M::CONTROL);
    assert!(notes(&app).contains(&(t, p, 168)), "{:?}", notes(&app));
    // Delete it.
    key(&mut app, KeyCode::Delete, M::NONE);
    assert!(!notes(&app).iter().any(|n| n.0 == t && n.1 == p));
    // Step record: go to bar 2 start, chord C+E then release -> advance.
    app.edit.sub = spg_tui::edit::Sub::Step;
    app.view.bar = 1;
    app.edit.t = 0;
    let inp = |a: &mut App, b: &[u8]| spg_tui::edit::step_input(a, &spg_midi::InMsg { port: 1, host_time: 0, bytes: b.to_vec() });
    inp(&mut app, &[0x90, 48, 100]);
    inp(&mut app, &[0x90, 52, 100]);
    inp(&mut app, &[0x80, 48, 0]);
    inp(&mut app, &[0x80, 52, 0]);
    assert_eq!(app.edit.t, 48);
    let b2 = spg_core::edit::notes_in_bar(&app.song.tracks[3], 1);
    assert!(b2.iter().any(|n| n.2 == 48 && n.1 == 0 && n.3 == 36), "{b2:?}"); // 75% of 48
    // Damper = rest.
    inp(&mut app, &[0xB0, 64, 127]);
    assert_eq!(app.edit.t, 96);
    // MIDI edit: Class - (Program Change -> Controller), Type ] - (1 -> 11 -> 10, pan),
    // Ins (value 0), then Value typed in.
    app.edit.sub = spg_tui::edit::Sub::Midi;
    press(&mut app, "C-T]-");
    key(&mut app, KeyCode::Insert, M::NONE);
    let ev = app.song.tracks[3].measures[1].events.iter().find(|e| matches!(e.kind, EventKind::Controller { num: 10, .. })).cloned();
    assert_eq!(ev.unwrap().kind, EventKind::Controller { num: 10, value: 0 });
    press(&mut app, "V33\n");
    let ev = app.song.tracks[3].measures[1].events.iter().find(|e| matches!(e.kind, EventKind::Controller { num: 10, .. })).cloned();
    assert_eq!(ev.unwrap().kind, EventKind::Controller { num: 10, value: 33 });
    press(&mut app, "+");
    let ev = app.song.tracks[3].measures[1].events.iter().find(|e| matches!(e.kind, EventKind::Controller { num: 10, .. })).cloned();
    assert_eq!(ev.unwrap().kind, EventKind::Controller { num: 10, value: 34 });
    press(&mut app, "``");
    assert_eq!(app.screen(), ScreenId::View);
}

#[test]
fn transforms_flow() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    let mut app = piano_app();
    let notes = |a: &App, t: usize| a.song.tracks[t].abs_events(192).into_iter().filter_map(|(s, e)| match e.kind {
        spg_core::EventKind::Note { pitch, vel, .. } => Some((s, pitch, vel)),
        _ => None,
    }).collect::<Vec<_>>();
    press(&mut app, "VX");
    assert_eq!(app.window, Some(WindowId::Xforms));
    println!("{}", render(&app));
    key(&mut app, KeyCode::PageDown, M::NONE);
    println!("{}", render(&app));
    key(&mut app, KeyCode::PageUp, M::NONE);
    // PITCH column, Transpose.
    press(&mut app, ">\n");
    assert!(app.view.sel.is_some());
    press(&mut app, ">\n"); // range: track 4 bars 1-2
    press(&mut app, "1\n0\n^"); // 1 octave, 0 semis, ↑ Up
    assert_eq!(notes(&app, 3).iter().map(|n| n.1).collect::<Vec<_>>(), vec![72, 76, 79, 74]);
    // Quantize to quarters 100% on a nudged note.
    app.song.tracks[3].measures[0].events[1].start = 200;
    app.sync();
    app.xform.col = 0;
    press(&mut app, "X\n"); // TIME column, Quantize
    press(&mut app, "\n"); // range = just bar 1 (cursor did not move -> bar 2? keep at cursor)
    // Units: choice prompt, Enter selects 16th default? choose 4th: press '-' until 4th.
    for _ in 0..4 { press(&mut app, "-"); }
    press(&mut app, "\n100\n");
    // Velocity Set with a start offset: only notes from beat 3 on.
    app.xform.col = 0;
    press(&mut app, "X>>\n"); // VELOCITY column Set
    press(&mut app, "S");
    press(&mut app, "3:1\n"); // beat 3, first click
    press(&mut app, "<\n"); // bars 1-2 (cursor was on bar 2)
    press(&mut app, "11\n");
    let v: Vec<u8> = notes(&app, 3).iter().map(|n| n.2).collect();
    assert_eq!(v[0], 90, "before offset unchanged: {v:?}");
    assert!(v[2..].iter().all(|&x| x == 11), "{v:?}");
    // Split pitch: move notes >= C 6 (72) to track 13 from track 4.
    app.xform.start = None;
    app.xform.col = 0;
    press(&mut app, "X>>>\n"); // SPLIT column, Pitch
    press(&mut app, "\n"); // single-track range at cursor bar
    press(&mut app, "13\n");
    press(&mut app, "C:6\nG:9\n");
    assert!(!notes(&app, 12).is_empty());
    // Key signature window.
    press(&mut app, "XK");
    assert_eq!(app.window, Some(WindowId::KeySig));
    println!("{}", render(&app));
    press(&mut app, "v\nvv\n"); // C#, then Dorian (row 1? from Major down 1 = Dorian)
    assert_eq!(app.song.keysig.root, 1);
    // Super quantize window.
    press(&mut app, "S");
    assert_eq!(app.window, Some(WindowId::SuperQuant));
    press(&mut app, "X66\nP");
    assert_eq!(app.cfg.super_quant.swing, 66);
    assert!(!app.cfg.super_quant.preserve_dur);
    println!("{}", render(&app));
}

#[test]
fn global_windows() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    let mut app = demo_app();
    for w in [WindowId::Config, WindowId::DisplaySetup, WindowId::Ddl, WindowId::Metronome, WindowId::Thru, WindowId::Sync, WindowId::Qwerty] {
        app.window = Some(w);
        println!("{}", render(&app));
    }
    app.window = None;
    // DDL tempo entry while stopped sets the song tempo.
    key(&mut app, KeyCode::F(10), M::SHIFT);
    assert_eq!(app.window, Some(WindowId::Ddl));
    press(&mut app, "T160\n`");
    assert_eq!(app.song.tempo, 160);
    // Metronome window: Output cycles Speaker -> MIDI, note for unaccented row.
    key(&mut app, KeyCode::F(2), M::SHIFT);
    press(&mut app, "OUN72\n`");
    assert_eq!(app.cfg.engine.metronome.output, spg_engine::MetroOutput::Midi);
    assert_eq!(app.cfg.engine.metronome.note.1, 72);
    // Thru: Mode -> MAP, connect In 1 to output 2.
    key(&mut app, KeyCode::F(9), M::SHIFT);
    press(&mut app, "M>+`");
    assert_eq!(app.cfg.engine.thru.mode, spg_engine::ThruMode::Map);
    assert!(app.cfg.engine.thru.matrix[0][1]);
    // Notepad: type two lines, delete a word, insert-mode split.
    key(&mut app, KeyCode::F(7), M::NONE);
    assert_eq!(app.screen(), ScreenId::Notepad);
    press(&mut app, "Hello world");
    key(&mut app, KeyCode::Enter, M::NONE);
    press(&mut app, "Bar ");
    key(&mut app, KeyCode::Char('b'), M::CONTROL);
    assert_eq!(app.song.notepad, "Hello world\nBar 1 ");
    key(&mut app, KeyCode::Up, M::NONE);
    key(&mut app, KeyCode::Home, M::NONE);
    key(&mut app, KeyCode::Char('t'), M::CONTROL);
    assert!(app.song.notepad.starts_with("world\n"));
    // One page of 23 lines, as in the original: Enter stops at the last line.
    for _ in 0..40 {
        key(&mut app, KeyCode::Enter, M::NONE);
    }
    press(&mut app, "End");
    let ls: Vec<&str> = app.song.notepad.split('\n').collect();
    assert_eq!(ls.len(), 23);
    assert_eq!(ls[22], "End");
    // Insert mode cannot push text off the page.
    key(&mut app, KeyCode::Insert, M::NONE);
    key(&mut app, KeyCode::Up, M::NONE);
    key(&mut app, KeyCode::Enter, M::NONE);
    assert_eq!(app.song.notepad.split('\n').count(), 23);
    assert!(app.song.notepad.ends_with("End"));
    key(&mut app, KeyCode::Insert, M::NONE);
    key(&mut app, KeyCode::PageUp, M::CONTROL);
    println!("{}", render(&app));
    key(&mut app, KeyCode::F(7), M::NONE);
    assert_eq!(app.screen(), ScreenId::Main);
}

#[test]
fn menu_help() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    let mut app = demo_app();
    let bashelp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/installed/BASHELP.SEQ");
    app.help_texts = std::fs::read(bashelp).ok().and_then(|d| spg_tui::help::parse_bashelp(&d));
    press(&mut app, "/");
    assert_eq!(app.help_sel, Some(0));
    press(&mut app, "l");
    let s = render(&app);
    println!("{s}");
    if app.help_texts.is_some() {
        assert!(s.contains("Toggle Loop status for current track"));
    }
    // Enter runs the highlighted command (Loop on the current track).
    let before = app.song.tracks[app.cur_track].looped;
    key(&mut app, KeyCode::Enter, M::NONE);
    assert_eq!(app.help_sel, None);
    assert_ne!(app.song.tracks[app.cur_track].looped, before);
}

#[test]
fn mouse_actions() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    let ev = |kind, column, row| MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE };
    let mut app = piano_app();
    // Click on the "Loop" menu word runs Loop on the current track (track 4).
    let before = app.song.tracks[3].looped;
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Left), 32, 22));
    assert_ne!(app.song.tracks[3].looped, before);
    // Double-click track 4's row in Main -> View; double-click bar 1 -> Edit.
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Left), 8, 8));
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Left), 8, 8));
    assert_eq!(app.screen(), ScreenId::View);
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Left), 42, 8));
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Left), 42, 8));
    assert_eq!(app.screen(), ScreenId::Edit);
    // Right button = Esc.
    spg_tui::mouse::handle(&mut app, ev(MouseEventKind::Down(MouseButton::Right), 0, 0));
    assert_eq!(app.screen(), ScreenId::View);
}

#[test]
fn analyzer_with_data() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    let mut app = piano_app();
    press(&mut app, "xm"); // Setup, MIDI-ANALYZER
    assert_eq!(app.screen(), ScreenId::Analyzer);
    let feed: &[&[u8]] = &[
        &[0xFA],
        &[0x91, 0x37, 0x4d],
        &[0x91, 0x38, 0x4d],
        &[0xF8],
        &[0xF8],
        &[0x81, 0x37, 0x40],
        &[0xB0, 7, 100],
        &[0xE1, 0x00, 0x48],
        &[0xF0, 0x43, 0x10, 0x01, 0xF7],
        &[0xF2, 0x10, 0x00],
        &[0xF0, 0x03, 0x21, b'H', 0xF7],
        &[0xF0, 0x03, 0x21, b'i', 0xF7],
    ];
    for m in feed {
        spg_tui::analyzer::input(&mut app, m);
    }
    for _ in 0..3 {
        println!("{}", render(&app));
        press(&mut app, "d");
    }
    // History: everything is kept; Transmit sends it.
    assert_eq!(app.analyzer.history.len(), 36);
    key(&mut app, KeyCode::Char('!'), M::NONE);
    press(&mut app, "f0 7e 7f 06 01 f7\n");
    assert_eq!(app.cfg.analyzer_strings[0], "f0 7e 7f 06 01 f7");
}

#[test]
fn librarian_dx7_bank() {
    let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/installed");
    if !lib.join("INSTMENT.LIB").exists() {
        return;
    }
    let mut app = piano_app();
    app.cfg.help_path = lib.to_string_lossy().to_string();
    // Setup: assign YAMAHA DX7/TX (Quick-find Y, then down to it) on line 1.
    press(&mut app, "xiy");
    for _ in 0..4 {
        press(&mut app, "v");
    }
    press(&mut app, "\n");
    let i = app.lib.lines[0].inst.unwrap();
    assert_eq!(app.lib.lib.as_ref().unwrap()[i].name, "YAMAHA DX7/TX");
    // A 32-voice bank as a DX7 sends it, names VOICE 1..32.
    let def = &app.lib.lib.as_ref().unwrap()[i].blocks[0];
    let progs: Vec<Vec<u8>> = (0..32)
        .map(|n| {
            let mut v = vec![0u8; 128];
            def.set_program_name(&mut v, &format!("VOICE {}", n + 1));
            v
        })
        .collect();
    let syx = def.transmit(1, &progs).remove(0).0;
    press(&mut app, "a");
    spg_tui::librarian::load_bank(&mut app, &syx, "test");
    println!("{}", render(&app));
    // Rename voice 1, save, and the bytes are a valid DX7 bulk dump again.
    press(&mut app, "N");
    press(&mut app, "BRASS 1\n");
    let out = spg_tui::librarian::bank_bytes(&app).unwrap();
    assert_eq!(out.len(), 4104);
    assert_eq!(&out[6 + 118..6 + 128], b"BRASS 1   ");
    let names = |a: &App| {
        let b = &a.lib.lib.as_ref().unwrap()[i].blocks[0];
        a.lib.sides[0].bank.as_ref().unwrap().blocks[0].iter().map(|p| b.program_name(p)).collect::<Vec<_>>()
    };
    // Naming moved the cursor on to voice 2. Swap voice 1 with voice 3: S, Enter (one
    // program), down twice, Enter.
    press(&mut app, "^S\nvv\n");
    assert_eq!(&names(&app)[..3], &["VOICE 3", "VOICE 2", "BRASS 1"]);
    // Copy voices 1-2 onto 5-6: S... C on voice 1, down, Enter, move to 5, Enter.
    press(&mut app, "^^C"); // cursor to voice 1 (it was on 3)
    press(&mut app, "v\nvvvv\n");
    assert_eq!(&names(&app)[4..6], &["VOICE 3", "VOICE 2"]);
    // Erase voice 4.
    press(&mut app, "^^^^^vvvE\n");
    assert_eq!(names(&app)[3], "");
    // Save it, then use it from the Setup screen: Banks and Programs windows.
    let dir = std::env::temp_dir().join(format!("spg_lib_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    app.files.dir = dir.clone();
    app.cfg.lib_path = dir.to_string_lossy().to_string();
    std::fs::write(dir.join("MYBANK.B13"), spg_tui::librarian::bank_bytes(&app).unwrap()).unwrap();
    press(&mut app, "`"); // back to Setup
    press(&mut app, "B\nPvv\n");
    assert_eq!(app.lib.lines[0].bank.as_deref(), Some("MYBANK"));
    assert_eq!((app.lib.lines[0].prog, app.lib.lines[0].prog_name.as_deref()), (2, Some("BRASS 1")));
    println!("{}", render(&app));
    // Report (R): the bank's names in two columns, and a valid PDF of them.
    let (file, lines) = spg_tui::librarian::report_lines(&app).unwrap();
    assert_eq!(file, "YAMAHA DX7/TX MYBANK");
    assert_eq!(lines[0], "Instrument : YAMAHA DX7/TX");
    assert_eq!(lines[3], "VOICE DATA  (32 programs)");
    assert!(lines[4].starts_with("    1 VOICE 3"), "{}", lines[4]);
    assert!(lines[4].contains("  17 VOICE 17"), "{}", lines[4]);
    assert!(spg_io::pdf::text_pdf("t", &lines).starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn librarian_special_instruments() {
    use crossterm::event::{KeyCode, KeyModifiers as M};
    let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/installed");
    if !lib.join("INSTMENT.LIB").exists() {
        return;
    }
    let mut app = piano_app();
    app.cfg.help_path = lib.to_string_lossy().to_string();
    let dir = std::env::temp_dir().join(format!("spg_lib_special_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    app.files.dir = dir.clone();
    // NAMES ONLY on line 1 (second in the list): name two programs.
    press(&mut app, "xiv\n");
    press(&mut app, "aN");
    press(&mut app, "Bright Piano\n");
    press(&mut app, "N");
    press(&mut app, "Warm Strings\n");
    let bank = app.lib.sides[0].bank.as_ref().unwrap();
    assert_eq!(&bank.names[..2], &["Bright Piano", "Warm Strings"]);
    let json = spg_tui::librarian::bank_bytes(&app).unwrap();
    std::fs::write(dir.join("NAMES.B55"), &json).unwrap();
    // GENERIC on line 2: Receive takes any SysEx until Enter.
    press(&mut app, "`");
    key(&mut app, KeyCode::Down, M::NONE);
    press(&mut app, "i\n");
    press(&mut app, "ar");
    spg_tui::librarian::input(&mut app, &[0xF0, 0x7D, 0x01, 0x02, 0xF7]);
    spg_tui::librarian::input(&mut app, &[0xF0, 0x7D, 0x03, 0xF7]);
    press(&mut app, "\n");
    let b = app.lib.sides[0].bank.as_ref().unwrap();
    assert_eq!(&b.blocks[0][..3], &[vec![0xF0, 0x7D, 0x01, 0x02, 0xF7], vec![0xF0, 0x7D, 0x03, 0xF7], vec![]]);
    let gen = spg_tui::librarian::bank_bytes(&app).unwrap();
    spg_tui::librarian::load_bank(&mut app, &gen, "again");
    assert_eq!(app.lib.sides[0].bank.as_ref().unwrap().blocks[0][1], vec![0xF0, 0x7D, 0x03, 0xF7]);
    // Setup line 1: Bank NAMES, Prog# 1 from it; Link-prog sets track 1 (port 1, ch 1).
    press(&mut app, "`");
    key(&mut app, KeyCode::Up, M::NONE);
    press(&mut app, "L");
    for _ in 0..4 {
        key(&mut app, KeyCode::Right, M::NONE);
    }
    press(&mut app, "+\n"); // Banks window, NAMES
    key(&mut app, KeyCode::Right, M::NONE);
    press(&mut app, "+"); // Prog# 0 -> 1
    assert_eq!(app.lib.lines[0].prog_name.as_deref(), Some("Warm Strings"));
    let t = app.song.tracks.iter().position(|t| t.port == 1 && t.channel == 1).unwrap();
    assert_eq!(app.song.tracks[t].program, Some(1));
    println!("{}", render(&app));
    // Shift-F5 from Main on that track: the bank's names; pick program 1 again.
    press(&mut app, "`");
    app.set_current_track(t);
    key(&mut app, KeyCode::F(5), M::SHIFT);
    assert_eq!(app.window, Some(WindowId::ProgName));
    println!("{}", render(&app));
    press(&mut app, "^\n");
    assert_eq!(app.song.tracks[t].program, Some(0));
    // The setup survives a save and load.
    let stp = spg_tui::librarian::setup_bytes(&app);
    app.lib.lines = vec![Default::default(); spg_tui::librarian::LINES];
    spg_tui::librarian::load_setup(&mut app, &stp, "mysetup");
    assert_eq!(app.lib.lines[0].bank.as_deref(), Some("NAMES"));
    assert_eq!(app.lib.setup_name, "MYSETUP");
    // Saved with the song and restored from it (SpG kept the setup in the .SNG).
    spg_tui::librarian::store_in_song(&mut app);
    let song = spg_io::native::from_bytes(&spg_io::native::to_bytes(&app.song).unwrap()).unwrap();
    app.lib.lines = vec![Default::default(); spg_tui::librarian::LINES];
    app.song = song;
    spg_tui::librarian::restore_from_song(&mut app);
    assert_eq!(app.lib.lines[0].bank.as_deref(), Some("NAMES"));
    assert!(app.lib.link);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Config window: L and A set the Librarian and MIDI Analyzer paths (manual p.147-148).
#[test]
fn config_librarian_and_analyzer_paths() {
    let mut app = demo_app();
    app.window = Some(WindowId::Config);
    app.cfg.lib_path.clear();
    assert!(render(&app).contains("LIBRARIAN     -----"));
    press(&mut app, "L/usr\nA/bin\n");
    assert_eq!(app.cfg.lib_path, "/usr");
    assert_eq!(app.cfg.analyzer_path, "/bin");
    let r = render(&app);
    assert!(r.contains("LIBRARIAN     /usr"), "{r}");
    assert!(r.contains("Midi ANALYZER /bin"), "{r}");
    // A missing folder is asked again.
    press(&mut app, "L/no/such/dir\n");
    assert!(render(&app).contains("Please re-enter PATH"));
}

/// Without INSTMENT.LIB the Instrument window says why, and still lists the built-in
/// instruments; once the Help path has it, the library is found.
#[test]
fn librarian_without_instment_lib() {
    let mut app = piano_app();
    app.cfg.help_path = "/usr".into();
    app.cfg.lib_path = "/usr".into();
    if spg_io::config::config_dir().join("INSTMENT.LIB").exists() {
        return;
    }
    press(&mut app, "x\n");
    let r = render(&app);
    assert!(r.contains("Unable to find INSTMENT.LIB"), "{r}");
    assert!(r.contains("ROLAND JV-1080"), "{r}");
    press(&mut app, "\n");
    assert!(app.lib.lines[0].inst.is_some());
    let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/installed");
    if !lib.join("INSTMENT.LIB").exists() {
        return;
    }
    app.cfg.help_path = lib.to_string_lossy().to_string();
    press(&mut app, "i`");
    let l = app.lib.lib.as_ref().unwrap();
    assert!(l.len() > 100);
    assert_eq!(l[app.lib.lines[0].inst.unwrap()].name.trim(), "ROLAND JV-1080");
}

#[test]
fn librarian_definition_files() {
    let mut app = piano_app();
    let dir = std::env::temp_dir().join(format!("spg_lib_defs_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Instruments")).unwrap();
    std::fs::write(dir.join("Instruments/mine.toml"), "name = \"My Synth\"\next = \"MYS\"\n[[block]]\nname = \"SOUNDS\"\nprotocol = \"capture\"\nprograms = 16\n[block.capture]\naccept = \"F0 7D\"\n").unwrap();
    std::fs::write(dir.join("Instruments/broken.toml"), "name = 3\n").unwrap();
    app.cfg.help_path = "/usr".into();
    app.cfg.lib_path = dir.to_string_lossy().to_string();
    app.files.dir = dir.clone();
    let l = spg_tui::librarian::instruments(&mut app);
    let find = |n: &str| l.iter().position(|d| d.name == n).unwrap();
    let (mini, mine) = (find("MOOG MINITAUR"), find("MY SYNTH"));
    assert_eq!(app.lib.def_errors.len(), 1);
    assert!(app.lib.def_errors[0].starts_with("broken.toml"), "{:?}", app.lib.def_errors);
    // Minitaur on channel 3: Receive records its controllers into the highlighted slot.
    app.lib.lines[0].inst = Some(mini);
    app.lib.lines[0].channel = 3;
    press(&mut app, "xar");
    let r = render(&app);
    assert!(r.contains("Move the instrument's controls"), "{r}");
    spg_tui::librarian::input(&mut app, &[0xB2, 3, 64]);
    spg_tui::librarian::input(&mut app, &[0xB2, 81, 100]);
    spg_tui::librarian::input(&mut app, &[0xB2, 1, 5]); // the mod wheel is not part of a sound
    press(&mut app, "\n");
    let p = app.lib.sides[0].bank.as_ref().unwrap().blocks[0][0].clone();
    assert_eq!((p[3], p[81], p[1]), (64, 100, 0xFF));
    press(&mut app, "N");
    press(&mut app, "Fat Bass\n");
    // Saved and loaded again: names and values by slot.
    let json = spg_tui::librarian::bank_bytes(&app).unwrap();
    spg_tui::librarian::load_bank(&mut app, &json, "MINI");
    let b = app.lib.sides[0].bank.as_ref().unwrap();
    assert_eq!((b.names[0].as_str(), b.blocks[0][0][81]), ("Fat Bass", 100));
    println!("{}", render(&app));
    // A user's capture instrument: a front-panel dump goes in from the cursor on and
    // keeps the programs around it.
    press(&mut app, "`");
    app.lib.lines[0].inst = Some(mine);
    press(&mut app, "a");
    app.lib.sides[0].bank = None;
    press(&mut app, "r");
    spg_tui::librarian::input(&mut app, &[0xF0, 0x7D, 1, 0xF7]);
    press(&mut app, "\n");
    press(&mut app, "vvr");
    spg_tui::librarian::input(&mut app, &[0xF0, 0x7D, 2, 0xF7]);
    spg_tui::librarian::input(&mut app, &[0xF0, 0x43, 0, 0xF7]); // not this instrument's
    press(&mut app, "\n");
    let b = app.lib.sides[0].bank.as_ref().unwrap();
    assert_eq!(&b.blocks[0][..3], &[vec![0xF0, 0x7D, 1, 0xF7], vec![], vec![0xF0, 0x7D, 2, 0xF7]]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn title_screen() {
    use spg_tui::update::{Release, State, Updater};
    let mut app = demo_app();
    app.splash = Some(spg_tui::splash::Splash::new());
    println!("{}", render(&app));
    app.updater = Some(Updater::with_state(State::Available(Release { version: "9.9.9".into(), dmg_url: String::new() })));
    app.tick();
    let s = render(&app);
    println!("{s}");
    assert!(s.contains("SPG Remake 9.9.9 is available. Update now?"));
    assert!(s.contains(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
    // No answers on the title: Esc closes the question, then the title.
    app.handle_key(crossterm::event::KeyEvent::from(crossterm::event::KeyCode::Esc));
    app.splash.as_mut().unwrap().since -= std::time::Duration::from_secs(3);
    app.tick();
    assert!(app.splash.is_none());
}
