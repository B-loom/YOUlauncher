//! Launcher-wide settings, `settings.json` in the data folder. Instances override the game
//! settings (memory, JVM arguments, resolution, Java) for themselves.

use serde::{Deserialize, Serialize};

use crate::paths::Dirs;
use crate::util;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub animations: bool,
    pub notifications: bool,
    /// Minimise the launcher window once the game started.
    pub minimize_on_launch: bool,
    /// Picture shown behind the home page banner.
    pub home_background: Option<String>,
    pub min_ram_mb: u32,
    pub max_ram_mb: u32,
    pub jvm_args: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub parallel_downloads: usize,
    /// Show snapshots and historical versions in the Versions page.
    pub show_snapshots: bool,
    pub show_historical: bool,
    /// Azure application (client) ID used for Microsoft sign-in. See docs/microsoft-auth.md.
    pub msa_client_id: String,
    pub last_instance: Option<String>,
    /// The light theme instead of the dark one.
    pub light_theme: bool,
    /// The first-launch setup was gone through (1.0.2): until then it opens at start.
    pub setup_done: bool,
    /// The tutorial was gone through (1.0.4, `pages::tutorial`): until then it opens once the
    /// setup is done.
    pub tutorial_done: bool,
    /// The official launcher's game folder (`.minecraft`), when not the usual one
    /// (`crate::official::dir`).
    pub minecraft_dir: Option<String>,
    /// Keep the "YOUlauncher Rust 26.3" installation in the official launcher up to date: it is
    /// added (or refreshed) each time a Rust 26.3 instance is ready.
    pub horizon_in_official: bool,
    /// The YOUlauncher version whose news the player has seen: a newer one shows its CHANGELOG
    /// section once, at start (`pages::changelog`).
    pub seen_version: String,
    /// The Nintendo Switch's Wi-Fi address the session went to last (Comptes page).
    pub switch_address: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            // The system's language (crate::i18n).
            language: "auto".into(),
            animations: true,
            notifications: true,
            minimize_on_launch: false,
            home_background: None,
            min_ram_mb: 512,
            max_ram_mb: default_max_ram(),
            jvm_args: String::new(),
            width: 1280,
            height: 720,
            fullscreen: false,
            parallel_downloads: 8,
            show_snapshots: false,
            show_historical: false,
            msa_client_id: String::new(),
            last_instance: None,
            light_theme: false,
            setup_done: false,
            tutorial_done: false,
            minecraft_dir: None,
            horizon_in_official: true,
            seen_version: String::new(),
            switch_address: String::new(),
        }
    }
}

/// A quarter of the machine's memory, between 2 and 4 GiB: enough for vanilla and light mods
/// without starving Windows on an 8 GiB computer.
fn default_max_ram() -> u32 {
    let total = total_memory_mb();
    if total == 0 {
        return 2048;
    }
    (total / 4).clamp(2048, 4096) / 256 * 256
}

impl Settings {
    pub fn load(dirs: &Dirs) -> Settings {
        util::read_json(&dirs.root.join("settings.json")).ok().flatten().unwrap_or_default()
    }

    pub fn save(&self, dirs: &Dirs) -> anyhow::Result<()> {
        util::write_json(&dirs.root.join("settings.json"), self)
    }

    /// The Microsoft client ID: settings, then `YOULAUNCHER_MSA_CLIENT_ID` at run time, then the
    /// one this build was compiled with.
    pub fn client_id(&self) -> Option<String> {
        let configured = self.msa_client_id.trim();
        if !configured.is_empty() {
            return Some(configured.to_string());
        }
        std::env::var("YOULAUNCHER_MSA_CLIENT_ID")
            .ok()
            .or_else(|| option_env!("YOULAUNCHER_MSA_CLIENT_ID").map(str::to_owned))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// Physical memory in MiB, 0 when unknown.
pub fn total_memory_mb() -> u32 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            memory_load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page_file: u64,
            avail_page_file: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_extended_virtual: u64,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
        }
        let mut status = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            memory_load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page_file: 0,
            avail_page_file: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended_virtual: 0,
        };
        // SAFETY: the struct has the documented MEMORYSTATUSEX layout and its length is set.
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
            return (status.total_phys / (1024 * 1024)) as u32;
        }
        0
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("MemTotal:"))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|kb| kb.parse::<u64>().ok())
            })
            .map(|kb| (kb / 1024) as u32)
            .unwrap_or(0)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        0
    }
}
