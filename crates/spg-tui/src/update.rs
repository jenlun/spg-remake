//! Modern addition: updates from the GitHub releases (SpG had none).
//!
//! The .app checks the latest release at start (Config `check_updates`). On Yes, the
//! release's .dmg is downloaded, checked (the disk image notarized, the app inside signed
//! by our Developer ID team, notarized and of the offered version), copied next to the
//! running bundle and swapped in; then the new version is started. Everything runs on a
//! background thread through the system's curl, hdiutil, codesign and spctl.
//! `SPG_UPDATE_AS=x.y.z` pretends to be that version (for testing, in any build).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const REPO: &str = "jenlun/spg-remake";
/// The Developer ID team that signs the releases.
pub const TEAM_ID: &str = "PPRXWT4D8E";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub dmg_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Checking,
    UpToDate,
    Available(Release),
    CheckFailed(String),
    /// Progress text while installing.
    Installing(String),
    /// The new bundle is in place: start it and quit.
    Installed(PathBuf),
    /// The install failed; the downloaded disk image, if any, was opened for a manual install.
    InstallFailed(String),
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
}

impl Updater {
    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// An updater in a given state (tests).
    pub fn with_state(s: State) -> Updater {
        Updater { state: Arc::new(Mutex::new(s)) }
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }

    /// Ask GitHub for the latest release in the background.
    pub fn check() -> Updater {
        let u = Updater { state: Arc::new(Mutex::new(State::Checking)) };
        let t = u.clone();
        std::thread::spawn(move || {
            let s = match latest_release() {
                Ok(r) if newer(&r.version, &current_version()) => State::Available(r),
                Ok(_) => State::UpToDate,
                Err(e) => State::CheckFailed(e),
            };
            t.set(s);
        });
        u
    }

    /// Download, verify and install `r` over the running bundle, in the background.
    pub fn install(&self, r: Release) {
        let t = self.clone();
        self.set(State::Installing(format!("Downloading SPG Remake {}...", r.version)));
        std::thread::spawn(move || {
            let Some(bundle) = bundle_path() else {
                return t.set(State::InstallFailed("SPG Remake is not running from an application bundle".into()));
            };
            let s = match install(&r, &bundle, |m| t.set(State::Installing(m.to_string()))) {
                Ok(()) => State::Installed(bundle),
                Err(e) => State::InstallFailed(e),
            };
            t.set(s);
        });
    }
}

/// This program's version (or `SPG_UPDATE_AS`).
pub fn current_version() -> String {
    std::env::var("SPG_UPDATE_AS").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

/// Whether to check at start: in the .app (when the config allows it), or when testing.
pub fn should_check(enabled: bool) -> bool {
    std::env::var_os("SPG_UPDATE_AS").is_some() || (enabled && bundle_path().is_some())
}

/// The running .app bundle (…/SPG Remake.app), if the executable is inside one.
pub fn bundle_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.extension()? == "app").then(|| app.to_path_buf())
}

fn parse_version(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect()
}

/// Whether version `a` is newer than `b` (numeric x.y.z).
pub fn newer(a: &str, b: &str) -> bool {
    let (mut x, mut y) = (parse_version(a), parse_version(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x > y
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let out = cmd.output().map_err(|e| format!("{name}: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{name} failed: {}", text.lines().last().unwrap_or("").trim()))
    }
}

/// The latest release and its .dmg, from the GitHub API.
pub fn latest_release() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let body = run(Command::new("/usr/bin/curl").args(["-fsSL", "--max-time", "8", "-H", "Accept: application/vnd.github+json", &url]))
        .map_err(|_| "Can't reach GitHub".to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| format!("Bad answer from GitHub: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("No release found")?;
    let dmg_url = v["assets"]
        .as_array()
        .and_then(|a| a.iter().filter_map(|x| x["browser_download_url"].as_str()).find(|u| u.ends_with(".dmg")))
        .ok_or("The release has no disk image")?;
    Ok(Release { version: tag.trim_start_matches('v').to_string(), dmg_url: dmg_url.to_string() })
}

/// Download `r`, check it and swap it in for `bundle`. `progress` gets status lines.
pub fn install(r: &Release, bundle: &Path, progress: impl Fn(&str)) -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("spg-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("Can't create {}: {e}", tmp.display()))?;
    let dmg = tmp.join("update.dmg");
    let mnt = tmp.join("mnt");
    let result = (|| {
        run(Command::new("/usr/bin/curl").args(["-fsSL", "--max-time", "600", "-o"]).arg(&dmg).arg(&r.dmg_url)).map_err(|_| "Download failed".to_string())?;
        progress("Checking the signature...");
        run(Command::new("/usr/sbin/spctl").args(["-a", "-t", "open", "--context", "context:primary-signature"]).arg(&dmg))
            .map_err(|_| "The disk image is not notarized".to_string())?;
        run(Command::new("/usr/bin/hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"]).arg(&mnt).arg(&dmg))
            .map_err(|_| "Can't open the disk image".to_string())?;
        let res = (|| {
            let app = std::fs::read_dir(&mnt)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .find(|p| p.extension().map(|x| x == "app").unwrap_or(false) && !p.is_symlink())
                .ok_or("No application in the disk image")?;
            verify_app(&app, &r.version)?;
            progress("Installing...");
            swap_in(&app, bundle)
        })();
        let _ = run(Command::new("/usr/bin/hdiutil").args(["detach", "-quiet", "-force"]).arg(&mnt));
        res
    })();
    match &result {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(&tmp);
        }
        Err(_) if dmg.exists() && result.as_ref().err().map(|e| e.starts_with("Can't write")).unwrap_or(false) => {
            // Verified but the bundle's folder isn't writable: let the user drag it over.
            let _ = Command::new("/usr/bin/open").arg(&dmg).status();
        }
        Err(_) => {
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }
    result
}

/// The app must be signed by our team, notarized, and be the version offered.
pub fn verify_app(app: &Path, version: &str) -> Result<(), String> {
    run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(app)).map_err(|_| "The application's signature is broken".to_string())?;
    let info = run(Command::new("/usr/bin/codesign").args(["-dv"]).arg(app)).map_err(|_| "Can't read the signature".to_string())?;
    if !info.lines().any(|l| l.trim() == format!("TeamIdentifier={TEAM_ID}")) {
        return Err("The application is not signed by the SPG Remake developer".into());
    }
    run(Command::new("/usr/sbin/spctl").args(["-a", "-t", "exec"]).arg(app)).map_err(|_| "The application is not notarized".to_string())?;
    let v = run(Command::new("/usr/bin/plutil").args(["-extract", "CFBundleShortVersionString", "raw"]).arg(app.join("Contents/Info.plist")))
        .map_err(|_| "Can't read the application's version".to_string())?;
    if v.trim() != version {
        return Err(format!("The disk image holds version {}, not {version}", v.trim()));
    }
    Ok(())
}

/// Copy `new_app` beside `bundle`, then swap the two by renaming (same folder, so the
/// swap can't be left half done); the old bundle is removed.
pub fn swap_in(new_app: &Path, bundle: &Path) -> Result<(), String> {
    let dir = bundle.parent().ok_or("No folder")?;
    let name = bundle.file_name().ok_or("No name")?.to_string_lossy().to_string();
    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        return Err("Can't write to the application's folder (move SPG Remake to Applications first)".into());
    }
    let staged = dir.join(format!(".{name}.new"));
    let old = dir.join(format!(".{name}.old"));
    let _ = std::fs::remove_dir_all(&staged);
    let _ = std::fs::remove_dir_all(&old);
    run(Command::new("/usr/bin/ditto").arg(new_app).arg(&staged)).map_err(|_| format!("Can't write to {}", dir.display()))?;
    if let Err(e) = std::fs::rename(bundle, &old) {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(format!("Can't write to {}: {e}", dir.display()));
    }
    if let Err(e) = std::fs::rename(&staged, bundle) {
        let _ = std::fs::rename(&old, bundle);
        let _ = std::fs::remove_dir_all(&staged);
        return Err(format!("Can't write to {}: {e}", dir.display()));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Start the (new) bundle as a separate instance.
pub fn relaunch(bundle: &Path) {
    let _ = Command::new("/usr/bin/open").arg("-n").arg(bundle).spawn();
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn version_order() {
        assert!(newer("0.2.2", "0.2.1"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("0.2.1", "0.2.1"));
        assert!(!newer("0.2.0", "0.2.1"));
    }
}

/// Downloads the latest real release and installs it over a copy of an app bundle:
/// `SPG_UPDATE_TEST_BUNDLE=/tmp/x/SPG\ Remake.app cargo test -p spg-tui -- --ignored install_latest`
#[cfg(test)]
mod install_test {
    #[test]
    #[ignore]
    fn install_latest() {
        let bundle = std::path::PathBuf::from(std::env::var("SPG_UPDATE_TEST_BUNDLE").expect("SPG_UPDATE_TEST_BUNDLE"));
        let r = super::latest_release().expect("latest release");
        println!("latest {r:?}");
        super::install(&r, &bundle, |m| println!("{m}")).expect("install");
        super::verify_app(&bundle, &r.version).expect("installed app verifies");
        println!("installed {} at {}", r.version, bundle.display());
    }
}
