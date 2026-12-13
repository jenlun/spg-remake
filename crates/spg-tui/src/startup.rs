//! Start-up shared by the terminal and the window front ends.

use crate::app::App;
use anyhow::Result;
use std::path::Path;

/// Load a song, .SNG or MIDI file given on the command line (or opened from Finder).
pub fn load_initial(app: &mut App, p: &Path) {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
    let res: Result<()> = (|| {
        if ext == "SNG" {
            let n = app.song.tracks.len();
            let d = std::fs::read(p)?;
            app.song = spg_io::sng::import(&d, n)?;
            if spg_io::sng::is_old(&d) {
                crate::files::ask_update_ppq(app);
            }
        } else if ext == "MID" || ext == "MIDI" {
            let data = std::fs::read(p)?;
            spg_io::smf::load(&mut app.song, &data, Default::default())?;
        } else {
            app.song = spg_io::native::load(p)?;
            app.path = Some(p.to_path_buf());
        }
        app.song.name = p.file_stem().map(|s| s.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
        Ok(())
    })();
    match res {
        Ok(()) => {
            app.sync();
            crate::librarian::restore_from_song(app);
        }
        Err(e) => app.msg(format!("Could not load {}: {e}", p.display())),
    }
}

