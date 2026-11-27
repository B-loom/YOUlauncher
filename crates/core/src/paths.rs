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
            (dir, true)
        } else {
            let base = dirs::data_dir().context("Dossier de données de l'utilisateur introuvable")?;
            (base.join("YOUlauncher"), false)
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
