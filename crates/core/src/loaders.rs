//! Fabric and Quilt. Both publish, for each Minecraft version and loader version, a ready
//! version JSON that inherits from vanilla; installing a loader is saving that profile.
//!
//! Forge and NeoForge are added by their own installer, in the official launcher's folder only
//! (`crate::official`).

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::{http, util, Core};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoaderKind {
    Fabric,
    Quilt,
}

impl LoaderKind {
    pub const ALL: [LoaderKind; 2] = [LoaderKind::Fabric, LoaderKind::Quilt];

    pub fn label(self) -> &'static str {
        match self {
            LoaderKind::Fabric => "Fabric",
            LoaderKind::Quilt => "Quilt",
        }
    }
    /// The loader name Modrinth uses.
    pub fn modrinth(self) -> &'static str {
        match self {
            LoaderKind::Fabric => "fabric",
            LoaderKind::Quilt => "quilt",
        }
    }
    fn meta(self) -> &'static str {
        match self {
            LoaderKind::Fabric => "https://meta.fabricmc.net/v2",
            LoaderKind::Quilt => "https://meta.quiltmc.org/v3",
        }
    }
    pub fn version_id(self, loader: &str, minecraft: &str) -> String {
        match self {
            LoaderKind::Fabric => format!("fabric-loader-{loader}-{minecraft}"),
            LoaderKind::Quilt => format!("quilt-loader-{loader}-{minecraft}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

#[derive(Deserialize)]
struct LoaderEntry {
    loader: LoaderInfo,
}
#[derive(Deserialize)]
struct LoaderInfo {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}
#[derive(Deserialize)]
struct GameEntry {
    version: String,
}

/// Loader versions available for a Minecraft version, newest first.
pub async fn versions(core: &Core, kind: LoaderKind, minecraft: &str) -> Result<Vec<LoaderVersion>> {
    let url = format!("{}/versions/loader/{}", kind.meta(), urlencoding::encode(minecraft));
    let entries: Vec<LoaderEntry> = http::get_json(&core.http, &url)
        .await
        .with_context(|| format!("Versions de {} indisponibles", kind.label()))?;
    Ok(entries
        .into_iter()
        .map(|e| LoaderVersion {
            stable: e.loader.stable.unwrap_or(!e.loader.version.contains('-')),
            version: e.loader.version,
        })
        .collect())
}

/// Minecraft versions the loader supports.
pub async fn games(core: &Core, kind: LoaderKind) -> Result<Vec<String>> {
    let url = format!("{}/versions/game", kind.meta());
    let entries: Vec<GameEntry> = http::get_json(&core.http, &url).await?;
    Ok(entries.into_iter().map(|g| g.version).collect())
}

/// The loader's profile for `minecraft`, checked to build on it, with its version id.
pub async fn profile(core: &Core, kind: LoaderKind, minecraft: &str, loader: &str) -> Result<(String, serde_json::Value)> {
    let id = kind.version_id(loader, minecraft);
    let url = format!(
        "{}/versions/loader/{}/{}/profile/json",
        kind.meta(),
        urlencoding::encode(minecraft),
        urlencoding::encode(loader)
    );
    let mut profile: serde_json::Value = http::get_json(&core.http, &url)
        .await
        .with_context(|| format!("Profil {} {loader} indisponible pour {minecraft}", kind.label()))?;
    let Some(obj) = profile.as_object_mut() else {
        bail!("Profil {} invalide", kind.label());
    };
    if obj.get("inheritsFrom").and_then(|v| v.as_str()) != Some(minecraft) {
        bail!("Profil {} inattendu (il ne s'appuie pas sur {minecraft})", kind.label());
    }
    obj.insert("id".into(), id.clone().into());
    Ok((id, profile))
}

/// Saves the loader's profile as `versions/<id>/<id>.json`.
pub async fn install_profile(core: &Core, kind: LoaderKind, minecraft: &str, loader: &str) -> Result<String> {
    let (id, profile) = profile(core, kind, minecraft, loader).await?;
    util::write_json(&core.dirs.version_json(&id), &profile)?;
    Ok(id)
}
