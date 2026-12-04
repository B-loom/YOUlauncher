//! Instances: independent game folders, grouped by client ([`Category`]). Each has its own
//! mods, configs, worlds, resource packs, shaders and screenshots under
//! `instances/<category>/<id>/minecraft`, and its settings in
//! `instances/<category>/<id>/instance.json`. Two categories never share a game folder; game
//! files (versions, libraries, assets) are shared. An id is unique across every category.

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
    /// PommeMC, a third-party Minecraft client in Rust for servers 1.20 to 26.3 (`crate::pomme`).
    Pomme,
}

/// The client an instance belongs to: its tab in the launcher and its folder under
/// `instances/`. Clients are never mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Category {
    /// Minecraft: Java Edition, vanilla or with Fabric / Quilt. No longer offered (1.0.1): its
    /// instances are not listed, and they do not start.
    Official,
    /// Horizon, Minecraft 26.3 in Rust. The tab shown first.
    #[default]
    Horizon,
    /// PommeMC.
    Pomme,
    /// RustCraft 1.8.9.
    RustCraft,
    /// Leafish, the Rust multiplayer client (1.7.10 to 1.19.2).
    Leafish,
    /// YOUlauncher's own Minecraft 1.8.9 in Rust (prototype).
    Rust189,
}

impl Category {
    pub const ALL: [Category; 6] =
        [Category::Official, Category::Horizon, Category::Pomme, Category::RustCraft, Category::Leafish, Category::Rust189];

    /// Its folder under `instances/`.
    pub fn dir_name(self) -> &'static str {
        match self {
            Category::Official => "officiel",
            Category::Horizon => "horizon",
            Category::Pomme => "pomme",
            Category::RustCraft => "rustcraft",
            Category::Leafish => "leafish",
            Category::Rust189 => "youlauncher-189",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Official => "Officiel",
            Category::Horizon => "Horizon",
            Category::Pomme => "PommeMC",
            Category::RustCraft => "RustCraft",
            Category::Leafish => "Leafish",
            Category::Rust189 => "YOUlauncher 1.8.9",
        }
    }

    /// The Minecraft versions it really runs, as shown to the player.
    pub fn versions_label(self) -> &'static str {
        match self {
            Category::Official => "toutes les versions de Mojang",
            Category::Horizon => "26.3",
            Category::Pomme => "1.20 à 26.3",
            Category::RustCraft => "1.8.9",
            Category::Leafish => "1.7.10 à 1.19.2",
            Category::Rust189 => "1.8.9",
        }
    }

    pub fn dir(self, dirs: &Dirs) -> PathBuf {
        dirs.instances().join(self.dir_name())
    }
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

    /// A PommeMC instance on one of [`crate::pomme::VERSIONS`].
    pub fn new_pomme(name: &str, minecraft: &str) -> Instance {
        Instance { engine: Engine::Pomme, ..Instance::new(name, minecraft, None) }
    }

    pub fn is_pomme(&self) -> bool {
        self.engine == Engine::Pomme
    }

    pub fn category(&self) -> Category {
        match self.engine {
            Engine::Java => Category::Official,
            Engine::Horizon { .. } => Category::Horizon,
            Engine::Pomme => Category::Pomme,
            Engine::RustCraft => Category::RustCraft,
            Engine::RustMulti => Category::Leafish,
            Engine::Rust189 => Category::Rust189,
        }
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
            Engine::Java | Engine::Rust189 | Engine::RustMulti | Engine::RustCraft | Engine::Pomme => None,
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
        if self.is_pomme() {
            return "PommeMC".into();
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
        self.category().dir(dirs).join(&self.id)
    }
    pub fn game_dir(&self, dirs: &Dirs) -> PathBuf {
        self.dir(dirs).join("minecraft")
    }
    pub fn mods_dir(&self, dirs: &Dirs) -> PathBuf {
        self.game_dir(dirs).join("mods")
    }
}

#[cfg(test)]
mod category_tests {
    use super::*;

    fn temp_dirs(tag: &str) -> Dirs {
        let root = std::env::temp_dir().join(format!("youlauncher-categories-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        Dirs::at(root)
    }

    fn write_old(dirs: &Dirs, id: &str, inst: &Instance) {
        let dir = dirs.instances().join(id);
        std::fs::create_dir_all(dir.join("minecraft/saves/world")).unwrap();
        std::fs::write(dir.join("minecraft/saves/world/level.dat"), id).unwrap();
        util::write_json(&file(&dir), inst).unwrap();
    }

    #[test]
    fn old_instances_move_to_their_category_with_a_backup_and_nothing_lost() {
        let dirs = temp_dirs("migrate");
        write_old(&dirs, "Vanilla", &Instance::new("Vanilla", "1.20.4", None));
        write_old(&dirs, "Craft", &Instance::new_rustcraft("Craft"));
        // Named like a category folder.
        write_old(&dirs, "horizon", &Instance::new_horizon("horizon", "26.3", "b1"));

        let backup = migrate_to_categories(&dirs).unwrap().expect("something moved");
        assert!(backup.join("Vanilla/instance.json").is_file());

        let all = list(&dirs);
        // The Java Edition instance is kept on disk but no longer listed (1.0.1).
        assert_eq!(all.len(), 2);
        let vanilla = load(&dirs, "Vanilla").unwrap();
        assert_eq!(vanilla.dir(&dirs), dirs.instances().join("officiel/Vanilla"));
        assert_eq!(std::fs::read_to_string(vanilla.game_dir(&dirs).join("saves/world/level.dat")).unwrap(), "Vanilla");
        assert_eq!(load(&dirs, "Craft").unwrap().dir(&dirs), dirs.instances().join("rustcraft/Craft"));
        let horizon = all.iter().find(|i| i.category() == Category::Horizon).unwrap();
        assert_ne!(horizon.id, "horizon");
        assert_eq!(std::fs::read_to_string(horizon.game_dir(&dirs).join("saves/world/level.dat")).unwrap(), "horizon");

        // Idempotent: nothing left to move.
        assert!(migrate_to_categories(&dirs).unwrap().is_none());
        std::fs::remove_dir_all(&dirs.root).ok();
    }

    #[test]
    fn an_interrupted_migration_resumes() {
        let dirs = temp_dirs("resume");
        // Left by a migration stopped between its two steps.
        write_old(&dirs, ".migrating-Leaf", &Instance::new_multi("Leaf", "1.8.9"));
        assert!(migrate_to_categories(&dirs).unwrap().is_some());
        let leaf = load(&dirs, "Leaf").unwrap();
        assert_eq!(leaf.dir(&dirs), dirs.instances().join("leafish/Leaf"));
        assert!(!dirs.instances().join(".migrating-Leaf").exists());
        std::fs::remove_dir_all(&dirs.root).ok();
    }

    #[test]
    fn ids_stay_unique_across_categories() {
        let dirs = temp_dirs("unique");
        let a = create(&dirs, Instance::new("Mon jeu", "1.20.4", None)).unwrap();
        let b = create(&dirs, Instance::new_rustcraft("Mon jeu")).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(a.category(), Category::Official);
        assert_eq!(b.category(), Category::RustCraft);
        assert!(a.game_dir(&dirs).starts_with(dirs.instances().join("officiel")));
        assert!(b.game_dir(&dirs).starts_with(dirs.instances().join("rustcraft")));
        std::fs::remove_dir_all(&dirs.root).ok();
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join("instance.json")
}

/// Reads `instance.json` in `dir`, an instance folder of `category`.
fn read_at(dir: &Path, category: Category) -> Result<Instance> {
    let id = dir.file_name().and_then(|n| n.to_str()).context("Dossier d'instance sans nom")?.to_string();
    let mut inst: Instance = util::read_json(&file(dir))?.with_context(|| format!("Instance introuvable : {id}"))?;
    inst.id = id;
    if inst.category() != category {
        bail!("L'instance {} ({}) est rangée dans la catégorie {}", inst.id, inst.category().label(), category.label());
    }
    Ok(inst)
}

pub fn load(dirs: &Dirs, id: &str) -> Result<Instance> {
    for category in Category::ALL {
        let dir = category.dir(dirs).join(id);
        if file(&dir).is_file() {
            return read_at(&dir, category);
        }
    }
    bail!("Instance introuvable : {id}")
}

/// Every instance YOUlauncher still runs, most recently played first. Minecraft: Java Edition
/// instances (`Category::Official`) are left out: YOUlauncher no longer offers Java Edition. Their
/// folders are kept as they are.
pub fn list(dirs: &Dirs) -> Vec<Instance> {
    let mut all: Vec<Instance> = Category::ALL
        .into_iter()
        .filter(|category| *category != Category::Official)
        .flat_map(|category| {
            let entries = std::fs::read_dir(category.dir(dirs)).into_iter().flatten().flatten();
            entries.filter_map(move |e| read_at(&e.path(), category).ok())
        })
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

/// `base`, `base-2`, `base-3`… not used as an id in any category (nor as a category folder).
fn unique_id(dirs: &Dirs, base: &str) -> String {
    let taken = |id: &str| Category::ALL.iter().any(|c| c.dir(dirs).join(id).exists() || c.dir_name() == id);
    std::iter::once(base.to_string())
        .chain((2..).map(|n| format!("{base}-{n}")))
        .find(|id| !taken(id))
        .expect("infinite iterator")
}

/// Creates the folder and the file of a new instance, in its category.
pub fn create(dirs: &Dirs, mut inst: Instance) -> Result<Instance> {
    if inst.name.is_empty() {
        bail!("Donne un nom à l'instance");
    }
    inst.id = unique_id(dirs, &util::slug(&inst.name));
    std::fs::create_dir_all(inst.game_dir(dirs)).context("Création du dossier de l'instance")?;
    save(dirs, &inst)?;
    Ok(inst)
}

/// Moves instances of the old layout (`instances/<id>/instance.json`) into their category
/// (`instances/<category>/<id>`). Before the first move, the whole `instances` folder is copied
/// to `backups/instances-<unix time>` (the way back: copy it over `instances`). Folders are
/// renamed, never copied, so nothing in them changes; each moved instance is read back from its
/// new place. Returns the backup folder when something was moved.
pub fn migrate_to_categories(dirs: &Dirs) -> Result<Option<PathBuf>> {
    let root = dirs.instances();
    let Ok(entries) = std::fs::read_dir(&root) else { return Ok(None) };
    let legacy: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| file(p).is_file()).collect();
    if legacy.is_empty() {
        return Ok(None);
    }
    let backup = dirs.root.join("backups").join(format!("instances-{}", util::now_unix()));
    util::copy_dir(&root, &backup)
        .with_context(|| format!("Sauvegarde des instances avant migration ({})", backup.display()))?;
    // 1. Every old folder to a staging name first: one may be called like a category folder
    //    (`horizon`) that another instance is about to go into. A staged folder still holds its
    //    instance.json, so an interrupted migration resumes on the next start.
    let mut staged = Vec::new();
    for old in legacy {
        let name = old.file_name().and_then(|n| n.to_str()).context("Dossier d'instance sans nom")?.to_string();
        let id = name.strip_prefix(STAGING).unwrap_or(&name).to_string();
        let staging = root.join(format!("{STAGING}{id}"));
        if old != staging {
            std::fs::rename(&old, &staging).with_context(|| format!("Déplacement de l'instance {id} (sauvegarde : {})", backup.display()))?;
        }
        staged.push((id, staging));
    }
    // 2. Each to its category, under its id unless that is taken or names a category folder.
    for (id, staging) in staged {
        let mut inst: Instance = util::read_json(&file(&staging))?.with_context(|| format!("Instance illisible : {id}"))?;
        inst.id = if Category::ALL.iter().any(|c| c.dir_name() == id) || load(dirs, &id).is_ok() { unique_id(dirs, &id) } else { id.clone() };
        let target = inst.dir(dirs);
        std::fs::create_dir_all(inst.category().dir(dirs))?;
        std::fs::rename(&staging, &target)
            .with_context(|| format!("Déplacement de l'instance {id} vers {} (sauvegarde : {})", target.display(), backup.display()))?;
        load(dirs, &inst.id).with_context(|| format!("Instance {id} illisible après migration (sauvegarde : {})", backup.display()))?;
    }
    Ok(Some(backup))
}

/// The prefix of an old instance folder while it moves to its category.
const STAGING: &str = ".migrating-";

/// Moves an instance to the recycle bin.
pub fn delete(dirs: &Dirs, id: &str) -> Result<()> {
    let inst = load(dirs, id)?;
    util::to_trash(&inst.dir(dirs))
}

/// Copies an instance (game folder included) under a new name.
pub fn duplicate(dirs: &Dirs, id: &str, new_name: &str) -> Result<Instance> {
    let src = load(dirs, id)?;
    let mut copy = src.clone();
    copy.id = unique_id(dirs, &util::slug(new_name));
    util::copy_dir(&src.dir(dirs), &copy.dir(dirs))?;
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
        let mut meta: Instance = util::read_json(&file(&tmp))?
            .context("Cette archive n'est pas une instance YOUlauncher (instance.json absent)")?;
        meta.id = unique_id(dirs, &util::slug(&meta.name));
        let dir = meta.dir(dirs);
        std::fs::create_dir_all(meta.category().dir(dirs))?;
        std::fs::rename(&tmp, &dir).or_else(|_| util::copy_dir(&tmp, &dir))?;
        load(dirs, &meta.id)
    })();
    std::fs::remove_dir_all(&tmp).ok();
    result
}
