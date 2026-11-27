//! Creates a "Rust 1.8.9 multijoueur" instance (once) and starts it exactly as the Rejoindre
//! button does, with an offline profile, on the server given as argument (default
//! 127.0.0.1:25565), for 40 seconds, then prints the client's log.
//!
//!     YOULAUNCHER_MULTI_EXE=target/release/youlauncher-multi.exe cargo run -p youlauncher-core --example multi_setup -- 127.0.0.1 25565

use std::time::Duration;

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let host = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1".into());
    let port: u16 = std::env::args().nth(2).map(|p| p.parse()).transpose()?.unwrap_or(25565);
    let core = Core::new()?;
    let inst = match instance::list(&core.dirs).into_iter().find(|i| i.is_multi() && i.minecraft == "1.8.9") {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_multi("Rust 1.8.9 multijoueur", "1.8.9"))?,
    };
    println!("Instance : {} ({})", inst.name, inst.id);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = youlauncher_core::accounts::local_session("Joueur");
        let opts = youlauncher_core::launch::Options { server: Some((host, port)) };
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, opts).await?;
        tokio::time::sleep(Duration::from_secs(40)).await;
        let running = game.is_running();
        for l in game.log_lines().iter().filter(|l| !l.contains("DEBUG") && !l.contains("TRACE")).take(40) {
            println!("  log: {l}");
        }
        let _ = game.kill();
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        Ok(())
    })
}
