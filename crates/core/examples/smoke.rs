//! End-to-end check against the real services: installs a version (and optionally Fabric),
//! starts it with an offline profile, waits until the game window is up, then stops it.
//!
//!     YOULAUNCHER_HOME=target/smoke-home cargo run -p youlauncher-core --example smoke -- 1.20.1 [fabric]

use std::time::{Duration, Instant};

use youlauncher_core::instance::{self, Instance, Loader};
use youlauncher_core::loaders::{self, LoaderKind};
use youlauncher_core::{accounts, launch, Core};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let version = args.first().cloned().unwrap_or_else(|| "1.20.1".into());
    let loader_kind = match args.get(1).map(String::as_str) {
        Some("fabric") => Some(LoaderKind::Fabric),
        Some("quilt") => Some(LoaderKind::Quilt),
        _ => None,
    };
    let core = Core::new()?;
    println!("Données : {}", core.dirs.root.display());
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let loader = match loader_kind {
            Some(kind) => {
                let versions = loaders::versions(&core, kind, &version).await?;
                let v = versions.iter().find(|v| v.stable).or(versions.first()).ok_or_else(|| anyhow::anyhow!("pas de loader"))?;
                Some(Loader { kind, version: v.version.clone() })
            }
            None => None,
        };
        let name = format!("smoke {version} {}", loader.as_ref().map(|l| l.kind.label()).unwrap_or("vanilla"));
        let inst = match instance::list(&core.dirs).into_iter().find(|i| i.name == name) {
            Some(i) => i,
            None => instance::create(&core.dirs, Instance::new(&name, &version, loader))?,
        };
        let account = accounts::add_offline(&core, "YOUsmoke")?;
        let session = accounts::session(&core, &account).await?;
        let job = core.jobs.start(format!("smoke {name}"), None);
        let started = Instant::now();
        let progress = {
            let job = job.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    println!(
                        "  {} — {:.0} % ({} / {} fichiers)",
                        job.stage(),
                        job.fraction() * 100.0,
                        job.files_done.load(std::sync::atomic::Ordering::Relaxed),
                        job.files_total.load(std::sync::atomic::Ordering::Relaxed)
                    );
                }
            })
        };
        let result = launch::launch(&core, &job, &inst, session, launch::Options::default()).await;
        progress.abort();
        core.jobs.finish(&job, &result);
        let game = result?;
        println!("Jeu démarré après {:.0} s, attente de la fenêtre…", started.elapsed().as_secs_f32());
        let deadline = Instant::now() + Duration::from_secs(180);
        let mut ok = false;
        while Instant::now() < deadline && game.is_running() {
            if game.log_lines().iter().any(|l| l.contains("Backend library") || l.contains("LWJGL Version") || l.contains("Setting user") || l.contains("Sound engine started")) {
                ok = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        let running = game.is_running();
        let tail: Vec<String> = game.log_lines().into_iter().rev().take(15).collect();
        let _ = game.kill();
        for l in tail.iter().rev() {
            println!("  | {l}");
        }
        if ok && running {
            println!("SMOKE OK : {name} a démarré et tournait encore.");
            Ok(())
        } else {
            anyhow::bail!("SMOKE ÉCHEC : le jeu n'a pas atteint l'initialisation (en cours : {running})")
        }
    })
}
