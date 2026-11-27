//! A local Minecraft server for single player: the official server of a version, from Mojang
//! (hash-checked), run on this computer only (`127.0.0.1`, offline mode) for a client that has
//! no single player of its own (RustCraft). The world lives in the instance's `solo` folder.
//!
//! Mojang's server asks its user to accept the Minecraft EULA (`eula.txt`): the launcher writes
//! it only once the player has accepted it in the launcher (`Settings::minecraft_eula_accepted`).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::download::{self, FileSpec, Verify};
use crate::jobs::Job;
use crate::version::VersionJson;
use crate::{java, Core};

pub const EULA_URL: &str = "https://aka.ms/MinecraftEULA";
/// World generation on a first start can take a while on a slow disk.
const READY_TIMEOUT: Duration = Duration::from_secs(180);
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

/// The official server jar of a version, beside its client jar.
pub fn jar_path(core: &Core, id: &str) -> PathBuf {
    core.dirs.version_dir(id).join(format!("{id}-server.jar"))
}

/// Downloads the version's official server (hash-checked) and the Java it needs.
pub async fn prepare(core: &Core, job: &Job, v: &VersionJson, verify: Verify) -> Result<(PathBuf, PathBuf)> {
    let server = v
        .downloads
        .as_ref()
        .and_then(|d| d.server.as_ref())
        .with_context(|| format!("Mojang ne fournit pas de serveur pour Minecraft {}", v.id))?;
    let jar = jar_path(core, &v.id);
    job.set_stage(format!("Serveur officiel {}…", v.id));
    download::fetch_all(&core.http, job, vec![FileSpec::new(server.url.clone(), jar.clone(), server.sha1.clone(), server.size)], 1, verify).await?;
    job.set_stage("Java du serveur…");
    let java = java::ensure(core, job, None, v.java_major(), &v.java_component()).await?;
    Ok((jar, java))
}

/// A running local server.
pub struct LocalServer {
    pub port: u16,
    child: Child,
    stdin: Option<ChildStdin>,
}

impl LocalServer {
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Asks the server to save and stop, then waits; kills it if it does not stop in time.
    pub fn stop(mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"stop\n");
        }
        let deadline = Instant::now() + STOP_TIMEOUT;
        while Instant::now() < deadline {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts the server in `dir` and returns once it accepts players. Its output goes to `log`.
pub fn start(jar: &Path, java: &Path, dir: &Path, log: &Path, motd: &str) -> Result<LocalServer> {
    std::fs::create_dir_all(dir)?;
    let port = free_port()?;
    std::fs::write(dir.join("eula.txt"), "# Accepted by the player in YOUlauncher (https://aka.ms/MinecraftEULA)\neula=true\n")?;
    write_properties(&dir.join("server.properties"), port, motd)?;

    let mut cmd = Command::new(java);
    cmd.args(["-Xms512M", "-Xmx2G", "-jar"])
        .arg(jar)
        .arg("nogui")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().with_context(|| format!("Impossible de démarrer le serveur ({})", java.display()))?;
    let stdin = child.stdin.take();
    let (ready_tx, ready_rx) = mpsc::channel::<String>();
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::sync::Arc::new(std::sync::Mutex::new(std::fs::File::create(log).ok()));
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<_>)]
        .into_iter()
        .flatten()
    {
        let ready_tx = ready_tx.clone();
        let file = file.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(|l| l.ok()) {
                if let Some(f) = file.lock().expect("server log lock").as_mut() {
                    let _ = writeln!(f, "{line}");
                }
                let _ = ready_tx.send(line);
            }
        });
    }
    drop(ready_tx);

    let mut server = LocalServer { port, child, stdin };
    let deadline = Instant::now() + READY_TIMEOUT;
    let mut tail: Vec<String> = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match ready_rx.recv_timeout(left.min(Duration::from_millis(500))) {
            Ok(line) => {
                if is_ready_line(&line) {
                    return Ok(server);
                }
                tail.push(line);
                if tail.len() > 8 {
                    tail.remove(0);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            // Both output streams closed: the server has stopped.
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let _ = server.child.wait();
                bail!("Le serveur du monde solo s'est arrêté au démarrage :\n{}", tail.join("\n"));
            }
        }
        if Instant::now() >= deadline {
            server.stop();
            bail!("Le serveur du monde solo n'a pas démarré en {} s :\n{}", READY_TIMEOUT.as_secs(), tail.join("\n"));
        }
    }
}

/// `[..] [Server thread/INFO]: Done (1,116s)! For help, type "help" or "?"`
fn is_ready_line(line: &str) -> bool {
    line.contains("]: Done (") && line.contains("For help")
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).context("Aucun port libre pour le monde solo")?;
    Ok(listener.local_addr()?.port())
}

/// Sets what single player needs in `server.properties` and keeps the rest (seed, game mode…)
/// as the player may have changed it.
fn write_properties(path: &Path, port: u16, motd: &str) -> Result<()> {
    let forced = [
        ("server-ip", "127.0.0.1".to_string()),
        ("server-port", port.to_string()),
        // No authentication on a server only this computer can reach.
        ("online-mode", "false".to_string()),
        ("max-players", "1".to_string()),
        ("enable-query", "false".to_string()),
        ("enable-rcon", "false".to_string()),
    ];
    let mut lines: Vec<String> = std::fs::read_to_string(path).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default();
    if lines.is_empty() {
        lines.push(format!("motd={motd}"));
        lines.push("spawn-protection=0".into());
    }
    for (key, value) in forced {
        let entry = format!("{key}={value}");
        match lines.iter_mut().find(|l| l.split('=').next() == Some(key)) {
            Some(line) => *line = entry,
            None => lines.push(entry),
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    std::fs::write(path, text).context("Écriture de server.properties")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_line_is_the_vanilla_done_line() {
        assert!(is_ready_line("[14:26:20] [Server thread/INFO]: Done (1,116s)! For help, type \"help\" or \"?\""));
        assert!(!is_ready_line("[14:26:19] [Server thread/INFO]: Preparing level \"world\""));
    }

    #[test]
    fn properties_keep_the_players_settings_and_force_local_offline() {
        let dir = std::env::temp_dir().join(format!("youlauncher-solo-props-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("server.properties");
        std::fs::write(&path, "level-seed=42\nserver-port=25565\nonline-mode=true\ngamemode=1\n").unwrap();
        write_properties(&path, 50123, "Solo").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for expected in ["level-seed=42", "gamemode=1", "server-port=50123", "online-mode=false", "server-ip=127.0.0.1"] {
            assert!(text.lines().any(|l| l == expected), "{expected} missing in {text}");
        }
        assert!(!text.contains("server-port=25565"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
