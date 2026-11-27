//! Modrinth API v2 (api.modrinth.com): search, versions, dependencies and update checks.
//! CurseForge is not integrated: its API requires a private key issued per application under
//! terms that forbid shipping it in an open client; see docs/architecture.md.

use std::collections::HashMap;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::{http, Core};

pub const API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectType {
    Mod,
    Modpack,
    ResourcePack,
    Shader,
}

impl ProjectType {
    fn facet(self) -> &'static str {
        match self {
            ProjectType::Mod => "mod",
            ProjectType::Modpack => "modpack",
            ProjectType::ResourcePack => "resourcepack",
            ProjectType::Shader => "shader",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    pub total_hits: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub client_side: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub date_published: String,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or(self.files.first())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub size: u64,
    pub hashes: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub description: String,
}

pub struct Query<'a> {
    pub text: &'a str,
    pub kind: ProjectType,
    pub game_version: Option<&'a str>,
    /// Any of these loaders (Quilt also runs Fabric mods).
    pub loaders: &'a [&'a str],
    pub offset: u32,
}

pub async fn search(core: &Core, q: &Query<'_>) -> Result<SearchResult> {
    let mut facets = vec![vec![format!("project_type:{}", q.kind.facet())]];
    if let Some(v) = q.game_version {
        facets.push(vec![format!("versions:{v}")]);
    }
    if !q.loaders.is_empty() {
        facets.push(q.loaders.iter().map(|l| format!("categories:{l}")).collect());
    }
    let facets = serde_json::to_string(&facets)?;
    let url = format!(
        "{API}/search?query={}&facets={}&limit=20&offset={}&index=relevance",
        urlencoding::encode(q.text),
        urlencoding::encode(&facets),
        q.offset
    );
    http::get_json(&core.http, &url).await.context("Recherche Modrinth indisponible")
}

/// Versions of a project compatible with a loader and a game version, newest first.
pub async fn versions(core: &Core, project: &str, loaders: &[&str], game_version: Option<&str>) -> Result<Vec<Version>> {
    let mut url = format!("{API}/project/{}/version?", urlencoding::encode(project));
    if !loaders.is_empty() {
        url.push_str(&format!("loaders={}&", urlencoding::encode(&serde_json::to_string(loaders)?)));
    }
    if let Some(g) = game_version {
        url.push_str(&format!("game_versions={}", urlencoding::encode(&format!("[\"{g}\"]"))));
    }
    http::get_json(&core.http, &url).await.context("Versions Modrinth indisponibles")
}

pub async fn version(core: &Core, id: &str) -> Result<Version> {
    http::get_json(&core.http, &format!("{API}/version/{}", urlencoding::encode(id))).await
}

pub async fn projects(core: &Core, ids: &[String]) -> Result<Vec<Project>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(ids)?;
    http::get_json(&core.http, &format!("{API}/projects?ids={}", urlencoding::encode(&ids))).await
}

/// The latest compatible version for each installed file, by SHA-1.
pub async fn updates(core: &Core, sha1s: &[String], loaders: &[&str], game_version: &str) -> Result<HashMap<String, Version>> {
    if sha1s.is_empty() {
        return Ok(HashMap::new());
    }
    let body = serde_json::json!({
        "hashes": sha1s,
        "algorithm": "sha1",
        "loaders": loaders,
        "game_versions": [game_version],
    });
    let resp = core
        .http
        .post(format!("{API}/version_files/update"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .context("VÃ©rification des mises Ã  jour Modrinth impossible")?;
    if !resp.status().is_success() {
        anyhow::bail!("Modrinth a rÃ©pondu {}", resp.status());
    }
    Ok(resp.json().await?)
}

/// Which installed files Modrinth knows (SHA-1 to version).
pub async fn identify(core: &Core, sha1s: &[String]) -> Result<HashMap<String, Version>> {
    if sha1s.is_empty() {
        return Ok(HashMap::new());
    }
    let body = serde_json::json!({ "hashes": sha1s, "algorithm": "sha1" });
    let resp = core
        .http
        .post(format!("{API}/version_files"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .context("Modrinth indisponible")?;
    if !resp.status().is_success() {
        anyhow::bail!("Modrinth a rÃ©pondu {}", resp.status());
    }
    Ok(resp.json().await?)
}
