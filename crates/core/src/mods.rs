//! Mods of an instance: the `.jar` files in `minecraft/mods`, what each one is, enabling and
//! disabling (`.jar.disabled`, the convention every launcher uses), installation from Modrinth
//! with required dependencies and incompatibility checks, and updates.
//!
//! These are Java mods: they run inside Minecraft: Java Edition on the JVM. YOUlauncher never
//! converts a `.jar` to Rust; a mod meant for another loader is reported as incompatible.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::download::{self, FileSpec, Verify};
use crate::instance::Instance;
use crate::jobs::Job;
use crate::loaders::LoaderKind;
use crate::modrinth::{self, Version};
use crate::paths::Dirs;
use crate::{util, Core};

/// What loader a jar was written for, from the metadata file inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JarLoader {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    /// A Horizon native mod (`.hmod`).
    Horizon,
    Unknown,
}

impl JarLoader {
    pub fn label(self) -> &'static str {
        match self {
            JarLoader::Fabric => "Fabric",
            JarLoader::Quilt => "Quilt",
            JarLoader::Forge => "Forge",
            JarLoader::NeoForge => "NeoForge",
            JarLoader::Horizon => "moteur Rust 26.3",
            JarLoader::Unknown => "inconnu",
        }
    }
}

/// How a mod relates to the instance it sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compatibility {
    /// A Java mod the instance's loader runs (on the JVM).
    Java,
    /// A Horizon native mod, run by Horizon itself (no JVM).
    NativeRust,
    /// A Java mod in a Horizon instance: Horizon does not load `.jar` files; the mod's author
    /// has to port it to Horizon's mod API, by hand.
    NeedsPort,
    /// It will not load here; the reason says why.
    Incompatible(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModMeta {
    pub project_id: String,
    pub version_id: String,
    pub title: String,
    pub version_number: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Projects this version declares incompatible.
    #[serde(default)]
    pub incompatible: Vec<String>,
    #[serde(default)]
    pub sha1: String,
}

#[derive(Debug, Clone)]
pub struct InstalledMod {
    /// File name without `.disabled`.
    pub file_name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub size: u64,
    pub loader: JarLoader,
    pub compatibility: Compatibility,
    pub meta: Option<ModMeta>,
}

fn index_path(dirs: &Dirs, inst: &Instance) -> PathBuf {
    inst.dir(dirs).join("mods.json")
}

pub fn read_index(dirs: &Dirs, inst: &Instance) -> HashMap<String, ModMeta> {
    util::read_json(&index_path(dirs, inst)).ok().flatten().unwrap_or_default()
}

fn write_index(dirs: &Dirs, inst: &Instance, index: &HashMap<String, ModMeta>) -> Result<()> {
    util::write_json(&index_path(dirs, inst), index)
}

pub fn jar_loader(path: &Path) -> JarLoader {
    let Ok(file) = std::fs::File::open(path) else { return JarLoader::Unknown };
    let Ok(zip) = zip::ZipArchive::new(file) else { return JarLoader::Unknown };
    let has = |n: &str| zip.index_for_name(n).is_some();
    if has("quilt.mod.json") {
        JarLoader::Quilt
    } else if has("fabric.mod.json") {
        JarLoader::Fabric
    } else if has("META-INF/neoforge.mods.toml") {
        JarLoader::NeoForge
    } else if has("META-INF/mods.toml") || has("mcmod.info") {
        JarLoader::Forge
    } else {
        JarLoader::Unknown
    }
}

fn compatibility(inst: &Instance, jar: JarLoader) -> Compatibility {
    let Some(loader) = &inst.loader else {
        return Compatibility::Incompatible("Instance Vanilla : aucun modloader ne chargera ce mod".into());
    };
    match (loader.kind, jar) {
        (_, JarLoader::Unknown) => Compatibility::Java,
        (LoaderKind::Fabric, JarLoader::Fabric) => Compatibility::Java,
        (LoaderKind::Quilt, JarLoader::Fabric | JarLoader::Quilt) => Compatibility::Java,
        (kind, jar) => Compatibility::Incompatible(format!("Mod {} : l'instance utilise {}", jar.label(), kind.label())),
    }
}

/// The mods of an instance, by file name.
pub fn list(dirs: &Dirs, inst: &Instance) -> Vec<InstalledMod> {
    if inst.horizon_build().is_some() {
        return horizon_list(dirs, inst);
    }
    let index = read_index(dirs, inst);
    let Ok(rd) = std::fs::read_dir(inst.mods_dir(dirs)) else { return Vec::new() };
    let mut out: Vec<InstalledMod> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (file_name, enabled) = if let Some(base) = name.strip_suffix(".disabled") {
                (base.to_string(), false)
            } else {
                (name.clone(), true)
            };
            if !file_name.ends_with(".jar") || !e.path().is_file() {
                return None;
            }
            let loader = jar_loader(&e.path());
            Some(InstalledMod {
                compatibility: compatibility(inst, loader),
                meta: index.get(&file_name).cloned(),
                size: util::size_of(&e.path()),
                path: e.path(),
                file_name,
                enabled,
                loader,
            })
        })
        .collect();
    out.sort_by_key(|m| m.meta.as_ref().map(|x| x.title.to_lowercase()).unwrap_or_else(|| m.file_name.to_lowercase()));
    out
}

/// Horizon reads native mods from `horizon-mods/`; `.jar` files left in `mods/` are listed as
/// needing a port.
fn horizon_list(dirs: &Dirs, inst: &Instance) -> Vec<InstalledMod> {
    let mut out = Vec::new();
    for (dir, native) in [(horizon_mods_dir(dirs, inst), true), (inst.mods_dir(dirs), false)] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let (file_name, enabled) = match name.strip_suffix(".disabled") {
                Some(base) => (base.to_string(), false),
                None => (name.clone(), true),
            };
            let wanted = if native { ".hmod" } else { ".jar" };
            if !file_name.ends_with(wanted) {
                continue;
            }
            out.push(InstalledMod {
                compatibility: if native { Compatibility::NativeRust } else { Compatibility::NeedsPort },
                loader: if native { JarLoader::Horizon } else { jar_loader(&e.path()) },
                meta: None,
                size: util::size_of(&e.path()),
                path: e.path(),
                file_name,
                enabled,
            });
        }
    }
    out.sort_by_key(|m| m.file_name.to_lowercase());
    out
}

pub fn horizon_mods_dir(dirs: &Dirs, inst: &Instance) -> PathBuf {
    inst.game_dir(dirs).join("horizon-mods")
}

pub fn set_enabled(dirs: &Dirs, inst: &Instance, file_name: &str, enabled: bool) -> Result<()> {
    let dir = if file_name.ends_with(".hmod") { horizon_mods_dir(dirs, inst) } else { inst.mods_dir(dirs) };
    let on = util::safe_join(&dir, file_name)?;
    let off = util::safe_join(&dir, &format!("{file_name}.disabled"))?;
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    std::fs::rename(&from, &to).with_context(|| format!("Impossible de modifier {file_name}"))
}

pub fn remove(dirs: &Dirs, inst: &Instance, m: &InstalledMod) -> Result<()> {
    util::to_trash(&m.path)?;
    let mut index = read_index(dirs, inst);
    index.remove(&m.file_name);
    write_index(dirs, inst, &index)
}

/// Loaders whose mods an instance can run, in Modrinth's names.
pub fn modrinth_loaders(inst: &Instance) -> Vec<&'static str> {
    match inst.loader.as_ref().map(|l| l.kind) {
        Some(LoaderKind::Fabric) => vec!["fabric"],
        Some(LoaderKind::Quilt) => vec!["quilt", "fabric"],
        None => vec![],
    }
}

/// The best version for the instance: the newest release, else the newest of any type.
fn pick(versions: &[Version]) -> Option<&Version> {
    versions.iter().find(|v| v.version_type == "release").or(versions.first())
}

/// Serialises installs: they read, change and write the same mods index.
static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Installs a Modrinth project (a chosen version, or the best one) and its required
/// dependencies. Returns the titles installed.
pub async fn install(core: &Core, job: &Job, inst: &Instance, project_id: &str, version_id: Option<&str>) -> Result<Vec<String>> {
    let _guard = INSTALL_LOCK.lock().await;
    if inst.loader.is_none() {
        bail!("Cette instance est Vanilla : crée une instance Fabric ou Quilt pour installer des mods.");
    }
    let loaders = modrinth_loaders(inst);
    let mut index = read_index(&core.dirs, inst);
    let installed_projects: HashSet<String> = index.values().map(|m| m.project_id.clone()).collect();
    let mut done = Vec::new();
    let mut queue: Vec<(String, Option<String>)> = vec![(project_id.to_string(), version_id.map(str::to_string))];
    let mut seen = HashSet::new();
    let mods_dir = inst.mods_dir(&core.dirs);
    while let Some((project, version)) = queue.pop() {
        job.check()?;
        if !seen.insert(project.clone()) || (project != project_id && installed_projects.contains(&project)) {
            continue;
        }
        job.set_stage(format!("Recherche d'une version compatible ({project})…"));
        let v = match version {
            Some(id) => modrinth::version(core, &id).await?,
            None => {
                let all = modrinth::versions(core, &project, &loaders, Some(&inst.minecraft)).await?;
                pick(&all)
                    .cloned()
                    .with_context(|| format!("Aucune version de {project} pour Minecraft {} ({})", inst.minecraft, inst.loader_label()))?
            }
        };
        for d in &v.dependencies {
            if d.dependency_type == "incompatible" {
                if let Some(p) = &d.project_id {
                    if let Some(m) = index.values().find(|m| &m.project_id == p) {
                        bail!("Incompatible avec « {} », déjà installé. Retire-le d'abord.", m.title);
                    }
                }
            }
        }
        if let Some(m) = index.values().find(|m| m.incompatible.contains(&v.project_id)) {
            bail!("« {} », déjà installé, se déclare incompatible avec ce mod.", m.title);
        }
        let file = v.primary_file().context("Cette version Modrinth n'a pas de fichier")?;
        if !file.filename.ends_with(".jar") {
            bail!("Fichier inattendu pour un mod : {}", file.filename);
        }
        let target = util::safe_join(&mods_dir, &file.filename)?;
        // Replace an older file of the same project.
        if let Some((old_name, _)) = index.iter().find(|(_, m)| m.project_id == v.project_id).map(|(k, m)| (k.clone(), m.clone())) {
            if old_name != file.filename {
                util::to_trash(&mods_dir.join(&old_name)).ok();
                util::to_trash(&mods_dir.join(format!("{old_name}.disabled"))).ok();
                index.remove(&old_name);
            }
        }
        let sha1 = file.hashes.get("sha1").cloned();
        job.set_stage(format!("Téléchargement de {}…", file.filename));
        let spec = FileSpec::new(file.url.clone(), target, sha1.clone(), Some(file.size));
        download::fetch_all(&core.http, job, vec![spec], 1, Verify::Full).await?;
        let project_info = modrinth::projects(core, std::slice::from_ref(&v.project_id)).await.ok().and_then(|p| p.into_iter().next());
        let title = project_info.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| v.name.clone());
        index.insert(
            file.filename.clone(),
            ModMeta {
                project_id: v.project_id.clone(),
                version_id: v.id.clone(),
                title: title.clone(),
                version_number: v.version_number.clone(),
                icon_url: project_info.and_then(|p| p.icon_url),
                incompatible: v
                    .dependencies
                    .iter()
                    .filter(|d| d.dependency_type == "incompatible")
                    .filter_map(|d| d.project_id.clone())
                    .collect(),
                sha1: sha1.unwrap_or_default(),
            },
        );
        write_index(&core.dirs, inst, &index)?;
        done.push(title);
        for d in &v.dependencies {
            if d.dependency_type == "required" {
                match (&d.project_id, &d.version_id) {
                    (Some(p), v) => queue.push((p.clone(), v.clone())),
                    (None, Some(vid)) => {
                        let dep = modrinth::version(core, vid).await?;
                        queue.push((dep.project_id, Some(dep.id)));
                    }
                    (None, None) => {}
                }
            }
        }
    }
    Ok(done)
}

#[derive(Debug, Clone)]
pub struct Update {
    pub file_name: String,
    pub title: String,
    pub current: String,
    pub latest: Version,
}

/// Mods with a newer compatible version on Modrinth.
pub async fn check_updates(core: &Core, inst: &Instance) -> Result<Vec<Update>> {
    let loaders = modrinth_loaders(inst);
    if loaders.is_empty() {
        return Ok(Vec::new());
    }
    let mods = list(&core.dirs, inst);
    let mut by_hash = HashMap::new();
    for m in &mods {
        let hash = match m.meta.as_ref().map(|x| x.sha1.clone()).filter(|h| !h.is_empty()) {
            Some(h) => h,
            None => util::sha1_file(&m.path)?,
        };
        by_hash.insert(hash, m);
    }
    let hashes: Vec<String> = by_hash.keys().cloned().collect();
    let latest = modrinth::updates(core, &hashes, &loaders, &inst.minecraft).await?;
    let mut out = Vec::new();
    for (hash, v) in latest {
        let Some(m) = by_hash.get(&hash) else { continue };
        let current_id = m.meta.as_ref().map(|x| x.version_id.clone());
        let same_file = v.files.iter().any(|f| f.hashes.get("sha1") == Some(&hash));
        if same_file || current_id.as_deref() == Some(v.id.as_str()) {
            continue;
        }
        out.push(Update {
            file_name: m.file_name.clone(),
            title: m.meta.as_ref().map(|x| x.title.clone()).unwrap_or_else(|| m.file_name.clone()),
            current: m.meta.as_ref().map(|x| x.version_number.clone()).unwrap_or_else(|| "?".into()),
            latest: v,
        });
    }
    Ok(out)
}

/// Installs an update found by [`check_updates`], keeping the disabled state.
pub async fn apply_update(core: &Core, job: &Job, inst: &Instance, update: &Update) -> Result<()> {
    let mods = list(&core.dirs, inst);
    let old = mods.iter().find(|m| m.file_name == update.file_name).context("Mod introuvable")?;
    let was_enabled = old.enabled;
    if old.meta.is_none() {
        // Not installed by YOUlauncher: remove the old file ourselves.
        util::to_trash(&old.path)?;
    }
    install(core, job, inst, &update.latest.project_id, Some(&update.latest.id)).await?;
    if !was_enabled {
        if let Some(f) = update.latest.primary_file() {
            set_enabled(&core.dirs, inst, &f.filename, false).ok();
        }
    }
    Ok(())
}
