//! Installing a version: its JSON, client jar, libraries, assets and logging configuration,
//! then the loader profile and the right Java. Every file comes from Mojang (or the loader's
//! own Maven) and is checked against the hash the source publishes.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};

use crate::download::{self, FileSpec, Verify};
use crate::instance::Instance;
use crate::jobs::Job;
use crate::version::VersionJson;
use crate::{assets, java, loaders, manifest, util, Core};

/// A version ready to start.
pub struct Prepared {
    pub version: VersionJson,
    pub java: PathBuf,
}

/// Installs a vanilla version's own files (not its libraries, see [`prepare`]).
pub async fn install_vanilla(core: &Core, job: &Job, id: &str, verify: Verify) -> Result<VersionJson> {
    let dirs = &core.dirs;
    let parallel = core.settings().parallel_downloads;
    let json_path = dirs.version_json(id);
    if !json_path.is_file() || verify == Verify::Full {
        job.set_stage(format!("Métadonnées de {id}…"));
        let (manifest, _) = manifest::load(core).await?;
        let entry = manifest
            .find(id)
            .with_context(|| format!("La version {id} n'existe pas dans le manifeste officiel"))?;
        let spec = FileSpec::new(entry.url.clone(), json_path.clone(), Some(entry.sha1.clone()), None);
        download::fetch_all(&core.http, job, vec![spec], 1, verify).await?;
    }
    let v = VersionJson::read(&json_path)?;
    let mut files = Vec::new();
    match v.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        Some(client) => files.push(FileSpec::new(client.url.clone(), dirs.version_jar(id), client.sha1.clone(), client.size)),
        None => bail!("La version {id} ne fournit pas de client"),
    }
    if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let path = util::safe_join(&dirs.assets().join("log_configs"), &log.file.id)?;
        files.push(FileSpec::new(log.file.url.clone(), path, log.file.sha1.clone(), log.file.size));
    }
    if let Some(index) = &v.asset_index {
        let path = assets::index_path(dirs, &util::slug(&index.id));
        files.push(FileSpec::new(index.url.clone(), path, index.sha1.clone(), index.size));
    }
    job.set_stage(format!("Jeu {id}…"));
    download::fetch_all(&core.http, job, files, parallel, verify).await?;
    if v.asset_index.is_some() {
        job.set_stage("Ressources du jeu (sons, langues)…");
        let index = assets::read_index(dirs, &util::slug(&v.asset_id()))?;
        let objects = assets::object_files(dirs, &index)?;
        download::fetch_all(&core.http, job, objects, parallel, verify).await?;
    }
    Ok(v)
}

/// Everything a version id needs (inherited versions, libraries, Java), installed and checked.
pub async fn prepare(core: &Core, job: &Job, inst: &Instance, verify: Verify) -> Result<Prepared> {
    install_vanilla(core, job, &inst.minecraft, verify).await?;
    if let Some(loader) = &inst.loader {
        let id = loader.kind.version_id(&loader.version, &inst.minecraft);
        if !core.dirs.version_json(&id).is_file() || verify == Verify::Full {
            job.set_stage(format!("{} {}…", loader.kind.label(), loader.version));
            loaders::install_profile(core, loader.kind, &inst.minecraft, &loader.version).await?;
        }
    }
    let version = VersionJson::load_resolved(&core.dirs, &inst.version_id())?;
    job.set_stage("Bibliothèques…");
    let libs = version.resolve_libraries(&core.dirs)?;
    let parallel = core.settings().parallel_downloads;
    download::fetch_all(&core.http, job, libs.all_files(), parallel, verify).await?;
    job.set_stage("Java…");
    let java = java::ensure(core, job, inst.java_path.as_deref(), version.java_major(), &version.java_component()).await?;
    Ok(Prepared { version, java })
}

/// Moves a version's folder to the recycle bin. Shared libraries and assets stay: other
/// versions use them.
pub fn delete_version(core: &Core, id: &str) -> Result<()> {
    let users: Vec<String> = crate::instance::list(&core.dirs)
        .into_iter()
        .filter(|i| i.minecraft == id || i.version_id() == id)
        .map(|i| i.name)
        .collect();
    if !users.is_empty() {
        bail!("Version utilisée par : {}. Supprime ou modifie ces instances d'abord.", users.join(", "));
    }
    util::to_trash(&core.dirs.version_dir(id))
}
