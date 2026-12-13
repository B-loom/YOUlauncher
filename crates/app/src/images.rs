//! Lazily loaded textures: mod icons, server icons, skins, screenshots, news pictures and the
//! home background. An image is fetched and decoded on a worker thread only when a page first
//! draws it, scaled down to what is shown, and the cache is bounded so memory stays low.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use youlauncher_core::Core;

#[derive(Clone)]
pub enum Source {
    Url(String),
    File(PathBuf),
    Bytes(Arc<Vec<u8>>),
    /// The 8×8 face (and hat layer) of a Minecraft skin.
    SkinFace(String),
    /// The face of a skin file (an offline profile's own).
    SkinFaceFile(PathBuf),
    /// The face of a Minecraft name's skin, from Mojang's public profiles.
    SkinFaceOfName(String),
}

enum Slot {
    Loading,
    Ready(TextureHandle),
    Failed,
}

pub struct Images {
    slots: HashMap<String, Slot>,
    order: VecDeque<String>,
    tx: Sender<(String, Option<ColorImage>)>,
    rx: Receiver<(String, Option<ColorImage>)>,
}

const CAPACITY: usize = 160;

impl Images {
    pub fn new() -> Images {
        let (tx, rx) = channel();
        Images { slots: HashMap::new(), order: VecDeque::new(), tx, rx }
    }

    /// Uploads images decoded since the last frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, image)) = self.rx.try_recv() {
            let slot = match image {
                Some(img) => Slot::Ready(ctx.load_texture(&key, img, TextureOptions::LINEAR)),
                None => Slot::Failed,
            };
            self.slots.insert(key, slot);
        }
    }

    /// The texture for `key`, starting its load the first time. `max` bounds its size in pixels.
    pub fn get(&mut self, core: &Arc<Core>, ctx: &egui::Context, key: &str, source: Source, max: u32) -> Option<TextureHandle> {
        match self.slots.get(key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(Slot::Loading) | Some(Slot::Failed) => return None,
            None => {}
        }
        self.slots.insert(key.to_string(), Slot::Loading);
        self.order.push_back(key.to_string());
        while self.order.len() > CAPACITY {
            if let Some(old) = self.order.pop_front() {
                self.slots.remove(&old);
            }
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let key = key.to_string();
        let core2 = core.clone();
        core.spawn(async move {
            let bytes = match &source {
                Source::Url(u) | Source::SkinFace(u) => youlauncher_core::http::get_bytes(&core2.http, u).await.ok().map(Arc::new),
                Source::File(p) | Source::SkinFaceFile(p) => tokio::fs::read(p).await.ok().map(Arc::new),
                Source::Bytes(b) => Some(b.clone()),
                Source::SkinFaceOfName(name) => youlauncher_core::accounts::public_skin(&core2.http, name).await.map(Arc::new),
            };
            let skin = matches!(source, Source::SkinFace(_) | Source::SkinFaceFile(_) | Source::SkinFaceOfName(_));
            let image = tokio::task::spawn_blocking(move || bytes.and_then(|b| decode(&b[..], max, skin))).await.ok().flatten();
            let _ = tx.send((key, image));
            ctx.request_repaint();
        });
        None
    }

    pub fn forget(&mut self, key: &str) {
        self.slots.remove(key);
    }
}

fn decode(bytes: &[u8], max: u32, skin_face: bool) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    if skin_face {
        if img.width() < 64 || img.height() < 32 {
            return None;
        }
        let mut face = image::imageops::crop_imm(&img, 8, 8, 8, 8).to_image();
        let hat = image::imageops::crop_imm(&img, 40, 8, 8, 8).to_image();
        image::imageops::overlay(&mut face, &hat, 0, 0);
        let face = image::imageops::resize(&face, 64, 64, image::imageops::FilterType::Nearest);
        return Some(ColorImage::from_rgba_unmultiplied([64, 64], face.as_raw()));
    }
    let img = if img.width() > max || img.height() > max {
        let scale = max as f32 / img.width().max(img.height()) as f32;
        let w = (img.width() as f32 * scale).round().max(1.0) as u32;
        let h = (img.height() as f32 * scale).round().max(1.0) as u32;
        image::imageops::thumbnail(&img, w, h)
    } else {
        img
    };
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}
