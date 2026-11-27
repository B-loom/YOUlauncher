//! Game assets (sounds, languages, textures outside the jar): an index per asset version and
//! content-addressed objects shared by every instance, from resources.download.minecraft.net.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::download::FileSpec;
use crate::paths::Dirs;
use crate::util;

pub const OBJECTS_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    /// Pre-1.7.3 versions read assets by name from `assets/virtual/<id>`.
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    /// Pre-1.6 versions read them from `<game dir>/resources`.
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetObject {
    fn rel(&self) -> String {
        format!("{}/{}", &self.hash[..2], self.hash)
    }
}

pub fn index_path(dirs: &Dirs, id: &str) -> PathBuf {
    dirs.assets().join("indexes").join(format!("{id}.json"))
}

pub fn read_index(dirs: &Dirs, id: &str) -> Result<AssetIndex> {
    util::read_json(&index_path(dirs, id))?.with_context(|| format!("Index des ressources {id} absent"))
}

/// The object files an index lists.
pub fn object_files(dirs: &Dirs, index: &AssetIndex) -> Result<Vec<FileSpec>> {
    let objects = dirs.assets().join("objects");
    index
        .objects
        .values()
        .filter(|o| o.hash.len() == 40 && o.hash.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|o| {
            let rel = o.rel();
            Ok(FileSpec::new(
                format!("{OBJECTS_URL}/{rel}"),
                util::safe_join(&objects, &rel)?,
                Some(o.hash.clone()),
                Some(o.size),
            ))
        })
        .collect()
}

/// Copies objects by name where old versions look for them. Returns the folder to pass as
/// `${game_assets}` (and as `${assets_root}` for virtual indexes).
pub fn prepare_legacy(dirs: &Dirs, id: &str, index: &AssetIndex, game_dir: &Path) -> Result<Option<PathBuf>> {
    let target = if index.map_to_resources {
        game_dir.join("resources")
    } else if index.is_virtual {
        dirs.assets().join("virtual").join(id)
    } else {
        return Ok(None);
    };
    let objects = dirs.assets().join("objects");
    for (name, object) in &index.objects {
        let dest = util::safe_join(&target, name)?;
        if dest.metadata().map(|m| m.len() == object.size).unwrap_or(false) {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let src = objects.join(object.rel());
        std::fs::copy(&src, &dest).with_context(|| format!("Copie de la ressource {name}"))?;
    }
    Ok(Some(target))
}
