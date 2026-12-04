//! YOUlauncher engine. Everything that touches the network, the disk or a game process lives
//! here; the `youlauncher` crate only draws it. Each module owns one concern:
//!
//! - [`paths`], [`settings`], [`util`]: where data lives and how it is written safely.
//! - [`http`], [`jobs`], [`download`]: the shared HTTP client and the verified download engine.
//! - [`manifest`], [`version`], [`assets`], [`install`], [`loaders`]: Mojang metadata and installs.
//! - [`java`]: detection and Mojang Java runtimes.
//! - [`accounts`], [`microsoft`], [`secrets`]: Microsoft and offline profiles, token storage.
//! - [`instance`], [`launch`]: independent game folders and starting the JVM.
//! - [`local_server`]: Mojang's official server run locally for a solo world.
//! - [`horizon`]: the Horizon engine (Minecraft in Rust): builds, preparation, native launch.
//! - [`rustcraft`]: RustCraft, a third-party Minecraft 1.8.9 client in Rust, started natively.
//! - [`pomme`]: PommeMC, a third-party Minecraft client in Rust (servers 1.20 to 26.3).
//! - [`modrinth`], [`mods`], [`mrpack`]: mod search, installation and modpacks.
//! - [`servers`], [`worlds`], [`nbt`], [`news`]: the remaining pages.

pub mod accounts;
pub mod assets;
pub mod download;
pub mod horizon;
pub mod http;
pub mod i18n;
pub mod install;
pub mod instance;
pub mod java;
pub mod jobs;
pub mod launch;
pub mod local_server;
pub mod loaders;
pub mod manifest;
pub mod microsoft;
pub mod modrinth;
pub mod mods;
pub mod mrpack;
pub mod nbt;
pub mod news;
pub mod paths;
pub mod pomme;
pub mod multi;
pub mod rust189;
pub mod rustcraft;
pub mod secrets;
pub mod servers;
pub mod settings;
pub mod updates;
pub mod util;
pub mod version;
pub mod worlds;

use std::future::Future;
use std::sync::{Arc, Mutex, RwLock};

pub use anyhow::{Context, Error, Result};

/// YOUlauncher's own version, from Cargo.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Shared engine state. One per process, held in an `Arc` by the UI and by background tasks.
pub struct Core {
    pub dirs: paths::Dirs,
    pub http: reqwest::Client,
    pub jobs: jobs::Jobs,
    pub settings: RwLock<settings::Settings>,
    pub games: Mutex<Vec<Arc<launch::RunningGame>>>,
    runtime: tokio::runtime::Runtime,
}

impl Core {
    pub fn new() -> Result<Arc<Core>> {
        let dirs = paths::Dirs::resolve()?;
        // Instances are grouped by client since 0.8: move old ones first (with a backup).
        instance::migrate_to_categories(&dirs).context("Migration des instances par catégorie")?;
        let settings = settings::Settings::load(&dirs);
        // Downloads are I/O bound: a few workers keep CPU and memory low on small machines.
        let workers = std::thread::available_parallelism().map(|n| n.get().clamp(2, 4)).unwrap_or(2);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .thread_name("youlauncher-worker")
            .enable_all()
            .build()
            .context("Impossible de démarrer le moteur asynchrone")?;
        Ok(Arc::new(Core {
            jobs: jobs::Jobs::new(dirs.root.join("downloads-history.json")),
            http: http::client()?,
            settings: RwLock::new(settings),
            games: Mutex::new(Vec::new()),
            dirs,
            runtime,
        }))
    }

    /// Runs a future on the engine's runtime without blocking the caller.
    pub fn spawn<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.runtime.spawn(fut);
    }

    /// A copy of the current settings.
    pub fn settings(&self) -> settings::Settings {
        self.settings.read().expect("settings lock").clone()
    }

    /// Changes the settings and saves them.
    pub fn update_settings(&self, change: impl FnOnce(&mut settings::Settings)) -> Result<()> {
        let mut s = self.settings.write().expect("settings lock");
        change(&mut s);
        s.save(&self.dirs)
    }

    /// Whether any game started by this launcher is still running.
    pub fn running_games(&self) -> Vec<Arc<launch::RunningGame>> {
        let mut games = self.games.lock().expect("games lock");
        games.retain(|g| g.is_running());
        games.clone()
    }
}
