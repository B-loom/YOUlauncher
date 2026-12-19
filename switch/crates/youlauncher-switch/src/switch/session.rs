//! The player's Microsoft session for online servers. YOUlauncher on the PC keeps the session the
//! official Minecraft Launcher gave its last "YOUlauncher Rust 26.3" game, and sends it here over
//! the Wi-Fi (Comptes > Nintendo Switch) while the launcher's Compte page waits for it, with the
//! code it shows. Kept in `sdmc:/switch/YOUlauncher/session.json` until it expires (Minecraft's
//! tokens last 24 hours); without one the game plays offline servers under the player's name.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::log;

/// The port the launcher listens on while it waits for a session.
pub const PORT: u16 = 28773;
/// How long a session is used after the PC kept it: Minecraft's tokens last 24 hours.
const LIFETIME: u64 = 23 * 3600;
/// Wrong codes before the launcher stops listening.
const TRIES: u32 = 5;

fn file() -> PathBuf {
    Path::new(super::DATA_DIR).join("session.json")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Clone)]
pub struct Session {
    pub name: String,
    /// `name`, `uuid`, `access_token`, `user_type`: the engine's `--session-file`.
    value: Value,
    /// When the PC kept it (Unix seconds).
    saved_at: u64,
}

impl Session {
    fn from_value(value: &Value) -> Option<Self> {
        let text = |key: &str| value[key].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let name = text("name")?;
        let session = json!({
            "name": name,
            "uuid": text("uuid")?,
            "access_token": text("access_token").filter(|t| t.len() > 16)?,
            "user_type": text("user_type").unwrap_or_else(|| "msa".to_owned()),
        });
        Some(Self { name, value: session, saved_at: value["saved_at"].as_u64().unwrap_or_else(now) })
    }

    /// The kept session, if it has not expired.
    pub fn load() -> Option<Self> {
        let text = std::fs::read_to_string(file()).ok()?;
        let session = Self::from_value(&serde_json::from_str(&text).ok()?)?;
        (session.hours_left() > 0).then_some(session)
    }

    /// Whole hours until it expires.
    pub fn hours_left(&self) -> u64 {
        (self.saved_at + LIFETIME).saturating_sub(now()) / 3600
    }

    /// The engine's `--session-file` for this launch, in `home`; the engine deletes it once read.
    pub fn launch_file(&self, home: &Path) -> Option<PathBuf> {
        let path = home.join("session-launch.json");
        match std::fs::write(&path, self.value.to_string()) {
            Ok(()) => Some(path),
            Err(e) => {
                log!("session: {}: {e}", path.display());
                None
            },
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let mut value = self.value.clone();
        value["saved_at"] = json!(self.saved_at);
        std::fs::write(file(), value.to_string())
    }
}

/// A fresher session of the kept account, which the PC sends with its files (transfer.rs): kept in
/// place of the older one. Without a kept session (signed out on the Switch) nothing is added.
pub fn refresh(value: &Value) -> bool {
    let kept = std::fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).and_then(|v| Session::from_value(&v));
    let (Some(kept), Some(new)) = (kept, Session::from_value(value)) else { return false };
    if new.name != kept.name || new.saved_at <= kept.saved_at {
        return false;
    }
    new.save().is_ok()
}

/// Forgets the kept session.
pub fn forget() {
    let _ = std::fs::remove_file(file());
}

/// What the launcher waits for from the PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wanted {
    /// Once, at the first start: proof that Minecraft Java Edition is on the player's PC.
    Minecraft,
    /// The account's session, for online servers (Comptes).
    Account,
}

/// What the PC found of Minecraft Java Edition (crates/core/src/switch.rs `minecraft_proof`): the
/// versions the official launcher downloaded, which it does only for an account that owns the
/// game, and the Minecraft profile of its signed-in account, which only such an account has.
pub struct Proof {
    pub versions: u64,
    pub profile: String,
}

impl Proof {
    fn from_value(value: &Value) -> Option<Self> {
        let versions = value["versions"].as_u64().filter(|n| *n > 0)?;
        let profile = value["profile"].as_str().filter(|s| !s.is_empty())?.to_owned();
        Some(Self { versions, profile })
    }
}

/// Waits for the PC on [`PORT`], polled from the launcher's frames.
pub struct Receiver {
    listener: TcpListener,
    pub code: String,
    pub address: Ipv4Addr,
    pub wanted: Wanted,
    /// The player's skin PNG (base64) that came with the last accepted message, if any.
    pub skin: Option<String>,
    wrong: u32,
}

enum Got {
    Session(Session),
    Proof(Proof),
}

pub enum Received {
    Nothing,
    Session(Session),
    Verified(Proof),
    /// What went wrong, for the screen; the receiver keeps listening unless it gave up.
    Refused(String),
    GaveUp,
}

impl Receiver {
    pub fn start(wanted: Wanted) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(|e| format!("port {PORT} : {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let mut n = [0u8; 4];
        unsafe { nx_sys::randomGet(n.as_mut_ptr().cast(), n.len()) };
        let code = format!("{:04}", u32::from_le_bytes(n) % 10_000);
        Ok(Self { listener, code, address: super::remote::console_address(), wanted, skin: None, wrong: 0 })
    }

    pub fn poll(&mut self) -> Received {
        let Ok((stream, peer)) = self.listener.accept() else { return Received::Nothing };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let mut reader = BufReader::new(stream.take(64 * 1024));
        let answer = match reader.read_line(&mut line).map_err(|e| e.to_string()).and_then(|_| {
            serde_json::from_str::<Value>(&line).map_err(|e| e.to_string())
        }) {
            Err(e) => Err(format!("message illisible ({e})")),
            Ok(message) if message["code"].as_str() != Some(self.code.as_str()) => {
                self.wrong += 1;
                Err("code faux".to_owned())
            },
            // The PC chose the other device (`device`, YOUlauncher 1.0.4).
            Ok(message) if message["device"].as_str() == Some("android") => Err("ceci est une Nintendo Switch : sur le PC, dans Comptes > Console et téléphone, choisis « Nintendo Switch »".to_owned()),
            Ok(message) => {
                self.skin = message["skin"].as_str().map(str::to_owned);
                match self.wanted {
                Wanted::Minecraft => Proof::from_value(&message["minecraft"]).map(Got::Proof).ok_or_else(|| {
                    "Minecraft Java Edition n'est pas sur ce PC : installe-le, connecte ton compte au launcher officiel et lance le jeu une fois".to_owned()
                }),
                Wanted::Account if message["session"].is_null() => Err(
                    "le PC n'a pas de session : lance une fois « YOUlauncher Rust 26.3 » depuis le launcher officiel".to_owned(),
                ),
                Wanted::Account => Session::from_value(&message["session"]).map(Got::Session).ok_or_else(|| "session incomplète".to_owned()),
                }
            },
        };
        let mut stream = reader.into_inner().into_inner();
        let reply = match &answer {
            Ok(Got::Session(_)) => "ok".to_owned(),
            Ok(Got::Proof(_)) => "ok minecraft".to_owned(),
            Err(e) => format!("erreur : {e}"),
        };
        let _ = stream.write_all(format!("{reply}\n").as_bytes());
        match answer {
            Ok(Got::Proof(proof)) => {
                log!("session: Minecraft on {peer}: {} versions, profile {}", proof.versions, proof.profile);
                Received::Verified(proof)
            },
            Ok(Got::Session(session)) => {
                log!("session: received from {peer} for {}", session.name);
                if let Err(e) = session.save() {
                    return Received::Refused(format!("{} : {e}", file().display()));
                }
                Received::Session(session)
            },
            Err(e) if self.wrong >= TRIES => {
                log!("session: {e} from {peer}, {TRIES} wrong codes: no longer listening");
                Received::GaveUp
            },
            Err(e) => {
                log!("session: {e} from {peer}");
                Received::Refused(e)
            },
        }
    }
}
