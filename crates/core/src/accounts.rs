//! Accounts: Microsoft accounts (signed in through Microsoft, tokens in the system's credential
//! store) and offline profiles (a local name only, for local play and servers that explicitly
//! allow offline mode). `accounts.json` holds names and UUIDs, never a token or a password.

use std::sync::atomic::AtomicBool;

use anyhow::{bail, Context, Result};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::microsoft::{self, DeviceCode};
use crate::{secrets, util, Core};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Microsoft,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// Minecraft UUID without dashes.
    pub uuid: String,
    pub name: String,
    pub kind: AccountKind,
    #[serde(default)]
    pub skin_url: Option<String>,
    /// An offline profile's own skin (`skins\<uuid>.png`, `set_skin`) has slim arms.
    #[serde(default)]
    pub skin_slim: bool,
    /// When the stored Minecraft token expires (Unix seconds).
    #[serde(default)]
    pub token_expires_at: i64,
    #[serde(default)]
    pub added_at: i64,
}

impl Account {
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            AccountKind::Microsoft => "Compte Microsoft",
            AccountKind::Offline => "Profil hors ligne (non authentifié)",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Accounts {
    pub active: Option<String>,
    pub list: Vec<Account>,
}

impl Accounts {
    pub fn load(core: &Core) -> Accounts {
        util::read_json(&path(core)).ok().flatten().unwrap_or_default()
    }
    pub fn save(&self, core: &Core) -> Result<()> {
        util::write_json(&path(core), self)
    }
    pub fn active(&self) -> Option<&Account> {
        let id = self.active.as_ref()?;
        self.list.iter().find(|a| &a.uuid == id)
    }
    fn upsert(&mut self, account: Account) {
        match self.list.iter_mut().find(|a| a.uuid == account.uuid && a.kind == account.kind) {
            Some(existing) => *existing = account.clone(),
            None => self.list.push(account.clone()),
        }
        self.active = Some(account.uuid);
    }
}

fn path(core: &Core) -> std::path::PathBuf {
    core.dirs.root.join("accounts.json")
}

fn refresh_key(uuid: &str) -> String {
    format!("{uuid}.refresh")
}
fn token_key(uuid: &str) -> String {
    format!("{uuid}.minecraft")
}

/// Vanilla's offline UUID: version 3 from "OfflinePlayer:<name>".
pub fn offline_uuid(name: &str) -> String {
    let mut hash: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    hash[6] = (hash[6] & 0x0f) | 0x30;
    hash[8] = (hash[8] & 0x3f) | 0x80;
    hex::encode(hash)
}

pub fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn add_offline(core: &Core, name: &str) -> Result<Account> {
    let name = name.trim();
    if !valid_name(name) {
        bail!("Pseudo invalide : 3 à 16 caractères, lettres, chiffres ou _.");
    }
    let account = Account {
        uuid: offline_uuid(name),
        name: name.to_string(),
        kind: AccountKind::Offline,
        skin_url: None,
        skin_slim: false,
        token_expires_at: 0,
        added_at: util::now_unix(),
    };
    let mut all = Accounts::load(core);
    all.upsert(account.clone());
    all.save(core)?;
    Ok(account)
}

/// Where an offline profile's own skin is kept: in the data folder, so a portable copy (and the
/// next version, which takes its data over) has it too.
/// A Minecraft name's skin, from Mojang's public profiles (no sign-in): the URL of its PNG. None
/// for a name no account has.
pub async fn public_skin_url(http: &reqwest::Client, name: &str) -> Option<String> {
    use base64::Engine;
    if !valid_name(name) {
        return None;
    }
    let id: serde_json::Value =
        crate::http::get_json(http, &format!("https://api.mojang.com/users/profiles/minecraft/{name}")).await.ok()?;
    let uuid = id["id"].as_str()?;
    let profile: serde_json::Value =
        crate::http::get_json(http, &format!("https://sessionserver.mojang.com/session/minecraft/profile/{uuid}")).await.ok()?;
    let textures = profile["properties"].as_array()?.iter().find(|p| p["name"] == "textures")?["value"].as_str()?;
    let textures = base64::engine::general_purpose::STANDARD.decode(textures).ok()?;
    let textures: serde_json::Value = serde_json::from_slice(&textures).ok()?;
    textures["textures"]["SKIN"]["url"].as_str().map(str::to_owned)
}

/// The PNG of a Minecraft name's skin (`public_skin_url`).
pub async fn public_skin(http: &reqwest::Client, name: &str) -> Option<Vec<u8>> {
    let url = public_skin_url(http, name).await?;
    crate::http::get_bytes(http, &url).await.ok()
}

pub fn skin_path(core: &Core, uuid: &str) -> std::path::PathBuf {
    core.dirs.root.join("skins").join(format!("{uuid}.png"))
}

/// A PNG's width and height, from its IHDR chunk.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let int = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((int(16), int(20)))
}

/// Gives the offline profile `uuid` the skin in `png` (a Minecraft skin: 64x64, or the old 64x32)
/// with classic or slim arms. The game shows it on this player only: other players see a skin
/// only from Mojang's servers, through a Microsoft account.
pub fn set_skin(core: &Core, uuid: &str, png: &std::path::Path, slim: bool) -> Result<()> {
    let bytes = std::fs::read(png).with_context(|| format!("Lecture de {}", png.display()))?;
    match png_size(&bytes) {
        Some((64, 64 | 32)) => {}
        Some((w, h)) => bail!("Ce n'est pas un skin Minecraft : l'image fait {w}×{h}, il faut 64×64 (ou 64×32)."),
        None => bail!("Ce fichier n'est pas une image PNG."),
    }
    let mut all = Accounts::load(core);
    let account = all.list.iter_mut().find(|a| a.uuid == uuid && a.kind == AccountKind::Offline).context("Profil hors ligne introuvable")?;
    account.skin_slim = slim;
    let dest = skin_path(core, uuid);
    std::fs::create_dir_all(dest.parent().context("dossier des skins")?)?;
    std::fs::write(&dest, &bytes)?;
    all.save(core)
}

/// Classic or slim arms for the profile's skin.
pub fn set_skin_slim(core: &Core, uuid: &str, slim: bool) -> Result<()> {
    let mut all = Accounts::load(core);
    if let Some(a) = all.list.iter_mut().find(|a| a.uuid == uuid) {
        a.skin_slim = slim;
    }
    all.save(core)
}

/// Back to the default skin.
pub fn remove_skin(core: &Core, uuid: &str) -> Result<()> {
    match std::fs::remove_file(skin_path(core, uuid)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// The offline profile named `name`'s own skin, when it has one: its file and whether its arms
/// are slim.
pub fn offline_skin(core: &Core, name: &str) -> Option<(std::path::PathBuf, bool)> {
    let all = Accounts::load(core);
    let account = all.list.iter().find(|a| a.kind == AccountKind::Offline && a.name == name)?;
    let path = skin_path(core, &account.uuid);
    path.is_file().then_some((path, account.skin_slim))
}

pub fn set_active(core: &Core, uuid: &str) -> Result<()> {
    let mut all = Accounts::load(core);
    if !all.list.iter().any(|a| a.uuid == uuid) {
        bail!("Compte introuvable");
    }
    all.active = Some(uuid.to_string());
    all.save(core)
}

/// Signs out: forgets the account and its tokens.
pub fn remove(core: &Core, uuid: &str) -> Result<()> {
    let mut all = Accounts::load(core);
    if let Some(a) = all.list.iter().find(|a| a.uuid == uuid) {
        if a.kind == AccountKind::Microsoft {
            secrets::delete(&refresh_key(uuid));
            secrets::delete(&token_key(uuid));
        }
    }
    all.list.retain(|a| a.uuid != uuid);
    if all.active.as_deref() == Some(uuid) {
        all.active = all.list.first().map(|a| a.uuid.clone());
    }
    all.save(core)
}

fn client_id(core: &Core) -> Result<String> {
    core.settings().client_id().context(
        "Aucun identifiant d'application Microsoft (client ID) n'est configuré. \
         Renseigne-le dans Paramètres › Comptes (voir docs/microsoft-auth.md).",
    )
}

pub async fn begin_microsoft(core: &Core) -> Result<DeviceCode> {
    microsoft::start(&core.http, &client_id(core)?).await
}

/// Finishes a device code sign-in and stores the account.
pub async fn finish_microsoft(core: &Core, code: &DeviceCode, cancel: &AtomicBool) -> Result<Account> {
    let id = client_id(core)?;
    let tokens = microsoft::wait(&core.http, &id, code, cancel).await?;
    complete(core, &tokens).await
}

/// Starts a browser sign-in: returns the Microsoft URL to open.
pub async fn begin_microsoft_browser(core: &Core) -> Result<microsoft::BrowserLogin> {
    microsoft::browser_start(&client_id(core)?).await
}

/// Finishes a browser sign-in and stores the account.
pub async fn finish_microsoft_browser(core: &Core, login: microsoft::BrowserLogin, cancel: &AtomicBool) -> Result<Account> {
    let id = client_id(core)?;
    let tokens = microsoft::browser_wait(&core.http, &id, login, cancel).await?;
    complete(core, &tokens).await
}

async fn complete(core: &Core, tokens: &microsoft::MsTokens) -> Result<Account> {
    let login = microsoft::minecraft_login(&core.http, &tokens.access).await?;
    let profile = microsoft::profile(&core.http, &login.access_token).await?.context(
        "Ce compte Microsoft ne possède pas Minecraft: Java Edition (ou n'a pas encore choisi de pseudo sur minecraft.net).",
    )?;
    secrets::set(&refresh_key(&profile.uuid), &tokens.refresh)?;
    secrets::set(&token_key(&profile.uuid), &login.access_token)?;
    let account = Account {
        uuid: profile.uuid,
        name: profile.name,
        kind: AccountKind::Microsoft,
        skin_url: profile.skin_url,
        skin_slim: false,
        token_expires_at: util::now_unix() + login.expires_in,
        added_at: util::now_unix(),
    };
    let mut all = Accounts::load(core);
    let added_at = all.list.iter().find(|a| a.uuid == account.uuid).map(|a| a.added_at);
    let account = Account { added_at: added_at.unwrap_or(account.added_at), ..account };
    all.upsert(account.clone());
    all.save(core)?;
    Ok(account)
}

/// What the game receives.
#[derive(Clone)]
pub struct Session {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: &'static str,
    pub client_id: String,
    /// When `access_token` expires (Unix seconds); 0 without a Microsoft token.
    pub expires_at: i64,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("name", &self.name).field("uuid", &self.uuid).finish_non_exhaustive()
    }
}

/// An unauthenticated local session (Horizon's account-free single player).
pub fn local_session(name: &str) -> Session {
    Session { name: name.to_string(), uuid: offline_uuid(name), access_token: "0".into(), user_type: "legacy", client_id: String::new(), expires_at: 0 }
}

/// A session for the account, renewing the Minecraft token when it expires within 10 minutes.
pub async fn session(core: &Core, account: &Account) -> Result<Session> {
    if account.kind == AccountKind::Offline {
        return Ok(Session {
            name: account.name.clone(),
            uuid: account.uuid.clone(),
            access_token: "0".into(),
            user_type: "legacy",
            client_id: String::new(),
            expires_at: 0,
        });
    }
    let id = client_id(core)?;
    let fresh = account.token_expires_at - util::now_unix() > 600;
    let stored = if fresh { secrets::get(&token_key(&account.uuid))? } else { None };
    let (token, account) = match stored {
        Some(token) => (token, account.clone()),
        None => {
            let refresh = secrets::get(&refresh_key(&account.uuid))?
                .context("Session Microsoft absente : reconnecte ce compte.")?;
            let tokens = microsoft::refresh(&core.http, &id, &refresh).await?;
            let renewed = complete(core, &tokens).await?;
            let token = secrets::get(&token_key(&renewed.uuid))?.context("Jeton Minecraft introuvable après renouvellement")?;
            (token, renewed)
        }
    };
    Ok(Session { name: account.name, uuid: account.uuid, access_token: token, user_type: "msa", client_id: id, expires_at: account.token_expires_at })
}

/// Renews a Microsoft account now (name and skin included).
pub async fn refresh_account(core: &Core, account: &Account) -> Result<Account> {
    let id = client_id(core)?;
    let refresh = secrets::get(&refresh_key(&account.uuid))?.context("Session Microsoft absente : reconnecte ce compte.")?;
    let tokens = microsoft::refresh(&core.http, &id, &refresh).await?;
    complete(core, &tokens).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_matches_vanilla() {
        // UUID.nameUUIDFromBytes("OfflinePlayer:Notch") in Java.
        assert_eq!(offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }

    #[test]
    fn names() {
        assert!(valid_name("Steve_42"));
        assert!(!valid_name("ab"));
        assert!(!valid_name("bad name"));
    }
}
