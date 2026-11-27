//! PommeMC (<https://github.com/PommeMC/Client>): a Minecraft: Java Edition client written in
//! Rust by Purdze and its contributors (GPL-3.0-or-later; its `pomme-singleplayer` crate links
//! SteelMC and is AGPL-3.0-or-later). YOUlauncher is not affiliated with it; it only starts it.
//!
//! Its game is 26.3 and it joins servers from 1.20 to 26.3. YOUlauncher installs the official
//! 26.3 (hash-checked) in its shared asset store, then starts `pomme-client.exe` with:
//! - `--assets-dir`: the shared store (PommeMC finds the objects there and adds its
//!   `indexes/26.3.json`);
//! - `--versions-dir`: `instances/pomme/.data/versions`, where PommeMC extracts its own copy of
//!   the 26.3 jar (kept apart from the other clients);
//! - `--game-dir`: the instance's folder (options, servers, worlds, logs, packs);
//! - `--no-update`: YOUlauncher builds PommeMC itself, so its self-update stays off.
//!
//! Microsoft sign-in: a release build of PommeMC always plays as the account signed in from
//! its own menu (tokens in the Windows credential store) and ignores accounts passed on the
//! command line, so YOUlauncher passes none.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::accounts::Session;
use crate::download::Verify;
use crate::instance::{Category, Instance};
use crate::jobs::Job;
use crate::launch::{self, RunningGame, Spawn};
use crate::version::VersionJson;
use crate::{install, Core};

/// The game PommeMC runs; it translates the servers' protocol from 1.20 up.
pub const VERSION: &str = "26.3";

/// The PommeMC folder (`pomme-client.exe`, `LICENSE`, `version.txt`): `YOULAUNCHER_POMME_DIR`, or
/// `pomme\` next to the launcher, where `packaging\build-pomme.ps1` puts it.
pub fn dir() -> PathBuf {
    if let Some(p) = std::env::var_os("YOULAUNCHER_POMME_DIR") {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("pomme")))
        .unwrap_or_else(|| PathBuf::from("pomme"))
}

pub fn exe() -> PathBuf {
    dir().join(if cfg!(windows) { "pomme-client.exe" } else { "pomme-client" })
}

pub fn available() -> bool {
    exe().is_file()
}

/// The installed build, as `packaging\build-pomme.ps1` recorded it (branch, commit and date).
pub fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(dir().join("version.txt")).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The official 26.3 in the shared store (hash-checked): PommeMC then has every object.
pub async fn prepare(core: &Core, job: &Job, verify: Verify) -> Result<VersionJson> {
    install::install_vanilla(core, job, VERSION, verify).await
}

/// PommeMC's own extraction of the 26.3 jar, shared by its instances only.
fn versions_dir(core: &Core) -> PathBuf {
    Category::Pomme.dir(&core.dirs).join(".data").join("versions")
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    let program = exe();
    if !program.is_file() {
        bail!(
            "PommeMC n'est pas compilé ({} introuvable). Compile-le avec packaging\\build-pomme.ps1 (voir README_POMMEMC.md).",
            program.display()
        );
    }
    prepare(core, job, Verify::Size).await?;
    job.check()?;
    job.set_stage("Démarrage de PommeMC…");
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let settings = core2.settings();
        let game_dir = inst2.game_dir(&core2.dirs);
        let versions = versions_dir(&core2);
        std::fs::create_dir_all(&game_dir)?;
        std::fs::create_dir_all(&versions)?;
        let mut args: Vec<String> = vec![
            "--version".into(),
            VERSION.into(),
            "--assets-dir".into(),
            core2.dirs.assets().display().to_string(),
            "--versions-dir".into(),
            versions.display().to_string(),
            "--game-dir".into(),
            game_dir.display().to_string(),
            "--no-update".into(),
            "--width".into(),
            inst2.width.unwrap_or(settings.width).to_string(),
            "--height".into(),
            inst2.height.unwrap_or(settings.height).to_string(),
        ];
        if let Some((host, port)) = &opts.server {
            args.extend(["--quick-access-multiplayer".into(), format!("{host}:{port}")]);
        }
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&args)
            .current_dir(&game_dir)
            // Plain lines for the launcher's log view (tracing honours NO_COLOR).
            .env("NO_COLOR", "1");
        let version = installed_version().unwrap_or_else(|| "version inconnue".into());
        let mut header = vec![
            format!("[YOUlauncher] Moteur : PommeMC ({version}) — client Minecraft {VERSION} en Rust (projet tiers, GPL-3.0), serveurs 1.20 à 26.3, sans JVM"),
            "[YOUlauncher] Compte : PommeMC gère lui-même la connexion Microsoft (menu de PommeMC, jetons dans le Gestionnaire d'identification de Windows) ; le compte du launcher ne lui est pas transmis.".into(),
        ];
        if session.user_type == "msa" {
            header.push(format!("[YOUlauncher] Connecte « {} » dans PommeMC s'il ne l'est pas encore.", session.name));
        }
        if let Some((host, port)) = &opts.server {
            header.push(format!("[YOUlauncher] Connexion directe à {host}:{port}"));
        }
        launch::spawn(
            &core2,
            &inst2,
            cmd,
            Spawn { program: program.clone(), shown_args: args.join(" "), secret: String::new(), stdin: None, header, on_exit: None },
        )
    })
    .await
    .context("Lancement interrompu")?
}
