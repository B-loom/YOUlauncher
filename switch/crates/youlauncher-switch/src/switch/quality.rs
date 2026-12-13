//! The picture the launcher's Réglages page chooses: a few lines of the game's `options.txt` and
//! `horizon-graphics.txt` (in the game folder), the player's other settings left as they are.
//! The game reads them at start; its own video options still change everything in game.

use std::path::Path;

/// The launcher's three pictures.
///
/// Every one: no frame cap of the game's own (VSync keeps the screen's 60 Hz), FXAA on the edges, and Horizon's Dynamic Resolution, which draws the
/// world at up to 100 % of the frame while the GPU keeps its target and never below the floor.
/// Measured docked at build 42 (10/12/2026, test world): a 1080p frame at 100 % ran at 25.8
/// images/s (GPU 22.7 ms at 768 MHz); a 720p frame at 75 % at 42 to 53, CPU 8.7 ms and GPU 10.1 ms
/// one after the other (the GPU does not start a frame's work before the CPU has finished it);
/// with Dynamic Resolution at 100 % and FXAA, 38 to 59 depending on the view.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// The most images/s: a 720p frame, the GPU given 8 ms (a target of 120), floor 50 %.
    Fluid,
    /// A sharp 720p frame (scaled up on the TV), floor 75 %, target 60 (the default).
    Balanced,
    /// The screen's own frame (1080p on the TV: sharp menus and text), floor 50 %, and a longer
    /// view: the nicest, around 30 images/s.
    Sharp,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Fluid, Quality::Balanced, Quality::Sharp];

    pub fn key(self) -> &'static str {
        match self {
            Quality::Fluid => "fluide",
            Quality::Balanced => "equilibre",
            Quality::Sharp => "nette",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Fluid => super::i18n::tr("Fluide"),
            Quality::Balanced => super::i18n::tr("Équilibré"),
            Quality::Sharp => super::i18n::tr("Image nette"),
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Quality::Fluid => super::i18n::tr("Le plus d'images/s : l'image devient moins nette dans les scènes chargées."),
            Quality::Balanced => super::i18n::tr("Image nette et bords lissés, de 40 à 60 images/s selon la scène."),
            Quality::Sharp => super::i18n::tr("1080p sur la TV, menus plus fins, vue plus loin : le plus beau, environ 30 images/s."),
        }
    }

    /// Its lines of `options.txt`.
    fn options(self) -> [(&'static str, &'static str); 3] {
        let view = if self == Quality::Sharp { "8" } else { "6" };
        [("maxFps", "260"), ("renderDistance", view), ("simulationDistance", "5")]
    }

    /// Its lines of `horizon-graphics.txt`.
    fn graphics(self) -> [(&'static str, &'static str); 5] {
        let (floor, target) = match self {
            Quality::Fluid => ("50", "120"),
            Quality::Balanced => ("75", "60"),
            Quality::Sharp => ("50", "60"),
        };
        [
            ("resolutionScale", floor),
            ("dynamicResolution", "true"),
            ("targetFps", target),
            ("fxaa", "true"),
            ("taa", "false"),
        ]
    }

    /// The frame the game draws into (winit's `YOULAUNCHER_SWITCH_FRAME`), the screen's without one.
    pub fn frame(self) -> Option<(u32, u32)> {
        match self {
            Quality::Fluid | Quality::Balanced => Some((1280, 720)),
            Quality::Sharp => None,
        }
    }

    /// Writes its lines into the game folder's files (made if missing).
    pub fn apply(self, game_dir: &Path) -> std::io::Result<()> {
        set_lines(&game_dir.join("options.txt"), &self.options())?;
        set_lines(&game_dir.join("horizon-graphics.txt"), &self.graphics())
    }
}

/// Sets `key:value` lines in a settings file, the others kept in their order.
fn set_lines(path: &Path, lines: &[(&str, &str)]) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut out: Vec<String> = Vec::new();
    let mut done = vec![false; lines.len()];
    for line in text.lines() {
        let key = line.split_once(':').map_or(line, |(k, _)| k);
        match lines.iter().position(|(k, _)| *k == key) {
            Some(i) => {
                if !done[i] {
                    out.push(format!("{key}:{}", lines[i].1));
                    done[i] = true;
                }
            },
            None => out.push(line.to_owned()),
        }
    }
    for (i, (key, value)) in lines.iter().enumerate() {
        if !done[i] {
            out.push(format!("{key}:{value}"));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    std::fs::write(path, text)
}
