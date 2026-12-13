//! Menu help ('/' or '?'), as in SpG: the menu item under the highlight is described on
//! the second menu line; a letter or ←/→ moves the highlight, [Enter] runs the command,
//! [Esc] leaves help.
//!
//! The descriptions are Voyetra's own texts and are read at run time from the user's
//! BASHELP.SEQ (from the original installation; Config [F4] → Help sets its folder).
//! Only the string numbers are stored here.

use crate::app::{App, ScreenId, WindowId};
use crate::edit::Sub;
use crate::main_screen::MainMode;
use std::path::{Path, PathBuf};

/// Parse BASHELP.SEQ: u16 offset table (relative to byte 2), NUL-terminated strings.
pub fn parse_bashelp(d: &[u8]) -> Option<Vec<String>> {
    let u16at = |o: usize| -> Option<usize> { Some(u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]) as usize) };
    let first = u16at(2)? + 2;
    let count = first.checked_sub(2)? / 2;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = u16at(2 + 2 * i)? + 2;
        let end = d.get(o..)?.iter().position(|&b| b == 0).map(|p| o + p)?;
        out.push(d[o..end].iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { ' ' }).collect::<String>());
    }
    Some(out)
}

pub fn help_file(dir: &str) -> PathBuf {
    Path::new(dir).join("BASHELP.SEQ")
}

pub fn load(dir: &str) -> Option<Vec<String>> {
    parse_bashelp(&std::fs::read(help_file(dir)).ok()?)
}

/// (menu line 1, menu line 2, [(item, BASHELP string number)])
type Menu = (&'static str, &'static str, &'static [(&'static str, u16)]);

const MAIN: Menu = (
    "Beat-learn Chase Delete Loop Mute Name Quit Record Solo Tempo EDIT",
    "FILES GROUP H_MULTI OPTIONS PUNCH-IN VIEW XSETUP",
    &[
        ("Beat-learn", 246), ("Chase", 16), ("Delete", 3), ("Loop", 5), ("Mute", 4), ("Name", 6), ("Quit", 14), ("Record", 2), ("Solo", 7), ("Tempo", 8),
        ("EDIT", 9), ("FILES", 10), ("GROUP", 172), ("H_MULTI", 103), ("OPTIONS", 11), ("PUNCH-IN", 13), ("VIEW", 12), ("XSETUP", 15),
    ],
);
const GROUP: Menu = (
    "Assign Backup Close EndSolo Gsort Hide Jump Mute Open Rename Solo",
    "Un-mute",
    &[("Assign", 75), ("Backup", 65), ("Close", 74), ("EndSolo", 93), ("Gsort", 126), ("Hide", 122), ("Jump", 70), ("Mute", 76), ("Open", 73), ("Rename", 125), ("Solo", 91), ("Un-mute", 87)],
);
const HMULTI: Menu = ("Fix/Float", "", &[("Fix/Float", 127)]);
const VIEW: Menu = (
    "Add Copy Delete Goto-bar Insert Loop Mute Name Replace Solo Width",
    "Zap BLOCK EDIT FILES H_MULTI OPTIONS PUNCH-IN TEMPO XFORMS",
    &[
        ("Add", 83), ("Copy", 78), ("Delete", 80), ("Goto-bar", 72), ("Insert", 81), ("Loop", 5), ("Mute", 4), ("Name", 6), ("Replace", 82), ("Solo", 7), ("Width", 77),
        ("Zap", 79), ("BLOCK", 90), ("EDIT", 86), ("FILES", 10), ("H_MULTI", 103), ("OPTIONS", 88), ("PUNCH-IN", 89), ("TEMPO", 85), ("XFORMS", 84),
    ],
);
const BLOCK: Menu = ("Copy Delete Goto-bar Insert Replace Zap", "", &[("Copy", 156), ("Delete", 158), ("Goto-bar", 72), ("Insert", 157), ("Replace", 174), ("Zap", 173)]);
const TEMPO: Menu = ("Add Delete Goto-bar Insert Loop On-Off Remove", "", &[("Add", 83), ("Delete", 94), ("Goto-bar", 72), ("Insert", 95), ("Loop", 98), ("On-Off", 96), ("Remove", 97)]);
const EDIT: Menu = (
    "Add Copy Delete Goto-Bar Insert Length Pitch Replace Start Track",
    "Units Zap KBD_ENTRY MIDI NOTE OPTIONS",
    &[
        ("Add", 113), ("Copy", 114), ("Delete", 115), ("Goto-Bar", 110), ("Insert", 117), ("Length", 107), ("Pitch", 108), ("Replace", 118), ("Start", 109), ("Track", 111),
        ("Units", 112), ("Zap", 116), ("KBD_ENTRY", 252), ("MIDI", 119), ("NOTE", 120), ("OPTIONS", 121),
    ],
);
const NOTE: Menu = (
    "Accidentals Durations Freeze Goto-Bar Hit-point Length Note-trig",
    "Off-vel Pitch Start Track Units Velocity",
    &[
        ("Accidentals", 130), ("Durations", 136), ("Freeze", 134), ("Goto-Bar", 110), ("Hit-point", 264), ("Length", 107), ("Note-trig", 135),
        ("Off-vel", 129), ("Pitch", 108), ("Start", 109), ("Track", 111), ("Units", 112), ("Velocity", 128),
    ],
);
const STEP: Menu = (
    "Articulation Durations Goto-Bar Length Mode Off-vel Pitch Start",
    "Track Units Velocity",
    &[
        ("Articulation", 227), ("Durations", 136), ("Goto-Bar", 110), ("Length", 107), ("Mode", 224), ("Off-vel", 226), ("Pitch", 108), ("Start", 109),
        ("Track", 111), ("Units", 112), ("Velocity", 225),
    ],
);
const MIDI: Menu = (
    "Class Goto-Bar Hit-point MIDI-Line Pitch Start Type Units Value",
    "",
    &[("Class", 143), ("Goto-Bar", 110), ("Hit-point", 264), ("MIDI-Line", 142), ("Pitch", 147), ("Start", 144), ("Type", 146), ("Units", 148), ("Value", 145)],
);
const FILES: Menu = (
    "All-print Buffers-clear Create-dir Delete Extension Free Jukebox",
    "Load Mode New Path Quick-find Rename Save Vmp-save Zsave",
    &[
        ("All-print", 124), ("Buffers-clear", 26), ("Create-dir", 253), ("Delete", 22), ("Extension", 25), ("Free", 27), ("Jukebox", 152),
        ("Load", 20), ("Mode", 19), ("New", 17), ("Path", 24), ("Quick-find", 99), ("Rename", 23), ("Save", 21), ("Vmp-save", 268), ("Zsave", 51),
    ],
);
const OPTIONS: Menu = (
    "Auto Bender Clock Default Fixed In-chan Kill-controllers Lead-in",
    "Metronome Omni-off Prgrms Source Tempo-trk Velocity Xped HARDWARE",
    &[
        ("Auto", 153), ("Bender", 35), ("Clock", 31), ("Default", 33), ("Fixed", 34), ("In-chan", 170), ("Kill-controllers", 40), ("Lead-in", 30),
        ("Metronome", 29), ("Omni-off", 39), ("Prgrms", 38), ("Source", 32), ("Tempo-trk", 218), ("Velocity", 251), ("Xped", 101), ("HARDWARE", 217),
    ],
);
const CONFIG: Menu = (
    "Analyzer Criteria Display Edit Files Help Librarian MIDI Note Order",
    "Printer Reset-Interface Save Tune Upload Xpose-mode",
    &[
        ("Analyzer", 66), ("Criteria", 213), ("Display", 212), ("Edit", 44), ("Files", 45), ("Help", 46), ("Librarian", 47), ("MIDI", 209), ("Note", 100), ("Order", 214),
        ("Printer", 28), ("Reset-Interface", 139), ("Save", 49), ("Tune", 263), ("Upload", 50), ("Xpose-mode", 48),
    ],
);
const PUNCH: Menu = ("Current-bar In Keep Out Rec Swap-take", "", &[("Current-bar", 58), ("In", 53), ("Keep", 57), ("Out", 54), ("Rec", 55), ("Swap-take", 56)]);
const RANGE: Menu = ("Current-bar End Loop On/Off Start", "", &[("Current-bar", 58), ("End", 69), ("Loop", 123), ("On/Off", 67), ("Start", 68)]);
const DISPLAY: Menu = (
    "Blue-color Color Draw-screen Hybrid LCD-C1 Monochrome",
    "Reverse-color Window-size",
    &[("Blue-color", 215), ("Color", 63), ("Draw-screen", 60), ("Hybrid", 64), ("LCD-C1", 219), ("Monochrome", 62), ("Reverse-color", 215), ("Window-size", 61)],
);
const XFORMS: Menu = ("KEYSIG SUPER_QUANTIZE", "", &[("KEYSIG", 102), ("SUPER_QUANTIZE", 216)]);
const SUPERQ: Menu = (
    "Interval Mode Offset PresDur Q-Strength Reset Sensitivity Tuples",
    "XSwing",
    &[("Interval", 231), ("Mode", 234), ("Offset", 230), ("PresDur", 233), ("Q-Strength", 235), ("Reset", 236), ("Sensitivity", 229), ("Tuples", 232), ("XSwing", 228)],
);
const METRO: Menu = (
    "Accented Channel Duration Frequency Metronome Note Output Port",
    "Velocity Unaccented",
    &[
        ("Accented", 261), ("Channel", 254), ("Duration", 259), ("Frequency", 256), ("Metronome", 29), ("Note", 258), ("Output", 260), ("Port", 255),
        ("Velocity", 257), ("Unaccented", 262),
    ],
);
const MARKERS: Menu = (
    "Current-time Delete Follow Mark-sort Name Position Recalculate",
    "SMPTE View-display",
    &[("Current-time", 244), ("Delete", 242), ("Follow", 240), ("Mark-sort", 243), ("Name", 237), ("Position", 238), ("Recalculate", 241), ("SMPTE", 239), ("View-display", 245)],
);
const THRU: Menu = ("Clear Mode Rechannel", "", &[("Clear", 221), ("Mode", 222), ("Rechannel", 223)]);
const SYNC: Menu = ("Generate", "", &[("Generate", 220)]);
const BARNUM: Menu = ("Beats Measures Smpte", "", &[("Beats", 176), ("Measures", 175), ("Smpte", 177)]);
const KEYSIG: Menu = ("Accidentals", "", &[("Accidentals", 208)]);

/// The menu currently on screen (None where SpG had no menu help).
pub fn current_menu(app: &App) -> Option<Menu> {
    if let Some(w) = app.window {
        return Some(match w {
            WindowId::Options => OPTIONS,
            WindowId::Config => CONFIG,
            WindowId::PunchIn => PUNCH,
            WindowId::PlayRange => RANGE,
            WindowId::DisplaySetup => DISPLAY,
            WindowId::Xforms => XFORMS,
            WindowId::SuperQuant => SUPERQ,
            WindowId::Metronome => METRO,
            WindowId::Markers => MARKERS,
            WindowId::Thru => THRU,
            WindowId::Sync => SYNC,
            WindowId::BarNumber => BARNUM,
            WindowId::KeySig => KEYSIG,
            WindowId::Tempo => TEMPO,
            _ => return None,
        });
    }
    if app.hmulti.is_some() {
        return Some(HMULTI);
    }
    Some(match app.screen() {
        ScreenId::Main => match app.main.mode {
            MainMode::Main => MAIN,
            _ => GROUP,
        },
        ScreenId::View if app.view.block => BLOCK,
        ScreenId::View => VIEW,
        ScreenId::Edit => match app.edit.sub {
            Sub::Edit => EDIT,
            Sub::Note => NOTE,
            Sub::Step => STEP,
            Sub::Midi => MIDI,
        },
        ScreenId::Files => FILES,
        ScreenId::Notepad | ScreenId::Setup | ScreenId::Analyzer | ScreenId::Arranger => return None,
    })
}

/// Help line for item `i` of the current menu.
pub fn text(app: &App, i: usize) -> String {
    let Some((_, _, items)) = current_menu(app) else { return String::new() };
    let Some((name, n)) = items.get(i) else { return String::new() };
    match &app.help_texts {
        Some(t) => t.get(*n as usize).cloned().unwrap_or_default().trim().to_string(),
        None => format!("{name} — menu help texts need BASHELP.SEQ (Config F4 → Help path)"),
    }
}

/// The key that runs a menu item (first letter, as SpG does).
pub fn item_key(item: &str) -> char {
    item.chars().next().unwrap_or(' ').to_ascii_lowercase()
}
