//! Official Microsoft sign-in for Minecraft: OAuth 2.0 device code flow on the `consumers`
//! tenant, then Xbox Live, XSTS and Minecraft services. YOUlauncher never sees a password: the
//! player types it on Microsoft's own page.
//!
//! A client ID (an Azure application registered for YOUlauncher, approved by Mojang for the
//! Minecraft API) is required; see docs/microsoft-auth.md.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use serde_json::json;

const AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";
const XBL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC: &str = "https://api.minecraftservices.com";

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct MsTokens {
    pub access: String,
    pub refresh: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct OAuthError {
    error: String,
    #[serde(default)]
    error_description: String,
}

pub async fn start(http: &reqwest::Client, client_id: &str) -> Result<DeviceCode> {
    let resp = http
        .post(format!("{AUTHORITY}/devicecode"))
        .form(&[("client_id", client_id), ("scope", SCOPE)])
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion à Microsoft impossible")?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        let err: Option<OAuthError> = serde_json::from_str(&text).ok();
        bail!(
            "Microsoft refuse la connexion ({}). Vérifie l'identifiant d'application (client ID) dans les paramètres.",
            err.map(|e| e.error_description).unwrap_or_else(|| status.to_string())
        );
    }
    serde_json::from_str(&text).context("Réponse de Microsoft invalide")
}

/// Waits until the player approved the code in the browser.
pub async fn wait(http: &reqwest::Client, client_id: &str, code: &DeviceCode, cancel: &AtomicBool) -> Result<MsTokens> {
    let mut interval = code.interval.max(1);
    let deadline = std::time::Instant::now() + Duration::from_secs(code.expires_in);
    loop {
        for _ in 0..interval * 4 {
            if cancel.load(Ordering::Relaxed) {
                return Err(crate::jobs::Cancelled.into());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if std::time::Instant::now() > deadline {
            bail!("Le code a expiré. Recommence la connexion.");
        }
        let resp = http
            .post(format!("{AUTHORITY}/token"))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", code.device_code.as_str()),
            ])
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .context("Connexion à Microsoft impossible")?;
        let status = resp.status();
        let text = resp.text().await?;
        if status.is_success() {
            return tokens(&text);
        }
        let err: OAuthError = serde_json::from_str(&text).map_err(|_| anyhow!("Microsoft a répondu {status}"))?;
        match err.error.as_str() {
            "authorization_pending" => {}
            "slow_down" => interval += 5,
            "authorization_declined" => bail!("Connexion refusée sur la page Microsoft."),
            "expired_token" => bail!("Le code a expiré. Recommence la connexion."),
            _ => bail!("Connexion Microsoft impossible : {}", err.error_description),
        }
    }
}

fn tokens(text: &str) -> Result<MsTokens> {
    let t: TokenResponse = serde_json::from_str(text).context("Réponse de Microsoft invalide")?;
    Ok(MsTokens {
        access: t.access_token,
        refresh: t.refresh_token.context("Microsoft n'a pas fourni de jeton de renouvellement")?,
    })
}

/// Browser sign-in (authorization code + PKCE, loopback redirect): the player signs in on
/// Microsoft's website in their usual browser, which then redirects to a one-shot local server.
pub struct BrowserLogin {
    pub url: String,
    redirect: String,
    verifier: String,
    state: String,
    v4: tokio::net::TcpListener,
    v6: Option<tokio::net::TcpListener>,
}

fn random_b64(bytes: usize) -> Result<String> {
    use base64::Engine;
    let mut buf = vec![0u8; bytes];
    getrandom::getrandom(&mut buf).map_err(|e| anyhow!("Générateur aléatoire indisponible : {e}"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf))
}

/// Opens the local listener and builds the Microsoft sign-in URL. The Azure application must list
/// the redirect URI `http://localhost` (platform "Mobile and desktop"); the port is ignored by
/// Microsoft for loopback addresses.
pub async fn browser_start(client_id: &str) -> Result<BrowserLogin> {
    use base64::Engine;
    use sha2::Digest;
    let v4 = tokio::net::TcpListener::bind("127.0.0.1:0").await.context("Impossible d'ouvrir le port local de connexion")?;
    let port = v4.local_addr()?.port();
    // Some browsers resolve localhost to ::1 first.
    let v6 = tokio::net::TcpListener::bind(("::1", port)).await.ok();
    let redirect = format!("http://localhost:{port}");
    let verifier = random_b64(48)?;
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()));
    let state = random_b64(24)?;
    let e = |s: &str| urlencoding::encode(s).into_owned();
    let url = format!(
        "{AUTHORITY}/authorize?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        e(client_id),
        e(&redirect),
        e(SCOPE),
        state,
        challenge
    );
    Ok(BrowserLogin { url, redirect, verifier, state, v4, v6 })
}

const PAGE_OK: &str = "Connexion réussie. Tu peux fermer cet onglet et revenir dans YOUlauncher.";
const PAGE_ERR: &str = "La connexion n'a pas abouti. Reviens dans YOUlauncher pour réessayer.";

fn page(msg: &str, ok: bool) -> String {
    let color = if ok { "#7cf0c8" } else { "#ff7a8a" };
    let body = format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>YOUlauncher</title></head>\
         <body style=\"background:#0b0d14;color:#e8ecf8;font-family:Segoe UI,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\">\
         <div style=\"text-align:center\"><h1 style=\"color:{color};font-weight:600\">YOUlauncher</h1><p>{msg}</p></div></body></html>"
    );
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
        body.len()
    )
}

/// Waits for Microsoft's redirect (up to 10 minutes), then exchanges the code for tokens.
pub async fn browser_wait(http: &reqwest::Client, client_id: &str, login: BrowserLogin, cancel: &AtomicBool) -> Result<MsTokens> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let deadline = tokio::time::Instant::now() + Duration::from_secs(600);
    let code = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(crate::jobs::Cancelled.into());
        }
        if tokio::time::Instant::now() > deadline {
            bail!("Délai dépassé : la connexion dans le navigateur n'a pas été terminée.");
        }
        let accept = async {
            match &login.v6 {
                Some(v6) => tokio::select! { r = login.v4.accept() => r, r = v6.accept() => r },
                None => login.v4.accept().await,
            }
        };
        let mut stream = match tokio::time::timeout(Duration::from_millis(250), accept).await {
            Err(_) => continue,
            Ok(r) => r?.0,
        };
        // Read the request head (bounded).
        let mut buf = Vec::with_capacity(2048);
        let mut chunk = [0u8; 1024];
        let read = tokio::time::timeout(Duration::from_secs(5), async {
            while buf.len() < 16 * 1024 && !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            Ok::<_, std::io::Error>(())
        })
        .await;
        if !matches!(read, Ok(Ok(()))) {
            continue;
        }
        let head = String::from_utf8_lossy(&buf);
        let target = head.lines().next().and_then(|l| l.split(' ').nth(1)).unwrap_or("");
        let Some(query) = target.strip_prefix("/?") else {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            continue;
        };
        let mut params = std::collections::HashMap::new();
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let v = urlencoding::decode(&v.replace('+', " ")).map(|c| c.into_owned()).unwrap_or_default();
            params.insert(k.to_string(), v);
        }
        if params.get("state").map(String::as_str) != Some(login.state.as_str()) {
            // Not our request (or forged): ignore it and keep waiting.
            let _ = stream.write_all(page(PAGE_ERR, false).as_bytes()).await;
            continue;
        }
        if let Some(err) = params.get("error") {
            let _ = stream.write_all(page(PAGE_ERR, false).as_bytes()).await;
            let desc = params.get("error_description").cloned().unwrap_or_default();
            if err == "access_denied" {
                bail!("Connexion annulée sur la page Microsoft.");
            }
            bail!("Microsoft refuse la connexion ({err}) : {desc}");
        }
        let Some(code) = params.get("code").cloned() else {
            let _ = stream.write_all(page(PAGE_ERR, false).as_bytes()).await;
            bail!("Réponse de Microsoft sans code d'autorisation.");
        };
        let _ = stream.write_all(page(PAGE_OK, true).as_bytes()).await;
        let _ = stream.shutdown().await;
        break code;
    };
    let resp = http
        .post(format!("{AUTHORITY}/token"))
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code.as_str()),
            ("redirect_uri", login.redirect.as_str()),
            ("code_verifier", login.verifier.as_str()),
            ("scope", SCOPE),
        ])
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion à Microsoft impossible")?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        let err: Option<OAuthError> = serde_json::from_str(&text).ok();
        bail!(
            "Microsoft refuse l'échange du code ({}). Vérifie que l'application Azure a l'URI de redirection http://localhost (« Client mobile et de bureau »).",
            err.map(|e| e.error_description).unwrap_or_else(|| status.to_string())
        );
    }
    tokens(&text)
}

pub async fn refresh(http: &reqwest::Client, client_id: &str, refresh_token: &str) -> Result<MsTokens> {
    let resp = http
        .post(format!("{AUTHORITY}/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ])
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion à Microsoft impossible")?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        bail!("La session Microsoft a expiré : reconnecte ce compte.");
    }
    tokens(&text)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxResponse {
    token: String,
    display_claims: DisplayClaims,
}
#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<Xui>,
}
#[derive(Deserialize)]
struct Xui {
    uhs: String,
}

#[derive(Debug, Clone)]
pub struct McLogin {
    pub access_token: String,
    pub expires_in: i64,
}

/// Microsoft access token to Minecraft access token (Xbox Live, XSTS, login_with_xbox).
pub async fn minecraft_login(http: &reqwest::Client, ms_access: &str) -> Result<McLogin> {
    let xbl: XboxResponse = post_json(
        http,
        XBL,
        &json!({
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")},
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }),
    )
    .await
    .context("Authentification Xbox Live impossible")?;
    let resp = http
        .post(XSTS)
        .json(&json!({
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl.token]},
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion à Xbox Live impossible")?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let v: serde_json::Value = resp.json().await.unwrap_or_default();
        let msg = match v.get("XErr").and_then(|x| x.as_u64()) {
            Some(2148916233) => "Ce compte Microsoft n'a pas de profil Xbox. Crée-le sur xbox.com puis réessaie.",
            Some(2148916235) => "Xbox Live n'est pas disponible dans le pays de ce compte.",
            Some(2148916236) | Some(2148916237) => "Ce compte doit d'abord vérifier l'âge de son titulaire sur xbox.com.",
            Some(2148916238) => "Compte enfant : un adulte doit l'ajouter à une famille Microsoft.",
            _ => "Xbox Live refuse ce compte.",
        };
        bail!("{msg}");
    }
    if !resp.status().is_success() {
        bail!("Xbox Live a répondu {}", resp.status());
    }
    let xsts: XboxResponse = resp.json().await.context("Réponse Xbox Live invalide")?;
    let uhs = xsts.display_claims.xui.first().map(|x| x.uhs.clone()).context("Réponse Xbox Live incomplète")?;
    let resp = http
        .post(format!("{MC}/authentication/login_with_xbox"))
        .json(&json!({"identityToken": format!("XBL3.0 x={uhs};{}", xsts.token)}))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion aux services Minecraft impossible")?;
    match resp.status().as_u16() {
        200 => {}
        403 => bail!(
            "Mojang n'a pas encore autorisé cet identifiant d'application (Invalid app registration). \
             Voir docs/microsoft-auth.md pour faire approuver ton client ID."
        ),
        429 => bail!("Trop de connexions à Minecraft : réessaie dans quelques minutes."),
        s => bail!("Les services Minecraft ont répondu {s}"),
    }
    #[derive(Deserialize)]
    struct Login {
        access_token: String,
        expires_in: i64,
    }
    let login: Login = resp.json().await.context("Réponse Minecraft invalide")?;
    Ok(McLogin { access_token: login.access_token, expires_in: login.expires_in })
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
}

/// The Java Edition profile. `Ok(None)`: the account does not own the game.
pub async fn profile(http: &reqwest::Client, mc_token: &str) -> Result<Option<Profile>> {
    let resp = http
        .get(format!("{MC}/minecraft/profile"))
        .bearer_auth(mc_token)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .context("Connexion aux services Minecraft impossible")?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        bail!("Profil Minecraft indisponible ({})", resp.status());
    }
    #[derive(Deserialize)]
    struct Raw {
        id: String,
        name: String,
        #[serde(default)]
        skins: Vec<Skin>,
    }
    #[derive(Deserialize)]
    struct Skin {
        url: String,
        #[serde(default)]
        state: String,
    }
    let raw: Raw = resp.json().await.context("Profil Minecraft invalide")?;
    let skin_url = raw.skins.iter().find(|s| s.state == "ACTIVE").or(raw.skins.first()).map(|s| s.url.clone());
    Ok(Some(Profile { uuid: raw.id, name: raw.name, skin_url }))
}

async fn post_json<T: serde::de::DeserializeOwned>(http: &reqwest::Client, url: &str, body: &serde_json::Value) -> Result<T> {
    let resp = http
        .post(url)
        .header("Accept", "application/json")
        .json(body)
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("{} a répondu {}", crate::http::host(url), resp.status());
    }
    Ok(resp.json().await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn hit(port: u16, path: &str) -> String {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn browser_redirect_checks_state_and_reports_denial() {
        let login = browser_start("00000000-0000-0000-0000-000000000000").await.unwrap();
        assert!(login.url.contains("code_challenge_method=S256"));
        assert!(login.url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));
        let port = login.v4.local_addr().unwrap().port();
        let state = login.state.clone();
        let client = tokio::spawn(async move {
            let favicon = hit(port, "/favicon.ico").await;
            let forged = hit(port, "/?code=x&state=wrong").await;
            let denied = hit(port, &format!("/?error=access_denied&state={state}")).await;
            (favicon, forged, denied)
        });
        let http = reqwest::Client::new();
        let cancel = AtomicBool::new(false);
        let err = browser_wait(&http, "x", login, &cancel).await.unwrap_err().to_string();
        let (favicon, forged, denied) = client.await.unwrap();
        assert!(favicon.starts_with("HTTP/1.1 404"));
        assert!(forged.contains("n'a pas abouti"));
        assert!(denied.contains("n'a pas abouti"));
        assert!(err.contains("annulée"), "{err}");
    }
}
