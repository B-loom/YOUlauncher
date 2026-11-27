//! The solo world (YOUlauncher): `youlauncher-world`, Minecraft 1.19.2's server written in Rust on
//! Valence, started on this computer on a free port, its world in `saves/Monde Rust` of the game
//! folder. One per game; it stops with the game.
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

static WORLD: Mutex<Option<(Child, u16)>> = Mutex::new(None);

fn exe() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("YOULAUNCHER_WORLD_EXE") {
        return Some(PathBuf::from(path));
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    Some(dir.join(if cfg!(windows) {
        "youlauncher-world.exe"
    } else {
        "youlauncher-world"
    }))
}

/// The solo world's address, starting its server when it is not running.
pub fn start() -> Result<String, String> {
    let mut world = WORLD.lock().unwrap();
    if let Some((child, port)) = world.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            return Ok(format!("127.0.0.1:{port}"));
        }
    }
    let exe = exe()
        .filter(|p| p.is_file())
        .ok_or("Le monde solo (youlauncher-world) manque a cote du jeu.")?;
    let port = TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map_err(|e| format!("Pas de port libre pour le monde solo : {e}"))?
        .port();
    let dir = crate::paths::get_data_dir().join("saves").join("Monde Rust");
    let mut command = Command::new(&exe);
    command
        .arg("--port")
        .arg(port.to_string())
        .arg("--world")
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console beside the game.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Le monde solo ne demarre pas : {e}"))?;
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    for _ in 0..100 {
        if TcpStream::connect_timeout(&address, Duration::from_millis(100)).is_ok() {
            *world = Some((child, port));
            return Ok(address.to_string());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("Le monde solo s'est arrete ({status})."));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    Err("Le monde solo ne repond pas.".into())
}

/// Stops the solo world's server, if it runs.
pub fn stop() {
    if let Some((mut child, _)) = WORLD.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}
