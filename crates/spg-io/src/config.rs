//! CONFIG.SEQ equivalent: TOML files in ~/.config/spg/.

use anyhow::Result;
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".config").join("spg")
}

pub fn path(name: &str) -> PathBuf {
    config_dir().join(name)
}

/// Load a TOML config; missing or unreadable files give the default.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read_to_string(path(name)).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
}

pub fn exists(name: &str) -> bool {
    path(name).exists()
}

pub fn save<T: Serialize>(name: &str, v: &T) -> Result<()> {
    std::fs::create_dir_all(config_dir())?;
    std::fs::write(path(name), toml::to_string_pretty(v)?)?;
    Ok(())
}
