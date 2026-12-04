//! Worlds and screenshots of an instance. Backups are zip files under `backups/<instance>/`,
//! outside the instance and outside the launcher's program folder, so neither an instance
//! repair nor a launcher update touches them.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::instance::Instance;
use crate::paths::Dirs;
use crate::{nbt, util};

#[derive(Debug, Clone)]
pub struct World {
    pub folder: String,
    pub name: String,
    pub version: Option<String>,
    pub game_mode: Option<&'static str>,
    pub hardcore: bool,
    /// Unix seconds.
    pub modified: i64,
    pub size: u64,
    pub path: PathBuf,
}

fn modified(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn saves_dir(dirs: &Dirs, inst: &Instance) -> PathBuf {
    inst.game_dir(dirs).join("saves")
}

/// Worlds of an instance, most recently changed first.
pub fn list(dirs: &Dirs, inst: &Instance) -> Vec<World> {
    let Ok(rd) = std::fs::read_dir(saves_dir(dirs, inst)) else { return Vec::new() };
    let mut out: Vec<World> = rd
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .map(|e| read_world(&e.path()))
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

fn read_world(path: &Path) -> World {
    let folder = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let level = std::fs::read(path.join("level.dat")).ok().and_then(|b| nbt::parse_gzip(&b).ok());
    let data = level.as_ref().and_then(|l| l.get("Data"));
    let name = data.and_then(|d| d.get("LevelName")).and_then(|t| t.str()).filter(|s| !s.is_empty()).unwrap_or(&folder).to_string();
    let version = data.and_then(|d| d.get("Version")).and_then(|v| v.get("Name")).and_then(|t| t.str()).map(str::to_string);
    let hardcore = data.and_then(|d| d.get("hardcore")).and_then(|t| t.int()).unwrap_or(0) != 0;
    let game_mode = data.and_then(|d| d.get("GameType")).and_then(|t| t.int()).map(|g| match g {
        0 => "Survie",
        1 => "Créatif",
        2 => "Aventure",
        3 => "Spectateur",
        _ => "Inconnu",
    });
    World {
        name,
        version,
        game_mode,
        hardcore,
        modified: modified(&path.join("level.dat")),
        size: util::size_of(path),
        path: path.to_path_buf(),
        folder,
    }
}

pub fn backups_dir(dirs: &Dirs, inst: &Instance) -> PathBuf {
    dirs.backups().join(&inst.id)
}

/// Zips a world into the backups folder.
pub fn backup(dirs: &Dirs, inst: &Instance, world: &World) -> Result<PathBuf> {
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let archive = backups_dir(dirs, inst).join(format!("{}_{stamp}.zip", util::slug(&world.folder)));
    util::zip_dir(&world.path, &archive, &world.folder)?;
    Ok(archive)
}

#[derive(Debug, Clone)]
pub struct Backup {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: i64,
}

pub fn backups(dirs: &Dirs, inst: &Instance) -> Vec<Backup> {
    let Ok(rd) = std::fs::read_dir(backups_dir(dirs, inst)) else { return Vec::new() };
    let mut out: Vec<Backup> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "zip"))
        .map(|e| Backup {
            name: e.file_name().to_string_lossy().into_owned(),
            size: util::size_of(&e.path()),
            modified: modified(&e.path()),
            path: e.path(),
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// Restores (or imports) a world zip into the instance, under a new folder when the name is
/// taken: an existing world is never overwritten. Returns the world folder.
pub fn import_zip(dirs: &Dirs, inst: &Instance, archive: &Path) -> Result<PathBuf> {
    let saves = saves_dir(dirs, inst);
    std::fs::create_dir_all(&saves)?;
    let tmp = util::unique_dir(&dirs.cache(), "world-import");
    let result = (|| {
        util::extract_zip(archive, &tmp, None)?;
        // The world is the archive root or its single top folder.
        let root = if tmp.join("level.dat").is_file() {
            tmp.clone()
        } else {
            let dirs_in: Vec<PathBuf> = std::fs::read_dir(&tmp)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            match dirs_in.as_slice() {
                [one] if one.join("level.dat").is_file() => one.clone(),
                _ => bail!("Cette archive ne contient pas de monde Minecraft (level.dat absent)"),
            }
        };
        let base = root.file_name().filter(|_| root != tmp).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| {
            archive.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Monde".into())
        });
        let dest = util::unique_dir(&saves, &base);
        std::fs::rename(&root, &dest).or_else(|_| util::copy_dir(&root, &dest))?;
        Ok(dest)
    })();
    std::fs::remove_dir_all(&tmp).ok();
    result
}

pub fn duplicate(dirs: &Dirs, inst: &Instance, world: &World) -> Result<PathBuf> {
    let dest = util::unique_dir(&saves_dir(dirs, inst), &format!("{} - copie", world.folder));
    util::copy_dir(&world.path, &dest)?;
    Ok(dest)
}

pub fn export(world: &World, archive: &Path) -> Result<()> {
    util::zip_dir(&world.path, archive, &world.folder)
}

/// Moves a world to the recycle bin.
pub fn delete(world: &World) -> Result<()> {
    if world.path.join("session.lock").exists() && is_locked(&world.path.join("session.lock")) {
        bail!("Ce monde est ouvert dans le jeu : ferme-le d'abord.");
    }
    util::to_trash(&world.path)
}

/// A world outside this instance: in another instance, another YOUlauncher (the installed one,
/// or another portable copy beside this one) or the official launcher.
#[derive(Debug, Clone)]
pub struct Found {
    /// Where it is, for the list: "Launcher officiel", "YOUlauncher installé · Horizon-26.3"…
    pub source: String,
    pub world: World,
}

/// The worlds `import_folder` can copy into `inst`, by source.
pub fn elsewhere(dirs: &Dirs, inst: &Instance) -> Vec<Found> {
    let own = saves_dir(dirs, inst);
    let mut roots: Vec<(String, PathBuf)> = vec![("Ce YOUlauncher".into(), dirs.root.clone())];
    if dirs.portable {
        if let Some(installed) = crate::paths::installed_root().filter(|r| *r != dirs.root) {
            roots.push(("YOUlauncher installé".into(), installed));
        }
        // Other portable copies in the folder this one sits in (older versions, say).
        let here = dirs.root.parent().map(Path::to_path_buf);
        if let Some(parent) = here.as_deref().and_then(Path::parent) {
            for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
                let p = e.path();
                if Some(&p) != here.as_ref() && p.join("portable.txt").is_file() && p.join("data").is_dir() {
                    roots.push((format!("YOUlauncher {}", e.file_name().to_string_lossy()), p.join("data")));
                }
            }
        }
    }
    let mut out = Vec::new();
    for (label, root) in roots {
        let mut found = Vec::new();
        find_saves(&root.join("instances"), 4, &mut found);
        for saves in found.into_iter().filter(|s| *s != own) {
            // instances/<kind>/<instance>/minecraft/saves: the instance's folder name.
            let instance = saves.parent().and_then(Path::parent).and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            push_worlds(&mut out, &format!("{label} · {instance}"), &saves);
        }
    }
    if let Some(official) = dirs::data_dir().map(|d| d.join(".minecraft").join("saves")) {
        push_worlds(&mut out, "Launcher officiel", &official);
    }
    out
}

fn find_saves(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        if e.file_name() == "saves" {
            out.push(p);
        } else if depth > 0 {
            find_saves(&p, depth - 1, out);
        }
    }
}

fn push_worlds(out: &mut Vec<Found>, source: &str, saves: &Path) {
    let Ok(rd) = std::fs::read_dir(saves) else { return };
    let mut worlds: Vec<World> = rd.flatten().filter(|e| e.path().join("level.dat").is_file()).map(|e| read_world(&e.path())).collect();
    worlds.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.extend(worlds.into_iter().map(|world| Found { source: source.to_string(), world }));
}

/// Copies a world folder into the instance, under a new folder when the name is taken: neither
/// the original nor an existing world is touched. Returns the new world folder.
pub fn import_folder(dirs: &Dirs, inst: &Instance, world: &Path) -> Result<PathBuf> {
    if !world.join("level.dat").is_file() {
        bail!("Ce dossier n'est pas un monde Minecraft (level.dat absent)");
    }
    if world.join("session.lock").exists() && is_locked(&world.join("session.lock")) {
        bail!("Ce monde est ouvert dans un jeu : ferme-le d'abord.");
    }
    let saves = saves_dir(dirs, inst);
    std::fs::create_dir_all(&saves)?;
    let base = world.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Monde".into());
    let dest = util::unique_dir(&saves, &base);
    if let Err(e) = util::copy_dir(world, &dest) {
        std::fs::remove_dir_all(&dest).ok();
        return Err(e);
    }
    // A copied lock would say the new world is open.
    std::fs::remove_file(dest.join("session.lock")).ok();
    Ok(dest)
}

fn is_locked(lock: &Path) -> bool {
    // A running game holds session.lock open with an exclusive lock on Windows.
    std::fs::OpenOptions::new().write(true).open(lock).is_err()
}

#[derive(Debug, Clone)]
pub struct Screenshot {
    pub path: PathBuf,
    pub name: String,
    pub modified: i64,
}

pub fn screenshots(dirs: &Dirs, inst: &Instance) -> Vec<Screenshot> {
    let dir = inst.game_dir(dirs).join("screenshots");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<Screenshot> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .map(|e| Screenshot { name: e.file_name().to_string_lossy().into_owned(), modified: modified(&e.path()), path: e.path() })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn delete_screenshot(shot: &Screenshot) -> Result<()> {
    util::to_trash(&shot.path).context("Suppression de la capture impossible")
}
