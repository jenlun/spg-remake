//! Application configuration — the CONFIG.SEQ equivalent (manual p.184).

use crate::theme::Theme;
use serde::{Deserialize, Serialize};
use spg_core::model::TsSource;
use spg_core::{TimeSig, Unit};
use spg_engine::EngineCfg;
use spg_midi::PortConfig;

pub const FILE: &str = "config.toml";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileDisplay {
    #[default]
    All,
    NameDate,
    NameSize,
    Name,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortCriteria {
    #[default]
    Name,
    Ext,
    Size,
    Date,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockSource {
    #[default]
    Internal,
    Smpte,
    NoSpp,
    SongPtr,
    Mtc,
}

impl ClockSource {
    pub fn label(&self) -> &'static str {
        match self {
            ClockSource::Internal => "INTERNAL",
            ClockSource::Smpte => "SMPTE",
            ClockSource::NoSpp => "NO SPP",
            ClockSource::SongPtr => "SONG PTR",
            ClockSource::Mtc => "MTC",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub ports: Option<PortConfig>,
    pub engine: EngineCfg,
    pub theme: Theme,
    pub theme_preset: String,
    // Options window
    pub lead_in: u8,
    pub auto_channel: bool,
    /// 0 Ignored, 1 No Press, 2 Recorded.
    pub bender: u8,
    pub in_channel: Option<u8>,
    pub velocity_offset: Option<i16>,
    pub ts_source: TsSource,
    pub default_ts: TimeSig,
    pub fixed_track: usize,
    pub clock: ClockSource,
    // Config window
    pub files_path: String,
    pub midi_path: String,
    /// Folder holding BASHELP.SEQ (menu help texts from the original installation).
    pub help_path: String,
    /// Librarian Setup and Bank files ("" = "-----": the Files path).
    pub lib_path: String,
    /// MIDI Data Analyzer files (.MDI; "" = the Files path).
    pub analyzer_path: String,
    /// Notepad files ("" = the Files path).
    pub notes_path: String,
    pub file_display: FileDisplay,
    pub sort: SortCriteria,
    pub sort_descending: bool,
    pub xpose_chromatic: bool,
    pub printer: u8,
    pub edit_expanded: bool,
    // Edit screens
    pub units: Unit,
    pub accidentals: u8,
    pub freeze: bool,
    pub note_trig: bool,
    /// Ctrl-W/D/H/Q/E/S/T durations in clicks @192 (the original's defaults are
    /// articulated: Quarter = 0:168).
    pub durations: [i64; 7],
    /// Insert Note Buffer (clicks @192, velocity, off-velocity).
    pub ins_dur: i64,
    pub ins_vel: u8,
    pub ins_off: u8,
    /// Step Record: 0 Step entry, 1 Edit existing, 2 Preserve rhythm.
    pub step_mode: u8,
    pub step_artic: u8,
    /// None = take from keyboard.
    pub step_vel: Option<u8>,
    pub step_off: Option<u8>,
    pub super_quant: spg_core::transforms::SuperQuant,
    /// MIDI Data Analyzer output strings #1..#10 (hex bytes as typed; manual p.229).
    pub analyzer_strings: Vec<String>,
    /// MIDI Data Analyzer history buffer size in bytes (/MT; 10,000 to 32,000).
    pub history_size: usize,
    // Command-line style options
    /// Mouse support (/nm turns it off).
    pub mouse: bool,
    pub keep_on_delete: bool,
    pub default_group_a: bool,
    pub tracks: usize,
    pub tempo: u16,
    /// Look for a newer release on GitHub when the .app starts (modern addition).
    pub check_updates: bool,
}

/// Where a new installation keeps its files: ~/Documents/SPG Remake.
pub fn documents_base() -> std::path::PathBuf {
    dirs::document_dir().unwrap_or_else(|| std::path::PathBuf::from(dirs_home()).join("Documents")).join("SPG Remake")
}

fn doc_dir(name: &str) -> String {
    documents_base().join(name).to_string_lossy().to_string()
}

pub const ORIGINAL_README: &str = "SPG Remake: files from the original program\n\n\
If you own Sequencer Plus Gold 4.x, copy these two files from its folder into this one:\n\n\
  BASHELP.SEQ   the menu help texts ('/' and '?' in the menus)\n\
  INSTMENT.LIB  the Librarian's 144 instrument definitions\n\n\
SPG Remake works without them. This folder is the HELP path in the Configuration window (F4).\n";

/// Create the default folders under ~/Documents/SPG Remake that the config points to.
/// Folders elsewhere (set by the user) are left alone.
pub fn ensure_dirs(c: &Config) {
    let base = documents_base();
    for p in [&c.files_path, &c.midi_path, &c.help_path, &c.lib_path, &c.analyzer_path, &c.notes_path] {
        let p = std::path::Path::new(p);
        if p.starts_with(&base) && !p.exists() {
            let _ = std::fs::create_dir_all(p);
        }
    }
    // The user's own instrument definitions for the Librarian.
    let lib = std::path::Path::new(&c.lib_path);
    if lib.starts_with(&base) && lib.is_dir() && !lib.join("Instruments").exists() {
        let _ = std::fs::create_dir_all(lib.join("Instruments"));
    }
    let orig = std::path::Path::new(&c.help_path);
    if orig.starts_with(&base) && orig.is_dir() && !orig.join("READ ME.txt").exists() {
        let _ = std::fs::write(orig.join("READ ME.txt"), ORIGINAL_README);
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ports: None,
            engine: EngineCfg::default(),
            theme: Theme::default(),
            theme_preset: "Blue-color".into(),
            lead_in: 0,
            auto_channel: true,
            bender: 2,
            in_channel: None,
            velocity_offset: None,
            ts_source: TsSource::Default,
            default_ts: TimeSig::new(4, 4),
            fixed_track: 0,
            clock: ClockSource::Internal,
            files_path: doc_dir("Songs"),
            midi_path: doc_dir("MIDI Files"),
            help_path: doc_dir("Original Files"),
            lib_path: doc_dir("Librarian"),
            analyzer_path: doc_dir("Analyzer"),
            notes_path: doc_dir("Notes"),
            file_display: FileDisplay::All,
            sort: SortCriteria::Name,
            sort_descending: false,
            xpose_chromatic: false,
            printer: 0,
            edit_expanded: false,
            units: Unit::N16,
            accidentals: 1,
            freeze: false,
            note_trig: true,
            durations: [744, 552, 360, 168, 72, 36, 18],
            ins_dur: 32, // the original shows "1 -16" in 16ths
            ins_vel: 64,
            ins_off: 64,
            step_mode: 0,
            step_artic: 75,
            step_vel: Some(64),
            step_off: Some(64),
            super_quant: Default::default(),
            analyzer_strings: vec![String::new(); 10],
            history_size: 10_000,
            mouse: true,
            keep_on_delete: false,
            default_group_a: false,
            tracks: spg_core::DEFAULT_TRACKS,
            tempo: 120,
            check_updates: true,
        }
    }
}

fn dirs_home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".into())
}

#[cfg(test)]
mod tests {
    use super::Config;

    /// Saving failed with "unsupported None value" (Thru map channels).
    #[test]
    fn config_round_trips_through_toml() {
        let mut c = Config::default();
        c.ports = Some(Default::default());
        c.engine.thru.out_channel[3] = Some(5);
        let s = toml::to_string_pretty(&c).expect("serializes");
        let back: Config = toml::from_str(&s).expect("parses");
        assert_eq!(back.engine.thru.out_channel[3], Some(5));
        assert_eq!(back.engine.thru.out_channel[0], None);
        assert_eq!(toml::to_string_pretty(&back).unwrap(), s);
    }
}
