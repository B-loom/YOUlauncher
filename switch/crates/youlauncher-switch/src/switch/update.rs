//! Updates from the Switch itself: the GitHub releases of YOUlauncher (github.com/B-loom/YOUlauncher).
//! A release asset named `YOUlauncher-Horizon-<x.y.z>.nro` above this release's version (a
//! development build: `YOUlauncher-Horizon-build<N>.nro`, N above its build) is a newer homebrew: it is downloaded beside the running one and takes its place on the SD card
//! (`sdmc:/switch/YOUlauncher/YOUlauncher-Horizon.nro`, the file hbmenu starts), the old one kept
//! as `.old` until the next update. It starts the next time YOUlauncher is opened. GitHub only: no
//! Nintendo server is reached.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::log;

const RELEASES: &str = "https://api.github.com/repos/B-loom/YOUlauncher/releases?per_page=20";
const PREFIX: &str = "YOUlauncher-Horizon-";

#[derive(Clone)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    /// A newer homebrew: its name ("version 1.0.1"), the asset's URL and size in bytes.
    Available { name: String, url: String, size: u64 },
    Downloading { name: String, done: u64, total: u64 },
    /// Downloaded and in place: YOUlauncher starts it next time.
    Installed(String),
    Failed(String),
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    /// A newer release is required here (`required_for`): Jouer waits for it.
    required: Arc<AtomicBool>,
}

/// The homebrew that runs: hbmenu gives its path as the first argument. Only one in
/// YOUlauncher's own folder is replaced, else `YOUlauncher-Horizon.nro` there.
fn nro() -> PathBuf {
    std::env::args()
        .next()
        .filter(|path| path.starts_with(super::DATA_DIR) && path.ends_with(".nro"))
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(super::DATA_DIR).join("YOUlauncher-Horizon.nro"))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent("YOUlauncher-Switch")
        .build()
}

impl Updater {
    pub fn new() -> Self {
        Self { state: Arc::new(Mutex::new(State::Idle)), required: Arc::new(AtomicBool::new(false)) }
    }

    /// A release newer than this one is marked required for this platform: the launcher plays only
    /// once it is installed and YOUlauncher restarted.
    pub fn required(&self) -> bool {
        self.required.load(Ordering::Relaxed)
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }

    fn busy(&self) -> bool {
        matches!(self.state(), State::Checking | State::Downloading { .. })
    }

    /// Looks for a newer homebrew, on its own thread.
    pub fn check(&self) {
        if self.busy() {
            return;
        }
        self.set(State::Checking);
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("update check".into()).stack_size(1 << 20).spawn(move || {
            let state = match newest() {
                Ok(Some((name, url, size, required))) => {
                    log!("update: {name} available ({size} bytes, required: {required})");
                    me.required.store(required, Ordering::Relaxed);
                    State::Available { name, url, size }
                },
                Ok(None) => State::UpToDate,
                Err(e) => {
                    log!("update: {e}");
                    State::Failed(e)
                },
            };
            me.set(state);
        });
        if let Err(e) = spawned {
            self.set(State::Failed(e.to_string()));
        }
    }

    /// Downloads the available build and puts it in place, on its own thread.
    pub fn install(&self) {
        let State::Available { name, url, size } = self.state() else { return };
        self.set(State::Downloading { name: name.clone(), done: 0, total: size });
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("update".into()).stack_size(1 << 20).spawn(move || {
            let state = match me.download(&name, &url, size) {
                Ok(()) => {
                    log!("update: {name} in place");
                    State::Installed(name)
                },
                Err(e) => {
                    log!("update: {e}");
                    State::Failed(e)
                },
            };
            me.set(state);
        });
        if let Err(e) = spawned {
            self.set(State::Failed(e.to_string()));
        }
    }

    fn download(&self, name: &str, url: &str, size: u64) -> Result<(), String> {
        let response = agent().get(url).call().map_err(|e| format!("téléchargement : {e}"))?;
        let new = nro().with_extension("nro.new");
        let mut file = std::fs::File::create(&new).map_err(|e| format!("{} : {e}", new.display()))?;
        let mut reader = response.into_reader();
        let mut buffer = vec![0u8; 256 << 10];
        let mut done = 0u64;
        loop {
            let n = reader.read(&mut buffer).map_err(|e| format!("téléchargement : {e}"))?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n]).map_err(|e| format!("{} : {e}", new.display()))?;
            done += n as u64;
            self.set(State::Downloading { name: name.to_owned(), done, total: size });
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        if size > 0 && done != size {
            let _ = std::fs::remove_file(&new);
            return Err(format!("téléchargement incomplet ({done} octets sur {size})"));
        }
        let old = nro().with_extension("nro.old");
        let _ = std::fs::remove_file(&old);
        if nro().exists() {
            std::fs::rename(nro(), &old).map_err(|e| format!("{} : {e}", nro().display()))?;
        }
        if let Err(e) = std::fs::rename(&new, nro()) {
            // The old one back: YOUlauncher must still start.
            let _ = std::fs::rename(&old, nro());
            return Err(format!("{} : {e}", nro().display()));
        }
        Ok(())
    }
}

/// The release an asset's name holds, in the kind this homebrew is (a version for a release build, a
/// build number for a development build), as numbers to compare, with its name on screen.
fn release_of(name: &str) -> Option<(Vec<u32>, String)> {
    use super::i18n::trf;
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".nro")?;
    match super::launcher::VERSION {
        Some(_) => Some((version_numbers(rest)?, trf("version {}", &[&rest]))),
        None => {
            let n = rest.strip_prefix("build")?.parse::<u32>().ok()?;
            Some((vec![n], trf("build {}", &[&n])))
        },
    }
}

/// "1.0.2" as [1, 0, 2]; `None` for anything else.
fn version_numbers(text: &str) -> Option<Vec<u32>> {
    text.split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() == 3)
}

/// The newest homebrew of the releases above this one: its name on screen, its URL, its size.
fn newest() -> Result<Option<(String, String, u64, bool)>, String> {
    let own = match super::launcher::VERSION {
        Some(version) => version_numbers(version).ok_or_else(|| format!("version {version} illisible"))?,
        None => vec![super::launcher::BUILD],
    };
    let text = agent()
        .get(RELEASES)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub : {e}"))?
        .into_string()
        .map_err(|e| format!("GitHub : {e}"))?;
    let releases: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("GitHub : {e}"))?;
    let mut best: Option<(Vec<u32>, String, String, u64)> = None;
    let mut required = false;
    for release in releases.as_array().into_iter().flatten() {
        if release["draft"].as_bool() == Some(true) {
            continue;
        }
        let marked = required_for(release["body"].as_str().unwrap_or(""));
        for asset in release["assets"].as_array().into_iter().flatten() {
            let Some(name) = asset["name"].as_str() else { continue };
            let Some((numbers, shown)) = release_of(name) else { continue };
            let Some(url) = asset["browser_download_url"].as_str() else { continue };
            // Any newer release marked required makes the update required, the newest or not.
            required |= marked && numbers > own;
            if numbers > own && best.as_ref().is_none_or(|(b, ..)| numbers > *b) {
                best = Some((numbers, shown, url.to_owned(), asset["size"].as_u64().unwrap_or(0)));
            }
        }
    }
    Ok(best.map(|(_, shown, url, size)| (shown, url, size, required)))
}

/// Whether a release's notes make it required here: the mark `packaging/release.ps1 -Obligatoire`
/// leaves, `<!-- youlauncher-required: windows switch android -->` (crates/core updates.rs).
fn required_for(body: &str) -> bool {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix("<!-- youlauncher-required:"))
        .filter_map(|rest| rest.split("-->").next())
        .any(|list| list.split_whitespace().any(|p| p.eq_ignore_ascii_case("switch")))
}
