//! Options window [F3] (manual pp. 179–184).

use crate::app::{App, WindowId};
use crate::config::ClockSource;
use crate::theme::f;
use crate::ui::Painter;
use crossterm::event::{KeyCode, KeyEvent};
use spg_core::model::TsSource;
use spg_core::TimeSig;
use spg_engine::{Cmd, Programs};

#[derive(Default)]
pub struct OptionsState {
    /// Highlighted field key.
    pub sel: Option<char>,
}

const MENU1: &str = "Auto Bender Clock Default Fixed In-chan Kill-controllers Lead-in";
const MENU2: &str = "Metronome Omni-off Prgrms Source Tempo-trk Velocity Xped HARDWARE";

fn ts_source_label(s: TsSource) -> &'static str {
    match s {
        TsSource::CurTrk => "CUR TRK",
        TsSource::FixTrk => "FIX TRK",
        TsSource::Default => "DEFAULT",
        TsSource::Smart => "SMART",
    }
}

/// Values keyed by menu letter.
fn values(app: &App) -> Vec<(char, String)> {
    let c = &app.cfg;
    let s = &app.song;
    vec![
        ('M', if c.engine.metronome.on { "ON".into() } else { "OFF".into() }),
        ('L', if c.lead_in == 0 { "OFF".into() } else { c.lead_in.to_string() }),
        ('S', ts_source_label(s.ts_source).into()),
        ('D', s.default_ts.to_string()),
        ('F', (s.fixed_ts_track + 1).to_string()),
        ('T', s.tempo_track.map(|t| (t + 1).to_string()).unwrap_or_else(|| "NONE".into())),
        ('B', ["IGNORED", "NO PRESS", "RECORDED"][c.bender as usize % 3].into()),
        ('X', if c.engine.xped { "ON".into() } else { "OFF".into() }),
        (
            'P',
            match c.engine.programs {
                Programs::On => "ON",
                Programs::Off => "OFF",
                Programs::Dynamic => "DYNAMIC",
            }
            .into(),
        ),
        ('C', c.clock.label().into()),
        ('A', if c.auto_channel { "ON".into() } else { "OFF".into() }),
        ('I', c.in_channel.map(|c| c.to_string()).unwrap_or_else(|| "ALL".into())),
        ('V', c.velocity_offset.map(|v| format!("{v:+}")).unwrap_or_else(|| "OFF".into())),
    ]
}

/// Window layout copied from SpG 4.11 (x = 4..63, y = 4..19).
const TEMPLATE: [&str; 14] = [
    "                            ┌                             ",
    " Metronome                  M BENDERS etc.                ",
    "                            I                             ",
    " Lead-in                    D X-PEDALS Up                 ",
    "                            I                             ",
    "     ┌SOURCE                │ PROGRAMS                    ",
    " T S │                      └                             ",
    " i i─┼DEFAULT               CLOCK Source                  ",
    " m g │                                                    ",
    " e   └FIXED Trk             AUTO chn assig                ",
    "                                                          ",
    " TEMPO track                INPUT channel                 ",
    "                                                          ",
    "                            VELOCITY offset               ",
];

/// (key, row in template, x)
const SLOTS: [(char, u16, u16); 13] =
    [('M', 1, 21), ('L', 3, 21), ('S', 5, 21), ('D', 7, 21), ('F', 9, 21), ('T', 11, 21), ('B', 1, 53), ('X', 3, 53), ('P', 5, 53), ('C', 7, 53), ('A', 9, 53), ('I', 11, 53), ('V', 13, 53)];

pub fn draw(app: &App, p: &mut Painter) {
    let (x0, y0, w, h) = (4u16, 4u16, 60u16, 16u16);
    p.window(x0, y0, w, h, "OPTIONS");
    let text = p.st(f::TEXT);
    for (i, l) in TEMPLATE.iter().enumerate() {
        p.put(x0 + 1, y0 + 1 + i as u16, l, text);
    }
    let vals = values(app);
    for (key, row, x) in SLOTS {
        let v = vals.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or_default();
        let style = if app.options.sel == Some(key) { p.st(f::SEL_TEXT) } else { text };
        p.put(x, y0 + 1 + row, &v, style);
    }
    p.screen_menu("Options Menu", MENU1, MENU2);
}

pub fn key(app: &mut App, k: KeyEvent) {
    match k.code {
        KeyCode::Esc | KeyCode::Enter => {
            app.window = None;
            app.options.sel = None;
            app.sync();
        }
        KeyCode::Char(c) if "+=-_[]".contains(c) => {
            let d = if "+=]".contains(c) { 1 } else { -1 };
            if let Some(sel) = app.options.sel {
                cycle(app, sel, d);
            }
        }
        KeyCode::Char(c) => {
            let c = c.to_ascii_uppercase();
            match c {
                'M' | 'S' | 'B' | 'X' | 'P' | 'C' | 'A' => {
                    if app.options.sel == Some(c) {
                        cycle(app, c, 1);
                    } else {
                        app.options.sel = Some(c);
                    }
                }
                'L' => {
                    app.options.sel = Some('L');
                    let cur = app.cfg.lead_in as i64;
                    app.ask_number("Enter number of BARS for LEADIN between 0 and 4 :", "", cur, 0, 4, |a, n| a.cfg.lead_in = n as u8);
                    app.hint("Press ESC to avoid making a change");
                }
                'D' => {
                    app.options.sel = Some('D');
                    // "Enter time signature (n/n) : 3", then "… : 3/4" (original 4.11).
                    let ts = app.song.default_ts;
                    app.ask_number("Enter time signature (n/n) : ", "", ts.num as i64, 1, 99, move |a, n| {
                        a.ask_number(format!("Enter time signature (n/n) : {n}/"), "", ts.den as i64, 1, 64, move |a, d| {
                            let ts = TimeSig::new(n as u8, d as u8);
                            if ts.is_valid(a.song.ppq) {
                                a.song.default_ts = ts;
                                a.cfg.default_ts = ts;
                            } else {
                                a.msg("Invalid time signature");
                            }
                        });
                        a.hint("Press ◄─┘ to use current value, or press ESC to leave");
                    });
                    app.hint("Press ◄─┘ to use current value, or ESC to leave.");
                }
                'F' => {
                    app.options.sel = Some('F');
                    let n = app.song.tracks.len() as i64;
                    let cur = app.song.fixed_ts_track as i64 + 1;
                    app.ask_number("Enter Track to be used as default Time Sig Source : ", "", cur, 1, n, |a, v| {
                        a.song.fixed_ts_track = (v - 1) as usize;
                        a.cfg.fixed_track = (v - 1) as usize;
                    });
                    app.hint("Press ESC to avoid making a change");
                }
                'T' => {
                    app.options.sel = Some('T');
                    let n = app.song.tracks.len() as i64;
                    let cur = app.song.tempo_track.map(|t| t as i64 + 1).unwrap_or(0);
                    app.ask_number("Enter tempo track, 0 for NONE :", "", cur, 0, n, |a, v| {
                        a.checkpoint();
                        a.song.tempo_track = if v == 0 { None } else { Some((v - 1) as usize) };
                        a.sync();
                    });
                    app.hint("Press ESC to avoid making a change");
                }
                'I' => {
                    app.options.sel = Some('I');
                    let cur = app.cfg.in_channel.unwrap_or(0) as i64;
                    app.ask_number("Enter input channel, 0 for ALL :", "", cur, 0, 16, |a, v| {
                        a.cfg.in_channel = if v == 0 { None } else { Some(v as u8) }
                    });
                    app.hint("Press ESC to avoid making a change");
                }
                'V' => {
                    app.options.sel = Some('V');
                    let cur = app.cfg.velocity_offset.unwrap_or(0) as i64;
                    app.ask_number("Enter amount of velocity offset (127- to 127, 0 = OFF):", "", cur, -127, 127, |a, v| {
                        a.cfg.velocity_offset = if v == 0 { None } else { Some(v as i16) }
                    });
                    app.hint("Press ESC to avoid making a change");
                }
                'K' => {
                    let ports = app.engine.status().num_ports.max(1);
                    for port in 1..=ports {
                        for m in spg_engine::kill_controllers_msgs() {
                            app.engine.send(Cmd::SendNow(port as u8, m));
                        }
                    }
                    app.msg("Controllers reset on all ports");
                }
                'O' => {
                    let ports = app.engine.status().num_ports.max(1);
                    for port in 1..=ports {
                        for ch in 0..16u8 {
                            app.engine.send(Cmd::SendNow(port as u8, vec![0xB0 | ch, 124, 0]));
                        }
                    }
                    app.msg("Omni Off sent");
                }
                'H' => {
                    app.options.sel = None;
                    app.window = Some(WindowId::Hardware);
                    let ports = app.cfg.ports.clone();
                    app.hw.load(ports);
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn cycle(app: &mut App, sel: char, d: i32) {
    let c = &mut app.cfg;
    match sel {
        'M' => c.engine.metronome.on = !c.engine.metronome.on,
        'X' => c.engine.xped = !c.engine.xped,
        'A' => c.auto_channel = !c.auto_channel,
        'B' => c.bender = ((c.bender as i32 + d).rem_euclid(3)) as u8,
        'P' => {
            let all = [Programs::On, Programs::Off, Programs::Dynamic];
            let i = all.iter().position(|p| *p == c.engine.programs).unwrap_or(0) as i32;
            c.engine.programs = all[((i + d).rem_euclid(3)) as usize];
        }
        'C' => {
            let all = [ClockSource::Internal, ClockSource::NoSpp, ClockSource::SongPtr];
            let i = all.iter().position(|p| *p == c.clock).unwrap_or(0) as i32;
            let next = all[((i + d).rem_euclid(3)) as usize];
            crate::globals::set_clock(app, next);
            return;
        }
        'S' => {
            let all = [TsSource::CurTrk, TsSource::FixTrk, TsSource::Default, TsSource::Smart];
            let i = all.iter().position(|p| *p == app.song.ts_source).unwrap_or(0) as i32;
            app.song.ts_source = all[((i + d).rem_euclid(4)) as usize];
            app.cfg.ts_source = app.song.ts_source;
        }
        _ => {}
    }
    app.push_cfg();
}

/// Key Help screen [F1] — layout from SpG 4.11 (its own frame; message on line 25).
pub fn draw_help(p: &mut Painter) {
    const LINES: [&str; 22] = [
        "",
        " Function Keys               Shifted Function Keys       Main & View Only",
        "",
        " F1  Key/Lib Help            Sh-F1  QWERTY Synth         Ctl-B Backup Track",
        " F2  Metronome On/Off        Sh-F2  Metronome Window     Ctl-C Channel",
        " F3  Options                 Sh-F3  Lib Options          Ctl-G Go to Track",
        " F4  Configuration           Sh-F4  Markers              Ctl-J Jump Track",
        " F5  Play Range              Sh-F5  Program Name         Ctl-O Port",
        " F6  Sync Window             Sh-F6  Display Setup        Ctl-P Program",
        " F7  Note Pad                Sh-F7  Check Bar Sync       Ctl-R Record",
        " F8  Bar Number              Sh-F8  Solo                 Ctl-T Tempo",
        " F9  Chase                   Sh-F9  MIDI Thru            Ctl-U Undo",
        " F10 Quit                    Sh-F10 DDL Calc",
        "",
        " Sync Source                 FM Sound Cards Only         Old Sound Blaster",
        "",
        " Alt-I Internal Clock        Alt-D Drum/Inst Mode        Alt-X MIDI In/Out",
        " Alt-M MIDI Time Code                                     Ctl-N Insert (Mac)",
        " Alt-S Song Pointer",
        " Alt-T SMPTE",
        " Alt-A Master mode",
        "      Spacebar starts Playback/Record from almost any screen",
    ];
    let w = p.w();
    let h = p.h();
    let text = p.st(f::TEXT);
    p.fill(0, 0, w, h, text);
    p.hrule(0, '╔', '═', '╗', Some("Key Help"));
    let b = p.st(f::BORDER);
    for (i, l) in LINES.iter().enumerate() {
        let y = 1 + i as u16;
        p.put(0, y, "║", b);
        p.put(w - 1, y, "║", b);
        p.put(2, y, l, text);
    }
    p.hrule(23, '╚', '═', '╝', None);
    p.put(1, 24, "Press any key to leave.", text);
}
