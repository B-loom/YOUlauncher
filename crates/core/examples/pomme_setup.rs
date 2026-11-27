//! Creates a "PommeMC" instance (once) and starts it exactly as the JOUER button does, for the
//! given number of seconds (default 60), optionally joining a server, then prints the end of
//! the game's log.
//!
//!     cargo run -p youlauncher-core --example pomme_setup -- 60 [host port]
//!
//! PommeMC is looked up as the launcher does (`YOULAUNCHER_POMME_DIR`, else `pomme\` beside the
//! program).

use std::time::Duration;

use youlauncher_core::accounts::{self, Accounts};
use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(60);
    let server = match (args.next(), args.next()) {
        (Some(host), Some(port)) => Some((host, port.parse()?)),
        _ => None,
    };
    let core = Core::new()?;
    let inst = match instance::list(&core.dirs).into_iter().find(Instance::is_pomme) {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_pomme("PommeMC", youlauncher_core::pomme::VERSION))?,
    };
    println!("Instance : {} ({}) dans {}", inst.name, inst.id, inst.dir(&core.dirs).display());
    println!("PommeMC : {} ({:?})", youlauncher_core::pomme::exe().display(), youlauncher_core::pomme::installed_version());
    let account = Accounts::load(&core).active().cloned();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = match &account {
            Some(a) => accounts::session(&core, a).await?,
            None => accounts::local_session("Joueur"),
        };
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, youlauncher_core::launch::Options { server }).await?;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        let running = game.is_running();
        for l in game.log_tail(40) {
            println!("  log: {l}");
        }
        if !running {
            println!("Arrêt : {:?}", game.exit_message());
        }
        let _ = game.kill();
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        Ok(())
    })
}
