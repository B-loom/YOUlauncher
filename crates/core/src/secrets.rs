//! Tokens live in the operating system's credential store (Windows Credential Manager, the
//! Secret Service on Linux), never in YOUlauncher's files. Windows limits one credential to
//! 2560 bytes, and Microsoft tokens can be longer, so a value is split across numbered entries.

use anyhow::{Context, Result};

const SERVICE: &str = "YOUlauncher";
/// Characters per entry: the store may keep them as UTF-16, 1000 × 2 bytes stays under 2560.
const CHUNK: usize = 1000;

fn entry(user: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, user).context("Gestionnaire d'identifiants du système indisponible")
}

pub fn set(key: &str, value: &str) -> Result<()> {
    delete(key);
    let chars: Vec<char> = value.chars().collect();
    let parts: Vec<String> = chars.chunks(CHUNK).map(|c| c.iter().collect()).collect();
    for (i, part) in parts.iter().enumerate() {
        entry(&format!("{key}#{i}"))?
            .set_password(part)
            .context("Impossible d'enregistrer le jeton dans le gestionnaire d'identifiants")?;
    }
    entry(&format!("{key}#n"))?
        .set_password(&parts.len().to_string())
        .context("Impossible d'enregistrer le jeton dans le gestionnaire d'identifiants")?;
    Ok(())
}

pub fn get(key: &str) -> Result<Option<String>> {
    let count = match entry(&format!("{key}#n"))?.get_password() {
        Ok(n) => n.parse::<usize>().unwrap_or(0),
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(e) => return Err(e).context("Lecture du gestionnaire d'identifiants impossible"),
    };
    let mut out = String::new();
    for i in 0..count {
        match entry(&format!("{key}#{i}"))?.get_password() {
            Ok(part) => out.push_str(&part),
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(e) => return Err(e).context("Lecture du gestionnaire d'identifiants impossible"),
        }
    }
    Ok(Some(out))
}

/// Removes a value; missing entries are fine.
pub fn delete(key: &str) {
    let Ok(n) = entry(&format!("{key}#n")) else { return };
    let count = n.get_password().ok().and_then(|c| c.parse::<usize>().ok()).unwrap_or(0);
    for i in 0..count {
        if let Ok(e) = entry(&format!("{key}#{i}")) {
            let _ = e.delete_credential();
        }
    }
    let _ = n.delete_credential();
}
