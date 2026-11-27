//! Starts the engine (which moves old instances to their category, with a backup), lists every
//! instance by category with its folder and number of files, then starts each one as the JOUER
//! button does for a few seconds (default 15; `0` to only list) and reports whether it runs.
//!
//!     cargo run -p youlauncher-core --example categories_check -- 15

use std::time::Duration;

use youlauncher_core::accounts::{self, Accounts};
use youlauncher_core::instance::{self, Category};
use youlauncher_core::Core;

fn files_under(dir: &std::path::Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => files_under(&e.path()),
            Ok(_) => 1,
            Err(_) => 0,
        })
        .sum()
}

fn main() -> anyhow::Result<()> {
    let seconds: u64 = std::env::args().nth(1).map(|s| s.parse()).transpose()?.unwrap_or(15);
    let core = Core::new()?;
    let backups = core.dirs.root.join("backups");
    if let Ok(rd) = std::fs::read_dir(&backups) {
        for e in rd.flatten() {
            println!("Sauvegarde : {}", e.path().display());
        }
    }
    let all = instance::list(&core.dirs);
    for category in Category::ALL {
        println!("== {} ({})", category.label(), category.dir(&core.dirs).display());
        for inst in all.iter().filter(|i| i.category() == category) {
            println!("   {} [{}] Minecraft {} : {} fichiers dans {}", inst.name, inst.id, inst.minecraft, files_under(&inst.dir(&core.dirs)), inst.dir(&core.dirs).display());
        }
    }
    if seconds == 0 {
        return Ok(());
    }
    let account = Accounts::load(&core).active().cloned();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    for inst in &all {
        let result = rt.block_on(async {
            let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
            let session = match &account {
                Some(a) => accounts::session(&core, a).await?,
                None => accounts::local_session("Joueur"),
            };
            let r = youlauncher_core::launch::launch(&core, &job, inst, session, Default::default()).await;
            core.jobs.finish(&job, &r.as_ref().map(|_| ()).map_err(|e| anyhow::anyhow!("{e:#}")));
            let game = r?;
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            let running = game.is_running();
            let tail = game.log_tail(3);
            let _ = game.kill();
            anyhow::Ok((running, game.exit_message(), tail))
        });
        match result {
            Ok((true, _, _)) => println!("OK      {} ({}) : lancé, toujours en cours après {seconds} s", inst.name, inst.category().label()),
            Ok((false, msg, tail)) => println!("ARRÊTÉ  {} ({}) : {:?} ; fin du journal : {:?}", inst.name, inst.category().label(), msg, tail),
            Err(e) => println!("ÉCHEC   {} ({}) : {e:#}", inst.name, inst.category().label()),
        }
    }
    Ok(())
}
