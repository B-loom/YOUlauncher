//! YOUlauncher's Rust engine: Minecraft: Java Edition 26.3 rewritten in Rust, a modified Horizon
//! (LGPL-3.0, horizon-rust/horizon; sources in `engine/`). The game runs as a native program, no
//! JVM while playing. Builds of Horizon itself work too. YOUlauncher talks to it only through
//! Horizon's documented Launch API (docs/api/launch.md of Horizon):
//!
//! - a **build** is a folder with `horizon-client`, `horizon-prepare`, `research-lock.json` and
//!   `exporters/`: a GitHub release (SHA-256 checked against `SHA256SUMS`) or a folder built from
//!   Horizon's sources and imported;
//! - **preparing** turns the player's own Minecraft 26.3 files into the resources the game reads
//!   (`horizon-prepare --prepare --output … --complete --progress json`). Mojang's data generator
//!   runs once, on Java, for this step only;
//! - **playing** starts `horizon-client --resources … --game-dir …` with the Microsoft session on
//!   standard input, or, for an offline profile on a developer build, Horizon's own account-free
//!   `--developer-single-player` mode (single player only).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::AsyncBufReadExt;

use crate::accounts::Session;
use crate::download::{self, FileSpec, Verify};
use crate::instance::Instance;
use crate::jobs::{Cancelled, Job};
use crate::launch::{self, RunningGame, Spawn};
use crate::version::VersionJson;
use crate::{http, install, java, util, Core};

pub const DEFAULT_REPO: &str = "horizon-rust/horizon";
const ASSET: &str = "horizon-windows-x64.zip";
const SUMS: &str = "SHA256SUMS";
const META: &str = "youlauncher-build.json";

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// The game program of a build: YOUlauncher's engine names it `youlauncher-game`, Horizon's own
/// releases `horizon-client`.
fn game_exe(dir: &Path) -> PathBuf {
    first_existing(dir, "youlauncher-game", "horizon-client")
}

/// The preparer: `youlauncher-prepare`, or `horizon-prepare` in Horizon's releases.
fn prepare_exe(dir: &Path) -> PathBuf {
    first_existing(dir, "youlauncher-prepare", "horizon-prepare")
}

fn first_existing(dir: &Path, ours: &str, upstream: &str) -> PathBuf {
    let p = dir.join(exe(ours));
    if p.is_file() {
        p
    } else {
        dir.join(exe(upstream))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// Built from Horizon's sources and imported: a developer build.
    Local { commit: Option<String> },
    /// A release from GitHub, checked against its SHA256SUMS.
    Release { tag: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Build {
    #[serde(skip)]
    pub id: String,
    /// The Minecraft version it rewrites (26.3).
    pub minecraft: String,
    /// The Java its preparer needs to run Mojang's data generator.
    pub java_major: u32,
    pub origin: Origin,
    pub installed_at: i64,
}

impl Build {
    pub fn dir(&self, core: &Core) -> PathBuf {
        builds_dir(core).join(&self.id)
    }
    pub fn label(&self) -> String {
        match &self.origin {
            Origin::Local { commit: Some(c) } => format!("Moteur Rust YOUlauncher ({c})"),
            Origin::Local { commit: None } => "Moteur Rust YOUlauncher".into(),
            Origin::Release { tag } => format!("Moteur 26.3 {tag}"),
        }
    }
    /// Developer builds may run Horizon's account-free single player.
    pub fn is_developer(&self) -> bool {
        matches!(self.origin, Origin::Local { .. })
    }
}

pub fn builds_dir(core: &Core) -> PathBuf {
    core.dirs.root.join("horizon").join("builds")
}

pub fn resources_dir(core: &Core, build: &Build) -> PathBuf {
    core.dirs.root.join("horizon").join("resources").join(&build.id)
}

pub fn list(core: &Core) -> Vec<Build> {
    let Ok(rd) = std::fs::read_dir(builds_dir(core)) else { return Vec::new() };
    let mut out: Vec<Build> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|id| load(core, &id).ok())
        .collect();
    out.sort_by(|a, b| b.installed_at.cmp(&a.installed_at));
    out
}

pub fn load(core: &Core, id: &str) -> Result<Build> {
    let dir = builds_dir(core).join(id);
    let mut b: Build = util::read_json(&dir.join(META))?.with_context(|| format!("Build du moteur introuvable : {id}"))?;
    b.id = id.to_string();
    Ok(b)
}

/// Runs one of the build's programs and returns its standard output (no console window).
fn run_capture(program: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args).current_dir(program.parent().unwrap_or(Path::new(".")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().with_context(|| format!("Impossible de démarrer {}", program.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("{} a échoué : {}", program.display(), err.lines().last().unwrap_or("").trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The preparer's pins: the Minecraft version and Java major it needs.
fn preparer_pins(dir: &Path) -> Result<(String, u32)> {
    let text = run_capture(&prepare_exe(dir), &["--launch-api"])?;
    let v: serde_json::Value = serde_json::from_str(text.trim()).context("Réponse --launch-api de horizon-prepare illisible")?;
    let minecraft = match &v["minecraft"] {
        serde_json::Value::String(s) => s.clone(),
        other => other["version"].as_str().or_else(|| other["id"].as_str()).unwrap_or_default().to_string(),
    };
    let java_major = v["java_major"].as_u64().unwrap_or(25) as u32;
    if minecraft.is_empty() {
        bail!("horizon-prepare n'indique pas la version de Minecraft qu'il prépare");
    }
    Ok((minecraft, java_major))
}

/// The options the game promises to accept (`horizon-client --launch-api`).
fn client_options(dir: &Path) -> Result<Vec<String>> {
    let text = run_capture(&game_exe(dir), &["--launch-api"])?;
    let v: serde_json::Value = serde_json::from_str(text.trim()).context("Réponse --launch-api de horizon-client illisible")?;
    Ok(v["options"].as_array().into_iter().flatten().filter_map(|o| o["name"].as_str().map(str::to_string)).collect())
}

/// Checks that a folder is a Horizon game build.
pub fn validate(dir: &Path) -> Result<()> {
    for (p, what) in [(game_exe(dir), "le jeu (youlauncher-game)"), (prepare_exe(dir), "le préparateur (youlauncher-prepare)")] {
        if !p.is_file() {
            bail!("Ce dossier n'est pas un moteur Rust : {what} manquant");
        }
    }
    for f in ["research-lock.json", "exporters/manifest.json"] {
        if !dir.join(f).is_file() {
            bail!("Ce dossier n'est pas un moteur Rust : {f} manquant");
        }
    }
    Ok(())
}

/// Copies a Horizon game folder (from Horizon's sources, or an extracted release) into
/// YOUlauncher's builds.
pub fn import_folder(core: &Core, src: &Path, origin: Option<Origin>) -> Result<Build> {
    validate(src)?;
    let (minecraft, java_major) = preparer_pins(src)?;
    let origin = origin.unwrap_or_else(|| {
        let commit = util::read_json::<serde_json::Value>(&src.join("horizon-build.json"))
            .ok()
            .flatten()
            .and_then(|v| v["commit"].as_str().map(str::to_string));
        Origin::Local { commit }
    });
    let base = match &origin {
        Origin::Local { commit } => format!("youlauncher-engine-{}", commit.as_deref().unwrap_or("local")),
        Origin::Release { tag } => tag.clone(),
    };
    std::fs::create_dir_all(builds_dir(core))?;
    let dir = util::unique_dir(&builds_dir(core), &util::slug(&base));
    util::copy_dir(src, &dir)?;
    let mut build = Build { id: String::new(), minecraft, java_major, origin, installed_at: util::now_unix() };
    util::write_json(&dir.join(META), &build)?;
    build.id = dir.file_name().expect("named dir").to_string_lossy().into_owned();
    Ok(build)
}

/// `src` in place of `old`'s files, in `old`'s folder (same id), installed now.
fn replace_folder(core: &Core, src: &Path, old: &Build) -> Result<Build> {
    validate(src)?;
    let (minecraft, java_major) = preparer_pins(src)?;
    let dir = builds_dir(core).join(&old.id);
    std::fs::remove_dir_all(&dir)?;
    util::copy_dir(src, &dir)?;
    let mut build = Build { id: String::new(), minecraft, java_major, origin: old.origin.clone(), installed_at: util::now_unix() };
    util::write_json(&dir.join(META), &build)?;
    build.id = old.id.clone();
    Ok(build)
}

/// The engine shipped with YOUlauncher (1.0.2): `engine\<build>` beside the executable (the
/// installer puts it there). Installed into the data folder at start when that commit isn't
/// there yet, whatever the data folder (`%APPDATA%`, portable, `YOULAUNCHER_HOME`), then the
/// Rust 26.3 instances on an older YOUlauncher engine move to it. The bundled copy is removed
/// once installed (it is 240 MB); the next installer brings the next one. `None`: nothing to do.
pub fn install_bundled(core: &Core) -> Result<Option<Build>> {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("engine"))) else {
        return Ok(None);
    };
    let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(None) };
    let bundled: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| validate(p).is_ok()).collect();
    let mut newest = None;
    for src in bundled {
        let stamp = |dir: &Path| {
            let v = util::read_json::<serde_json::Value>(&dir.join("horizon-build.json")).ok().flatten();
            let field = |k: &str| v.as_ref().and_then(|v| v[k].as_str().map(str::to_string));
            (field("commit"), field("built"))
        };
        let (commit, built) = stamp(&src);
        // The same commit built again (changes not committed yet) is another engine: the time it
        // was built tells them apart, or the data folder would keep running the first one. It
        // replaces that build in its own folder (the newest of that commit): same id, so the
        // instances and the prepared resources stay (`prepared_dir` checks them with the new
        // engine's preparer), instead of a second 240 MB copy beside it.
        let same = list(core)
            .into_iter()
            .find(|b| matches!(&b.origin, Origin::Local { commit: c } if c.is_some() && *c == commit));
        match same {
            Some(b) if stamp(&builds_dir(core).join(&b.id)).1 == built => {},
            Some(b) => newest = Some(match replace_folder(core, &src, &b) {
                Ok(build) => build,
                // Its files in use (the game still open): a new folder, as before.
                Err(_) => import_folder(core, &src, None)?,
            }),
            None => newest = Some(import_folder(core, &src, None)?),
        }
        std::fs::remove_dir_all(&src).ok();
    }
    let Some(build) = newest else { return Ok(None) };
    // Older YOUlauncher engines' instances take the new one (a release a player chose stays), and
    // so do those whose engine is gone: a new portable copy takes the worlds and settings of the
    // previous one but not its engines (`paths::adopt_previous_portable`).
    for mut inst in crate::instance::list(&core.dirs) {
        let Some(id) = inst.horizon_build() else { continue };
        let take = match load(core, id) {
            Ok(old) => old.id != build.id && old.is_developer() && old.installed_at < build.installed_at,
            Err(_) => true,
        };
        if take {
            inst.engine = crate::instance::Engine::Horizon { build: build.id.clone() };
            crate::instance::save(&core.dirs, &inst)?;
        }
    }
    Ok(Some(build))
}

pub fn delete(core: &Core, id: &str) -> Result<()> {
    let users: Vec<String> = crate::instance::list(&core.dirs)
        .into_iter()
        .filter(|i| i.horizon_build() == Some(id))
        .map(|i| i.name)
        .collect();
    if !users.is_empty() {
        bail!("Build utilisé par : {}", users.join(", "));
    }
    util::to_trash(&builds_dir(core).join(id))?;
    util::to_trash(&core.dirs.root.join("horizon").join("resources").join(id))
}

// ---- GitHub releases --------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub published: String,
    pub prerelease: bool,
    asset_url: String,
    asset_size: u64,
    sums_url: String,
}

/// Game builds published on GitHub for Windows x64.
pub async fn releases(core: &Core, repo: &str) -> Result<Vec<Release>> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        bail!("Les builds publiés du moteur ne sont gérés que pour Windows x64 dans cette version");
    }
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=40");
    let resp = core
        .http
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .context("GitHub injoignable")?;
    match resp.status().as_u16() {
        200 => {}
        404 => bail!("Le dépôt GitHub {repo} est introuvable (supprimé ou devenu privé) : aucun build publié n'est disponible. Importe un build compilé depuis les sources."),
        403 | 429 => bail!("GitHub limite les requêtes : réessaie dans une heure."),
        s => bail!("GitHub a répondu {s}"),
    }
    let list: Vec<serde_json::Value> = resp.json().await.context("Réponse GitHub invalide")?;
    Ok(list
        .into_iter()
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?.to_string();
            if !(tag.starts_with('v') || tag.starts_with("nightly")) {
                return None;
            }
            let assets = r["assets"].as_array()?;
            let find = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name));
            let asset = find(ASSET)?;
            let sums = find(SUMS)?;
            Some(Release {
                tag,
                published: r["published_at"].as_str().unwrap_or("").to_string(),
                prerelease: r["prerelease"].as_bool().unwrap_or(false),
                asset_url: asset["browser_download_url"].as_str()?.to_string(),
                asset_size: asset["size"].as_u64().unwrap_or(0),
                sums_url: sums["browser_download_url"].as_str()?.to_string(),
            })
        })
        .collect())
}

/// Downloads a release, checks its SHA-256 against the release's SHA256SUMS, installs it.
pub async fn install_release(core: &Core, job: &Job, r: &Release) -> Result<Build> {
    let sums = http::get_text(&core.http, &r.sums_url).await?;
    let expected = sums
        .lines()
        .filter_map(|l| l.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim().trim_start_matches('*') == ASSET)
        .map(|(hash, _)| hash.trim().to_ascii_lowercase())
        .context("SHA256SUMS ne mentionne pas l'archive Windows")?;
    let zip = core.dirs.cache().join("horizon").join(format!("{}-{ASSET}", util::slug(&r.tag)));
    job.set_stage(format!("Téléchargement du moteur {}…", r.tag));
    download::fetch_all(&core.http, job, vec![FileSpec::new(r.asset_url.clone(), zip.clone(), None, Some(r.asset_size))], 1, Verify::Size).await?;
    job.set_stage("Vérification SHA-256…");
    let zip2 = zip.clone();
    let got = tokio::task::spawn_blocking(move || util::hash_file::<Sha256>(&zip2)).await??;
    if got != expected {
        std::fs::remove_file(&zip).ok();
        bail!("Archive du moteur corrompue ou modifiée (SHA-256 différent de SHA256SUMS)");
    }
    let tmp = util::unique_dir(&core.dirs.cache(), "horizon-extract");
    let result = (|| {
        util::extract_zip(&zip, &tmp, None)?;
        let root = if validate(&tmp).is_ok() {
            tmp.clone()
        } else {
            std::fs::read_dir(&tmp)?
                .flatten()
                .map(|e| e.path())
                .find(|p| validate(p).is_ok())
                .context("L'archive ne contient pas de build du moteur")?
        };
        import_folder(core, &root, Some(Origin::Release { tag: r.tag.clone() }))
    })();
    std::fs::remove_dir_all(&tmp).ok();
    result
}

// ---- preparing --------------------------------------------------------------------------

/// The official launcher's folder when it has this version (the player started it there).
fn official_minecraft(core: &Core, version: &str) -> Option<PathBuf> {
    let dir = crate::official::dir(core)?;
    dir.join("versions").join(version).join(format!("{version}.json")).is_file().then_some(dir)
}

/// Whether the official launcher has downloaded at least one Java Edition version: it only
/// does so for an account that owns the game, so this stands for "the player's own copy".
pub fn official_install_exists(core: &Core) -> bool {
    let Some(dir) = crate::official::dir(core) else { return false };
    std::fs::read_dir(dir.join("versions")).is_ok_and(|rd| {
        rd.flatten().any(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            e.path().join(format!("{id}.jar")).is_file()
        })
    })
}

/// The official launcher's installation that starts the Rust 26.3 engine with its own sign-in.
pub const OFFICIAL_PROFILE: &str = "youlauncher-rust-26-3";

/// Adds to the official Minecraft Launcher an installation, "YOUlauncher Rust 26.3", whose Java
/// is `youlauncher-java-bridge.exe` (beside YOUlauncher.exe): the official launcher signs the
/// player in with their Microsoft account and hands that session to it, as to any game, and it
/// starts this instance on the Rust engine (`crates/bridge`). The official launcher's
/// `launcher_profiles.json` is kept first as `launcher_profiles.json.youlauncher-backup` (once),
/// and only this installation's entry changes. Returns the official launcher's folder.
pub fn add_to_official_launcher(core: &Core, inst: &Instance) -> Result<PathBuf> {
    let build_id = inst.horizon_build().context("Ce n'est pas une instance Rust 26.3")?;
    let build = load(core, build_id)?;
    let resources = prepared_dir(core, &build)
        .context("Lance d'abord cette instance une fois depuis YOUlauncher : ses ressources ne sont pas encore préparées.")?;
    let bridge = std::env::current_exe()?
        .parent()
        .context("Dossier de YOUlauncher introuvable")?
        .join(exe("youlauncher-java-bridge"));
    if !bridge.is_file() {
        bail!("{} introuvable : réinstalle YOUlauncher.", bridge.display());
    }
    let config = serde_json::json!({
        "game": game_exe(&build.dir(core)),
        "resources": resources,
        "game_dir": inst.game_dir(&core.dirs),
        "home": inst.dir(&core.dirs).join("horizon-home"),
    });
    std::fs::write(bridge.with_file_name("youlauncher-bridge.json"), serde_json::to_string_pretty(&config)?)?;

    let official = crate::official::dir(core).context("Dossier du launcher officiel introuvable")?;
    crate::official::set_profile(
        &official,
        OFFICIAL_PROFILE,
        serde_json::json!({
            "name": "YOUlauncher Rust 26.3",
            "type": "custom",
            "lastVersionId": build.minecraft,
            "javaDir": bridge,
            "icon": "Furnace_On",
        }),
    )?;
    Ok(official)
}

/// Downloads (once) the version JSON the build pins, from piston-meta, checked by its SHA-1.
async fn pinned_version_json(core: &Core, job: &Job, build: &Build) -> Result<PathBuf> {
    let lock: serde_json::Value = util::read_json(&build.dir(core).join("research-lock.json"))?.context("research-lock.json absent du build")?;
    let sha1 = lock["minecraft"]["manifest_sha1"].as_str().context("research-lock.json sans manifest_sha1")?;
    if sha1.len() != 40 || !sha1.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("research-lock.json : empreinte de version invalide");
    }
    let mc = &build.minecraft;
    let path = core.dirs.root.join("horizon").join("pinned").join(format!("{}-{sha1}.json", util::slug(mc)));
    let url = format!("https://piston-meta.mojang.com/v1/packages/{sha1}/{}.json", urlencoding::encode(mc));
    download::fetch_all(&core.http, job, vec![FileSpec::new(url, path.clone(), Some(sha1.to_string()), None)], 1, Verify::Full).await?;
    Ok(path)
}

/// Whether the build's resources are complete and current (`horizon-prepare --check`).
pub fn is_prepared(core: &Core, build: &Build) -> bool {
    prepared_dir(core, build).is_some()
}

/// The newest build's complete resources on this computer, prepared from the player's own
/// Minecraft (YOUlauncher for Android receives them over the Wi-Fi: `switch::send_resources`).
pub fn prepared_resources(core: &Core) -> Option<PathBuf> {
    list(core).iter().find_map(|build| prepared_dir(core, build))
}

/// The build's complete resources: its own, or, for a portable copy, the installed version's
/// for the same build on this computer. Preparing writes some 25,000 small files, which takes
/// minutes on a USB drive; the installed version's are on the computer's own disk.
fn prepared_dir(core: &Core, build: &Build) -> Option<PathBuf> {
    let checks = |res: &Path| {
        res.is_dir() && run_capture(&prepare_exe(&build.dir(core)), &["--check", "--output", &res.display().to_string()]).is_ok()
    };
    let own = resources_dir(core, build);
    if checks(&own) {
        return Some(own);
    }
    let installed = crate::paths::installed_root()?.join("horizon").join("resources").join(&build.id);
    (core.dirs.portable && installed != own && checks(&installed)).then_some(installed)
}

/// Prepares the build's resources from the player's own Minecraft files, once.
/// Why Horizon cannot start yet, said plainly: no build imported, or none prepared and no copy
/// of Minecraft to prepare one from (the official launcher's, or a Microsoft account to fetch
/// it from Mojang). `None` when it can.
pub fn not_ready(core: &Core, microsoft: bool) -> Option<String> {
    let builds = list(core);
    let Some(build) = builds.first() else {
        return Some("Aucun moteur Horizon importé : « Nouvelle instance » > Importer le moteur Rust…".into());
    };
    if builds.iter().any(|b| is_prepared(core, b)) || microsoft || official_install_exists(core) || official_minecraft(core, &build.minecraft).is_some() {
        return None;
    }
    Some(format!(
        "Horizon a besoin de ta copie officielle de Minecraft {} : lance-la une fois avec le launcher officiel de Mojang, ou connecte un compte Microsoft qui possède le jeu.",
        build.minecraft
    ))
}

pub async fn prepare(core: &Core, job: &Job, build: &Build, microsoft: bool) -> Result<PathBuf> {
    if let Some(res) = prepared_dir(core, build) {
        return Ok(res);
    }
    let res = resources_dir(core, build);
    let mc = build.minecraft.clone();
    // Horizon builds its resources from the player's own copy: the official launcher's 26.3 when
    // there is one, else (for a Microsoft account that owns the game) the copy YOUlauncher
    // installs from Mojang.
    let mc_dir = match official_minecraft(core, &mc) {
        Some(d) => d,
        None if microsoft || official_install_exists(core) => {
            job.set_stage(format!("Minecraft {mc} (fichiers de Mojang)…"));
            install::prepare(core, job, &Instance::new(&mc, &mc, None), Verify::Size).await?;
            core.dirs.root.clone()
        }
        None => bail!(
            "Le moteur 26.3 prépare ses ressources depuis ta propre copie de Minecraft. Lance Minecraft: Java Edition une fois avec le \
             launcher officiel, ou connecte un compte Microsoft qui possède le jeu."
        ),
    };
    // Mojang republishes version JSONs (new translations); the preparer accepts only the one the
    // build pins in research-lock.json, which Mojang still serves at its content address.
    let pinned = pinned_version_json(core, job, build).await?;
    let version = VersionJson::read(&pinned)?;
    // That JSON may name other library versions than the republished one: fetch them from
    // Mojang into YOUlauncher's libraries, which the preparer reads with --libraries-dir.
    job.set_stage(format!("Bibliothèques de Minecraft {mc} épinglées par le moteur…"));
    let libs = version.resolve_libraries(&core.dirs)?;
    download::fetch_all(&core.http, job, libs.all_files(), core.settings().parallel_downloads, Verify::Size).await?;
    let server = version.downloads.as_ref().and_then(|d| d.server.clone()).context("La version n'indique pas de jar serveur")?;
    let server_jar = core.dirs.root.join("horizon").join("server").join(&mc).join("server.jar");
    job.set_stage(format!("Jar serveur {mc} (Mojang)…"));
    download::fetch_all(&core.http, job, vec![FileSpec::new(server.url, server_jar.clone(), server.sha1, server.size)], 1, Verify::Size).await?;
    job.set_stage(format!("Java {} pour le générateur de données…", build.java_major));
    let java = java::ensure(core, job, None, build.java_major, java::component_for(build.java_major)).await?;
    let java_home = java.parent().and_then(Path::parent).context("Dossier Java invalide")?.to_path_buf();

    std::fs::create_dir_all(&res)?;
    job.set_stage("Préparation des ressources du moteur Rust…");
    job.set_fraction(0.0);
    let program = prepare_exe(&build.dir(core));
    let mut cmd = tokio::process::Command::new(&program);
    cmd.args(["--prepare", "--complete", "--progress", "json", "--output"])
        .arg(&res)
        .arg("--server-jar")
        .arg(&server_jar)
        .arg("--minecraft-dir")
        .arg(&mc_dir)
        .arg("--version-json")
        .arg(&pinned)
        .arg("--libraries-dir")
        .arg(core.dirs.libraries())
        .arg("--java-home")
        .arg(&java_home)
        .current_dir(build.dir(core))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd.spawn().with_context(|| format!("Impossible de démarrer {}", program.display()))?;
    let stdout = child.stdout.take().context("pas de sortie")?;
    let stderr = child.stderr.take().context("pas de sortie d'erreur")?;
    let err_tail = tokio::spawn(async move {
        let mut lines = tokio::io::BufReader::new(stderr).lines();
        let mut tail = Vec::new();
        while let Ok(Some(l)) = lines.next_line().await {
            tail.push(l);
            if tail.len() > 20 {
                tail.remove(0);
            }
        }
        tail
    });
    let mut error = None;
    let mut lines = tokio::io::BufReader::new(stdout).lines();
    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                if let Some(m) = v["message"].as_str() { job.set_stage(m.to_string()); }
                if let Some(f) = v["fraction"].as_f64() { job.set_fraction(f as f32); }
                if let Some(e) = v["error"].as_str() { error = Some(e.to_string()); }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(300)) => {
                if job.is_cancelled() {
                    let _ = child.kill().await;
                    return Err(Cancelled.into());
                }
            }
        }
    }
    let status = child.wait().await?;
    let tail = err_tail.await.unwrap_or_default();
    if !status.success() {
        let why = error.or_else(|| tail.iter().rev().find(|l| !l.trim().is_empty()).cloned()).unwrap_or_else(|| status.to_string());
        bail!("La préparation du moteur Rust a échoué : {why}");
    }
    Ok(res)
}

// ---- playing ----------------------------------------------------------------------------

/// The session JSON of Horizon's Launch API.
fn session_json(s: &Session) -> String {
    serde_json::json!({"name": s.name, "uuid": s.uuid, "access_token": s.access_token, "user_type": "msa"}).to_string()
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    let id = inst.horizon_build().context("Instance sans build du moteur")?;
    let build = load(core, id)?;
    let microsoft = session.user_type == "msa";
    if !microsoft && !build.is_developer() {
        bail!("Ce build publié demande un compte Microsoft qui possède Minecraft. Le mode solo sans compte est réservé aux builds compilés localement.");
    }
    // An offline profile joins offline-mode servers only (the game refuses an online one itself).
    let offline_server = !microsoft && opts.server.is_some();
    let res = prepare(core, job, &build, microsoft).await?;
    job.check()?;
    job.set_stage("Démarrage du moteur Rust…");
    let dir = build.dir(core);
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let offered = client_options(&dir)?;
        let has = |o: &str| offered.iter().any(|x| x == o);
        let settings = core2.settings();
        let game_dir = inst2.game_dir(&core2.dirs);
        let home = inst2.dir(&core2.dirs).join("horizon-home");
        std::fs::create_dir_all(&game_dir)?;
        std::fs::create_dir_all(&home)?;
        let mut args: Vec<String> = vec!["--resources".into(), res.display().to_string(), "--game-dir".into(), game_dir.display().to_string()];
        if has("--home") {
            args.extend(["--home".into(), home.display().to_string()]);
        }
        let fullscreen = inst2.fullscreen.unwrap_or(settings.fullscreen);
        if fullscreen && has("--fullscreen") {
            args.push("--fullscreen".into());
        } else if has("--width") {
            args.extend([
                "--width".into(),
                inst2.width.unwrap_or(settings.width).to_string(),
                "--height".into(),
                inst2.height.unwrap_or(settings.height).to_string(),
            ]);
        }
        if let Some((host, port)) = &opts.server {
            args.extend(["--quickPlayMultiplayer".into(), format!("{host}:{port}")]);
        }
        let stdin = if microsoft {
            args.push("--session-stdin".into());
            Some(session_json(&session))
        } else if has("--name") {
            // An offline profile: its name, in single player and on the servers that allow
            // offline players (and LAN). Online servers still need a Microsoft account.
            args.extend(["--name".into(), session.name.clone()]);
            None
        } else if offline_server {
            bail!("Ce moteur ne sait pas rejoindre un serveur sans compte : connecte un compte Microsoft.");
        } else {
            if !has("--developer-single-player") {
                bail!("Ce moteur ne propose pas le mode solo sans compte : connecte un compte Microsoft.");
            }
            args.push("--developer-single-player".into());
            None
        };
        let program = game_exe(&dir);
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&args).current_dir(&game_dir).env("HORIZON_HOME", &home);
        // An offline profile's own skin (Comptes), which the engine shows on this player.
        if !microsoft {
            if let Some((skin, slim)) = crate::accounts::offline_skin(&core2, &session.name) {
                cmd.env("HORIZON_OFFLINE_SKIN", skin).env("HORIZON_OFFLINE_SKIN_MODEL", if slim { "slim" } else { "classic" });
            }
        }
        launch::spawn(
            &core2,
            &inst2,
            cmd,
            Spawn {
                program: program.clone(),
                shown_args: args.join(" "),
                secret: session.access_token.clone(),
                stdin,
                header: vec![
                    format!("[YOUlauncher] Moteur : {} — natif Rust, sans JVM", build.label()),
                    if microsoft { format!("[YOUlauncher] Compte Microsoft : {}", session.name) } else if offline_server { format!("[YOUlauncher] Profil hors ligne {} : serveurs en mode hors ligne seulement", session.name) } else { "[YOUlauncher] Solo développeur sans compte (pas de serveurs ni de LAN)".into() },
                ],
                on_exit: None,
            },
        )
    })
    .await
    .context("Lancement interrompu")?
}
