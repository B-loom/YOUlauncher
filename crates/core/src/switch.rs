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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

/// The device Comptes > Console et téléphone talks to: the Switch, or YOUlauncher for Android.
static ANDROID: AtomicBool = AtomicBool::new(false);

/// Chooses the device the next requests are for (`device` in each: the other one refuses them).
pub fn target(android: bool) {
    ANDROID.store(android, Ordering::Relaxed);
}

/// "La Switch" or "Le téléphone", for the errors.
fn who() -> &'static str {
    if ANDROID.load(Ordering::Relaxed) { "Le téléphone" } else { "La Switch" }
}

fn device() -> &'static str {
    if ANDROID.load(Ordering::Relaxed) { "android" } else { "switch" }
}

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

/// Keeps the session of the Microsoft account signed in to YOUlauncher (the active one, else the
/// first), renewed if needed, as the bridge does for the official launcher's. Nothing without one.
pub async fn keep_account(core: &Core) {
    use crate::accounts::{AccountKind, Accounts};
    let accounts = Accounts::load(core);
    let microsoft = |a: &&crate::accounts::Account| a.kind == AccountKind::Microsoft;
    let Some(account) = accounts.active().filter(microsoft).or_else(|| accounts.list.iter().find(microsoft)).cloned() else {
        return;
    };
    match crate::accounts::session(core, &account).await {
        Ok(s) => {
            let value = json!({ "name": s.name, "uuid": s.uuid, "access_token": s.access_token, "user_type": "msa" });
            if let Err(e) = keep(&value) {
                eprintln!("YOUlauncher: session pour la console : {e:#}");
            }
        },
        Err(e) => eprintln!("YOUlauncher: session pour la console : {e:#}"),
    }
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
        .with_context(|| if ANDROID.load(Ordering::Relaxed) { "Le téléphone n'attend pas la session : dans YOUlauncher sur le téléphone, ouvre Comptes > « Recevoir la session du PC », sur le même Wi-Fi, et entre le code affiché.".to_owned() } else { "La Switch n'attend pas la session : sur la Switch, ouvre Comptes > « Recevoir la session du PC » (ou « Mettre à jour la session »), sur le même Wi-Fi, et entre le code affiché. Pour les packs et les mondes, ce sont les boutons d'en dessous.".to_owned() })?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let minecraft = proof.as_ref().map(|(versions, profile)| json!({ "versions": versions, "profile": profile }));
    let skin = skin.map(|png| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(png)
    });
    let message = json!({ "code": code, "device": device(), "minecraft": minecraft, "session": session.as_ref().map(|s| &s.value), "skin": skin });
    stream.write_all(format!("{message}\n").as_bytes())?;
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply).with_context(|| format!("{} n'a pas répondu", who()))?;
    match reply.trim() {
        "ok" => Ok(Sent::Session(session.map(|s| s.name).unwrap_or_default())),
        "ok minecraft" => {
            let (versions, profile) = proof.unwrap_or_default();
            Ok(Sent::Minecraft { versions, profile })
        },
        other => bail!("{} a refusé : {}", who(), other.trim_start_matches("erreur : ")),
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
    request["device"] = json!(device());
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
        .with_context(|| if ANDROID.load(Ordering::Relaxed) { "Le téléphone ne répond pas : dans YOUlauncher sur le téléphone, ouvre « Échanger avec le PC », sur le même Wi-Fi." } else { "La Switch ne répond pas : ouvre « Échanger avec le PC » dans Captures et mondes, sur le même Wi-Fi." })?;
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
    reader.read_line(&mut line).with_context(|| format!("{} n'a pas répondu", who()))?;
    let line = line.trim().to_owned();
    if let Some(error) = line.strip_prefix("erreur : ") {
        bail!("{} a refusé : {error}", who());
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

/// Everything of a game folder on the PC (its `saves/` worlds and `resourcepacks/` packs) to the
/// Switch or the phone, one after the other. `step` says which, for the progress bar.
/// Returns how many worlds and packs went.
pub fn send_all(core: &Core, address: &str, code: &str, game: &Path, step: &dyn Fn(String), progress: &Progress) -> Result<(usize, usize)> {
    let listed = |dir: &str, keep: &dyn Fn(&Path) -> bool| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(game.join(dir)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| keep(p)).collect();
        found.sort();
        found
    };
    let worlds = listed("saves", &|p| p.join("level.dat").is_file());
    let packs = listed("resourcepacks", &|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")));
    if worlds.is_empty() && packs.is_empty() {
        bail!("Rien à envoyer : ce dossier n'a ni saves/ avec des mondes, ni resourcepacks/ avec des packs (.zip).");
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for (n, world) in worlds.iter().enumerate() {
        step(format!("Monde {}/{} : {}", n + 1, worlds.len(), name(world)));
        send_world(core, address, code, world, progress)?;
    }
    for (n, pack) in packs.iter().enumerate() {
        step(format!("Pack {}/{} : {}", n + 1, packs.len(), name(pack)));
        send_pack(address, code, pack, progress)?;
    }
    Ok((worlds.len(), packs.len()))
}

/// Every world of the Switch or the phone into `dest`, one after the other (`fetch_world`).
/// Returns how many came.
pub fn fetch_all(core: &Core, address: &str, code: &str, dest: &Path, step: &dyn Fn(String), progress: &Progress) -> Result<usize> {
    let worlds = switch_worlds(address, code)?;
    if worlds.is_empty() {
        bail!("Aucun monde à récupérer.");
    }
    for (n, world) in worlds.iter().enumerate() {
        step(format!("Monde {}/{} : {}", n + 1, worlds.len(), world.folder));
        fetch_world(core, address, code, &world.folder, dest, progress)?;
    }
    Ok(worlds.len())
}

// ---- The game's resources to YOUlauncher for Android (android/.../transfer.rs `resources`) ----

/// One file of a tar: its path inside (with `/`), on disk, and its size.
struct TarFile {
    name: String,
    path: PathBuf,
    size: u64,
}

fn tar_files(dir: &Path, inside: &str, out: &mut Vec<TarFile>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let name = if inside.is_empty() { name } else { format!("{inside}/{name}") };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            tar_files(&entry.path(), &name, out)?;
        } else if kind.is_file() {
            out.push(TarFile { size: entry.metadata()?.len(), path: entry.path(), name });
        }
    }
    Ok(())
}

const fn padded(n: u64) -> u64 {
    n.div_ceil(512) * 512
}

/// A tar header block (ustar, GNU's `L` entry before a name longer than 100 bytes).
fn tar_header(name: &[u8], size: u64, kind: u8) -> [u8; 512] {
    let mut h = [0u8; 512];
    let n = name.len().min(100);
    h[..n].copy_from_slice(&name[..n]);
    h[100..107].copy_from_slice(b"0000644");
    h[108..115].copy_from_slice(b"0000000");
    h[116..123].copy_from_slice(b"0000000");
    h[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
    h[136..147].copy_from_slice(b"00000000000");
    h[156] = kind;
    h[257..265].copy_from_slice(b"ustar  \0");
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|b| *b as u32).sum();
    h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    h
}

/// The bytes a file takes in the tar: its long name's entry if any, its header and its data.
fn tar_size(file: &TarFile) -> u64 {
    let long = if file.name.len() > 100 { 512 + padded(file.name.len() as u64 + 1) } else { 0 };
    long + 512 + padded(file.size)
}

/// The game's resources Horizon prepared on this PC from the player's own Minecraft 26.3, to
/// YOUlauncher for Android, which waits with an address and a code (Captures et mondes > Échanger
/// avec le PC, or its first start). Sent as a tar, made on the way. Returns the phone's message.
pub fn send_resources(address: &str, code: &str, resources: &Path, progress: &Progress) -> Result<String> {
    let code = code.trim();
    if code.len() != 4 || !code.chars().all(|c| c.is_ascii_digit()) {
        bail!("Le code du téléphone a 4 chiffres.");
    }
    let mut files = Vec::new();
    tar_files(resources, "", &mut files).with_context(|| resources.display().to_string())?;
    if !files.iter().any(|f| f.name == "horizon-resources.json") {
        bail!("Les ressources du moteur ne sont pas complètes sur ce PC : lance une fois l'instance Rust 26.3.");
    }
    let size = files.iter().map(tar_size).sum::<u64>() + 1024;
    let target = (address.trim(), EXCHANGE_PORT)
        .to_socket_addrs()
        .with_context(|| format!("Adresse du téléphone invalide : {address}"))?
        .next()
        .with_context(|| format!("Adresse du téléphone invalide : {address}"))?;
    let stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
        .context("Le téléphone ne répond pas : dans YOUlauncher pour Android, ouvre Captures et mondes > Échanger avec le PC, sur le même Wi-Fi.")?;
    stream.set_read_timeout(Some(Duration::from_secs(600)))?;
    let mut out = std::io::BufWriter::with_capacity(1 << 20, &stream);
    out.write_all(format!("{}\n", json!({ "code": code, "device": device(), "kind": "resources", "size": size })).as_bytes())?;
    progress.start(size);
    let mut sent = 0u64;
    let mut buffer = vec![0u8; 256 * 1024];
    for file in &files {
        if file.name.len() > 100 {
            let mut long = file.name.as_bytes().to_vec();
            long.push(0);
            out.write_all(&tar_header(b"././@LongLink", long.len() as u64, b'L'))?;
            long.resize(padded(long.len() as u64) as usize, 0);
            out.write_all(&long)?;
        }
        out.write_all(&tar_header(file.name.as_bytes(), file.size, b'0'))?;
        let mut from = std::fs::File::open(&file.path).with_context(|| file.path.display().to_string())?.take(file.size);
        let mut copied = 0u64;
        loop {
            let n = from.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            out.write_all(&buffer[..n])?;
            copied += n as u64;
        }
        if copied != file.size {
            bail!("{} a changé pendant l'envoi.", file.path.display());
        }
        out.write_all(&vec![0u8; (padded(file.size) - file.size) as usize])?;
        sent += tar_size(file);
        progress.done.store(sent, Ordering::Relaxed);
    }
    out.write_all(&[0u8; 1024])?;
    out.flush()?;
    drop(out);
    progress.done.store(size, Ordering::Relaxed);
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply).context("Le téléphone n'a pas répondu")?;
    let reply = reply.trim();
    if let Some(error) = reply.strip_prefix("erreur : ") {
        bail!("Le téléphone a refusé : {error}");
    }
    Ok(reply.trim_start_matches("ok ").to_owned())
}

#[cfg(test)]
mod tar_tests {
    use super::*;

    #[test]
    fn a_header_has_its_checksum_and_size() {
        let h = tar_header(b"a/b.txt", 1234, b'0');
        assert_eq!(&h[124..135], b"00000002322");
        let mut copy = h;
        copy[148..156].copy_from_slice(b"        ");
        let sum: u32 = copy.iter().map(|b| *b as u32).sum();
        assert_eq!(std::str::from_utf8(&h[148..154]).unwrap(), format!("{sum:06o}"));
    }

    #[test]
    fn a_long_name_takes_its_own_entry() {
        let file = TarFile { name: "x".repeat(150), path: PathBuf::new(), size: 10 };
        assert_eq!(tar_size(&file), 512 + 512 + 512 + 512);
    }
}
