//! `spg` — Sequencer Plus Gold remake.
//!
//! Usage: spg [options] [SONGFILE]
//!   /tk:n  (or --tk n)   number of tracks (default 64)
//!   /keep                keep Main settings when deleting a track
//!   /grp                 new tracks default to group A
//!   --list-ports         list CoreMIDI endpoints and exit
//!   --test-out N         play a C major scale on port N and exit
//!   --window / --tty     run in its own window / in the terminal (default: the
//!                        terminal when started from one, else a window)

use anyhow::Result;
use spg_tui::app::App;
use spg_tui::config::{self, Config};
use std::path::PathBuf;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cfg: Config = spg_io::config::load(config::FILE);
    let mut song_file: Option<PathBuf> = None;
    use std::io::IsTerminal;
    let mut window = !std::io::stdin().is_terminal();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_lowercase();
        let (key, val) = match a.trim_start_matches(['/', '-']).split_once(':') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (a.trim_start_matches(['/', '-']).to_string(), None),
        };
        let next = |i: &mut usize| -> Option<String> {
            *i += 1;
            args.get(*i).cloned()
        };
        if a.starts_with('/') || a.starts_with('-') {
            match key.as_str() {
                "tk" => {
                    let v = val.or_else(|| next(&mut i)).and_then(|v| v.parse().ok()).unwrap_or(64);
                    cfg.tracks = (v as usize).clamp(1, 2000);
                }
                "keep" => cfg.keep_on_delete = true,
                "window" => window = true,
                "tty" => window = false,
                // macOS adds -psn_… when started from Finder on older systems.
                k if k.starts_with("psn_") => {}
                "nm" => cfg.mouse = false,
                "grp" => cfg.default_group_a = true,
                "list-ports" => return list_ports(),
                "test-out" => {
                    let p = val.or_else(|| next(&mut i)).and_then(|v| v.parse().ok()).unwrap_or(1);
                    return test_out(&cfg, p);
                }
                "h" | "?" | "help" => {
                    println!("spg [/tk:n] [/keep] [/grp] [/nm] [--window|--tty] [--list-ports] [--test-out N] [SONGFILE]");
                    return Ok(());
                }
                _ => eprintln!("unknown option {a}"),
            }
        } else {
            song_file = Some(PathBuf::from(&args[i]));
        }
        i += 1;
    }
    let ports = cfg.ports.clone().unwrap_or_default();
    if cfg.ports.is_none() {
        cfg.ports = Some(ports.clone());
    }
    config::ensure_dirs(&cfg);
    let engine = spg_engine::start(ports, cfg.engine.clone());
    let mut app = App::new(cfg, engine);
    app.splash = Some(spg_tui::splash::Splash::new());
    if spg_tui::update::should_check(app.cfg.check_updates) {
        app.updater = Some(spg_tui::update::Updater::check());
    }
    if let Some(p) = song_file {
        spg_tui::startup::load_initial(&mut app, &p);
    }
    if window {
        spg_gui::run(app)
    } else {
        spg_tui::run(app)
    }
}

fn list_ports() -> Result<()> {
    println!("Destinations (outputs):");
    for (i, d) in spg_midi::list_destinations().iter().enumerate() {
        println!("  {:2}  {}  (id {})", i + 1, d.name, d.unique_id);
    }
    println!("Sources (inputs):");
    for (i, s) in spg_midi::list_sources().iter().enumerate() {
        println!("  {:2}  {}  (id {})", i + 1, s.name, s.unique_id);
    }
    let c: Config = spg_io::config::load(config::FILE);
    let pc = c.ports.unwrap_or_default();
    println!("SpG port table:");
    for (i, o) in pc.outputs.iter().enumerate() {
        println!("  Port {}  -> {}", i + 1, o.label());
    }
    for (i, inp) in pc.inputs.iter().enumerate() {
        println!("  In {}    <- {}", i + 1, inp.label());
    }
    Ok(())
}

fn test_out(cfg: &Config, port: u8) -> Result<()> {
    use spg_core::model::{Event, Measure};
    use spg_core::{Song, TimeSig};
    let mut song = Song::new(4);
    song.tempo = 140;
    let t = &mut song.tracks[0];
    t.port = port;
    t.measures = vec![Measure {
        ts: TimeSig::new(4, 4),
        events: [60u8, 62, 64, 65, 67, 69, 71, 72].iter().enumerate().map(|(i, p)| Event::note(i as i64 * 96, *p, 100, 90)).collect(),
    }];
    let engine = spg_engine::start(cfg.ports.clone().unwrap_or_default(), cfg.engine.clone());
    engine.send(spg_engine::Cmd::SetSong(std::sync::Arc::new(song)));
    std::thread::sleep(std::time::Duration::from_millis(100));
    if let Some(e) = engine.status().last_error {
        eprintln!("MIDI error: {e}");
    }
    println!("Playing C major scale on port {port} ({})", engine.status().port_labels.get(port as usize - 1).cloned().unwrap_or_default());
    engine.send(spg_engine::Cmd::Play(spg_engine::PlaySpec {
        from: 0,
        lead_in: 0,
        stop_at: None,
        loop_range: false,
        send_init: true,
        record: None,
        current_track: 0,
    }));
    while engine.status().transport == spg_engine::Transport::Stopped {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    while engine.status().transport != spg_engine::Transport::Stopped {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Ok(())
}
