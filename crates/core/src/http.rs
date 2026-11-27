//! The one HTTP client of the process (connection pooling, a clear user agent as Modrinth and
//! Mojang ask) and the JSON helpers built on it.

use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::de::DeserializeOwned;

pub fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(format!("YOUlauncher/{}", crate::VERSION))
        .connect_timeout(Duration::from_secs(15))
        .pool_idle_timeout(Duration::from_secs(30))
        .build()
        .context("Impossible de créer le client HTTP")
}

/// GET a JSON document with a 30 s limit.
pub async fn get_json<T: DeserializeOwned>(http: &reqwest::Client, url: &str) -> Result<T> {
    let text = get_text(http, url).await?;
    serde_json::from_str(&text).with_context(|| format!("Réponse JSON invalide de {}", host(url)))
}

pub async fn get_text(http: &reqwest::Client, url: &str) -> Result<String> {
    let resp = http
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .with_context(|| format!("Connexion impossible à {}", host(url)))?;
    let status = resp.status();
    if !status.is_success() {
        bail!("{} a répondu {}", host(url), status);
    }
    resp.text().await.with_context(|| format!("Réponse interrompue de {}", host(url)))
}

pub async fn get_bytes(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let resp = http
        .get(url)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .with_context(|| format!("Connexion impossible à {}", host(url)))?;
    let status = resp.status();
    if !status.is_success() {
        bail!("{} a répondu {}", host(url), status);
    }
    Ok(resp.bytes().await?.to_vec())
}

/// The host of a URL, for error messages that never echo tokens or query strings.
pub fn host(url: &str) -> &str {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?']).next().unwrap_or(rest)
}
