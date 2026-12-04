//! The data folder. Its layout follows the official launcher's for the shared game files
//! (`versions/`, `libraries/`, `assets/`), so tools that expect a `.minecraft`-style root work
//! against it, while every instance keeps its own game folder under `instances/`.
//!
//! Location, first match wins:
//! 1. `YOULAUNCHER_HOME` (non-empty), for scripts and tests;
//! 2. `data/` beside the executable when `portable.txt` sits beside it (portable version);
//! 3. the platform data folder (`%APPDATA%\YOUlauncher` on Windows).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub root: PathBuf,
    pub portable: bool,
}

impl Dirs {
    pub fn resolve() -> Result<Dirs> {
        let (root, portable) = if let Some(home) = std::env::var_os("YOULAUNCHER_HOME").filter(|h| !h.is_empty()) {
            (PathBuf::from(home), false)
        } else if let Some(dir) = portable_dir() {
            adopt_previous_portable(&dir);
            (dir, true)
        } else {
            (installed_root().context("Dossier de données de l'utilisateur introuvable")?, false)
        };
        std::fs::create_dir_all(&root)
            .with_context(|| format!("Impossible de créer le dossier de données {}", root.display()))?;
        Ok(Dirs { root, portable })
    }

    pub fn at(root: impl Into<PathBuf>) -> Dirs {
        Dirs { root: root.into(), portable: false }
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions().join(id)
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.jar"))
    }
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtimes")
    }
    pub fn natives(&self, version_id: &str) -> PathBuf {
        self.root.join("natives").join(version_id)
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }
}

/// The installed version's data folder (`%APPDATA%\YOUlauncher` on Windows), which a portable
/// copy on the same computer may reuse caches from.
pub fn installed_root() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join("YOUlauncher"))
}

/// A new portable version's first start: its `data\` has neither settings nor instances (only
/// the engine its zip brings). It takes over the data of the most recently used other portable
/// copy in the same folder (an earlier version extracted beside it): settings, accounts,
/// instances and their worlds. That copy is not changed. The other copy's engine builds stay
/// out (the new version brings its own), and so does its cache.
fn adopt_previous_portable(data: &Path) {
    if data.join("settings.json").exists() || data.join("instances").exists() {
        return;
    }
    let Some(here) = data.parent() else { return };
    let Some(folder) = here.parent() else { return };
    let used = |d: &Path| std::fs::metadata(d.join("settings.json")).and_then(|m| m.modified()).ok();
    let previous = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p != here && p.join("portable.txt").is_file())
        .map(|p| p.join("data"))
        .filter_map(|d| used(&d).map(|t| (t, d)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, d)| d);
    let Some(previous) = previous else { return };
    let skip = [previous.join("horizon").join("builds"), previous.join("cache")];
    if copy_except(&previous, data, &skip).is_ok() {
        let _ = std::fs::write(data.join("repris-de.txt"), previous.display().to_string());
    }
}

fn copy_except(from: &Path, to: &Path, skip: &[PathBuf]) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if skip.contains(&src) {
            continue;
        }
        if e.file_type()?.is_dir() {
            copy_except(&src, &dst, skip)?;
        } else if !dst.exists() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("portable.txt").is_file().then(|| dir.join("data"))
}

/// Opens a folder or file with the system's default handler.
pub fn reveal(path: &Path) -> Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path).ok();
    }
    open::that_detached(path).with_context(|| format!("Impossible d'ouvrir {}", path.display()))
}
