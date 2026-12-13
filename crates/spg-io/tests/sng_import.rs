//! .SNG import tests.
//! * Fixtures T1/T2.SNG were written by the original SpG 4.11 (in DOSBox-X) from our own
//!   TEST.MID / TEST2.MID, so the expected content is known exactly.
//! * The Voyetra demo songs (references/, not in git) are compared event-for-event with
//!   MIDI files exported by the original program, when present.

use spg_core::model::{EventKind, Song};
use spg_core::{Tick, TimeSig};
use std::path::Path;

fn fixture(n: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(n)).unwrap()
}

fn notes(s: &Song, t: usize) -> Vec<(Tick, u8, u8, u8, Tick)> {
    s.tracks[t]
        .abs_events(s.ppq)
        .into_iter()
        .filter_map(|(t, e)| match e.kind {
            EventKind::Note { pitch, vel, off_vel, dur } => Some((t, pitch, vel, off_vel, dur)),
            _ => None,
        })
        .collect()
}

#[test]
fn t1_controlled_song() {
    let s = spg_io::sng::import(&fixture("T1.SNG"), 64).unwrap();
    assert_eq!((s.ppq, s.tempo), (192, 100));
    let a = &s.tracks[0];
    assert_eq!((a.name.as_str(), a.channel, a.program), ("A", 1, Some(5)));
    // Notes incl. two tied across bar lines (900 and 2000 clicks) and off-velocity 30.
    assert_eq!(notes(&s, 0), vec![(0, 60, 100, 30, 96), (700, 62, 90, 64, 900), (1600, 64, 80, 64, 2000)]);
    let ev: Vec<(Tick, EventKind)> = a.abs_events(192).into_iter().filter(|(_, e)| !e.kind.is_note()).map(|(t, e)| (t, e.kind.clone())).collect();
    assert_eq!(
        ev,
        vec![
            (10, EventKind::Controller { num: 7, value: 100 }),
            (200, EventKind::Bender(1000)),
            (300, EventKind::Aftertouch(50)),
            (400, EventKind::KeyAftertouch { pitch: 60, value: 40 }),
        ]
    );
    // Meter change to 3/4 at bar 5 is stored in every track's bar headers.
    assert_eq!(a.measures[3].ts, TimeSig::new(4, 4));
    assert_eq!(a.measures[4].ts, TimeSig::new(3, 4));
    let b = &s.tracks[1];
    assert_eq!((b.name.as_str(), b.channel), ("ABCDEFGHIJKLMNOP", 3));
    assert_eq!(notes(&s, 1), vec![(0, 48, 70, 64, 50), (3200, 50, 71, 64, 60)]);
    // Tempo & meter track on 64 with 150 BPM at bar 3.
    assert_eq!(s.tempo_track, Some(63));
    let tempos: Vec<_> = s.tracks[63].abs_events(192).into_iter().map(|(t, e)| (t, e.kind.clone())).collect();
    assert_eq!(tempos, vec![(1536, EventKind::Tempo(150))]);
}

#[test]
fn t2_tempos_and_programs() {
    let s = spg_io::sng::import(&fixture("T2.SNG"), 64).unwrap();
    assert_eq!(s.tempo, 120);
    let tempos: Vec<_> = s.tracks[63].abs_events(192).into_iter().map(|(t, e)| (t, e.kind.clone())).collect();
    assert_eq!(tempos, vec![(1636, EventKind::Tempo(150)), (1836, EventKind::Tempo(200)), (2704, EventKind::Tempo(60))]);
    let progs: Vec<_> = s.tracks[0].abs_events(192).into_iter().filter(|(_, e)| matches!(e.kind, EventKind::Program(_))).map(|(t, e)| (t, e.kind.clone())).collect();
    assert_eq!(progs, vec![(500, EventKind::Program(9)), (900, EventKind::Program(77))]);
}

/// Notes of a song (all tracks except the tempo track), sorted: (abs, pitch, vel, dur).
fn all_notes(song: &Song) -> Vec<(Tick, u8, u8, Tick)> {
    let mut v: Vec<(Tick, u8, u8, Tick)> = (0..song.tracks.len())
        .filter(|&t| song.tempo_track != Some(t))
        .flat_map(|t| notes(song, t).into_iter().map(|(a, p, v, _, d)| (a, p, v, d)))
        .collect();
    v.sort();
    v
}

/// Import `sng` and compare every note with `mid`, the original program's MIDI export
/// (Type 1, All, Ignore playback variables, Verbose). Returns a description of the
/// first difference.
fn compare(sd: &[u8], md: &[u8]) -> Result<usize, String> {
    let s = spg_io::sng::import(sd, 64).map_err(|e| e.to_string())?;
    let mut m = Song::new(64);
    m.ppq = s.ppq;
    spg_io::smf::load(&mut m, md, Default::default()).map_err(|e| e.to_string())?;
    // Track names (the export writes them space-padded, in track order).
    let names = |song: &Song| song.tracks.iter().enumerate().filter(|(i, t)| song.tempo_track != Some(*i) && t.measures.iter().any(|m| !m.events.is_empty()) && !t.name.trim().is_empty()).map(|(_, t)| t.name.trim().to_string()).collect::<Vec<_>>();
    if names(&s) != names(&m) {
        return Err(format!("names {:?} vs {:?}", names(&s), names(&m)));
    }
    let (a, b) = (all_notes(&s), all_notes(&m));
    if a == b {
        return Ok(a.len());
    }
    let k = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    Err(format!("{} notes vs {} in the export; first difference at #{k}: {:?} vs {:?}", a.len(), b.len(), a.get(k), b.get(k)))
}

/// Compare every note of a demo song with the original program's MIDI export.
fn demo(sng: &str, mid: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references");
    let (Ok(sd), Ok(md)) = (std::fs::read(root.join("spg_411").join(sng)), std::fs::read(root.join("sng-groundtruth").join(mid))) else {
        eprintln!("skipping {sng}: reference files not present");
        return;
    };
    let n = compare(&sd, &md).unwrap_or_else(|e| panic!("{sng}: {e}"));
    assert!(n > 0);
}

/// Real-world songs (references/my-vspg-songs, not in git): each NAME.SNG with a
/// mid/NAME.MID exported by the original SpG 4.11 must match note for note.
#[test]
fn user_songs_match_original_exports() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/my-vspg-songs");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut names: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "SNG")).collect();
    names.sort();
    let mut bad = Vec::new();
    let mut ok = 0;
    for p in names {
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        let Ok(md) = std::fs::read(dir.join("mid").join(format!("{stem}.MID"))) else { continue };
        match compare(&std::fs::read(&p).unwrap(), &md) {
            Ok(_) => ok += 1,
            Err(e) => bad.push(format!("{stem}: {e}")),
        }
    }
    eprintln!("{ok} songs match");
    assert!(bad.is_empty(), "{} songs differ:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn demo_minuet() {
    demo("MINUETG.SNG", "MINUET.MID");
}

#[test]
fn demo_maplerag() {
    demo("MAPLERAG.SNG", "MAPLE.MID");
}

#[test]
fn demo_taptutor() {
    demo("TAPTUTOR.SNG", "TAP.MID");
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/spg_411/TAPTUTOR.SNG");
    let Ok(d) = std::fs::read(p) else { return };
    let np = spg_io::sng::import(&d, 64).unwrap().notepad;
    assert_eq!(np.lines().count(), 10);
    assert!(np.lines().all(|l| l == "Copyright (C) 1991 by Voyetra Technologies"));
}

#[test]
fn mem_display_matches_original() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/spg_411/MINUETG.SNG");
    let Ok(d) = std::fs::read(root) else { return };
    let s = spg_io::sng::import(&d, 64).unwrap();
    assert_eq!(s.notepad, "");
    // Original SpG 4.11: Edit screen "Mem 63062" for track 1 (Melody).
    assert_eq!(s.track_mem_free(0), 63062);
    // Main screen "Mem 298976" also counts the two measure buffers.
    assert_eq!(s.mem_free(), 298976);
    // Buffer 1 holds 1 bar, Temp 24 bars (inserting them in the original adds as many).
    assert_eq!(s.buffers[1].as_ref().map(|b| b.len()), Some(1));
    assert_eq!(s.buffers[spg_core::TEMP_BUFFER].as_ref().map(|b| b.len()), Some(24));
    assert!(s.buffers[0].is_none());
}

/// Songs saved by the original SpG 4.11 after changing one field at a time
/// (references/sng_probe, made with tools/dosbox/runk.sh; not in git).
#[test]
fn track_fields_and_markers_from_original_saves() {
    use spg_core::{time::Unit, MarkerFollow, VolMode};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/sng_probe");
    let load = |n: &str| std::fs::read(dir.join(n)).ok().map(|d| spg_io::sng::import(&d, 64).unwrap());
    let Some(m1) = load("M1.SNG") else { return };
    // Main screen of the original: Gp A, Trans 1: 1↑, Quant 64, Offset 0:3 →, Vol +4, Pan 6.
    assert_eq!(m1.tracks[0].group, Some('A'));
    assert_eq!(m1.tracks[1].transpose, 13);
    assert_eq!(m1.tracks[2].quant, Some(Unit::N64));
    assert_eq!(m1.tracks[4].offset, 3);
    assert_eq!((m1.tracks[5].vol_mode, m1.tracks[5].vol), (VolMode::Velocity, Some(4)));
    assert_eq!(m1.tracks[6].pan, Some(6));
    assert_eq!(m1.tracks[0].vol, None);
    let m4 = load("M4.SNG").unwrap();
    // Vol toggled to CC7 mode and set to 2; Trans 0: 1↓; Offset 0:2 ←; Pan -2.
    assert_eq!((m4.tracks[0].vol_mode, m4.tracks[0].vol), (VolMode::Volume, Some(2)));
    assert_eq!(m4.tracks[1].transpose, -1);
    assert_eq!(m4.tracks[2].offset, -2);
    assert_eq!(m4.tracks[4].pan, Some(-2));
    // Markers: 1 "ABC" at 5:02:010 following SMPTE, 2 "XY" at 3:01:001.
    let m3 = load("M3.SNG").unwrap();
    let a = m3.markers[0].as_ref().unwrap();
    assert_eq!((a.name.as_str(), a.follow), ("ABC", MarkerFollow::Smpte));
    assert_eq!(a.pos, 4 * 576 + 192 + 9);
    let b = m3.markers[1].as_ref().unwrap();
    assert_eq!((b.name.as_str(), b.pos, b.follow), ("XY", 2 * 576, MarkerFollow::Bars));
    assert!(m3.markers[2].is_none());
    assert!(load("M0.SNG").unwrap().markers.iter().all(|m| m.is_none()));
    // M5: "I AM TESTING" / "LINE TWO" typed into the original's Notepad.
    assert_eq!(load("M5.SNG").unwrap().notepad, "I AM TESTING\nLINE TWO");
    assert_eq!(load("M0.SNG").unwrap().notepad, "");
}

/// Old 96 PPQ song (`EB 03`): fields as shown by SpG 4.11's Main screen for SYNTPOP.
#[test]
fn old_format_song() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/my-vspg-songs/SYNTPOP.SNG");
    let Ok(d) = std::fs::read(p) else { return };
    assert!(spg_io::sng::is_old(&d));
    let s = spg_io::sng::import(&d, 64).unwrap();
    assert_eq!((s.ppq, s.tempo), (96, 120));
    let t: Vec<_> = s.tracks[..6].iter().map(|t| (t.name.as_str(), t.channel, t.program, t.looped, t.muted)).collect();
    assert_eq!(
        t,
        vec![
            ("click", 10, Some(0), false, true),
            ("rhodes", 1, Some(2), true, false),
            ("bas", 3, Some(69), true, false),
            ("kagge", 10, Some(0), true, false),
            ("track just recorded", 10, Some(0), true, false),
            ("blipp", 4, Some(18), false, false),
        ]
    );
    assert_eq!(s.tracks[3].quant, Some(spg_core::time::Unit::N4));
}
