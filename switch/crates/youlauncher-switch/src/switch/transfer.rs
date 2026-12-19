//! Files between YOUlauncher on the PC and the Switch over the Wi-Fi: resource packs and worlds
//! sent from the PC, worlds the PC takes back (crates/core/src/switch.rs `Exchange`). The Switch
//! waits on [`PORT`] with a code it shows, as for the session (session.rs, whose port it leaves
//! free); the PC connects and asks.
//!
//! Each request is one JSON line, `{"code", "kind", ...}`, then its bytes:
//! - `pack` (`name`, `size`): a resource pack's zip, saved in the game's `resourcepacks/`;
//! - `world` (`name`, `size`): a world's zip, unpacked in `saves/` under a free folder name;
//! - `worlds`: the answer is a JSON line, the worlds `[{"folder", "bytes"}]`;
//! - `get_world` (`folder`): the answer is `ok <size>`, then that world's zip;
//! - `resources` (`size`): the game's resources Horizon prepared on the PC, as a tar (from the
//!   launcher only, not while the game runs).
//!
//! The answer is a line, `ok ...` or `erreur : ...`. Everything stays under
//! `sdmc:/switch/YOUlauncher/` (the game's folder and a temporary zip beside it).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::log;

/// The port the Switch waits on for files (the session's is 28773).
pub const PORT: u16 = 28774;
/// The largest file taken: a world or a pack.
const MAX_BYTES: u64 = 2 << 30;
/// Wrong codes before the Switch stops listening.
const TRIES: u32 = 5;

/// The exchange the game's "Open Pack Folder" started, until the game ends ([`end_game_exchange`]).
static GAME_EXCHANGE: Mutex<Option<Exchange>> = Mutex::new(None);

/// The game's "Open Pack Folder" (horizon-client desktop.rs `FOLDER_HANDLER`): the Switch waits
/// for the PC's packs in `dir`, and the toast says how to send them.
pub fn game_folder(dir: &Path) -> Result<String, String> {
    let mut slot = GAME_EXCHANGE.lock().unwrap_or_else(|e| e.into_inner());
    // Another folder than the one shared: the exchange starts again for it.
    if slot.as_ref().is_some_and(|exchange| exchange.share != dir) {
        slot.take();
    }
    if slot.is_none() {
        // The game's packs and worlds, whichever of its folders asked (packs, a world, backups);
        // the PC's file explorer sees only that folder.
        let game = GAME_DIR.get().cloned().or_else(|| dir.parent().map(Path::to_path_buf)).ok_or_else(|| "dossier du jeu introuvable".to_owned())?;
        *slot = Some(Exchange::start(game.join("resourcepacks"), game.join("saves"), None, dir.to_path_buf())?);
        POLLED.store(now_ms(), Ordering::Relaxed);
        watch_game_window();
    }
    drop(slot);
    Ok(game_status().unwrap_or_default())
}

/// When the game's window over the exchange last asked for its text ([`game_status`]), in
/// milliseconds since the homebrew started.
static POLLED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// The game's window closed (it no longer asks for its text): the exchange stops, and with it the
/// folder the PC's file explorer had open, as the launcher's does when its window closes.
fn watch_game_window() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("pc exchange window".into()).stack_size(64 << 10).spawn(|| loop {
        std::thread::sleep(Duration::from_millis(500));
        let open = GAME_EXCHANGE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if open && now_ms().saturating_sub(POLLED.load(Ordering::Relaxed)) > 2_000 {
            log!("transfer: the game's window closed");
            end_game_exchange();
        }
    });
}

/// The game's folder (its `resourcepacks` and `saves`), for [`open_on_pc`].
pub static GAME_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The game's "Open World Folder" and other folder buttons (horizon-client desktop.rs
/// `OPEN_PATH`): a Switch has no file manager, so the exchange with the PC starts, and a notice
/// says where to enter its address and code; the PC then fetches the world.
pub fn open_on_pc(path: &Path) -> std::io::Result<()> {
    game_folder(path).map_err(std::io::Error::other)?;
    let (address, code) = {
        let slot = GAME_EXCHANGE.lock().unwrap_or_else(|e| e.into_inner());
        let exchange = slot.as_ref().ok_or_else(|| std::io::Error::other("échange indisponible"))?;
        (exchange.address.clone(), exchange.code.clone())
    };
    horizon_client::android::notice(
        "Voir le monde sur le PC",
        &format!("Sur le PC : YOUlauncher > Comptes > Nintendo Switch > Mondes de la Switch. Adresse : {address}   Code : {code}"),
    );
    Ok(())
}

/// What the game's exchange has received, newest last.
static GAME_LOG: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

/// The game's window over the pack screen, as it is now (horizon-client desktop.rs
/// `FOLDER_STATUS`): where to send from, the transfer under way, what came.
pub fn game_status() -> Option<String> {
    let slot = GAME_EXCHANGE.lock().unwrap_or_else(|e| e.into_inner());
    let exchange = slot.as_ref()?;
    POLLED.store(now_ms(), Ordering::Relaxed);
    let mut log = GAME_LOG.lock().unwrap_or_else(|e| e.into_inner());
    log.extend(exchange.take_events());
    let mut text = format!(
        "Sur le PC : YOUlauncher > Comptes > Console et téléphone > Nintendo Switch : packs et mondes, dans les deux sens.\n\nAdresse : {}     Code : {}\n\n",
        exchange.address, exchange.code
    );
    if exchange.ftp.is_some() {
        text.push_str(&format!(
            "Ou comme avec un câble USB : dans l'Explorateur de fichiers du PC, tape dans la barre d'adresse\nftp://switch:{}@{}:{}/\n\n",
            exchange.code,
            exchange.address,
            super::ftp::PORT
        ));
    }
    match exchange.doing() {
        Some(doing) => match doing.fraction() {
            Some(f) => text.push_str(&format!("{} : {} %", doing.what, (f * 100.0).round() as u32)),
            None => text.push_str(&format!("{}…", doing.what)),
        },
        None if log.is_empty() => text.push_str("En attente du PC…"),
        None => {},
    }
    for (line, good) in log.iter().rev().take(3) {
        text.push_str(&format!("\n{}{line}", if *good { "- " } else { "! " }));
    }
    text.push_str("\n\nFerme cette fenêtre quand c'est fini : les packs et mondes reçus sont dans leurs listes.");
    Some(text)
}

/// The game ended: the exchange it started stops.
pub fn end_game_exchange() {
    GAME_EXCHANGE.lock().unwrap_or_else(|e| e.into_inner()).take();
    GAME_LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The Switch waiting for the PC, on its own thread until dropped.
pub struct Exchange {
    pub code: String,
    pub address: Ipv4Addr,
    /// What happened, newest last, for the screen.
    events: Arc<Mutex<Vec<(String, bool)>>>,
    stop: Arc<AtomicBool>,
    doing: Arc<Mutex<Option<Doing>>>,
    /// The game's folder for the PC's file explorer (ftp.rs), with the same code; None if its
    /// port could not open.
    pub ftp: Option<super::ftp::Ftp>,
    /// The one folder the PC's file explorer sees.
    pub share: PathBuf,
}

/// The transfer under way, for a progress bar: what it is, bytes done of `total` (0: not known,
/// as while a world is zipped).
#[derive(Clone)]
pub struct Doing {
    pub what: String,
    pub done: u64,
    pub total: u64,
}

impl Doing {
    /// 0.0 to 1.0; None while the size is not known.
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f64 / self.total as f64).min(1.0) as f32)
    }
}

impl Exchange {
    /// Waits for the PC: packs go to `packs`, worlds to `saves` (and come from there), the game's
    /// resources to `resources` (None while the game runs: it reads them). The PC's file explorer
    /// sees `share` alone.
    pub fn start(packs: PathBuf, saves: PathBuf, resources: Option<PathBuf>, share: PathBuf) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(|e| format!("port {PORT} : {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let mut n = [0u8; 4];
        unsafe { nx_sys::randomGet(n.as_mut_ptr().cast(), n.len()) };
        let code = format!("{:04}", u32::from_le_bytes(n) % 10_000);
        let events = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let doing = Arc::new(Mutex::new(None));
        let _ = std::fs::create_dir_all(&share);
        let ftp = match super::ftp::Ftp::start(share.clone(), code.clone()) {
            Ok(ftp) => Some(ftp),
            Err(e) => {
                log!("ftp: {e}");
                None
            },
        };
        let me = Self { code: code.clone(), address: super::remote::console_address(), events: events.clone(), stop: stop.clone(), doing: doing.clone(), ftp, share };
        let place = Place { packs, saves, resources, doing };
        std::thread::Builder::new()
            .name("pc exchange".into())
            .stack_size(256 << 10)
            .spawn(move || serve(listener, code, place, events, stop))
            .map_err(|e| e.to_string())?;
        log!("transfer: waiting for the PC on {}:{PORT}", me.address);
        Ok(me)
    }

    /// What happened since the last call: (text, good).
    pub fn take_events(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut *self.events.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The transfer under way, if any.
    pub fn doing(&self) -> Option<Doing> {
        self.doing.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Exchange {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

struct Place {
    packs: PathBuf,
    saves: PathBuf,
    resources: Option<PathBuf>,
    doing: Arc<Mutex<Option<Doing>>>,
}

impl Place {
    fn set(&self, doing: Option<Doing>) {
        *self.doing.lock().unwrap_or_else(|e| e.into_inner()) = doing;
    }

    fn progress(&self, done: u64) {
        if let Some(doing) = self.doing.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            doing.done = done;
        }
    }

    /// `std::io::copy` of at most `limit` bytes, shown as `what` while it goes.
    fn copy(&self, what: String, from: &mut impl Read, to: &mut impl Write, limit: u64) -> std::io::Result<u64> {
        self.set(Some(Doing { what, done: 0, total: limit }));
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
            self.progress(copied);
        }
        Ok(copied)
    }
}

fn serve(listener: TcpListener, code: String, place: Place, events: Arc<Mutex<Vec<(String, bool)>>>, stop: Arc<AtomicBool>) {
    let mut wrong = 0;
    while !stop.load(Ordering::Acquire) {
        let Ok((stream, peer)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let answer = handle(stream, &code, &place);
        place.set(None);
        let event = match answer {
            Ok(Some(done)) => {
                log!("transfer: {done} ({peer})");
                Some((done, true))
            },
            Ok(None) => None,
            Err(Refusal::Code) => {
                wrong += 1;
                log!("transfer: wrong code from {peer}");
                Some(("Code faux.".to_owned(), false))
            },
            Err(Refusal::Other(e)) => {
                log!("transfer: {e} ({peer})");
                Some((e, false))
            },
        };
        if let Some(event) = event {
            events.lock().unwrap_or_else(|e| e.into_inner()).push(event);
        }
        if wrong >= TRIES {
            events.lock().unwrap_or_else(|e| e.into_inner()).push(("Trop de codes faux : la Switch n'attend plus.".to_owned(), false));
            break;
        }
    }
    log!("transfer: no longer waiting");
}

enum Refusal {
    Code,
    Other(String),
}

impl From<std::io::Error> for Refusal {
    fn from(e: std::io::Error) -> Self {
        Refusal::Other(e.to_string())
    }
}

/// One request: what was done, for the screen (None for a listing).
fn handle(stream: TcpStream, code: &str, place: &Place) -> Result<Option<String>, Refusal> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    // One socket read through a buffer and written directly (`&TcpStream` does both; Horizon
    // has no `try_clone`, connection.rs).
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    (&mut reader).take(16 * 1024).read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line).map_err(|e| Refusal::Other(format!("message illisible ({e})")))?;
    let mut out = &stream;
    if request["code"].as_str() != Some(code) {
        let _ = out.write_all(b"erreur : code faux\n");
        return Err(Refusal::Code);
    }
    // The PC chose the other device (`device`, YOUlauncher 1.0.4).
    if request["device"].as_str() == Some("android") {
        let _ = out.write_all("erreur : ceci est une Nintendo Switch : sur le PC, dans Comptes > Console et téléphone, choisis « Nintendo Switch »\n".as_bytes());
        return Err(Refusal::Other("ceci est une Nintendo Switch : sur le PC, dans Comptes > Console et téléphone, choisis « Nintendo Switch »".to_owned()));
    }
    // The PC's session, if fresher than the kept one (Comptes' time left).
    if super::session::refresh(&request["session"]) {
        log!("transfer: the PC's newer session kept");
    }
    let result = match request["kind"].as_str() {
        Some("pack") => receive_pack(&request, &mut reader, place).map(Some),
        Some("world") => receive_world(&request, &mut reader, place).map(Some),
        Some("worlds") => {
            let list = worlds(&place.saves);
            let _ = out.write_all(format!("{}\n", Value::Array(list)).as_bytes());
            return Ok(None);
        },
        Some("get_world") => return send_world(&request, &mut out, place),
        Some("resources") => receive_resources(&request, &mut reader, place).map(Some),
        _ => Err("demande inconnue".to_owned()),
    };
    let reply = match &result {
        Ok(done) => format!("ok {}\n", done.as_deref().unwrap_or_default()),
        Err(e) => format!("erreur : {e}\n"),
    };
    let _ = out.write_all(reply.as_bytes());
    result.map_err(Refusal::Other)
}

/// The game's files from the PC: a tar of what Horizon prepared from the player's own Minecraft
/// 26.3 (never in the homebrew: Mojang's files). Unpacked beside the old ones, which it replaces
/// only once complete (its manifest, `horizon-resources.json`, is there); the game then makes its
/// `horizon-data.bin` again from them.
fn receive_resources(request: &Value, from: &mut impl Read, place: &Place) -> Result<String, String> {
    let Some(resources) = &place.resources else {
        return Err("quitte le jeu, puis envoie les ressources depuis l'écran du launcher (Échanger avec le PC)".to_owned());
    };
    let size = request["size"].as_u64().filter(|n| *n > 0 && *n <= 8 << 30).ok_or_else(|| "taille invalide".to_owned())?;
    let root = resources.parent().ok_or_else(|| "dossier introuvable".to_owned())?;
    let new = root.join("resources.new");
    let old = root.join("resources.old");
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let mut limited = from.take(size);
    let unpacked = place.untar(&mut limited, &new, size);
    // A tar ends with padding: read to the size the PC said.
    let _ = std::io::copy(&mut limited, &mut std::io::sink());
    let result = unpacked.and_then(|files| {
        if !new.join("horizon-resources.json").is_file() {
            return Err("ces fichiers ne sont pas des ressources préparées (horizon-resources.json absent)".to_owned());
        }
        if resources.exists() {
            std::fs::rename(resources, &old).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&new, resources).map_err(|e| e.to_string())?;
        Ok(files)
    });
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    result.map(|files| format!("Ressources du jeu reçues ({files} fichiers, {} Mo).", size >> 20))
}

impl Place {
    /// The PC's tar (`crates/core/src/switch.rs` `send_resources`: ustar files, GNU long names)
    /// into `dest`, counted as it comes. Returns the number of files.
    fn untar(&self, from: &mut impl Read, dest: &Path, size: u64) -> Result<usize, String> {
        self.set(Some(Doing { what: "Réception des ressources du jeu".to_owned(), done: 0, total: size }));
        let mut done = 0u64;
        let mut files = 0usize;
        let mut long: Option<String> = None;
        let mut header = [0u8; 512];
        let mut buffer = vec![0u8; 128 * 1024];
        loop {
            from.read_exact(&mut header).map_err(|e| format!("archive : {e}"))?;
            done += 512;
            if header.iter().all(|b| *b == 0) {
                return Ok(files);
            }
            let octal = |field: &[u8]| {
                let text = std::str::from_utf8(field).unwrap_or("").trim_matches(|c: char| c == '\0' || c == ' ');
                u64::from_str_radix(text, 8).map_err(|_| "archive : taille illisible".to_owned())
            };
            let length = octal(&header[124..136])?;
            let padded = length.div_ceil(512) * 512;
            let kind = header[156];
            if kind == b'L' {
                let mut name = vec![0u8; padded as usize];
                from.read_exact(&mut name).map_err(|e| format!("archive : {e}"))?;
                done += padded;
                name.truncate(length as usize);
                long = Some(String::from_utf8_lossy(&name).trim_end_matches('\0').to_owned());
                continue;
            }
            let name = long.take().unwrap_or_else(|| {
                let end = header[..100].iter().position(|b| *b == 0).unwrap_or(100);
                String::from_utf8_lossy(&header[..end]).into_owned()
            });
            // Only plain names under `dest`: no root, drive or "..".
            let relative = Path::new(&name);
            if relative.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
                return Err(format!("archive : nom refusé ({name})"));
            }
            let path = dest.join(relative);
            if kind == b'5' {
                std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut file = std::io::BufWriter::with_capacity(64 * 1024, std::fs::File::create(&path).map_err(|e| format!("{name} : {e}"))?);
                let mut left = length;
                while left > 0 {
                    let want = buffer.len().min(left as usize);
                    from.read_exact(&mut buffer[..want]).map_err(|e| format!("archive : {e}"))?;
                    file.write_all(&buffer[..want]).map_err(|e| format!("{name} : {e}"))?;
                    left -= want as u64;
                    done += want as u64;
                    self.progress(done);
                }
                file.flush().map_err(|e| format!("{name} : {e}"))?;
                files += 1;
            }
            let skip = padded - length;
            if skip > 0 {
                std::io::copy(&mut from.by_ref().take(skip), &mut std::io::sink()).map_err(|e| format!("archive : {e}"))?;
                done += skip;
            }
            self.progress(done);
        }
    }
}

/// A file name the PC sent, kept to its last part and safe characters.
fn file_name(request: &Value) -> Result<String, String> {
    let name = request["name"].as_str().unwrap_or_default();
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let name: String = name.chars().filter(|c| !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    if name.is_empty() || name.starts_with('.') {
        return Err("nom de fichier invalide".to_owned());
    }
    Ok(name)
}

fn size(request: &Value) -> Result<u64, String> {
    request["size"].as_u64().filter(|n| *n > 0 && *n <= MAX_BYTES).ok_or_else(|| "taille invalide".to_owned())
}

/// `size` bytes from `from` into `path` (through a `.part` file).
fn save(place: &Place, what: String, from: &mut impl Read, size: u64, path: &Path) -> Result<(), String> {
    let part = path.with_extension("part");
    let result = (|| {
        let mut file = std::fs::File::create(&part)?;
        let copied = place.copy(what, from, &mut file, size)?;
        if copied != size {
            return Err(std::io::Error::other(format!("{copied} octets reçus sur {size}")));
        }
        file.sync_all()?;
        drop(file);
        let _ = std::fs::remove_file(path);
        std::fs::rename(&part, path)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{} : {e}", path.display())
    })
}

fn receive_pack(request: &Value, from: &mut impl Read, place: &Place) -> Result<String, String> {
    let mut name = file_name(request)?;
    if !name.to_ascii_lowercase().ends_with(".zip") {
        name.push_str(".zip");
    }
    let size = size(request)?;
    std::fs::create_dir_all(&place.packs).map_err(|e| e.to_string())?;
    let target = place.packs.join(&name);
    // A pack already there is never replaced: the game may have it open (replacing an open file
    // fails on the SD card, EIO). The same size: already there; another: kept beside it.
    if let Ok(meta) = std::fs::metadata(&target) {
        if meta.len() == size {
            place.copy(format!("Réception du pack {name}"), from, &mut std::io::sink(), size).map_err(|e| e.to_string())?;
            return Ok(format!("Le pack {name} est déjà sur la Switch."));
        }
        let stem = name.strip_suffix(".zip").unwrap_or(&name).to_owned();
        let mut n = 2;
        while place.packs.join(format!("{stem} ({n}).zip")).exists() {
            n += 1;
        }
        name = format!("{stem} ({n}).zip");
    }
    save(place, format!("Réception du pack {name}"), from, size, &place.packs.join(&name))?;
    Ok(format!("Pack de ressources {name} reçu."))
}

fn receive_world(request: &Value, from: &mut impl Read, place: &Place) -> Result<String, String> {
    let name = file_name(request)?;
    let base = name.strip_suffix(".zip").unwrap_or(&name).to_owned();
    let size = size(request)?;
    let zip = Path::new(super::DATA_DIR).join("world-import.zip");
    save(place, format!("Réception du monde « {base} »"), from, size, &zip)?;
    place.set(Some(Doing { what: format!("Installation du monde « {base} »"), done: 0, total: 0 }));
    let result = unpack_world(&zip, &place.saves, &base);
    let _ = std::fs::remove_file(&zip);
    result.map(|folder| format!("Monde « {folder} » reçu."))
}

/// A world's zip into `saves/`: the archive's root or its single top folder is the world (it
/// holds `level.dat`), under a folder name not taken yet. Returns that name.
fn unpack_world(zip: &Path, saves: &Path, base: &str) -> Result<String, String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("archive illisible : {e}"))?;
    let names: Vec<PathBuf> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().and_then(|f| f.enclosed_name()))
        .collect();
    let prefix = if names.iter().any(|n| n == Path::new("level.dat")) {
        PathBuf::new()
    } else {
        let tops: std::collections::BTreeSet<_> = names.iter().filter_map(|n| n.components().next()).map(|c| PathBuf::from(c.as_os_str())).collect();
        match tops.into_iter().collect::<Vec<_>>().as_slice() {
            [one] if names.iter().any(|n| *n == one.join("level.dat")) => one.clone(),
            _ => return Err("cette archive ne contient pas de monde Minecraft (level.dat absent)".to_owned()),
        }
    };
    let folder_base = prefix.to_str().filter(|s| !s.is_empty()).unwrap_or(base).to_owned();
    std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
    let mut folder = folder_base.clone();
    let mut n = 2;
    while saves.join(&folder).exists() {
        folder = format!("{folder_base} ({n})");
        n += 1;
    }
    let dest = saves.join(&folder);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name() else { continue };
        let Ok(inside) = name.strip_prefix(&prefix) else { continue };
        let path = dest.join(inside);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("{} : {e}", path.display()))?;
    }
    Ok(folder)
}

fn worlds(saves: &Path) -> Vec<Value> {
    let Ok(dir) = std::fs::read_dir(saves) else { return Vec::new() };
    let mut list: Vec<Value> = dir
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .map(|e| json!({ "folder": e.file_name().to_string_lossy(), "bytes": folder_size(&e.path()) }))
        .collect();
    list.sort_by(|a, b| a["folder"].as_str().cmp(&b["folder"].as_str()));
    list
}

fn folder_size(path: &Path) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}

/// A world's zip to the PC: made beside the game's folder, sent, then removed.
fn send_world(request: &Value, out: &mut impl Write, place: &Place) -> Result<Option<String>, Refusal> {
    let folder = request["folder"].as_str().unwrap_or_default();
    let world = place.saves.join(folder);
    if folder.is_empty() || folder.contains(['/', '\\']) || folder.starts_with('.') || !world.join("level.dat").is_file() {
        let _ = out.write_all(b"erreur : monde introuvable\n");
        return Err(Refusal::Other("monde introuvable".to_owned()));
    }
    let zip = Path::new(super::DATA_DIR).join("world-export.zip");
    place.set(Some(Doing { what: format!("Préparation du monde « {folder} »"), done: 0, total: 0 }));
    let made = pack_world(&world, folder, &zip);
    let result = made.and_then(|()| {
        let size = std::fs::metadata(&zip).map_err(|e| e.to_string())?.len();
        out.write_all(format!("ok {size}\n").as_bytes()).map_err(|e| e.to_string())?;
        let mut file = std::fs::File::open(&zip).map_err(|e| e.to_string())?;
        place.copy(format!("Envoi du monde « {folder} » au PC"), &mut file, out, size).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())
    });
    let _ = std::fs::remove_file(&zip);
    match result {
        Ok(()) => Ok(Some(format!("Monde « {folder} » envoyé au PC."))),
        Err(e) => {
            let _ = out.write_all(format!("erreur : {e}\n").as_bytes());
            Err(Refusal::Other(e))
        },
    }
}

/// The world folder into a zip, under its folder name (what the PC's import finds).
fn pack_world(world: &Path, folder: &str, zip: &Path) -> Result<(), String> {
    let file = std::fs::File::create(zip).map_err(|e| e.to_string())?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn add(writer: &mut zip::ZipWriter<std::fs::File>, dir: &Path, inside: &str, options: zip::write::SimpleFileOptions) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // The game's lock while it runs: not part of the world.
            if name == "session.lock" {
                continue;
            }
            let path = entry.path();
            let inside = format!("{inside}/{name}");
            if path.is_dir() {
                writer.add_directory(format!("{inside}/"), options).map_err(|e| e.to_string())?;
                add(writer, &path, &inside, options)?;
            } else {
                writer.start_file(inside.as_str(), options).map_err(|e| e.to_string())?;
                let mut file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
                std::io::copy(&mut file, writer).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
    add(&mut writer, world, folder, options)?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(())
}
