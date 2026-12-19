//! The game's folder over the Wi-Fi as the PC's file explorer opens it, like a USB cable's
//! (MTP) but with an address: a small FTP server while the exchange window is open
//! (transfer.rs `Exchange`). On the PC: File Explorer, `ftp://switch:<code>@<address>:<PORT>/`.
//!
//! Only the game's folder (`sdmc:/switch/YOUlauncher/game`: `saves/`, `resourcepacks/`...) is
//! served, never above it. The password is the exchange window's code; after [`TRIES`] wrong ones
//! the server stops. Passive mode only (the PC connects for each listing or file), one folder
//! view per connection, binary transfers.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::log;

/// The port the PC's explorer connects to (the exchange's is 28774).
pub const PORT: u16 = 28775;
/// The ports offered for the data connections (passive mode).
const DATA_PORTS: std::ops::RangeInclusive<u16> = 28776..=28785;
/// Wrong passwords before the server stops.
const TRIES: u32 = 5;
/// Connections served at once (the explorer opens a few).
const MAX_CLIENTS: u32 = 4;

/// The server, on its own thread until dropped.
pub struct Ftp {
    stop: Arc<AtomicBool>,
}

impl Ftp {
    /// Serves `root` with `code` as the password.
    pub fn start(root: PathBuf, code: String) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(|e| format!("port {PORT} : {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("pc ftp".into())
            .stack_size(128 << 10)
            .spawn(move || accept(listener, root, code, flag))
            .map_err(|e| e.to_string())?;
        log!("ftp: the game's folder on port {PORT}");
        Ok(Self { stop })
    }
}

impl Drop for Ftp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn accept(listener: TcpListener, root: PathBuf, code: String, stop: Arc<AtomicBool>) {
    let wrong = Arc::new(AtomicU32::new(0));
    let clients = Arc::new(AtomicU32::new(0));
    while !stop.load(Ordering::Acquire) && wrong.load(Ordering::Relaxed) < TRIES {
        let Ok((stream, peer)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        if clients.load(Ordering::Relaxed) >= MAX_CLIENTS {
            let _ = (&stream).write_all(b"421 Trop de connexions.\r\n");
            continue;
        }
        clients.fetch_add(1, Ordering::Relaxed);
        let session = Session { root: root.clone(), code: code.clone(), cwd: "/".to_owned(), logged: false, rename: None, passive: None, stop: stop.clone(), wrong: wrong.clone() };
        let done = clients.clone();
        let spawned = std::thread::Builder::new().name("pc ftp client".into()).stack_size(128 << 10).spawn(move || {
            if let Err(e) = session.run(stream) {
                log!("ftp: {peer}: {e}");
            }
            done.fetch_sub(1, Ordering::Relaxed);
        });
        if spawned.is_err() {
            clients.fetch_sub(1, Ordering::Relaxed);
        }
    }
    log!("ftp: stopped");
}

struct Session {
    root: PathBuf,
    code: String,
    /// The folder the PC is in, as it names it ("/saves/My world").
    cwd: String,
    logged: bool,
    /// RNFR's file, for RNTO.
    rename: Option<PathBuf>,
    /// PASV's listener, for the next listing or file.
    passive: Option<TcpListener>,
    stop: Arc<AtomicBool>,
    wrong: Arc<AtomicU32>,
}

impl Session {
    fn run(mut self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(300)))?;
        let mut out = &stream;
        let mut reader = BufReader::new(&stream);
        out.write_all(b"220 YOUlauncher pour Nintendo Switch\r\n")?;
        let mut line = String::new();
        loop {
            line.clear();
            if (&mut reader).take(4096).read_line(&mut line)? == 0 || self.stop.load(Ordering::Acquire) {
                return Ok(());
            }
            let line = line.trim_end_matches(['\r', '\n']);
            let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
            let verb = verb.to_ascii_uppercase();
            let reply = self.command(&verb, arg, &stream);
            out.write_all(reply.as_bytes())?;
            if verb == "QUIT" {
                return Ok(());
            }
        }
    }

    fn command(&mut self, verb: &str, arg: &str, control: &TcpStream) -> String {
        match verb {
            "USER" => return "331 Mot de passe : le code de la Switch.\r\n".into(),
            "PASS" => {
                return if arg == self.code {
                    self.logged = true;
                    "230 Connecté.\r\n".into()
                } else {
                    self.wrong.fetch_add(1, Ordering::Relaxed);
                    "530 Code faux.\r\n".into()
                };
            },
            "QUIT" => return "221 Au revoir.\r\n".into(),
            "FEAT" => return "211-Features:\r\n UTF8\r\n SIZE\r\n MDTM\r\n EPSV\r\n PASV\r\n211 End\r\n".into(),
            "SYST" => return "215 UNIX Type: L8\r\n".into(),
            "NOOP" => return "200 OK\r\n".into(),
            "OPTS" => return "200 OK\r\n".into(),
            _ if !self.logged => return "530 Connecte-toi d'abord.\r\n".into(),
            _ => {},
        }
        match verb {
            "PWD" | "XPWD" => format!("257 \"{}\"\r\n", self.cwd.replace('"', "\"\"")),
            "TYPE" | "MODE" | "STRU" | "ALLO" => "200 OK\r\n".into(),
            "CWD" | "XCWD" => match self.resolve(arg) {
                Some((name, path)) if path.is_dir() => {
                    self.cwd = name;
                    "250 OK\r\n".into()
                },
                _ => "550 Dossier introuvable.\r\n".into(),
            },
            "CDUP" | "XCUP" => {
                let (name, _) = self.resolve("..").unwrap_or_else(|| ("/".into(), self.root.clone()));
                self.cwd = name;
                "250 OK\r\n".into()
            },
            "PASV" | "EPSV" => match DATA_PORTS.clone().find_map(|p| TcpListener::bind((Ipv4Addr::UNSPECIFIED, p)).ok().map(|l| (p, l))) {
                Some((port, listener)) => {
                    let _ = listener.set_nonblocking(true);
                    self.passive = Some(listener);
                    if verb == "EPSV" {
                        format!("229 Entering Extended Passive Mode (|||{port}|)\r\n")
                    } else {
                        let [a, b, c, d] = super::remote::console_address().octets();
                        format!("227 Entering Passive Mode ({a},{b},{c},{d},{},{})\r\n", port >> 8, port & 0xff)
                    }
                },
                None => "425 Aucun port libre.\r\n".into(),
            },
            "LIST" | "NLST" | "MLSD" => {
                // "LIST -la" and the like: the options are not a folder.
                let arg = if arg.starts_with('-') { arg.split_once(' ').map_or("", |(_, rest)| rest) } else { arg };
                let Some((_, path)) = self.resolve(arg) else { return "550 Introuvable.\r\n".into() };
                let listing = match listing(&path, verb) {
                    Ok(text) => text,
                    Err(e) => return format!("550 {e}\r\n"),
                };
                self.data(control, |data| data.write_all(listing.as_bytes()))
            },
            "RETR" => {
                let Some((_, path)) = self.resolve(arg).filter(|(_, p)| p.is_file()) else { return "550 Fichier introuvable.\r\n".into() };
                self.data(control, |data| {
                    let mut file = std::fs::File::open(&path)?;
                    std::io::copy(&mut file, data).map(|_| ())
                })
            },
            "STOR" => {
                let Some((_, path)) = self.resolve(arg) else { return "550 Nom refusé.\r\n".into() };
                let part = path.with_extension("ftp-part");
                let answer = self.data(control, |data| {
                    let mut file = std::fs::File::create(&part)?;
                    std::io::copy(data, &mut file)?;
                    file.flush()
                });
                if answer.starts_with("226") {
                    let _ = std::fs::remove_file(&path);
                    if let Err(e) = std::fs::rename(&part, &path) {
                        return format!("550 {e}\r\n");
                    }
                    log!("ftp: received {}", path.display());
                } else {
                    let _ = std::fs::remove_file(&part);
                }
                answer
            },
            "DELE" => self.change(arg, |p| std::fs::remove_file(p)),
            "MKD" | "XMKD" => self.change(arg, |p| std::fs::create_dir(p)),
            "RMD" | "XRMD" => self.change(arg, |p| std::fs::remove_dir(p)),
            "RNFR" => match self.resolve(arg).filter(|(_, p)| p.exists()) {
                Some((_, path)) => {
                    self.rename = Some(path);
                    "350 Nouveau nom ?\r\n".into()
                },
                None => "550 Introuvable.\r\n".into(),
            },
            "RNTO" => match (self.rename.take(), self.resolve(arg)) {
                (Some(from), Some((_, to))) => match std::fs::rename(&from, &to) {
                    Ok(()) => "250 OK\r\n".into(),
                    Err(e) => format!("550 {e}\r\n"),
                },
                _ => "503 RNFR d'abord.\r\n".into(),
            },
            "SIZE" => match self.resolve(arg).and_then(|(_, p)| std::fs::metadata(p).ok()).filter(|m| m.is_file()) {
                Some(meta) => format!("213 {}\r\n", meta.len()),
                None => "550 Introuvable.\r\n".into(),
            },
            "MDTM" => match self.resolve(arg).and_then(|(_, p)| std::fs::metadata(p).ok()) {
                Some(meta) => {
                    let (y, mo, d, h, mi, s) = civil(modified(&meta));
                    format!("213 {y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}\r\n")
                },
                None => "550 Introuvable.\r\n".into(),
            },
            _ => "502 Commande non prise en charge.\r\n".into(),
        }
    }

    /// A change in the folder: `f` on the path `arg` names.
    fn change(&self, arg: &str, f: impl FnOnce(&Path) -> std::io::Result<()>) -> String {
        match self.resolve(arg) {
            Some((_, path)) if path != self.root => match f(&path) {
                Ok(()) => "250 OK\r\n".into(),
                Err(e) => format!("550 {e}\r\n"),
            },
            _ => "550 Refusé.\r\n".into(),
        }
    }

    /// The data connection PASV opened: `f` on it, then the answer for the control connection.
    fn data(&mut self, control: &TcpStream, f: impl FnOnce(&mut TcpStream) -> std::io::Result<()>) -> String {
        let Some(listener) = self.passive.take() else { return "425 PASV d'abord.\r\n".into() };
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut data = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return format!("425 {e}\r\n"),
            }
        };
        if (&*control).write_all(b"150 OK\r\n").is_err() {
            return String::new();
        }
        let _ = data.set_nonblocking(false);
        let _ = data.set_read_timeout(Some(Duration::from_secs(60)));
        match f(&mut data) {
            Ok(()) => {
                let _ = data.shutdown(std::net::Shutdown::Both);
                "226 Terminé.\r\n".into()
            },
            Err(e) => format!("451 {e}\r\n"),
        }
    }

    /// `arg` from the current folder: its name for the PC ("/saves/x") and its path on the SD
    /// card, never above the root.
    fn resolve(&self, arg: &str) -> Option<(String, PathBuf)> {
        let joined = if arg.starts_with('/') { arg.to_owned() } else { format!("{}/{arg}", self.cwd) };
        let mut parts: Vec<&str> = Vec::new();
        for part in joined.split(['/', '\\']) {
            match part {
                "" | "." => {},
                ".." => {
                    parts.pop();
                },
                p => parts.push(p),
            }
        }
        let mut path = self.root.clone();
        for part in &parts {
            // A drive, a root or anything but a plain name is refused.
            let mut components = Path::new(part).components();
            if !matches!((components.next(), components.next()), (Some(Component::Normal(_)), None)) {
                return None;
            }
            path.push(part);
        }
        Some((format!("/{}", parts.join("/")), path))
    }
}

/// A folder's (or a file's) listing as `ls -l` writes it (LIST), or names only (NLST).
fn listing(path: &Path, verb: &str) -> std::io::Result<String> {
    let mut entries: Vec<(String, std::fs::Metadata)> = if path.is_dir() {
        std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?)))
            .filter(|(name, _)| !name.ends_with(".ftp-part"))
            .collect()
    } else {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        vec![(name, std::fs::metadata(path)?)]
    };
    entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    let mut text = String::new();
    for (name, meta) in entries {
        if verb == "NLST" {
            text.push_str(&format!("{name}\r\n"));
            continue;
        }
        let (y, mo, d, h, mi, _) = civil(modified(&meta));
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let kind = if meta.is_dir() { 'd' } else { '-' };
        let month = MONTHS[(mo as usize).saturating_sub(1).min(11)];
        if verb == "MLSD" {
            let kind = if meta.is_dir() { "dir" } else { "file" };
            text.push_str(&format!("type={kind};size={};modify={y:04}{mo:02}{d:02}{h:02}{mi:02}00; {name}\r\n", meta.len()));
        } else {
            text.push_str(&format!("{kind}rw-rw-rw- 1 switch switch {:>12} {month} {d:>2} {y} {name}\r\n", meta.len()));
            let _ = (h, mi);
        }
    }
    Ok(text)
}

/// When a file last changed, in seconds since 1970 (0 if the SD card does not say).
fn modified(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Seconds since 1970 as (year, month, day, hour, minute, second), UTC.
fn civil(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Howard Hinnant's days_from_civil, backwards.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rest / 3600) as u32, (rest / 60 % 60) as u32, (rest % 60) as u32)
}

#[cfg(test)]
mod tests {
    use super::civil;

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil(1_766_016_000), (2025, 12, 18, 0, 0, 0));
    }
}
