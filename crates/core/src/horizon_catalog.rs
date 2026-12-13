//! Horizon's mod catalogue in the launcher (1.0.2): the mods of Horizon's signed registry, as
//! the game last downloaded and verified it (`<instance>/horizon-home/mod-browser/v2`: its
//! `record.json` pins the index by SHA-256), and installing one into an instance's
//! `horizon-mods` folder, the file checked against the index's SHA-256.
//!
//! The launcher does not fetch the registry itself: checking its signature is the game's job
//! (`mod_registry::refresh_registry` in the engine). Until a Rust 26.3 instance has been played
//! once, there is no catalogue to show.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

use crate::instance::Instance;
use crate::paths::Dirs;
use crate::Core;

/// One mod of the catalogue, at its newest version.
#[derive(Debug, Clone)]
pub struct CatalogMod {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub authors: Vec<String>,
    pub downloads: u64,
    pub icon: Option<String>,
    pub version: String,
    pub game: String,
    pub file_name: String,
    url: String,
    size: u64,
    sha256: String,
}

/// The catalogue the game verified most recently, among the Rust 26.3 instances (`None`: no
/// instance has fetched it yet).
pub fn load(dirs: &Dirs, instances: &[Instance]) -> Result<Option<Vec<CatalogMod>>> {
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for inst in instances.iter().filter(|i| i.horizon_build().is_some()) {
        let record = inst.dir(dirs).join("horizon-home").join("mod-browser/v2/record.json");
        if let Ok(modified) = std::fs::metadata(&record).and_then(|m| m.modified()) {
            if newest.as_ref().is_none_or(|(t, _)| modified > *t) {
                newest = Some((modified, record));
            }
        }
    }
    let Some((_, record)) = newest else { return Ok(None) };
    let pin: serde_json::Value = serde_json::from_slice(&std::fs::read(&record)?).context("record.json illisible")?;
    let sha256 = pin["index"]["sha256"].as_str().context("record.json sans empreinte")?.to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("record.json : empreinte invalide");
    }
    let index_path = record.with_file_name(format!("index-{sha256}.json"));
    let bytes = std::fs::read(&index_path).with_context(|| format!("{} absent", index_path.display()))?;
    if hex::encode(Sha256::digest(&bytes)) != sha256 {
        bail!("Le catalogue Horizon enregistré ne correspond pas à son empreinte : relance le jeu pour le télécharger à nouveau.");
    }
    let index: serde_json::Value = serde_json::from_slice(&bytes).context("Catalogue Horizon illisible")?;
    Ok(Some(parse(&index)))
}

fn parse(index: &serde_json::Value) -> Vec<CatalogMod> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let mut mods: Vec<CatalogMod> = index["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| matches!(p["kind"].as_str(), Some("mod" | "native-mod")))
        .filter_map(|p| {
            let version = p["versions"].as_array()?.iter().max_by(|a, b| text(&a["published"]).cmp(&text(&b["published"])))?;
            let file = &version["file"];
            Some(CatalogMod {
                id: text(&p["id"]),
                name: text(&p["name"]),
                summary: text(&p["summary"]),
                authors: p["authors"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_owned)).collect(),
                downloads: p["downloads"].as_u64().unwrap_or(0),
                icon: p["icon"].as_str().map(str::to_owned).filter(|u| u.starts_with("https://")),
                version: text(&version["version"]),
                game: text(&version["game"]),
                file_name: text(&file["name"]),
                url: text(&file["url"]),
                size: file["size"].as_u64().unwrap_or(0),
                sha256: text(&file["sha256"]).to_ascii_lowercase(),
            })
        })
        .filter(|m| !m.id.is_empty() && m.url.starts_with("https://") && m.sha256.len() == 64)
        .collect();
    mods.sort_by(|a, b| b.downloads.cmp(&a.downloads).then_with(|| a.name.cmp(&b.name)));
    mods
}

/// A file name the folder can hold: no path, no separator.
fn safe_name(name: &str) -> Option<&str> {
    let ok = !name.is_empty() && name.ends_with(".hmod") && !name.contains(['/', '\\', ':']) && !name.starts_with('.');
    ok.then_some(name)
}

/// Whether `m` is already in the instance's `horizon-mods` folder (on or off).
pub fn is_installed(dirs: &Dirs, inst: &Instance, m: &CatalogMod) -> bool {
    let dir = crate::mods::horizon_mods_dir(dirs, inst);
    safe_name(&m.file_name).is_some_and(|n| dir.join(n).is_file() || dir.join(format!("{n}.disabled")).is_file())
}

/// Downloads `m` into the instance's `horizon-mods`, checked against the catalogue's SHA-256.
pub async fn install(core: &Core, inst: &Instance, m: &CatalogMod) -> Result<PathBuf> {
    let name = safe_name(&m.file_name).with_context(|| format!("Nom de fichier refusé : {}", m.file_name))?;
    let bytes = crate::http::get_bytes(&core.http, &m.url).await.with_context(|| format!("Téléchargement de {}", m.name))?;
    if m.size != 0 && bytes.len() as u64 != m.size {
        bail!("{} : taille inattendue ({} octets au lieu de {})", m.name, bytes.len(), m.size);
    }
    if hex::encode(Sha256::digest(&bytes)) != m.sha256 {
        bail!("{} : le fichier ne correspond pas à son empreinte dans le catalogue", m.name);
    }
    let dir = crate::mods::horizon_mods_dir(&core.dirs, inst);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    write_atomic(&path, &bytes)?;
    Ok(path)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("hmod.part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_of_each_mod() {
        let sha = "a".repeat(64);
        let index = serde_json::json!({"projects": [
            {"id": "map", "kind": "mod", "name": "Map", "summary": "A map", "downloads": 5, "versions": [
                {"version": "1.0", "published": "2026-01-01", "game": "26.3", "file": {"name": "map-1.0.hmod", "url": "https://x/map-1.0.hmod", "size": 3, "sha256": sha}},
                {"version": "1.1", "published": "2026-02-01", "game": "26.3", "file": {"name": "map-1.1.hmod", "url": "https://x/map-1.1.hmod", "size": 3, "sha256": sha}}
            ]},
            {"id": "pack", "kind": "resourcepack", "name": "Pack", "summary": "", "versions": []},
            {"id": "bad", "kind": "mod", "name": "Bad", "summary": "", "versions": [
                {"version": "1", "published": "", "game": "26.3", "file": {"name": "bad.hmod", "url": "http://x/bad.hmod", "size": 1, "sha256": sha}}
            ]}
        ]});
        let mods = parse(&index);
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].version, "1.1");
        assert_eq!(mods[0].file_name, "map-1.1.hmod");
        assert_eq!(safe_name("../x.hmod"), None);
        assert_eq!(safe_name("x.hmod"), Some("x.hmod"));
    }
}
