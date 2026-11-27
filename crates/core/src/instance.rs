//! Instances: independent game folders. Each has its own mods, configs, worlds, resource packs,
//! shaders and screenshots under `instances/<id>/minecraft`, and its settings in
//! `instances/<id>/instance.json`. Game files (versions, libraries, assets) are shared.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::loaders::LoaderKind;
use crate::paths::Dirs;
use crate::util;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loader {
    pub kind: LoaderKind,
    pub version: String,
}

/// What runs the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Engine {
    /// Minecraft: Java Edition on the JVM.
    #[default]
    Java,
    /// Horizon, Minecraft rewritten in Rust: a native program, no JVM while playing.
    Horizon { build: String },
    /// YOUlauncher 1.8.9: Minecraft 1.8.9 rewritten in Rust (prototype), no JVM.
    Rust189,
    /// Real multiplayer client in Rust (Leafish), 1.7.10 to 1.16.5, no JVM.
    RustMulti,
    /// RustCraft, a third-party Minecraft 1.8.9 client in Rust (`crate::rustcraft`), no JVM.
    RustCraft,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    /// Folder name under `instances/`.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub minecraft: String,
    #[serde(default)]
    pub loader: Option<Loader>,
    #[serde(default)]
    pub engine: Engine,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub min_ram_mb: Option<u32>,
    #[serde(default)]
    pub max_ram_mb: Option<u32>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fullscreen: Option<bool>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub play_time_secs: u64,
    /// The release of the servers a Rust 26.3 instance is made for, when older: its engine translates
    /// their protocol (1.8.9). The game itself stays 26.3 (`minecraft`).
    #[serde(default)]
    pub servers: Option<String>,
    /// A solo world for a client without single player of its own (RustCraft): the version's
    /// official server runs on this computer while the game is open (`crate::local_server`).
    #[serde(default)]
    pub solo: bool,
}

impl Instance {
    pub fn new(name: &str, minecraft: &str, loader: Option<Loader>) -> Instance {
        Instance {
            id: String::new(),
            name: name.trim().to_string(),
            minecraft: minecraft.to_string(),
            loader,
            engine: Engine::Java,
            java_path: None,
            min_ram_mb: None,
            max_ram_mb: None,
            jvm_args: None,
            width: None,
            height: None,
            fullscreen: None,
            created_at: util::now_unix(),
            last_played: None,
            play_time_secs: 0,
            servers: None,
            solo: false,
        }
    }

    /// A Horizon instance on an installed Horizon build.
    pub fn new_horizon(name: &str, minecraft: &str, build: &str) -> Instance {
        Instance { engine: Engine::Horizon { build: build.to_string() }, ..Instance::new(name, minecraft, None) }
    }

    /// A Rust 26.3 instance for Minecraft 1.8.9 servers: the 26.3 engine, which translates their protocol.
    pub fn new_horizon_1_8(name: &str, minecraft: &str, build: &str) -> Instance {
        Instance { servers: Some("1.8.9".into()), ..Instance::new_horizon(name, minecraft, build) }
    }

    /// The version the player knows the instance by: its servers' release when it has one.
    pub fn shown_version(&self) -> &str {
        self.servers.as_deref().unwrap_or(&self.minecraft)
    }

    /// A YOUlauncher 1.8.9 (Rust) instance.
    pub fn new_rust189(name: &str) -> Instance {
        Instance { engine: Engine::Rust189, ..Instance::new(name, "1.8.9", None) }
    }

    /// A Rust multiplayer client (Leafish) instance for one of [`crate::multi::VERSIONS`].
    pub fn new_multi(name: &str, minecraft: &str) -> Instance {
        Instance { engine: Engine::RustMulti, ..Instance::new(name, minecraft, None) }
    }

    /// A RustCraft 1.8.9 instance.
    pub fn new_rustcraft(name: &str) -> Instance {
        Instance { engine: Engine::RustCraft, ..Instance::new(name, crate::rustcraft::VERSION, None) }
    }

    pub fn is_rustcraft(&self) -> bool {
        self.engine == Engine::RustCraft
    }

    pub fn is_rust189(&self) -> bool {
        self.engine == Engine::Rust189
    }

    pub fn is_multi(&self) -> bool {
        self.engine == Engine::RustMulti
    }

    /// Runs natively in Rust (no JVM while playing).
    pub fn is_native(&self) -> bool {
        self.engine != Engine::Java
    }

    pub fn horizon_build(&self) -> Option<&str> {
        match &self.engine {
            Engine::Horizon { build } => Some(build),
            Engine::Java | Engine::Rust189 | Engine::RustMulti | Engine::RustCraft => None,
        }
    }

    /// The version to start: vanilla, or the loader profile inheriting from it.
    pub fn version_id(&self) -> String {
        match &self.loader {
            Some(l) => l.kind.version_id(&l.version, &self.minecraft),
            None => self.minecraft.clone(),
        }
    }

    pub fn loader_label(&self) -> String {
        if self.is_rust189() {
            return "Rust 1.8.9".into();
        }
        if self.is_multi() {
            return "Rust multijoueur".into();
        }
        if self.is_rustcraft() {
            return "RustCraft 1.8.9".into();
        }
        if self.horizon_build().is_some() {
            return if self.servers.is_some() { "moteur Rust 26.3".into() } else { "Rust 26.3".into() };
        }
        match &self.loader {
            Some(l) => format!("{} {}", l.kind.label(), l.version),
            None => "Vanilla".into(),
        }
    }

    pub fn dir(&self, dirs: &Dirs) -> PathBuf {
        dirs.instances().join(&self.id)
    }
    pub fn game_dir(&self, dirs: &Dirs) -> PathBuf {
        self.dir(dirs).join("minecraft")
    }
    pub fn mods_dir(&self, dirs: &Dirs) -> PathBuf {
        self.game_dir(dirs).join("mods")
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join("instance.json")
}

pub fn load(dirs: &Dirs, id: &str) -> Result<Instance> {
    let dir = dirs.instances().join(id);
    let mut inst: Instance = util::read_json(&file(&dir))?.with_context(|| format!("Instance introuvable : {id}"))?;
    inst.id = id.to_string();
    Ok(inst)
}

/// Every instance, most recently played first.
pub fn list(dirs: &Dirs) -> Vec<Instance> {
    let Ok(rd) = std::fs::read_dir(dirs.instances()) else { return Vec::new() };
    let mut all: Vec<Instance> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|id| load(dirs, &id).ok())
        .collect();
    all.sort_by(|a, b| {
        b.last_played
            .unwrap_or(b.created_at)
            .cmp(&a.last_played.unwrap_or(a.created_at))
    });
    all
}

pub fn save(dirs: &Dirs, inst: &Instance) -> Result<()> {
    if inst.id.is_empty() {
        bail!("Instance sans dossier");
    }
    util::write_json(&file(&inst.dir(dirs)), inst)
}

/// Creates the folder and the file of a new instance.
pub fn create(dirs: &Dirs, mut inst: Instance) -> Result<Instance> {
    if inst.name.is_empty() {
        bail!("Donne un nom à l'instance");
    }
    std::fs::create_dir_all(dirs.instances())?;
    let dir = util::unique_dir(&dirs.instances(), &util::slug(&inst.name));
    inst.id = dir.file_name().expect("named dir").to_string_lossy().into_owned();
    std::fs::create_dir_all(inst.game_dir(dirs)).context("Création du dossier de l'instance")?;
    save(dirs, &inst)?;
    Ok(inst)
}

/// Moves an instance to the recycle bin.
pub fn delete(dirs: &Dirs, id: &str) -> Result<()> {
    let inst = load(dirs, id)?;
    util::to_trash(&inst.dir(dirs))
}

/// Copies an instance (game folder included) under a new name.
pub fn duplicate(dirs: &Dirs, id: &str, new_name: &str) -> Result<Instance> {
    let src = load(dirs, id)?;
    let dir = util::unique_dir(&dirs.instances(), &util::slug(new_name));
    util::copy_dir(&src.dir(dirs), &dir)?;
    let mut copy = src.clone();
    copy.id = dir.file_name().expect("named dir").to_string_lossy().into_owned();
    copy.name = new_name.trim().to_string();
    copy.created_at = util::now_unix();
    copy.last_played = None;
    copy.play_time_secs = 0;
    save(dirs, &copy)?;
    Ok(copy)
}

/// Exports an instance as a zip holding `instance.json` and `minecraft/`.
pub fn export_zip(dirs: &Dirs, id: &str, archive: &Path) -> Result<()> {
    let inst = load(dirs, id)?;
    util::zip_dir(&inst.dir(dirs), archive, "")
}

/// Imports a zip made by [`export_zip`].
pub fn import_zip(dirs: &Dirs, archive: &Path) -> Result<Instance> {
    let tmp = util::unique_dir(&dirs.cache(), "import");
    let result = (|| {
        util::extract_zip(archive, &tmp, None)?;
        let meta: Instance = util::read_json(&file(&tmp))?
            .context("Cette archive n'est pas une instance YOUlauncher (instance.json absent)")?;
        let dir = util::unique_dir(&dirs.instances(), &util::slug(&meta.name));
        std::fs::create_dir_all(dirs.instances())?;
        std::fs::rename(&tmp, &dir).or_else(|_| util::copy_dir(&tmp, &dir))?;
        load(dirs, &dir.file_name().expect("named dir").to_string_lossy())
    })();
    std::fs::remove_dir_all(&tmp).ok();
    result
}
