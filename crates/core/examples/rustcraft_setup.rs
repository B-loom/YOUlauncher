//! Creates a "RustCraft 1.8.9" instance (once) and starts it exactly as the JOUER button does,
//! with the active account (Microsoft or offline; none: a local profile), optionally on a
//! server, for the given number of seconds (default 40), then prints the game's log.
//!
//!     cargo run -p youlauncher-core --example rustcraft_setup -- 40 [host port]
//!
//! RustCraft is looked up as the launcher does (`YOULAUNCHER_RUSTCRAFT_DIR`, else `rustcraft\`
//! beside the program).

use std::time::Duration;

use youlauncher_core::accounts::{self, Accounts};
use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(40);
    let server = match (args.next(), args.next()) {
        (Some(host), Some(port)) => Some((host, port.parse()?)),
        _ => None,
    };
    let core = Core::new()?;
    let inst = match instance::list(&core.dirs).into_iter().find(Instance::is_rustcraft) {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_rustcraft("RustCraft 1.8.9"))?,
    };
    println!("Instance : {} ({})", inst.name, inst.id);
    println!("RustCraft : {} ({:?})", youlauncher_core::rustcraft::exe().display(), youlauncher_core::rustcraft::installed_version());
    let account = Accounts::load(&core).active().cloned();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = match &account {
            Some(a) => accounts::session(&core, a).await?,
            None => accounts::local_session("Joueur"),
        };
        println!("Compte : {} ({})", session.name, session.user_type);
        let opts = youlauncher_core::launch::Options { server };
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, opts).await?;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        let running = game.is_running();
        for l in game.log_lines().iter().filter(|l| !l.contains(" DEBUG ") && !l.contains(" TRACE ")) {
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
