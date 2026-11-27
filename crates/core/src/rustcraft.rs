//! RustCraft (<https://github.com/RustCraftMC/RustCraft-Public>): a Minecraft 1.8.9 client
//! written in Rust by the RustCraft developers, under the RustCraft Noncommercial
//! Source-Available License. YOUlauncher is not affiliated with it; it only starts it.
//!
//! RustCraft reads everything from its working directory: `assets/indexes/1.8.json`,
//! `assets/objects/`, `assets/minecraft/` (the resources of the 1.8.9 jar) and its own files
//! (`assets/fonts`, `assets/minecraft/lang`, `mods/`). The launcher downloads the official
//! 1.8.9 (hash-checked) like any version, then lays that folder out in the instance's game
//! folder: objects are hard links to the shared store, the jar's resources are extracted from
//! the player's own jar. The Microsoft session goes on standard input (`--launcher-session`)
//! and is never written to disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::accounts::Session;
use crate::download::Verify;
use crate::instance::Instance;
use crate::jobs::Job;
use crate::launch::{self, RunningGame, Spawn};
use crate::paths::Dirs;
use crate::version::VersionJson;
use crate::{assets, install, local_server, util, Core};

pub const VERSION: &str = "1.8.9";
/// The asset index RustCraft opens (`assets/indexes/1.8.json`, fixed in its code).
const ASSET_INDEX: &str = "1.8";
/// Written in the game folder once the jar's resources and RustCraft's files are in place.
const PREPARED: &str = "assets/.youlauncher-prepared";

/// The RustCraft folder (`rustcraft.exe`, its `assets/`, `mods/`, `LICENSE`, `version.txt`):
/// `YOULAUNCHER_RUSTCRAFT_DIR`, or `rustcraft\` next to the launcher, where
/// `packaging\build-rustcraft.ps1` puts it.
pub fn dir() -> PathBuf {
    if let Some(p) = std::env::var_os("YOULAUNCHER_RUSTCRAFT_DIR") {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("rustcraft")))
        .unwrap_or_else(|| PathBuf::from("rustcraft"))
}

pub fn exe() -> PathBuf {
    dir().join(if cfg!(windows) { "rustcraft.exe" } else { "rustcraft" })
}

pub fn available() -> bool {
    exe().is_file()
}

/// The installed build, as `packaging\build-rustcraft.ps1` recorded it (commit and date).
pub fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(dir().join("version.txt")).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The official 1.8.9: version JSON, client jar and assets, hash-checked.
pub async fn prepare(core: &Core, job: &Job, verify: Verify) -> Result<VersionJson> {
    let v = install::install_vanilla(core, job, VERSION, verify).await?;
    if v.asset_id() != ASSET_INDEX {
        bail!("Minecraft {VERSION} annonce l'index de ressources « {} » ; RustCraft lit « {ASSET_INDEX} ».", v.asset_id());
    }
    Ok(v)
}

/// Lays out what RustCraft reads in `game_dir`. Idempotent: objects already linked are kept,
/// the jar is extracted again only when it or the RustCraft build changed.
pub fn prepare_game_dir(dirs: &Dirs, game_dir: &Path, rustcraft_dir: &Path) -> Result<()> {
    let assets_dir = game_dir.join("assets");
    std::fs::create_dir_all(assets_dir.join("indexes"))?;
    std::fs::copy(assets::index_path(dirs, ASSET_INDEX), assets_dir.join("indexes").join(format!("{ASSET_INDEX}.json")))
        .context("Index des ressources 1.8 absent : répare l'instance")?;
    link_objects(dirs, &assets::read_index(dirs, ASSET_INDEX)?, &assets_dir.join("objects"))?;

    let jar = dirs.version_jar(VERSION);
    let stamp = format!("{}\n{}\n", util::sha1_file(&jar)?, build_stamp(rustcraft_dir));
    let marker = game_dir.join(PREPARED);
    if std::fs::read_to_string(&marker).ok().as_deref() == Some(stamp.as_str()) {
        return Ok(());
    }
    // The jar's resources first, then RustCraft's own files over them (its language files
    // carry RustCraft's own keys).
    util::extract_zip(&jar, &assets_dir.join("minecraft"), Some("assets/minecraft"))
        .context("Extraction des ressources du jar 1.8.9")?;
    let own_assets = rustcraft_dir.join("assets");
    if own_assets.is_dir() {
        util::copy_dir(&own_assets, &assets_dir)?;
    }
    // The bundled example mods, once: the player may change or remove them afterwards.
    let mods = game_dir.join("mods");
    if !mods.exists() && rustcraft_dir.join("mods").is_dir() {
        util::copy_dir(&rustcraft_dir.join("mods"), &mods)?;
    }
    util::write_atomic(&marker, stamp.as_bytes())
}

/// What identifies the RustCraft build: its recorded version, else the program's size and date.
fn build_stamp(rustcraft_dir: &Path) -> String {
    if let Ok(text) = std::fs::read_to_string(rustcraft_dir.join("version.txt")) {
        return text.trim().to_string();
    }
    let program = rustcraft_dir.join(if cfg!(windows) { "rustcraft.exe" } else { "rustcraft" });
    match program.metadata() {
        Ok(m) => format!("{} {:?}", m.len(), m.modified().ok()),
        Err(_) => String::new(),
    }
}

/// Puts the index's objects under `objects/xx/<hash>`: a hard link to the shared store (same
/// disk, no copy), else a copy.
fn link_objects(dirs: &Dirs, index: &assets::AssetIndex, objects: &Path) -> Result<()> {
    let store = dirs.assets().join("objects");
    for object in index.objects.values() {
        if object.hash.len() != 40 || !object.hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let rel = format!("{}/{}", &object.hash[..2], object.hash);
        let dest = util::safe_join(objects, &rel)?;
        if dest.metadata().map(|m| m.len() == object.size).unwrap_or(false) {
            continue;
        }
        let src = util::safe_join(&store, &rel)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::remove_file(&dest).ok();
        if std::fs::hard_link(&src, &dest).is_err() {
            std::fs::copy(&src, &dest).with_context(|| format!("Copie de la ressource {rel} (répare l'instance)"))?;
        }
    }
    Ok(())
}

/// RustCraft's language for the launcher's: Chinese for Chinese, else English.
fn rustcraft_language(launcher_language: &str) -> &'static str {
    if launcher_language.starts_with("zh") {
        "zh_CN"
    } else {
        "en_US"
    }
}

/// The JSON object RustCraft reads on standard input with `--launcher-session`.
fn session_json(session: &Session) -> String {
    serde_json::json!({
        "name": session.name,
        "uuid": session.uuid,
        "access_token": session.access_token,
        "expires_at": session.expires_at,
    })
    .to_string()
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    let program = exe();
    if !program.is_file() {
        bail!(
            "RustCraft n'est pas compilé ({} introuvable). Compile-le avec packaging\\build-rustcraft.ps1 (voir README_RUSTCRAFT.md).",
            program.display()
        );
    }
    let v = prepare(core, job, Verify::Size).await?;
    // Solo: Mojang's official 1.8.9 server, on this computer only, for the Singleplayer button.
    let solo = if inst.solo {
        if !core.settings().minecraft_eula_accepted {
            bail!(
                "Le monde solo utilise le serveur officiel de Mojang : accepte d'abord le CLUF de Minecraft ({}) dans « Modifier l'instance ».",
                local_server::EULA_URL
            );
        }
        Some(local_server::prepare(core, job, &v, Verify::Size).await?)
    } else {
        None
    };
    job.check()?;
    job.set_stage(if solo.is_some() { "Démarrage du monde solo (serveur officiel 1.8.9)…" } else { "Préparation du dossier RustCraft…" });
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let game_dir = inst2.game_dir(&core2.dirs);
        std::fs::create_dir_all(&game_dir)?;
        prepare_game_dir(&core2.dirs, &game_dir, &dir())?;
        let server = match &solo {
            Some((jar, java)) => {
                let log = inst2.dir(&core2.dirs).join("logs").join("solo-server-latest.log");
                Some(local_server::start(jar, java, &game_dir.join("solo"), &log, &format!("{} (solo)", inst2.name))?)
            }
            None => None,
        };

        let online = session.user_type == "msa";
        let mut args: Vec<String> = Vec::new();
        let mut cmd = std::process::Command::new(&program);
        cmd.current_dir(&game_dir)
            // RustCraft colours its log by default: plain lines for the launcher's log view.
            .env("RUST_LOG_STYLE", "never")
            // The name RustCraft offers in offline mode on its first start.
            .env("RUSTCRAFT_USERNAME", &session.name)
            // Its first-start language (it starts in Chinese otherwise); it offers en_US and zh_CN.
            .env("RUSTCRAFT_LANGUAGE", rustcraft_language(&core2.settings().language));
        if online {
            args.push("--launcher-session".into());
        }
        if let Some((host, port)) = &opts.server {
            // RustCraft has no auto-join: the address fills its direct connection field.
            cmd.env("RUSTCRAFT_SERVER", format!("{host}:{port}"));
        }
        if let Some(server) = &server {
            // Enables RustCraft's Singleplayer button, which joins this server.
            cmd.env("RUSTCRAFT_SINGLEPLAYER_SERVER", server.address());
        }
        cmd.args(&args);
        let version = installed_version().unwrap_or_else(|| "version inconnue".into());
        let mut header = vec![
            format!("[YOUlauncher] Moteur : RustCraft ({version}) — client Minecraft 1.8.9 en Rust (projet tiers, licence non commerciale), sans JVM"),
            if online {
                format!("[YOUlauncher] Joueur : {} (compte Microsoft transmis à RustCraft pour cette partie)", session.name)
            } else {
                "[YOUlauncher] Aucun compte Microsoft : serveurs hors ligne seulement (ou connecte un compte dans RustCraft)".into()
            },
        ];
        if let Some((host, port)) = &opts.server {
            header.push(format!("[YOUlauncher] Serveur {host}:{port} : adresse pré-remplie dans Multijoueur > Connexion directe"));
        }
        if let Some(server) = &server {
            header.push(format!(
                "[YOUlauncher] Monde solo : serveur officiel 1.8.9 sur {} (ce PC seulement), bouton Singleplayer. Arrêté et sauvegardé à la fermeture du jeu.",
                server.address()
            ));
        }
        launch::spawn(
            &core2,
            &inst2,
            cmd,
            Spawn {
                program: program.clone(),
                shown_args: args.join(" "),
                secret: session.access_token.clone(),
                stdin: online.then(|| session_json(&session)),
                header,
                on_exit: server.map(|server| Box::new(move || server.stop()) as Box<dyn FnOnce() + Send>),
            },
        )
    })
    .await
    .context("Lancement interrompu")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_json_carries_the_token_and_its_expiry() {
        let mut s = crate::accounts::local_session("Steve");
        s.access_token = "abc".into();
        s.expires_at = 42;
        let v: serde_json::Value = serde_json::from_str(&session_json(&s)).unwrap();
        assert_eq!(v["name"], "Steve");
        assert_eq!(v["access_token"], "abc");
        assert_eq!(v["expires_at"], 42);
    }

    #[test]
    fn game_dir_gets_index_objects_jar_resources_and_own_files() {
        let root = std::env::temp_dir().join(format!("youlauncher-rustcraft-test-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let dirs = Dirs::at(root.join("data"));
        let hash = "0123456789abcdef0123456789abcdef01234567";
        let object = dirs.assets().join("objects").join(&hash[..2]).join(hash);
        std::fs::create_dir_all(object.parent().unwrap()).unwrap();
        std::fs::write(&object, b"ogg").unwrap();
        std::fs::create_dir_all(dirs.assets().join("indexes")).unwrap();
        std::fs::write(
            assets::index_path(&dirs, ASSET_INDEX),
            format!(r#"{{"objects":{{"minecraft/sounds/a.ogg":{{"hash":"{hash}","size":3}}}}}}"#),
        )
        .unwrap();
        let jar = dirs.version_jar(VERSION);
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for (name, body) in [("assets/minecraft/lang/en_US.lang", "jar"), ("assets/minecraft/textures/a.png", "png"), ("net/A.class", "x")] {
                zip.start_file(name, opts).unwrap();
                std::io::Write::write_all(&mut zip, body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        let own = root.join("rustcraft");
        std::fs::create_dir_all(own.join("assets/minecraft/lang")).unwrap();
        std::fs::write(own.join("assets/minecraft/lang/en_US.lang"), "own").unwrap();
        std::fs::create_dir_all(own.join("mods/example")).unwrap();
        std::fs::write(own.join("mods/example/main.lua"), "-- mod").unwrap();
        let game = root.join("game");

        prepare_game_dir(&dirs, &game, &own).unwrap();
        prepare_game_dir(&dirs, &game, &own).unwrap();

        let read = |p: &str| std::fs::read_to_string(game.join(p)).unwrap();
        assert_eq!(read(&format!("assets/objects/{}/{hash}", &hash[..2])), "ogg");
        assert!(game.join("assets/indexes/1.8.json").is_file());
        assert_eq!(read("assets/minecraft/textures/a.png"), "png");
        assert_eq!(read("assets/minecraft/lang/en_US.lang"), "own");
        assert!(!game.join("assets/minecraft/net").exists() && !game.join("net").exists());
        assert_eq!(read("mods/example/main.lua"), "-- mod");
        std::fs::remove_dir_all(&root).ok();
    }
}
