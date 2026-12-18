//! The phone and the Switch, as the PC and the Switch: the phone connects to the Switch's
//! "Échanger avec le PC" window (its address and 4-digit code, switch/.../transfer.rs) and asks
//! with the PC's own requests (crates/core/src/switch.rs `exchange`): the Switch's worlds, one of
//! them into the phone's `saves/`, a world or a resource pack of the phone to the Switch.
//!
//! Each task runs on its own thread; the launcher's window shows its progress and its result.

use crate::i18n::{tr, trf};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};


/// The port the Switch waits on for files (transfer.rs `PORT`).
const PORT: u16 = 28774;

/// A world on the Switch: its folder under `saves/` and its size in bytes.
#[derive(Clone)]
pub struct SwitchWorld {
    pub folder: String,
    pub bytes: u64,
}

/// What the link is doing or did, for the window.
#[derive(Clone, Default)]
pub struct State {
    /// The task under way: its text, bytes done of `total` (0: not known yet).
    pub doing: Option<(String, u64, u64)>,
    /// The Switch's worlds, once listed.
    pub worlds: Option<Vec<SwitchWorld>>,
    /// What happened, newest last: (text, good).
    pub log: Vec<(String, bool)>,
}

#[derive(Clone)]
pub struct Link {
    pub address: String,
    pub code: String,
    state: Arc<Mutex<State>>,
}

impl Link {
    pub fn new(address: String, code: String) -> Self {
        Self { address: address.trim().to_owned(), code: code.trim().to_owned(), state: Arc::default() }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn busy(&self) -> bool {
        self.state().doing.is_some()
    }

    fn set_doing(&self, doing: Option<(String, u64, u64)>) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).doing = doing;
    }

    fn progress(&self, done: u64, total: u64) {
        if let Some(doing) = self.state.lock().unwrap_or_else(|e| e.into_inner()).doing.as_mut() {
            doing.1 = done;
            doing.2 = total;
        }
    }

    fn told(&self, text: String, good: bool) {
        log!("switch link: {text}");
        self.state.lock().unwrap_or_else(|e| e.into_inner()).log.push((text, good));
    }

    /// Runs `task` on its own thread, `what` shown meanwhile; its message (or error) goes to the log.
    fn spawn(&self, what: String, task: impl FnOnce(&Link) -> Result<String, String> + Send + 'static) {
        if self.busy() {
            return;
        }
        self.set_doing(Some((what, 0, 0)));
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("switch link".into()).stack_size(512 << 10).spawn(move || {
            let result = task(&me);
            me.set_doing(None);
            match result {
                Ok(text) if text.is_empty() => {}
                Ok(text) => me.told(text, true),
                Err(e) => me.told(e, false),
            }
        });
        if let Err(e) = spawned {
            self.set_doing(None);
            self.told(e.to_string(), false);
        }
    }

    /// The Switch's worlds.
    pub fn list(&self) {
        self.spawn(tr("Connexion à la Switch").to_owned(), |me| {
            let (_, line) = me.request(json!({ "kind": "worlds" }), None)?;
            let list: Vec<Value> = serde_json::from_str(&line).map_err(|_| "réponse illisible de la Switch".to_owned())?;
            let worlds: Vec<SwitchWorld> = list
                .iter()
                .filter_map(|w| Some(SwitchWorld { folder: w["folder"].as_str()?.to_owned(), bytes: w["bytes"].as_u64().unwrap_or(0) }))
                .collect();
            let n = worlds.len();
            me.state.lock().unwrap_or_else(|e| e.into_inner()).worlds = Some(worlds);
            Ok(trf("Connecté à la Switch : {} monde(s).", &[&n]))
        });
    }

    /// A world of the Switch into the phone's `saves/`.
    pub fn fetch_world(&self, folder: String, saves: PathBuf) {
        self.spawn(trf("Préparation du monde « {} » sur la Switch", &[&folder]), move |me| {
            let (mut reader, line) = me.request(json!({ "kind": "get_world", "folder": folder }), None)?;
            let size: u64 = line.strip_prefix("ok ").and_then(|n| n.trim().parse().ok()).ok_or_else(|| "réponse illisible de la Switch".to_owned())?;
            let zip = crate::system::paths().root.join("switch-world.zip");
            let result = (|| {
                let mut file = std::fs::File::create(&zip).map_err(|e| e.to_string())?;
                me.set_doing(Some((trf("Réception du monde « {} »", &[&folder]), 0, size)));
                let got = me.copy(&mut reader, &mut file, size).map_err(|e| e.to_string())?;
                if got != size {
                    return Err(format!("monde incomplet : {got} octets reçus sur {size}"));
                }
                drop(file);
                me.set_doing(Some((trf("Installation du monde « {} »", &[&folder]), 0, 0)));
                crate::transfer::unpack_world(&zip, &saves, &folder)
            })();
            let _ = std::fs::remove_file(&zip);
            result.map(|folder| trf("Monde « {} » reçu de la Switch.", &[&folder]))
        });
    }

    /// A world of the phone (its folder) to the Switch.
    pub fn send_world(&self, world: PathBuf) {
        let name = world.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tr("Monde").into());
        self.spawn(trf("Préparation du monde « {} »", &[&name]), move |me| {
            let zip = crate::system::paths().root.join("switch-send.zip");
            let result = (|| {
                crate::transfer::pack_world(&world, &name, &zip)?;
                let size = std::fs::metadata(&zip).map_err(|e| e.to_string())?.len();
                me.set_doing(Some((trf("Envoi du monde « {} » à la Switch", &[&name]), 0, size)));
                let (_, line) = me.request(json!({ "kind": "world", "name": name, "size": size }), Some((&zip, size)))?;
                Ok(line.trim_start_matches("ok ").to_owned())
            })();
            let _ = std::fs::remove_file(&zip);
            result
        });
    }

    /// A resource pack (`.zip`) of the phone to the Switch's `resourcepacks/`.
    pub fn send_pack(&self, pack: PathBuf) {
        let name = pack.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.spawn(trf("Envoi du pack {} à la Switch", &[&name]), move |me| {
            let size = std::fs::metadata(&pack).map_err(|e| e.to_string())?.len();
            let (_, line) = me.request(json!({ "kind": "pack", "name": name, "size": size }), Some((&pack, size)))?;
            Ok(line.trim_start_matches("ok ").to_owned())
        });
    }

    /// `std::io::copy` of at most `limit` bytes, shown as it goes.
    fn copy(&self, from: &mut impl Read, to: &mut impl Write, limit: u64) -> std::io::Result<u64> {
        let mut buffer = vec![0u8; 128 * 1024];
        let mut copied = 0u64;
        while copied < limit {
            let want = buffer.len().min((limit - copied) as usize);
            let n = from.read(&mut buffer[..want])?;
            if n == 0 {
                break;
            }
            to.write_all(&buffer[..n])?;
            copied += n as u64;
            self.progress(copied, limit);
        }
        Ok(copied)
    }

    /// One request to the Switch: its JSON line, then `payload`'s bytes; the reader, past the
    /// answer's first line, and that line (crates/core/src/switch.rs `exchange`).
    fn request(&self, mut request: Value, payload: Option<(&Path, u64)>) -> Result<(BufReader<TcpStream>, String), String> {
        if self.code.len() != 4 || !self.code.chars().all(|c| c.is_ascii_digit()) {
            return Err("le code de la Switch a 4 chiffres".to_owned());
        }
        request["code"] = json!(self.code);
        let target = (self.address.as_str(), PORT)
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.next())
            .ok_or_else(|| format!("adresse de la Switch invalide : {}", self.address))?;
        let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
            .map_err(|_| "la Switch ne répond pas : ouvre « Échanger avec le PC » dans Captures et mondes, sur le même Wi-Fi".to_owned())?;
        // A world zips on the Switch before it comes: its SD card is slow.
        let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
        stream.write_all(format!("{request}\n").as_bytes()).map_err(|e| e.to_string())?;
        if let Some((path, size)) = payload {
            let mut file = std::fs::File::open(path).map_err(|e| format!("{} : {e}", path.display()))?;
            let sent = self.copy(&mut file, &mut stream, size).map_err(|e| e.to_string())?;
            if sent != size {
                return Err(format!("{sent} octets envoyés sur {size}"));
            }
        }
        stream.flush().map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|_| "la Switch n'a pas répondu".to_owned())?;
        let line = line.trim().to_owned();
        if let Some(error) = line.strip_prefix("erreur : ") {
            return Err(format!("la Switch a refusé : {error}"));
        }
        Ok((reader, line))
    }
}
