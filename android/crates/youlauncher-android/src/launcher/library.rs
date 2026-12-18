//! What the launcher's pages list: the worlds of saves/, the screenshots, the servers of
//! servers.dat with their status (the server-list ping every client sends, in the background), and
//! the news of switch/CHANGELOG.md.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, UNIX_EPOCH};

use egui::{ColorImage, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};
use horizon_protocol::{server_status, servers};


/// Smooth at any size: the pictures are drawn smaller than they are (mipmaps).
pub const SMOOTH: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(TextureFilter::Linear),
};

/// The most screenshots listed, the newest first.
const CAPTURES: usize = 40;

pub struct World {
    /// Its folder under saves/: what `--quickPlaySingleplayer` opens.
    pub folder: String,
    /// Unix seconds of its level.dat (saved when last played); 0 when unknown.
    pub played: i64,
    pub bytes: u64,
}

pub struct Capture {
    pub path: PathBuf,
    pub taken: i64,
    pub thumb: Option<TextureHandle>,
}

#[derive(Clone)]
pub enum Status {
    Checking,
    Online { online: u64, max: u64, ms: u64 },
    Offline,
}

pub struct Server {
    pub name: String,
    pub ip: String,
    /// The favicon of its last status, from servers.dat.
    pub icon: Option<TextureHandle>,
    icon_png: Option<Vec<u8>>,
    pub status: Status,
}

enum Found {
    Status { generation: u64, ip: String, status: Status },
    Thumb { generation: u64, index: usize, image: ColorImage },
}

pub struct Library {
    game_dir: PathBuf,
    pub worlds: Vec<World>,
    pub captures: Vec<Capture>,
    pub servers: Vec<Server>,
    /// Each refresh's number: what an earlier one's threads find comes too late.
    generation: u64,
    tx: Sender<Found>,
    rx: Receiver<Found>,
}

impl Library {
    pub fn new(game_dir: &Path) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut library =
            Self { game_dir: game_dir.to_owned(), worlds: Vec::new(), captures: Vec::new(), servers: Vec::new(), generation: 0, tx, rx };
        library.refresh();
        library
    }

    fn servers_dat(&self) -> PathBuf {
        self.game_dir.join("servers.dat")
    }

    /// Reads the folders again and asks every server for its status.
    pub fn refresh(&mut self) {
        self.generation += 1;
        self.worlds = worlds(&self.game_dir.join("saves"));
        self.captures = captures(&self.game_dir.join("screenshots"));
        self.servers = servers::load(&self.servers_dat())
            .into_iter()
            .map(|e| Server { icon_png: e.icon.as_deref().and_then(base64), name: e.name, ip: e.ip, icon: None, status: Status::Checking })
            .collect();
        for server in &self.servers {
            let (tx, generation, ip) = (self.tx.clone(), self.generation, server.ip.clone());
            let spawned = std::thread::Builder::new().name("server ping".into()).stack_size(256 << 10).spawn(move || {
                let start = Instant::now();
                let status = match server_status::players(&ip, Duration::from_secs(4)) {
                    Ok(p) => Status::Online { online: p.online, max: p.max, ms: start.elapsed().as_millis() as u64 },
                    Err(e) => {
                        log!("launcher: server {ip}: {e}");
                        Status::Offline
                    },
                };
                let _ = tx.send(Found::Status { generation, ip, status });
            });
            if let Err(e) = spawned {
                log!("launcher: server ping: {e}");
            }
        }
        if !self.captures.is_empty() {
            let (tx, generation) = (self.tx.clone(), self.generation);
            let paths: Vec<PathBuf> = self.captures.iter().map(|c| c.path.clone()).collect();
            let spawned = std::thread::Builder::new().name("thumbnails".into()).stack_size(512 << 10).spawn(move || {
                for (index, path) in paths.into_iter().enumerate() {
                    let Some(image) = std::fs::read(&path).ok().and_then(|bytes| decode_png(&bytes, 320)) else { continue };
                    if tx.send(Found::Thumb { generation, index, image }).is_err() {
                        return;
                    }
                }
            });
            if let Err(e) = spawned {
                log!("launcher: thumbnails: {e}");
            }
        }
    }

    /// What the threads found, and the servers' favicons as pictures.
    pub fn poll(&mut self, ctx: &egui::Context) {
        for server in &mut self.servers {
            if let Some(png) = server.icon_png.take() {
                server.icon = decode_png(&png, 64).map(|image| ctx.load_texture(format!("server {}", server.ip), image, SMOOTH));
            }
        }
        while let Ok(found) = self.rx.try_recv() {
            match found {
                Found::Status { generation, ip, status } if generation == self.generation => {
                    for server in self.servers.iter_mut().filter(|s| s.ip == ip) {
                        server.status = status.clone();
                    }
                },
                Found::Thumb { generation, index, image } if generation == self.generation => {
                    if let Some(capture) = self.captures.get_mut(index) {
                        capture.thumb = Some(ctx.load_texture(format!("capture {index}"), image, SMOOTH));
                    }
                },
                _ => {},
            }
        }
        // eframe draws again only on input: while a ping is still on its way (4 s at most), look
        // again soon, or "Vérification…" stays until the player touches the screen.
        let waiting = self.servers.iter().any(|s| matches!(s.status, Status::Checking));
        if waiting {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    /// Puts the server first in servers.dat, as the game's Multiplayer screen does.
    pub fn add_server(&mut self, name: &str, ip: &str) -> std::io::Result<()> {
        {
            let _saving = servers::lock();
            servers::prepend(&self.servers_dat(), &servers::ServerEntry::new(name, ip))?;
        }
        self.refresh();
        Ok(())
    }

    pub fn remove_server(&mut self, name: &str, ip: &str) -> std::io::Result<()> {
        {
            let _saving = servers::lock();
            servers::remove_where(&self.servers_dat(), |n, i| n == name && i == ip)?;
        }
        self.refresh();
        Ok(())
    }

    /// A screenshot at the screen's size, for the viewer.
    pub fn open_capture(&self, ctx: &egui::Context, index: usize) -> Option<TextureHandle> {
        let bytes = std::fs::read(&self.captures.get(index)?.path).ok()?;
        decode_png(&bytes, 1280).map(|image| ctx.load_texture("capture shown", image, SMOOTH))
    }
}

fn modified(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}

fn folder_size(path: &Path) -> u64 {
    let Ok(dir) = std::fs::read_dir(path) else { return 0 };
    dir.flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => folder_size(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn worlds(saves: &Path) -> Vec<World> {
    let Ok(dir) = std::fs::read_dir(saves) else { return Vec::new() };
    let mut worlds: Vec<World> = dir
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .map(|e| {
            let path = e.path();
            World { folder: e.file_name().to_string_lossy().into_owned(), played: modified(&path.join("level.dat")), bytes: folder_size(&path) }
        })
        .collect();
    worlds.sort_by(|a, b| b.played.cmp(&a.played).then_with(|| a.folder.cmp(&b.folder)));
    worlds
}

fn captures(folder: &Path) -> Vec<Capture> {
    let Ok(dir) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut captures: Vec<Capture> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .map(|path| Capture { taken: modified(&path), path, thumb: None })
        .collect();
    captures.sort_by(|a, b| b.taken.cmp(&a.taken));
    captures.truncate(CAPTURES);
    captures
}

/// "12,3 Mo".
pub fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 1.0 {
        format!("{} Ko", (bytes / 1024).max(1))
    } else if mb < 1024.0 {
        format!("{mb:.1} Mo").replace('.', ",")
    } else {
        format!("{:.1} Go", mb / 1024.0).replace('.', ",")
    }
}

/// A PNG as an egui picture, at most `max_width` wide (an average of each block of pixels).
pub fn decode_png(bytes: &[u8], max_width: usize) -> Option<ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (width, height, line) = (info.width as usize, info.height as usize, info.line_size);
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return None,
    };
    let step = width.div_ceil(max_width.max(1)).max(1);
    let (out_w, out_h) = (width / step, height / step);
    if out_w == 0 || out_h == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(out_w * out_h * 4);
    let n = (step * step) as u32;
    for oy in 0..out_h {
        for ox in 0..out_w {
            let mut sum = [0u32; 4];
            for dy in 0..step {
                let row = &buf[(oy * step + dy) * line..];
                for dx in 0..step {
                    let p = &row[(ox * step + dx) * channels..];
                    let rgba = match channels {
                        4 => [p[0], p[1], p[2], p[3]],
                        3 => [p[0], p[1], p[2], 255],
                        2 => [p[0], p[0], p[0], p[1]],
                        _ => [p[0], p[0], p[0], 255],
                    };
                    for (s, v) in sum.iter_mut().zip(rgba) {
                        *s += v as u32;
                    }
                }
            }
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([out_w, out_h], &out))
}

/// The face of a Minecraft skin PNG with its hat layer over it, 8x8 pixels (app/src/images.rs).
pub fn skin_face(png: &[u8]) -> Option<ColorImage> {
    let skin = decode_png(png, 64)?;
    let [w, h] = skin.size;
    if w < 64 || h < 32 {
        return None;
    }
    let mut face = Vec::with_capacity(64);
    for y in 8..16 {
        for x in 8..16 {
            let hat = skin.pixels[y * w + x + 32];
            face.push(if hat.a() > 0 { hat } else { skin.pixels[y * w + x] });
        }
    }
    Some(ColorImage { size: [8, 8], pixels: face })
}

/// Standard base64 (servers.dat's favicons, the skin from the PC).
pub fn base64(text: &str) -> Option<Vec<u8>> {
    let text = text.strip_prefix("data:image/png;base64,").unwrap_or(text);
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub enum Line {
    /// `## Build 42 — 10/12/2026`: "Build 42" and its date.
    Build { title: String, date: String },
    /// `- **Headline** : text`: the bold start, when there is one, and the whole item.
    Item { headline: Option<String>, text: String },
}

/// `switch/CHANGELOG.md`'s builds and items, wrapped lines joined.
pub fn changelog(text: &str) -> Vec<Line> {
    let clean = |s: &str| s.trim().replace("**", "").replace('`', "");
    let mut lines = Vec::new();
    for raw in text.lines() {
        if let Some(title) = raw.strip_prefix("## ") {
            let title = clean(title);
            let (title, date) = match title.split_once(" — ") {
                Some((t, d)) => (t.to_owned(), d.to_owned()),
                None => (title, String::new()),
            };
            lines.push(Line::Build { title, date });
        } else if let Some(item) = raw.strip_prefix("- ") {
            let headline = item.strip_prefix("**").and_then(|rest| rest.split_once("**")).map(|(bold, _)| clean(bold));
            lines.push(Line::Item { headline, text: clean(item) });
        } else if raw.starts_with("  ") {
            if let Some(Line::Item { text, .. }) = lines.last_mut() {
                text.push(' ');
                text.push_str(&clean(raw));
            }
        }
    }
    lines
}
