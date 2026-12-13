//! Modrinth modpacks (`.mrpack`): a zip with `modrinth.index.json` (files to download, each
//! with hashes) and `overrides/` copied into the game folder. Import creates an instance;
//! export writes an instance back as a modpack.

use std::io::{Read, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::download::{self, FileSpec, Verify};
use crate::instance::{self, Instance, Loader};
use crate::jobs::Job;
use crate::loaders::LoaderKind;
use crate::{install, mods, modrinth, util, Core};

/// Hosts the format allows files to come from.
const ALLOWED_HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub format_version: u32,
    pub game: String,
    pub version_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub files: Vec<IndexFile>,
    pub dependencies: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexFile {
    pub path: String,
    pub hashes: std::collections::HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Env>,
    pub downloads: Vec<String>,
    pub file_size: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Env {
    pub client: String,
    pub server: String,
}

pub fn read_index(archive: &Path) -> Result<Index> {
    let file = std::fs::File::open(archive).with_context(|| format!("Fichier introuvable : {}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file).context("Ce fichier n'est pas un modpack .mrpack valide")?;
    let entry = zip.by_name("modrinth.index.json").context("modrinth.index.json absent : ce n'est pas un modpack Modrinth")?;
    let mut text = String::new();
    entry.take(16 << 20).read_to_string(&mut text)?;
    let index: Index = serde_json::from_str(&text).context("modrinth.index.json invalide")?;
    if index.game != "minecraft" || index.format_version != 1 {
        bail!("Format de modpack non pris en charge ({} v{})", index.game, index.format_version);
    }
    Ok(index)
}

fn loader_of(index: &Index) -> Result<Option<Loader>> {
    let d = &index.dependencies;
    if let Some(v) = d.get("fabric-loader") {
        return Ok(Some(Loader { kind: LoaderKind::Fabric, version: v.clone() }));
    }
    if let Some(v) = d.get("quilt-loader") {
        return Ok(Some(Loader { kind: LoaderKind::Quilt, version: v.clone() }));
    }
    if d.contains_key("forge") || d.contains_key("neoforge") {
        bail!("Ce modpack utilise Forge/NeoForge, pas encore pris en charge par YOUlauncher (prévu en 0.2).");
    }
    Ok(None)
}

/// Creates an instance from a `.mrpack` and installs everything it needs.
pub async fn import(core: &Core, job: &Job, archive: &Path) -> Result<Instance> {
    let index = read_index(archive)?;
    let minecraft = index.dependencies.get("minecraft").context("Le modpack n'indique pas sa version de Minecraft")?.clone();
    let loader = loader_of(&index)?;
    let mut files = Vec::new();
    for f in &index.files {
        if f.env.as_ref().is_some_and(|e| e.client == "unsupported") {
            continue;
        }
        let url = f
            .downloads
            .iter()
            .find(|u| u.starts_with("https://") && ALLOWED_HOSTS.contains(&crate::http::host(u)))
            .with_context(|| format!("Source non autorisée pour {}", f.path))?;
        let sha1 = f.hashes.get("sha1").with_context(|| format!("Empreinte SHA-1 absente pour {}", f.path))?;
        files.push((f.path.clone(), url.clone(), sha1.clone(), f.file_size));
    }
    let inst = instance::create(&core.dirs, Instance::new(&index.name, &minecraft, loader))?;
    let result = async {
        let game = inst.game_dir(&core.dirs);
        let specs = files
            .into_iter()
            .map(|(path, url, sha1, size)| Ok(FileSpec::new(url, util::safe_join(&game, &path)?, Some(sha1), Some(size))))
            .collect::<Result<Vec<_>>>()?;
        job.set_stage("Fichiers du modpack…");
        download::fetch_all(&core.http, job, specs, core.settings().parallel_downloads, Verify::Full).await?;
        job.set_stage("Configuration du modpack…");
        let archive = archive.to_path_buf();
        let game2 = game.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            util::extract_zip(&archive, &game2, Some("overrides/"))?;
            util::extract_zip(&archive, &game2, Some("client-overrides/"))?;
            Ok(())
        })
        .await??;
        install::prepare(core, job, &inst, Verify::Size).await?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        std::fs::remove_dir_all(inst.dir(&core.dirs)).ok();
        return Err(e);
    }
    Ok(inst)
}

/// Downloads a modpack version from Modrinth, then imports it.
pub async fn install_from_modrinth(core: &Core, job: &Job, project_id: &str) -> Result<Instance> {
    let versions = modrinth::versions(core, project_id, &[], None).await?;
    let v = versions
        .iter()
        .find(|v| v.version_type == "release" && v.loaders.iter().any(|l| l == "fabric" || l == "quilt" || l == "minecraft"))
        .or_else(|| versions.iter().find(|v| v.loaders.iter().any(|l| l == "fabric" || l == "quilt")))
        .context("Aucune version de ce modpack n'utilise Fabric ou Quilt (Forge/NeoForge prévus en 0.2)")?;
    let file = v.primary_file().context("Version de modpack sans fichier")?;
    let path = core.dirs.cache().join("modpacks").join(util::slug(&file.filename));
    job.set_stage(format!("Téléchargement de {}…", file.filename));
    let spec = FileSpec::new(file.url.clone(), path.clone(), file.hashes.get("sha1").cloned(), Some(file.size));
    download::fetch_all(&core.http, job, vec![spec], 1, Verify::Full).await?;
    let inst = import(core, job, &path).await;
    std::fs::remove_file(&path).ok();
    inst
}

/// Folders of the game folder that belong to a modpack.
const EXPORTED: [&str; 7] = ["config", "resourcepacks", "shaderpacks", "kubejs", "defaultconfigs", "options.txt", "servers.dat"];

#[derive(Debug)]
pub struct ExportReport {
    /// Mods referenced by Modrinth download link.
    pub linked: usize,
    /// Mods copied into the archive (not found on Modrinth).
    pub embedded: usize,
}

/// Writes an instance as a `.mrpack`.
pub async fn export(core: &Core, inst: &Instance, archive: &Path, version: &str) -> Result<ExportReport> {
    let installed = mods::list(&core.dirs, inst);
    let mut files = Vec::new();
    let mut embedded = Vec::new();
    for m in installed.iter().filter(|m| m.enabled) {
        let linked = match &m.meta {
            Some(meta) => modrinth::version(core, &meta.version_id)
                .await
                .ok()
                .and_then(|v| v.files.into_iter().find(|f| f.filename == m.file_name)),
            None => None,
        };
        match linked {
            Some(f) if f.hashes.contains_key("sha1") && f.hashes.contains_key("sha512") => files.push(IndexFile {
                path: format!("mods/{}", m.file_name),
                hashes: f.hashes,
                env: None,
                downloads: vec![f.url],
                file_size: f.size,
            }),
            _ => embedded.push(m.path.clone()),
        }
    }
    let mut dependencies = std::collections::HashMap::from([("minecraft".to_string(), inst.minecraft.clone())]);
    if let Some(l) = &inst.loader {
        let key = match l.kind {
            LoaderKind::Fabric => "fabric-loader",
            LoaderKind::Quilt => "quilt-loader",
        };
        dependencies.insert(key.into(), l.version.clone());
    }
    let index = Index {
        format_version: 1,
        game: "minecraft".into(),
        version_id: version.to_string(),
        name: inst.name.clone(),
        summary: None,
        files,
        dependencies,
    };
    let report = ExportReport { linked: index.files.len(), embedded: embedded.len() };
    let game = inst.game_dir(&core.dirs);
    let archive = archive.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let tmp = archive.with_extension("mrpack.tmp");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("modrinth.index.json", options)?;
        zip.write_all(&serde_json::to_vec_pretty(&index)?)?;
        for jar in &embedded {
            let name = jar.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            zip.start_file(format!("overrides/mods/{name}"), options)?;
            std::io::copy(&mut std::fs::File::open(jar)?, &mut zip)?;
        }
        for item in EXPORTED {
            let p = game.join(item);
            if p.is_dir() {
                util::add_dir_to_zip(&mut zip, &p, &format!("overrides/{item}"))?;
            } else if p.is_file() {
                zip.start_file(format!("overrides/{item}"), options)?;
                std::io::copy(&mut std::fs::File::open(&p)?, &mut zip)?;
            }
        }
        zip.finish()?;
        std::fs::rename(&tmp, &archive)?;
        Ok(())
    })
    .await??;
    Ok(report)
}
