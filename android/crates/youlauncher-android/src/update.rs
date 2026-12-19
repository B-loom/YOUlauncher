//! Updates from the phone itself: the GitHub releases of YOUlauncher (github.com/B-loom/YOUlauncher).
//! A release asset named `YOUlauncher-Android-<x.y.z>.apk` above this app's version (a test build:
//! `YOUlauncher-Android-build<N>.apk`, N above its build) is a newer app. Android lets only the
//! system's installer replace an app, after the player says yes: the launcher opens the asset's
//! address in the browser, which downloads it, and the player opens the download to install it
//! (over this app: the worlds and the resources stay). GitHub only.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;


const RELEASES: &str = "https://api.github.com/repos/B-loom/YOUlauncher/releases?per_page=20";
const PREFIX: &str = "YOUlauncher-Android-";

#[derive(Clone)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    /// A newer app: its name ("version 1.0.1"), the asset's URL and size in bytes.
    Available { name: String, url: String, size: u64 },
    /// Handed to the browser: the player installs the download.
    Installed(String),
    Failed(String),
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    /// A newer release is required here (`required_for`): Jouer waits for it.
    required: Arc<AtomicBool>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent("YOUlauncher-Android")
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

    /// Looks for a newer app, on its own thread.
    pub fn check(&self) {
        if matches!(self.state(), State::Checking) {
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
                }
                Ok(None) => State::UpToDate,
                Err(e) => {
                    log!("update: {e}");
                    State::Failed(e)
                }
            };
            me.set(state);
        });
        if let Err(e) = spawned {
            self.set(State::Failed(e.to_string()));
        }
    }

    /// The available app to the browser, which downloads it.
    pub fn install(&self) {
        let State::Available { name, url, .. } = self.state() else { return };
        match crate::system::open_url(&url) {
            Ok(()) => {
                log!("update: {name} handed to the browser");
                self.set(State::Installed(name));
            }
            Err(e) => {
                log!("update: browser: {e}");
                self.set(State::Failed(e));
            }
        }
    }
}

/// The release an asset's name holds, in the kind this app is (a version for a release build, a
/// build number for a test build), as numbers to compare, with its name on screen.
fn release_of(name: &str) -> Option<(Vec<u32>, String)> {
    use crate::i18n::trf;
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".apk")?;
    match crate::launcher::VERSION {
        Some(_) => Some((version_numbers(rest)?, trf("version {}", &[&rest]))),
        None => {
            let n = rest.strip_prefix("build")?.parse::<u32>().ok()?;
            Some((vec![n], trf("build {}", &[&n])))
        }
    }
}

/// "1.0.2" as [1, 0, 2]; `None` for anything else.
fn version_numbers(text: &str) -> Option<Vec<u32>> {
    text.split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() == 3)
}

/// The newest app of the releases above this one: its name on screen, its URL, its size.
fn newest() -> Result<Option<(String, String, u64, bool)>, String> {
    let own = match crate::launcher::VERSION {
        Some(version) => version_numbers(version).ok_or_else(|| format!("version {version} illisible"))?,
        None => vec![crate::launcher::BUILD],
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
        .any(|list| list.split_whitespace().any(|p| p.eq_ignore_ascii_case("android")))
}
