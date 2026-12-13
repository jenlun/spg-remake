//! Files Screen (manual pp. 129–142).

use crate::app::App;
use crate::config::{Config, FileDisplay, SortCriteria};
use crate::theme::f;
use crate::ui::{pad, rpad, Painter};
use crossterm::event::{KeyCode, KeyEvent};
use spg_io::smf::{LoadOpts, SaveOpts, SaveScope, Verbosity};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMode {
    Spg,
    Mid,
    Sng,
    /// Notepad text (entered with Ctrl-F from the Notepad).
    Txt,
    /// MIDI Data Analyzer history (FILES from the Analyzer).
    Mdi,
    /// Librarian bank (FILES from the Bank Arranger); the extension is the instrument's.
    Bank,
    /// Librarian setup (FILES from the Setup screen).
    Setup,
}

/// Jukebox: play the song list in order (manual p.134).
pub struct Jukebox {
    pub list: Vec<PathBuf>,
    pub idx: usize,
    /// Song name ended in '_': wait for [Spacebar].
    pub waiting: bool,
}

impl FileMode {
    fn ext(&self) -> &'static str {
        match self {
            FileMode::Spg => "SPG",
            FileMode::Mid => "MID",
            FileMode::Sng => "SNG",
            FileMode::Txt => "TXT",
            FileMode::Mdi => "MDI",
            FileMode::Bank => "BNK",
            FileMode::Setup => "STP",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

pub struct FilesState {
    pub dir: PathBuf,
    pub mode: FileMode,
    /// Custom extension filter ("*" = all); None = mode extension.
    pub ext: Option<String>,
    pub entries: Vec<Entry>,
    pub sel: usize,
    pub left: usize,
    pub quick: Option<String>,
    /// Mode to restore when leaving text mode.
    pub prev_mode: Option<FileMode>,
    /// Directory to restore when leaving a Librarian / Analyzer / Notepad mode.
    pub prev_dir: Option<PathBuf>,
}

impl FilesState {
    pub fn new(cfg: &Config) -> Self {
        let dir = PathBuf::from(&cfg.files_path);
        let dir = if dir.is_dir() { dir } else { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into())) };
        FilesState { dir, mode: FileMode::Spg, ext: None, entries: vec![], sel: 0, left: 0, quick: None, prev_mode: None, prev_dir: None }
    }

    pub fn ext_filter(&self) -> String {
        self.ext.clone().unwrap_or_else(|| self.mode.ext().to_string())
    }

    pub fn refresh(&mut self, cfg: &Config) {
        let filt = self.ext_filter().to_ascii_uppercase();
        let mut dirs = vec![];
        let mut files = vec![];
        if self.dir.parent().is_some() {
            dirs.push(Entry { name: "..".into(), is_dir: true, size: 0, modified: None });
        }
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                let ent = Entry { name: name.clone(), is_dir: md.is_dir(), size: md.len(), modified: md.modified().ok() };
                if md.is_dir() {
                    dirs.push(ent);
                } else {
                    let ext = Path::new(&name).extension().map(|x| x.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
                    let ok = filt == "*" || ext == filt || (filt == "MID" && ext == "MIDI");
                    if ok {
                        files.push(ent);
                    }
                }
            }
        }
        let sort = |v: &mut Vec<Entry>| {
            v.sort_by(|a, b| {
                let ab = a.name.starts_with('!');
                let bb = b.name.starts_with('!');
                if ab != bb {
                    return bb.cmp(&ab);
                }
                let o = match cfg.sort {
                    SortCriteria::Name | SortCriteria::None => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    SortCriteria::Ext => {
                        let ea = Path::new(&a.name).extension().map(|x| x.to_string_lossy().to_lowercase());
                        let eb = Path::new(&b.name).extension().map(|x| x.to_string_lossy().to_lowercase());
                        ea.cmp(&eb).then(a.name.cmp(&b.name))
                    }
                    SortCriteria::Size => a.size.cmp(&b.size),
                    SortCriteria::Date => a.modified.cmp(&b.modified),
                };
                if cfg.sort_descending {
                    o.reverse()
                } else {
                    o
                }
            })
        };
        let mut d2: Vec<Entry> = dirs.split_off(if dirs.first().map(|d| d.name == "..").unwrap_or(false) { 1 } else { 0 });
        sort(&mut d2);
        dirs.extend(d2);
        sort(&mut files);
        dirs.extend(files);
        self.entries = dirs;
        self.sel = self.sel.min(self.entries.len().saturating_sub(1));
    }

    fn current(&self) -> Option<&Entry> {
        self.entries.get(self.sel)
    }
}

/// mm/dd/yy hh:mm from a SystemTime (local time ignored; UTC civil date).
fn fmt_date(t: Option<SystemTime>) -> (String, String) {
    let Some(t) = t else { return (String::new(), String::new()) };
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + local_offset();
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // Civil from days (Howard Hinnant).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (format!("{:>2}/{:02}/{:02}", m, d, y % 100), format!("{:>2}:{:02}", rem / 3600, (rem % 3600) / 60))
}

fn local_offset() -> i64 {
    // Best effort: honour TZ offset via `date +%z` once.
    use std::sync::OnceLock;
    static OFF: OnceLock<i64> = OnceLock::new();
    *OFF.get_or_init(|| {
        std::process::Command::new("date")
            .arg("+%z")
            .output()
            .ok()
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let d = s.trim_start_matches(['+', '-']);
                let h: i64 = d.get(0..2)?.parse().ok()?;
                let m: i64 = d.get(2..4)?.parse().ok()?;
                Some(sign * (h * 3600 + m * 60))
            })
            .unwrap_or(0)
    })
}

const MENU1: &str = "All-print  Buffers-clear  Create-dir  Delete  Extension  Free   Jukebox";
const MENU2: &str = "Load  Mode  New  Path  Quick-find  Rename  Save  Vmp-save  Zsave";
const COL_W: u16 = 34;

fn rows_per_col(h: u16) -> usize {
    (h.saturating_sub(9)) as usize
}

pub fn draw(app: &App, p: &mut Painter) {
    let (top, _bottom) = p.frame("Files", "Files Menu");
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let st = &app.files;
    // Status
    let fname = app.path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| app.song.name.clone());
    p.put(2, 1, &fname, text);
    let dir = st.dir.to_string_lossy();
    let dshow: String = if dir.chars().count() > 55 { format!("…{}", dir.chars().rev().take(54).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { dir.to_string() };
    p.put(3 + fname.chars().count().max(8) as u16, 1, &dshow, text);
    p.put(2, 2, "Mem", lab);
    p.put(6, 2, &crate::status::mem_free(app).to_string(), text);
    p.put(14, 2, "Ext.", lab);
    p.put(18, 2, &st.ext_filter(), text);
    p.put(30, 2, "BPM", lab);
    p.put(34, 2, &app.song.tempo.to_string(), text);
    p.put(40, 2, "CK:", lab);
    p.put(43, 2, app.cfg.clock.label(), text);
    p.put(58, 2, &crate::status::bar_beat(app), text);
    // Columns
    let rows = rows_per_col(p.h());
    let title = match st.mode {
        FileMode::Spg | FileMode::Sng => "SONG",
        FileMode::Mid => "MIDI",
        FileMode::Txt => "TEXT",
        FileMode::Mdi => "MIDI DATA",
        FileMode::Bank => "BANK",
        FileMode::Setup => "SETUP",
    };
    let b = p.st(f::BORDER);
    let shown = st.entries.len().saturating_sub(st.left * rows);
    for c in 0..2u16 {
        // SpG heads a column only when it holds files.
        if c > 0 && shown <= rows {
            continue;
        }
        let x = 2 + c * (COL_W + 1);
        let header = match app.cfg.file_display {
            FileDisplay::All => format!("{}{}{}{}", pad(title, 11), pad("Size", 8), pad("Date", 8), "Time"),
            FileDisplay::NameDate => format!("{}{}{}", pad(title, 19), pad("Date", 8), "Time"),
            FileDisplay::NameSize => format!("{}{}", pad(title, 22), "Size"),
            FileDisplay::Name => title.to_string(),
        };
        p.put(x, top, &header, lab);
    }
    for y in top..top + rows as u16 + 1 {
        p.put(COL_W, y, "│", b);
    }
    for (i, e) in st.entries.iter().enumerate().skip(st.left * rows).take(rows * 2) {
        let rel = i - st.left * rows;
        let col = (rel / rows) as u16;
        let row = (rel % rows) as u16;
        let x = 2 + col * (COL_W + 1);
        let y = top + 1 + row;
        let (date, time) = fmt_date(e.modified);
        let size = if e.is_dir { "<DIR>".to_string() } else { e.size.to_string() };
        let name: String = e.name.chars().take(match app.cfg.file_display { FileDisplay::Name => 32, FileDisplay::All => 10, _ => 18 }).collect();
        let line = match app.cfg.file_display {
            FileDisplay::All => format!("{}{} {} {}", pad(&name, 11), rpad(&size, 5), pad(&date, 8), time),
            FileDisplay::NameDate => format!("{}{} {}", pad(&name, 19), pad(&date, 8), time),
            FileDisplay::NameSize => format!("{}{}", pad(&name, 21), rpad(&size, 5)),
            FileDisplay::Name => name.clone(),
        };
        let style = if i == st.sel {
            p.st(f::SEL_TEXT)
        } else if e.is_dir {
            p.st(f::ACNT_TEXT)
        } else {
            text
        };
        p.put(x, y, &pad(&line, (COL_W - 2) as usize), style);
        let _ = col;
    }
    if let Some(q) = &st.quick {
        let t = p.st(f::TEXT);
        p.menu_text("Quick-find:  Type filename until cursor bar is located.", &format!("Filename:  {}", q.to_uppercase()), t);
    } else {
        p.menu(MENU1, MENU2);
    }
}

pub fn key(app: &mut App, k: KeyEvent) {
    let rows = rows_per_col(crate::ui::screen_size().1.max(25));
    let n = app.files.entries.len();
    if let Some(q) = app.files.quick.clone() {
        match k.code {
            KeyCode::Enter | KeyCode::Esc => app.files.quick = None,
            KeyCode::Backspace => {
                let mut q = q;
                q.pop();
                app.files.quick = Some(q);
            }
            KeyCode::Char(c) => {
                let q = format!("{q}{c}").to_lowercase();
                if let Some(i) = app.files.entries.iter().position(|e| e.name.to_lowercase().starts_with(&q)) {
                    app.files.sel = i;
                    fix_scroll(app, rows);
                }
                app.files.quick = Some(q);
            }
            _ => {}
        }
        return;
    }
    match k.code {
        KeyCode::Esc => return leave(app),
        KeyCode::Up => app.files.sel = app.files.sel.saturating_sub(1),
        KeyCode::Down => app.files.sel = (app.files.sel + 1).min(n.saturating_sub(1)),
        KeyCode::Left => app.files.sel = app.files.sel.saturating_sub(rows),
        KeyCode::Right => app.files.sel = (app.files.sel + rows).min(n.saturating_sub(1)),
        KeyCode::Home => app.files.sel = 0,
        KeyCode::End => app.files.sel = n.saturating_sub(1),
        KeyCode::PageUp => app.files.sel = app.files.sel.saturating_sub(rows * 2),
        KeyCode::PageDown => app.files.sel = (app.files.sel + rows * 2).min(n.saturating_sub(1)),
        KeyCode::Enter => {
            if let Some(e) = app.files.current().cloned() {
                if e.is_dir {
                    enter_dir(app, &e.name);
                } else {
                    load(app);
                }
            }
        }
        KeyCode::Char(' ') => app.toggle_play(0, true),
        KeyCode::Char(c) => command(app, c.to_ascii_uppercase()),
        _ => {}
    }
    fix_scroll(app, rows);
}

fn fix_scroll(app: &mut App, rows: usize) {
    let col = app.files.sel / rows.max(1);
    if col < app.files.left {
        app.files.left = col;
    } else if col > app.files.left + 1 {
        app.files.left = col - 1;
    }
}

fn enter_dir(app: &mut App, name: &str) {
    let new = if name == ".." { app.files.dir.parent().map(|p| p.to_path_buf()) } else { Some(app.files.dir.join(name)) };
    if let Some(d) = new {
        // Like Path: the folder becomes the mode's Config path, so the
        // Librarian's Bank list (and the next visit) look where you are.
        *mode_path(app, app.files.mode) = d.to_string_lossy().to_string();
        app.files.dir = d;
        app.files.sel = 0;
        app.files.left = 0;
        let cfg = app.cfg.clone();
        app.files.refresh(&cfg);
    }
}

fn reread(app: &mut App) {
    let cfg = app.cfg.clone();
    app.files.refresh(&cfg);
}

/// A file's name as the original shows it in prompts ("ACIIIID": no extension).
fn shown_name(p: &Path) -> String {
    if p.is_dir() {
        return p.file_name().unwrap_or_default().to_string_lossy().to_string();
    }
    p.file_stem().unwrap_or_default().to_string_lossy().to_string()
}

fn command(app: &mut App, c: char) {
    let sel_path = app.files.current().filter(|e| e.name != "..").map(|e| app.files.dir.join(&e.name));
    match c {
        'A' if app.files.mode == FileMode::Bank => crate::librarian::all_print(app),
        'A' => app.msg("Function not available from this screen"),
        'B' => {
            // One key: 0-9 or A (original 4.11).
            let opts = ["All", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
            app.ask_choice("Enter number of buffer to empty (0-9), or 'A' to empty ALL buffers.", &opts, |a, i| {
                a.checkpoint();
                if i == 0 {
                    a.song.buffers.iter_mut().for_each(|b| *b = None);
                    a.msg("All Edit Buffers Emptied.");
                } else {
                    a.song.buffers[i - 1] = None;
                }
            });
            app.hotkeys(&"a0123456789".chars().map(|c| (c, false)).collect::<Vec<_>>());
            app.hint("Or press Esc");
            app.on_bad("Select a buffer");
        }
        'C' => {
            app.ask_text("Directory name:", "", 40, |a, s| {
                let s = s.trim();
                if s.is_empty() {
                    return;
                }
                if let Err(e) = std::fs::create_dir(a.files.dir.join(s)) {
                    a.msg(format!("Can't create directory: {e}."));
                }
                reread(a);
            });
            app.hint("Directory will be created from current direc.  Don't enter any : or \\ characters.");
        }
        'D' => {
            if let Some(p) = sel_path {
                let verb = if p.is_dir() { "remove" } else { "delete" };
                app.ask_choice(format!("Do you really want to {verb} {} ? Press Y  ", shown_name(&p)), &["Yes", "No"], move |a, i| {
                    if i != 0 {
                        return;
                    }
                    let r = if p.is_dir() { std::fs::remove_dir(&p) } else { std::fs::remove_file(&p) };
                    if r.is_err() {
                        a.msg(if p.is_dir() { "Directory may not be deleted.  Probably not empty." } else { "Unable to delete !" });
                    }
                    reread(a);
                });
                app.select(1);
                app.hint("Press 'Y', 'N', Esc or Enter");
                app.on_bad("Please enter 'Y' or 'N'");
            }
        }
        'E' => {
            let cur = app.files.ext_filter();
            app.ask_text("Enter extension to be used for file directory :", "", 3, |a, s| {
                let s = s.trim().trim_start_matches('.').to_ascii_uppercase();
                if s.is_empty() {
                    return;
                }
                a.files.ext = Some(s);
                reread(a);
            });
            app.hint(format!("Enter maximum of 3 letters or '*'. Current EXTENSION is <.{cur}>. ESC to leave."));
        }
        'F' => {
            let free = disk_free(&app.files.dir);
            let need = spg_io::native::to_bytes(&app.song).map(|b| b.len() as u64).unwrap_or(0);
            let l2 = if free >= need { "The current song will fit on disk! Press any key to continue." } else { "The current song will NOT fit on disk! Press any key to continue." };
            app.any_key(format!("There are {free} bytes free on disk. The current song size is {need} bytes"), l2, |_| {});
        }
        'J' => start_jukebox(app),
        'L' => load(app),
        'M' if matches!(app.files.mode, FileMode::Txt | FileMode::Mdi | FileMode::Bank | FileMode::Setup) => app.msg("Only one mode in this context."),
        'M' => {
            app.files.mode = match app.files.mode {
                FileMode::Spg => FileMode::Mid,
                FileMode::Mid => FileMode::Sng,
                _ => FileMode::Spg,
            };
            app.files.ext = None;
            app.files.sel = 0;
            reread(app);
        }
        'N' => reread(app),
        'P' => {
            let cur = app.files.dir.to_string_lossy().to_string();
            ask_path(app, cur, false);
        }
        'Q' => app.files.quick = Some(String::new()),
        'R' => {
            if let Some(p) = sel_path {
                app.ask_text(format!("Enter new name for {} :", shown_name(&p)), "", 60, move |a, s| {
                    let s = s.trim();
                    if s.is_empty() {
                        return;
                    }
                    // Keep the extension when only a name is typed.
                    let mut to = p.with_file_name(s);
                    if to.extension().is_none() {
                        if let Some(x) = p.extension() {
                            to.set_extension(x);
                        }
                    }
                    if std::fs::rename(&p, to).is_err() {
                        a.msg("Unable to rename !");
                    }
                    reread(a);
                });
                app.hint("Press ESC to avoid making a change");
            }
        }
        'S' => save(app),
        'Z' => app.msg("Zsave (Sp v2.0 format) is not supported"),
        'V' if app.files.mode != FileMode::Mid => app.msg("You can only Vmp-save .mid files."),
        'V' => app.msg("Vmp-save (MIDI file for Voyetra VMP apps) is not supported; use Save"),
        _ => {}
    }
}

/// "Path:" (the current path on the second line); a bad one: "Please re-enter PATH :".
fn ask_path(app: &mut App, cur: String, retry: bool) {
    let text = if retry { "Please re-enter PATH :" } else { "Path:" };
    app.ask_text(text, "", 200, move |a, s| {
        let s = s.trim();
        if s.is_empty() {
            return;
        }
        let p = if let Some(rest) = s.strip_prefix('~') { PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest.trim_start_matches('/')) } else { a.files.dir.join(s) };
        if p.is_dir() {
            a.files.dir = p.canonicalize().unwrap_or(p);
            a.files.sel = 0;
            let d = a.files.dir.to_string_lossy().to_string();
            *mode_path(a, a.files.mode) = d;
            reread(a);
        } else {
            ask_path(a, cur, true);
        }
    });
    let shown = format!("{}/", app.files.dir.to_string_lossy().trim_end_matches('/'));
    app.hint(format!("PATH is: {shown}"));
}

fn disk_free(dir: &Path) -> u64 {
    std::process::Command::new("df")
        .arg("-k")
        .arg(dir)
        .output()
        .ok()
        .and_then(|o| {
            let s = String::from_utf8_lossy(&o.stdout).to_string();
            let line = s.lines().nth(1)?.to_string();
            line.split_whitespace().nth(3)?.parse::<u64>().ok()
        })
        .map(|k| k * 1024)
        .unwrap_or(0)
}

fn load(app: &mut App) {
    let Some(e) = app.files.current().cloned() else { return };
    if e.is_dir {
        return;
    }
    let path = app.files.dir.join(&e.name);
    let ext = path.extension().map(|x| x.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
    if app.files.mode == FileMode::Setup {
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // "Loading begins when you press any key except the Esc key" (manual p.200).
        return app.any_key("Press ESC to leave, or any other key to continue Load : Enter", "WARNING: loading a file will overwrite current SETUP.", move |a| match std::fs::read(&path) {
            Ok(d) => {
                crate::librarian::load_setup(a, &d, &name);
                leave(a);
            }
            Err(_) => a.msg("Operation Failed: DOS Error reading file."),
        });
    }
    if app.files.mode == FileMode::Bank {
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        return match std::fs::read(&path) {
            Ok(d) => {
                crate::librarian::load_bank(app, &d, &name);
                leave(app);
            }
            Err(_) => app.msg("Operation Failed: DOS Error reading file."),
        };
    }
    match ext.as_str() {
        "MDI" if app.files.mode == FileMode::Mdi => match std::fs::read(&path) {
            Ok(d) => {
                let a = &mut app.analyzer;
                a.history = d.into_iter().collect();
                a.total += a.history.len() as u64;
                a.reset_at = a.total - a.history.len() as u64;
                a.hist_ptr = 0;
            }
            Err(_) => app.msg("Operation Failed: DOS Error reading file."),
        },
        "TXT" if app.files.mode == FileMode::Txt => match std::fs::read_to_string(&path) {
            Ok(t) => {
                app.song.notepad = crate::notepad::limit(&t.replace('\r', ""));
                app.dirty = true;
                app.msg("Notepad loaded");
            }
            Err(e) => app.msg(format!("Can't read file: {e}")),
        },
        "MID" | "MIDI" => {
            app.ask_choice("", &["Both", "Tempo", "Meters", "Neither"], move |a, i| {
                let opts = LoadOpts { accept_tempo: i == 0 || i == 1, accept_timesig: i == 0 || i == 2 };
                match std::fs::read(&path) {
                    Ok(data) => {
                        a.checkpoint();
                        match spg_io::smf::load(&mut a.song, &data, opts) {
                            Ok(rep) => {
                                if a.song.name == "NEW-SONG" {
                                    a.song.name = song_name(&path);
                                }
                                a.sync();
                                let mut m = match rep.tempo_track {
                                    Some(t) => format!("Tempo & meter tracks have been placed on track {} — ", t + 1),
                                    None => String::new(),
                                };
                                m += &format!("loaded {} track(s)", rep.tracks_loaded.len());
                                if rep.skipped_channels > 0 {
                                    m += &format!(", {} skipped (no empty tracks)", rep.skipped_channels);
                                }
                                a.msg(m);
                                if let Some(&t) = rep.tracks_loaded.first() {
                                    a.set_current_track(t);
                                }
                            }
                            Err(err) => a.msg(format!("Load failed: {err}")),
                        }
                    }
                    Err(err) => a.msg(format!("Can't read file: {err}")),
                }
            });
            app.descs(&["Accept both tempo and timesig", "Accept tempo, ignore timesig", "Accept timesig, ignore tempo", "Accept neither timesig nor tempo"]);
        }
        "SNG" => {
            // Loading an SNG replaces the song in memory (manual p.136).
            let go = move |a: &mut App| match std::fs::read(&path).map_err(anyhow::Error::from).and_then(|d| spg_io::sng::import(&d, a.song.tracks.len())) {
                Ok(song) => {
                    if a.is_running() {
                        a.engine.send(spg_engine::Cmd::Stop);
                    }
                    a.checkpoint();
                    a.song = song;
                    a.song.name = song_name(&path);
                    a.path = None; // save as .SPG to keep edits
                    a.dirty = false;
                    a.cur_track = 0;
                    a.position = 0;
                    a.sync();
                    let n = a.song.tracks.iter().filter(|t| t.is_recorded()).count();
                    a.msg(format!("Sequencer Plus song imported: {n} track(s), PPQ {}", a.song.ppq));
                    if std::fs::read(&path).is_ok_and(|d| spg_io::sng::is_old(&d)) {
                        ask_update_ppq(a);
                    }
                }
                Err(err) => a.msg(format!("SNG import failed: {err}")),
            };
            load_warning(app, go);
        }
        _ => {
            let go = move |a: &mut App| match spg_io::native::load(&path) {
                Ok(song) => {
                    if a.is_running() {
                        a.engine.send(spg_engine::Cmd::Stop);
                    }
                    a.checkpoint();
                    a.song = song;
                    a.song.name = song_name(&path);
                    a.path = Some(path.clone());
                    a.dirty = false;
                    a.cur_track = 0;
                    a.position = 0;
                    a.sync();
                    crate::librarian::restore_from_song(a);
                    a.msg("Song loaded");
                }
                Err(err) => a.msg(format!("Load failed: {err}")),
            };
            load_warning(app, go);
        }
    }
}

fn song_name(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_ascii_uppercase()).unwrap_or_else(|| "NEW-SONG".into()).chars().take(20).collect()
}

/// "Press ESC to leave, or any other key to continue Load" (original 4.11, always).
fn load_warning(app: &mut App, go: impl FnOnce(&mut App) + 'static) {
    app.any_key("Press ESC to leave, or any other key to continue Load : Enter", "WARNING: loading a file will overwrite current SONG.", go);
}

fn save(app: &mut App) {
    let mode = app.files.mode;
    let what = match mode {
        FileMode::Mid => "STANDARD MIDI file",
        FileMode::Txt => "TEXT file",
        FileMode::Mdi => "HISTORY",
        FileMode::Bank => "BANK",
        FileMode::Setup => "SETUP",
        _ => "SONG",
    };
    let default = app.song.name.clone();
    app.ask_text(format!("Enter name of {what} to be saved :-"), "", 60, move |a, name| {
        // Enter alone uses the song's name.
        let name = Some(name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or(default);
        let has_ext = Path::new(&name).extension().is_some();
        let ext = if mode == FileMode::Bank { a.files.ext.clone().unwrap_or_else(|| mode.ext().into()) } else { mode.ext().into() };
        let fname = if has_ext { name.clone() } else { format!("{}.{}", name, ext) };
        let path = a.files.dir.join(&fname);
        let exists = path.exists();
        let write = move |a: &mut App| match mode {
            FileMode::Mid => ask_midi_save(a, path.clone()),
            FileMode::Sng => a.msg("Saving in .SNG format is not supported — use Mode to choose SPG or MID"),
            FileMode::Setup => match std::fs::write(&path, crate::librarian::setup_bytes(a)) {
                Ok(()) => {
                    let stem = path.file_stem().map(|s| s.to_string_lossy().to_uppercase()).unwrap_or_default();
                    a.lib.setup_name = stem;
                    reread(a);
                }
                Err(_) => a.msg("Operation Failed: DOS Error writing file."),
            },
            FileMode::Bank => match crate::librarian::bank_bytes(a) {
                Some(b) => match std::fs::write(&path, b) {
                    Ok(()) => {
                        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        crate::librarian::saved(a, &stem);
                        reread(a);
                    }
                    Err(_) => a.msg("Operation Failed: DOS Error writing file."),
                },
                None => a.msg("This function cannot be used until a bank is loaded"),
            },
            FileMode::Mdi => {
                let b: Vec<u8> = a.analyzer.history.iter().copied().collect();
                match std::fs::write(&path, b) {
                    Ok(()) => reread(a),
                    Err(_) => a.msg("Operation Failed: DOS Error writing file."),
                }
            }
            FileMode::Txt => {
                // Blank lines are removed and tabs become 5 spaces (manual p.142).
                let t: String = a.song.notepad.lines().filter(|l| !l.trim().is_empty()).map(|l| l.replace('\t', "     ") + "\r\n").collect();
                match std::fs::write(&path, t) {
                    Ok(()) => reread(a),
                    Err(_) => a.msg("Operation Failed: DOS Error writing file."),
                }
            }
            FileMode::Spg => match {
                crate::librarian::store_in_song(a);
                spg_io::native::save(&a.song, &path)
            } {
                Ok(()) => {
                    a.song.name = song_name(&path);
                    a.path = Some(path.clone());
                    a.dirty = false;
                    reread(a);
                }
                Err(_) => a.msg("Operation Failed: DOS Error writing file."),
            },
        };
        if exists {
            a.ask_choice(format!("{name} already exists, do you want to overwrite?   "), &["Yes", "No"], move |a, i| {
                if i == 0 {
                    write(a)
                }
            });
            a.select(1);
            a.hint("Press 'Y', 'N', Esc or Enter");
            a.on_bad("Please enter 'Y' or 'N'");
        } else {
            write(a);
        }
    });
    let shown = app.song.name.clone();
    app.hint(format!("Press ◄─┘ to use {shown} as {what} name, or ESC to leave."));
}

/// MIDI save prompts (manual p.138; options and descriptions from 4.11): Type, scope,
/// playback variables, verbosity.
fn ask_midi_save(app: &mut App, path: PathBuf) {
    app.ask_choice("", &["1:Type 1", "0:Type 0"], move |a, t| {
        let ty = if t == 0 { 1u8 } else { 0 };
        a.ask_choice("", &["All", "Group", "Single", "Tempo"], move |a, sc| {
            let cont = move |a: &mut App, scope: SaveScope| {
                a.ask_choice("", &["Use", "Ignore"], move |a, u| {
                    a.ask_choice("", &["Verbose", "Terse", "Midi-Only"], move |a, v| {
                        let opts = SaveOpts { smf_type: ty, scope, use_playback_vars: u == 0, verbosity: [Verbosity::Verbose, Verbosity::Terse, Verbosity::MidiOnly][v] };
                        match spg_io::smf::save(&a.song, opts).and_then(|b| Ok(std::fs::write(&path, b)?)) {
                            Ok(()) => reread(a),
                            Err(e) => a.msg(format!("Operation Failed: {e}")),
                        }
                    });
                    a.descs(&["Include all supported events", "Include only very common events", "Suppress all meta-events"]);
                });
                a.descs(&["Use Main Screen settings", "Ignore Main Screen settings"]);
            };
            match sc {
                1 => {
                    a.ask_text("Which group? (A-Z)", "A", 1, move |a, s| {
                        let g = s.chars().next().unwrap_or('A').to_ascii_uppercase();
                        cont(a, SaveScope::Group(g));
                    });
                }
                2 => {
                    let n = a.song.tracks.len() as i64;
                    let cur = a.cur_track as i64 + 1;
                    a.ask_number("Enter source track:", "", cur, 1, n, move |a, t| cont(a, SaveScope::Single((t - 1) as usize)));
                }
                3 => cont(a, SaveScope::Tempo),
                _ => cont(a, SaveScope::All),
            }
        });
        a.descs(&["Include data from ALL tracks", "Include data from one GROUP of tracks", "Include data from a SINGLE track", "Include data from TEMPO track only"]);
    });
    app.hotkeys(&[('1', false), ('0', false)]);
    app.descs(&["Create a Type 1 Midi File", "Create a Type 0 Midi File"]);
}


/// Old 96 PPQ songs: offer the update to 192 PPQ, as SpG 4.11 does when loading them.
pub fn ask_update_ppq(app: &mut App) {
    app.confirm("Do you want to update song to 192 PPQ?  (Old songs were recorded at 96 PPQ)", |a| {
        a.song.convert_ppq(192);
        a.sync();
    });
}

/// Load a song for the Jukebox without prompts (MIDI files replace the song).
pub fn load_quiet(app: &mut App, path: &Path) -> anyhow::Result<()> {
    let ext = path.extension().map(|x| x.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
    let n = app.song.tracks.len();
    let song = match ext.as_str() {
        "SNG" => spg_io::sng::import(&std::fs::read(path)?, n)?,
        "MID" | "MIDI" => {
            let mut s = spg_core::Song::new(n);
            spg_io::smf::load(&mut s, &std::fs::read(path)?, LoadOpts::default())?;
            s
        }
        _ => spg_io::native::load(path)?,
    };
    app.song = song;
    app.song.name = song_name(path);
    app.path = None;
    app.dirty = false;
    app.position = 0;
    app.sync();
    Ok(())
}

fn start_jukebox(app: &mut App) {
    let list: Vec<PathBuf> = app.files.entries.iter().skip(app.files.sel).filter(|e| !e.is_dir).map(|e| app.files.dir.join(&e.name)).collect();
    if list.is_empty() {
        return app.msg("Highlight the first song of the list");
    }
    if app.dirty {
        return app.confirm("Song in memory has been modified. Start the Jukebox anyway? (Y/N)", |a| {
            a.dirty = false;
            start_jukebox(a)
        });
    }
    app.jukebox = Some(Jukebox { list, idx: 0, waiting: false });
    jukebox_play(app);
}

/// Load and play the current Jukebox song.
pub fn jukebox_play(app: &mut App) {
    let Some(j) = &app.jukebox else { return };
    let Some(path) = j.list.get(j.idx).cloned() else {
        app.jukebox = None;
        return app.msg("Jukebox finished");
    };
    match load_quiet(app, &path) {
        Ok(()) => {
            app.msg(format!("Jukebox: {} — [Esc] stops, [Spacebar] skips", app.song.name));
            app.toggle_play(0, true);
        }
        Err(e) => {
            app.msg(format!("Jukebox: can't load {}: {e}", path.display()));
            jukebox_next(app);
        }
    }
}

/// Song ended (or skipped): next one, pausing after names ending in '_'.
pub fn jukebox_next(app: &mut App) {
    let Some(j) = app.jukebox.as_mut() else { return };
    let ended_pause = j.list.get(j.idx).and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().ends_with('_')).unwrap_or(false);
    j.idx += 1;
    if ended_pause && !j.waiting {
        j.waiting = true;
        return app.msg("Jukebox paused — press [Spacebar] for the next song");
    }
    j.waiting = false;
    jukebox_play(app);
}

/// The Config window path that belongs to a Files mode.
fn mode_path(app: &mut App, mode: FileMode) -> &mut String {
    match mode {
        FileMode::Setup | FileMode::Bank => &mut app.cfg.lib_path,
        FileMode::Mdi => &mut app.cfg.analyzer_path,
        FileMode::Txt => &mut app.cfg.notes_path,
        _ => &mut app.cfg.files_path,
    }
}

/// The folder for a Files mode: its Config path, or the Files path when unset.
pub fn mode_dir(app: &App, mode: FileMode) -> PathBuf {
    let p = match mode {
        FileMode::Setup | FileMode::Bank => &app.cfg.lib_path,
        FileMode::Mdi => &app.cfg.analyzer_path,
        FileMode::Txt => &app.cfg.notes_path,
        _ => &app.cfg.files_path,
    };
    let d = PathBuf::from(p);
    if !p.is_empty() && d.is_dir() { d } else { app.files.dir.clone() }
}

/// Open the Files screen in a one-mode context (Librarian, Analyzer, Notepad),
/// in that mode's Config folder; Esc returns to the previous mode and folder.
pub fn open_for(app: &mut App, mode: FileMode, ext: Option<String>) {
    app.files.prev_mode = Some(app.files.mode);
    let dir = mode_dir(app, mode);
    if dir != app.files.dir {
        app.files.prev_dir = Some(std::mem::replace(&mut app.files.dir, dir));
        app.files.sel = 0;
    }
    app.files.mode = mode;
    app.files.ext = ext;
    let cfg = app.cfg.clone();
    app.files.refresh(&cfg);
    app.push_screen(crate::app::ScreenId::Files);
}

/// Leave the Files screen, back to the mode and folder it was opened from.
fn leave(app: &mut App) {
    if let Some(m) = app.files.prev_mode.take() {
        app.files.mode = m;
    }
    if let Some(d) = app.files.prev_dir.take() {
        app.files.dir = d;
        let cfg = app.cfg.clone();
        app.files.refresh(&cfg);
    }
    app.pop_screen();
}
