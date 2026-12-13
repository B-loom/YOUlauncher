//! The Nintendo Switch homebrew's online account. The official Minecraft Launcher gives
//! `youlauncher-java-bridge.exe` the player's session each time it starts "YOUlauncher Rust
//! 26.3"; the bridge keeps a copy in the system's credential store (`secrets`), and the Comptes
//! page sends it to the Switch over the Wi-Fi, to the launcher waiting for it there with a code
//! (switch/crates/youlauncher-switch/src/switch/session.rs). Minecraft's tokens last 24 hours.
//!
//! The same message carries the proof that Minecraft Java Edition is on this PC, which the
//! Switch's launcher asks for once, at its first start, before anything plays: the versions the
//! official launcher downloaded (it downloads them only for an account that owns the game) and the
//! Minecraft profile it signed in. The Switch keeps what it waits for: the proof, or the session.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::{Core, official, secrets};

const KEY: &str = "switch-session";
/// The port the Switch's launcher listens on while it waits.
pub const PORT: u16 = 28773;
/// How long a kept session is sent: Minecraft's tokens last 24 hours.
const LIFETIME: u64 = 23 * 3600;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The session the official launcher gave the bridge, as the Switch reads it.
pub struct KeptSession {
    pub name: String,
    saved_at: u64,
    value: Value,
}

impl KeptSession {
    /// Whole hours it is still sent for (0: expired).
    pub fn hours_left(&self) -> u64 {
        (self.saved_at + LIFETIME).saturating_sub(now()) / 3600
    }
}

/// Keeps the session the bridge got (`name`, `uuid`, `access_token`, `user_type`).
pub fn keep(session: &Value) -> Result<()> {
    let mut value = session.clone();
    value["saved_at"] = json!(now());
    secrets::set(KEY, &value.to_string())
}

/// The kept session, expired or not.
pub fn kept() -> Result<Option<KeptSession>> {
    let Some(text) = secrets::get(KEY)? else { return Ok(None) };
    let value: Value = serde_json::from_str(&text).context("Session gardée illisible")?;
    let name = value["name"].as_str().unwrap_or_default().to_owned();
    let saved_at = value["saved_at"].as_u64().unwrap_or(0);
    Ok(Some(KeptSession { name, saved_at, value }))
}

/// What the Switch kept.
pub enum Sent {
    /// The account's session (Comptes on the Switch): its name.
    Session(String),
    /// The proof that Minecraft is on this PC (the Switch's first start): the official launcher's
    /// versions, and its Minecraft profile if it has one.
    Minecraft { versions: u64, profile: String },
}

/// Minecraft Java Edition on this PC: the official launcher's downloaded versions (a `.jar`
/// each), and the Minecraft profile of its signed-in account (only an account that owns the game
/// has one). None without both.
pub fn minecraft_proof(core: &Core) -> Option<(u64, String)> {
    let dir = official::dir(core)?;
    let versions = std::fs::read_dir(dir.join("versions"))
        .ok()?
        .flatten()
        .filter(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            e.path().join(format!("{id}.jar")).is_file()
        })
        .count() as u64;
    if versions == 0 {
        return None;
    }
    Some((versions, official_profile(&dir)?))
}

/// The Minecraft name of the official launcher's account (the active one first).
fn official_profile(dir: &std::path::Path) -> Option<String> {
    ["launcher_accounts_microsoft_store.json", "launcher_accounts.json"].iter().find_map(|file| {
        let value: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(file)).ok()?).ok()?;
        let accounts = value["accounts"].as_object()?;
        let name = |account: &Value| account["minecraftProfile"]["name"].as_str().filter(|n| !n.is_empty()).map(str::to_owned);
        value["activeAccountLocalId"]
            .as_str()
            .and_then(|id| accounts.get(id))
            .and_then(name)
            .or_else(|| accounts.values().find_map(name))
    })
}

/// The name whose skin goes to the Switch: the official launcher's profile, else the session's.
pub fn player_name(core: &Core) -> Option<String> {
    minecraft_proof(core).map(|(_, name)| name).or_else(|| kept().ok().flatten().map(|s| s.name).filter(|n| !n.is_empty()))
}

/// Sends to the Switch at `address` (its Wi-Fi address, shown with the code by its launcher) the
/// proof that Minecraft is on this PC and the kept session, whichever there is; the Switch keeps
/// the one it waits for. `skin`: the player's skin PNG, for the heads the Switch shows.
pub fn send(core: &Core, address: &str, code: &str, skin: Option<Vec<u8>>) -> Result<Sent> {
    let proof = minecraft_proof(core);
    let session = kept()?.filter(|s| s.hours_left() > 0);
    if proof.is_none() && session.is_none() {
        bail!("Minecraft Java Edition n'est pas sur ce PC : installe-le, connecte ton compte au launcher officiel et lance le jeu une fois.");
    }
    let code = code.trim();
    if code.len() != 4 || !code.chars().all(|c| c.is_ascii_digit()) {
        bail!("Le code de la Switch a 4 chiffres.");
    }
    let target = (address.trim(), PORT)
        .to_socket_addrs()
        .with_context(|| format!("Adresse de la Switch invalide : {address}"))?
        .next()
        .with_context(|| format!("Adresse de la Switch invalide : {address}"))?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
        .context("La Switch n'attend pas la session : sur la Switch, ouvre Comptes > « Recevoir la session du PC » (ou « Mettre à jour la session »), sur le même Wi-Fi, et entre le code affiché. Pour les packs et les mondes, ce sont les boutons d'en dessous.")?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let minecraft = proof.as_ref().map(|(versions, profile)| json!({ "versions": versions, "profile": profile }));
    let skin = skin.map(|png| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(png)
    });
    let message = json!({ "code": code, "minecraft": minecraft, "session": session.as_ref().map(|s| &s.value), "skin": skin });
    stream.write_all(format!("{message}\n").as_bytes())?;
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply).context("La Switch n'a pas répondu")?;
    match reply.trim() {
        "ok" => Ok(Sent::Session(session.map(|s| s.name).unwrap_or_default())),
        "ok minecraft" => {
            let (versions, profile) = proof.unwrap_or_default();
            Ok(Sent::Minecraft { versions, profile })
        },
        other => bail!("La Switch a refusé : {}", other.trim_start_matches("erreur : ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_session_lasts_23_hours() {
        let at = |saved_at| KeptSession { name: String::new(), saved_at, value: Value::Null };
        assert_eq!(at(now()).hours_left(), 23);
        assert_eq!(at(now() - 24 * 3600).hours_left(), 0);
    }
}

// ---- Files: resource packs and worlds (switch/crates/youlauncher-switch/src/switch/transfer.rs) ----

/// The port the Switch waits on for files, while its "Échanger avec le PC" window (or the game's
/// "Open Pack Folder") is open.
pub const EXCHANGE_PORT: u16 = 28774;

/// How far a transfer with the Switch is, for a progress bar: bytes done of `total` (0 while the
/// size is not known yet, as while the Switch zips a world).
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
}

impl Progress {
    fn start(&self, total: u64) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    /// 0.0 to 1.0; None while the size is not known.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32)
    }
}

/// `std::io::copy` of at most `limit` bytes, counted in `progress` as it goes.
fn copy_counted(from: &mut impl Read, to: &mut impl Write, limit: u64, progress: &Progress) -> std::io::Result<u64> {
    let mut buffer = vec![0u8; 256 * 1024];
    let mut copied = 0u64;
    while copied < limit {
        let want = buffer.len().min((limit - copied) as usize);
        let n = from.read(&mut buffer[..want])?;
        if n == 0 {
            break;
        }
        to.write_all(&buffer[..n])?;
        copied += n as u64;
        progress.done.store(copied, Ordering::Relaxed);
    }
    Ok(copied)
}

/// A world on the Switch: its folder under `saves/` and its size in bytes.
pub struct SwitchWorld {
    pub folder: String,
    pub bytes: u64,
}

/// One request to the Switch: its JSON line, then `payload`'s bytes; the reader, past the
/// answer's first line, and that line.
fn exchange(address: &str, code: &str, mut request: Value, payload: Option<(&Path, u64)>, progress: &Progress) -> Result<(BufReader<TcpStream>, String)> {
    let code = code.trim();
    if code.len() != 4 || !code.chars().all(|c| c.is_ascii_digit()) {
        bail!("Le code de la Switch a 4 chiffres.");
    }
    request["code"] = json!(code);
    // The fresher session goes along: the Switch keeps it in place of an older one of the same
    // account (never adds one it was signed out of).
    if let Ok(Some(session)) = kept() {
        if session.hours_left() > 0 {
            request["session"] = session.value.clone();
        }
    }
    let target = (address.trim(), EXCHANGE_PORT)
        .to_socket_addrs()
        .with_context(|| format!("Adresse de la Switch invalide : {address}"))?
        .next()
        .with_context(|| format!("Adresse de la Switch invalide : {address}"))?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
        .context("La Switch ne répond pas : ouvre « Échanger avec le PC » dans Captures et mondes, sur le même Wi-Fi.")?;
    // A world zips on the Switch before it comes: its SD card is slow.
    stream.set_read_timeout(Some(Duration::from_secs(600)))?;
    stream.write_all(format!("{request}\n").as_bytes())?;
    if let Some((path, size)) = payload {
        let mut file = std::fs::File::open(path).with_context(|| path.display().to_string())?;
        progress.start(size);
        let sent = copy_counted(&mut file, &mut stream, size, progress)?;
        if sent != size {
            bail!("{} : {sent} octets envoyés sur {size}", path.display());
        }
    }
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).context("La Switch n'a pas répondu")?;
    let line = line.trim().to_owned();
    if let Some(error) = line.strip_prefix("erreur : ") {
        bail!("La Switch a refusé : {error}");
    }
    Ok((reader, line))
}

/// A resource pack (`.zip`) to the Switch's `resourcepacks/`. Returns the Switch's message.
pub fn send_pack(address: &str, code: &str, pack: &Path, progress: &Progress) -> Result<String> {
    let size = std::fs::metadata(pack).with_context(|| pack.display().to_string())?.len();
    let name = pack.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (_, line) = exchange(address, code, json!({ "kind": "pack", "name": name, "size": size }), Some((pack, size)), progress)?;
    Ok(line.trim_start_matches("ok ").to_owned())
}

/// A world to the Switch's `saves/`: its folder (zipped on the way) or a world's `.zip`.
/// Returns the Switch's message.
pub fn send_world(core: &Core, address: &str, code: &str, world: &Path, progress: &Progress) -> Result<String> {
    let name = world.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Monde".into());
    let (zip, temporary) = if world.is_dir() {
        if !world.join("level.dat").is_file() {
            bail!("Ce dossier n'est pas un monde Minecraft (level.dat absent).");
        }
        let zip = crate::util::unique_dir(&core.dirs.cache(), "switch-world").with_extension("zip");
        crate::util::zip_dir(world, &zip, &name)?;
        (zip, true)
    } else {
        (world.to_owned(), false)
    };
    let result = (|| {
        let size = std::fs::metadata(&zip)?.len();
        let (_, line) = exchange(address, code, json!({ "kind": "world", "name": name, "size": size }), Some((&zip, size)), progress)?;
        Ok(line.trim_start_matches("ok ").to_owned())
    })();
    if temporary {
        std::fs::remove_file(&zip).ok();
    }
    result
}

/// The worlds on the Switch.
pub fn switch_worlds(address: &str, code: &str) -> Result<Vec<SwitchWorld>> {
    let (_, line) = exchange(address, code, json!({ "kind": "worlds" }), None, &Progress::default())?;
    let list: Vec<Value> = serde_json::from_str(&line).context("Réponse illisible de la Switch")?;
    Ok(list
        .iter()
        .filter_map(|w| Some(SwitchWorld { folder: w["folder"].as_str()?.to_owned(), bytes: w["bytes"].as_u64().unwrap_or(0) }))
        .collect())
}

/// A world of the Switch into `dest` (a folder the player chose), under its own folder name
/// (another if taken). Returns the world's folder.
pub fn fetch_world(core: &Core, address: &str, code: &str, folder: &str, dest: &Path, progress: &Progress) -> Result<PathBuf> {
    progress.start(0);
    let (mut reader, line) = exchange(address, code, json!({ "kind": "get_world", "folder": folder }), None, progress)?;
    let size: u64 = line.strip_prefix("ok ").and_then(|n| n.trim().parse().ok()).context("Réponse illisible de la Switch")?;
    let zip = crate::util::unique_dir(&core.dirs.cache(), "switch-world").with_extension("zip");
    let result = (|| {
        if let Some(parent) = zip.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(&zip)?;
        progress.start(size);
        let got = copy_counted(&mut reader, &mut file, size, progress)?;
        if got != size {
            bail!("Monde incomplet : {got} octets reçus sur {size}");
        }
        drop(file);
        std::fs::create_dir_all(dest)?;
        let target = crate::util::unique_dir(dest, folder);
        crate::util::extract_zip(&zip, &target, Some(&format!("{folder}/")))?;
        Ok(target)
    })();
    std::fs::remove_file(&zip).ok();
    result
}
