//! Mojang's version manifest: every Java Edition version ever published, from piston-meta.
//! A copy is cached so the Versions page still lists versions without a connection.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::{http, util, Core};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<ManifestVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub release_time: String,
    pub sha1: String,
    #[serde(default)]
    pub compliance_level: u32,
}

impl ManifestVersion {
    /// "Release", "Snapshot", "Bêta historique", "Alpha historique".
    pub fn kind_label(&self) -> &'static str {
        kind_label(&self.kind)
    }
    pub fn is_historical(&self) -> bool {
        matches!(self.kind.as_str(), "old_beta" | "old_alpha")
    }
    /// "2024-06-13".
    pub fn date(&self) -> &str {
        self.release_time.get(..10).unwrap_or(&self.release_time)
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "release" => "Release",
        "snapshot" => "Snapshot",
        "old_beta" => "Bêta historique",
        "old_alpha" => "Alpha historique",
        _ => "Autre",
    }
}

impl Manifest {
    pub fn find(&self, id: &str) -> Option<&ManifestVersion> {
        self.versions.iter().find(|v| v.id == id)
    }
}

/// The manifest from Mojang, falling back to the cached copy when offline.
/// The flag says whether it came from the cache.
pub async fn load(core: &Core) -> Result<(Manifest, bool)> {
    let cache = core.dirs.cache().join("version_manifest_v2.json");
    match http::get_json::<Manifest>(&core.http, MANIFEST_URL).await {
        Ok(m) => {
            util::write_json(&cache, &m).ok();
            Ok((m, false))
        }
        Err(e) => match util::read_json::<Manifest>(&cache) {
            Ok(Some(m)) => Ok((m, true)),
            _ => Err(e).context("Liste des versions indisponible (pas de connexion et aucune copie locale)"),
        },
    }
}

/// Versions installed in the data folder (a version file and, for vanilla, its jar).
pub fn installed(core: &Core) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(core.dirs.versions()) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| core.dirs.version_json(id).is_file())
        .collect()
}
