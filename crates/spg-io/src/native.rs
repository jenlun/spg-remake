//! Native song format (.SPG): versioned JSON of the full song (tracks, buffers, markers,
//! notepad, key signature) — everything SpG kept in a .SNG.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use spg_core::Song;
use std::path::Path;

pub const EXT: &str = "SPG";
const MAGIC: &str = "spg-remake-song";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Envelope {
    magic: String,
    version: u32,
    song: Song,
}

pub fn to_bytes(song: &Song) -> Result<Vec<u8>> {
    let env = Envelope { magic: MAGIC.into(), version: VERSION, song: song.clone() };
    Ok(serde_json::to_vec(&env)?)
}

pub fn from_bytes(b: &[u8]) -> Result<Song> {
    let env: Envelope = serde_json::from_slice(b)?;
    if env.magic != MAGIC {
        bail!("Not an SPG song file");
    }
    if env.version > VERSION {
        bail!("Song was saved by a newer version");
    }
    Ok(env.song)
}

pub fn save(song: &Song, path: &Path) -> Result<()> {
    std::fs::write(path, to_bytes(song)?)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Song> {
    from_bytes(&std::fs::read(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spg_core::model::{Event, Measure};
    use spg_core::TimeSig;

    #[test]
    fn roundtrip() {
        let mut s = Song::new(8);
        s.tracks[2].name = "Bass".into();
        s.tracks[2].measures.push(Measure { ts: TimeSig::new(7, 8), events: vec![Event::note(5, 40, 90, 50)] });
        s.notepad = "hello".into();
        s.buffers[3] = Some(vec![Measure::default()]);
        let b = to_bytes(&s).unwrap();
        assert_eq!(from_bytes(&b).unwrap(), s);
    }
}
