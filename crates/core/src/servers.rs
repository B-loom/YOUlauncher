//! Saved servers and their live status through the Server List Ping protocol (Minecraft 1.7+),
//! the same request the game's multiplayer screen sends. Status, players, version, MOTD,
//! icon and latency are what the server itself answers; nothing is invented when it does not.

use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{util, Core};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub id: u64,
    pub name: String,
    pub address: String,
    pub port: u16,
    #[serde(default)]
    pub description: String,
    /// Instance to join with.
    #[serde(default)]
    pub instance: Option<String>,
    #[serde(default)]
    pub favorite: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Servers {
    pub list: Vec<Server>,
}

impl Servers {
    pub fn load(core: &Core) -> Servers {
        util::read_json(&core.dirs.root.join("servers.json")).ok().flatten().unwrap_or_default()
    }
    pub fn save(&self, core: &Core) -> Result<()> {
        util::write_json(&core.dirs.root.join("servers.json"), self)
    }
    pub fn upsert(&mut self, mut server: Server) {
        if server.id == 0 {
            server.id = self.list.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        }
        match self.list.iter_mut().find(|s| s.id == server.id) {
            Some(s) => *s = server,
            None => self.list.push(server),
        }
    }
}

/// "play.example.net", "play.example.net:25570", "[::1]:25565".
pub fn parse_address(input: &str) -> Result<(String, u16)> {
    let input = input.trim();
    if input.is_empty() {
        bail!("Adresse vide");
    }
    if let Some(rest) = input.strip_prefix('[') {
        let (host, tail) = rest.split_once(']').context("Adresse IPv6 invalide")?;
        let port = match tail.strip_prefix(':') {
            Some(p) => p.parse().context("Port invalide")?,
            None => 25565,
        };
        return Ok((host.to_string(), port));
    }
    match input.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => Ok((host.to_string(), port.parse().context("Port invalide")?)),
        _ => Ok((input.to_string(), 25565)),
    }
}

#[derive(Debug, Clone)]
pub struct Status {
    pub version: String,
    pub protocol: i64,
    pub online: i64,
    pub max: i64,
    pub motd: String,
    /// PNG bytes of the server icon.
    pub icon: Option<Vec<u8>>,
    pub latency_ms: Option<u64>,
}

fn write_varint(buf: &mut Vec<u8>, mut v: i32) {
    loop {
        let mut byte = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if v == 0 {
            break;
        }
    }
}

async fn read_varint(s: &mut TcpStream) -> Result<i32> {
    let mut out = 0i32;
    for i in 0..5 {
        let b = s.read_u8().await?;
        out |= ((b & 0x7f) as i32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(out);
        }
    }
    bail!("Réponse du serveur invalide")
}

fn packet(id: i32, body: &[u8]) -> Vec<u8> {
    let mut inner = Vec::new();
    write_varint(&mut inner, id);
    inner.extend_from_slice(body);
    let mut out = Vec::new();
    write_varint(&mut out, inner.len() as i32);
    out.extend(inner);
    out
}

/// Asks a server for its status (5 s limit).
pub async fn ping(host: &str, port: u16) -> Result<Status> {
    tokio::time::timeout(Duration::from_secs(5), ping_inner(host, port))
        .await
        .context("Le serveur ne répond pas (délai dépassé)")?
}

async fn ping_inner(host: &str, port: u16) -> Result<Status> {
    let mut s = TcpStream::connect((host, port)).await.context("Serveur injoignable")?;
    let mut hs = Vec::new();
    write_varint(&mut hs, -1);
    write_varint(&mut hs, host.len() as i32);
    hs.extend_from_slice(host.as_bytes());
    hs.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut hs, 1);
    s.write_all(&packet(0x00, &hs)).await?;
    s.write_all(&packet(0x00, &[])).await?;
    let _len = read_varint(&mut s).await?;
    let id = read_varint(&mut s).await?;
    if id != 0 {
        bail!("Réponse du serveur inattendue");
    }
    let json_len = read_varint(&mut s).await?;
    if !(0..=1 << 21).contains(&json_len) {
        bail!("Réponse du serveur trop grande");
    }
    let mut json = vec![0u8; json_len as usize];
    s.read_exact(&mut json).await?;
    let v: serde_json::Value = serde_json::from_slice(&json).context("Statut du serveur illisible")?;

    let sent = Instant::now();
    let latency_ms = async {
        s.write_all(&packet(0x01, &42i64.to_be_bytes())).await.ok()?;
        let _ = read_varint(&mut s).await.ok()?;
        let _ = read_varint(&mut s).await.ok()?;
        s.read_i64().await.ok()?;
        Some(sent.elapsed().as_millis() as u64)
    }
    .await;

    let icon = v
        .get("favicon")
        .and_then(|f| f.as_str())
        .and_then(|f| f.strip_prefix("data:image/png;base64,"))
        .and_then(|b| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(b.replace('\n', "")).ok()
        });
    Ok(Status {
        version: v["version"]["name"].as_str().unwrap_or("?").to_string(),
        protocol: v["version"]["protocol"].as_i64().unwrap_or(-1),
        online: v["players"]["online"].as_i64().unwrap_or(0),
        max: v["players"]["max"].as_i64().unwrap_or(0),
        motd: strip_formatting(&motd_text(&v["description"])),
        icon,
        latency_ms,
    })
}

/// The MOTD as plain text: either a string or a chat component tree.
fn motd_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => {
            let mut out = o.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
            if let Some(extra) = o.get("extra").and_then(|e| e.as_array()) {
                for e in extra {
                    out.push_str(&motd_text(e));
                }
            }
            out
        }
        serde_json::Value::Array(a) => a.iter().map(motd_text).collect(),
        _ => String::new(),
    }
}

/// Removes `§x` colour codes.
fn strip_formatting(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = false;
        } else if c == '§' {
            skip = true;
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("mc.example.net").unwrap(), ("mc.example.net".into(), 25565));
        assert_eq!(parse_address("mc.example.net:25570").unwrap(), ("mc.example.net".into(), 25570));
        assert_eq!(parse_address("[::1]:1234").unwrap(), ("::1".into(), 1234));
        assert!(parse_address("a:notaport").is_err());
    }

    #[test]
    fn varints() {
        let mut b = Vec::new();
        write_varint(&mut b, -1);
        assert_eq!(b, vec![0xff, 0xff, 0xff, 0xff, 0x0f]);
        let mut b = Vec::new();
        write_varint(&mut b, 300);
        assert_eq!(b, vec![0xac, 0x02]);
    }

    #[test]
    fn motd() {
        let v: serde_json::Value = serde_json::from_str(r#"{"text":"§aHello ","extra":[{"text":"world"}]}"#).unwrap();
        assert_eq!(strip_formatting(&motd_text(&v)), "Hello world");
    }
}
