//! YOUlauncher 1.8.9 — Minecraft 1.8.9 rewritten in Rust (prototype, creative mode).
//!
//! Usage: youlauncher-189 --jar <1.8.9.jar> --saves <saves dir> [--name Pseudo] [--world Folder] [--new Nom [--seed Graine]]
//!        [--width W --height H] [--fullscreen]
//!
//! The textures come from the player's own 1.8.9 client jar; worlds are standard 1.8.9 Anvil
//! worlds, readable by Minecraft Java Edition 1.8.9.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod atlas;
mod blocks;
mod gen;
mod mesh;
mod nbt;
mod player;
mod region;
mod render;
mod world;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui::{self, Color32, Key, RichText, Vec2};

use crate::atlas::Atlas;
use crate::blocks::{State, AIR};
use crate::mesh::Table;
use crate::player::{Input, Player};
use crate::render::Renderer;
use crate::world::{PlayerSave, World};

struct Args {
    jar: Option<PathBuf>,
    saves: PathBuf,
    name: String,
    world: Option<String>,
    new_world: Option<(String, String)>,
    width: f32,
    height: f32,
    fullscreen: bool,
    selftest: bool,
}

fn args() -> Args {
    let mut a = Args {
        jar: None,
        saves: std::env::current_dir().unwrap_or_default().join("saves"),
        name: "Joueur".into(),
        world: None,
        new_world: None,
        width: 1280.0,
        height: 720.0,
        fullscreen: false,
        selftest: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--jar" => a.jar = it.next().map(PathBuf::from),
            "--saves" => a.saves = it.next().map(PathBuf::from).unwrap_or(a.saves),
            "--name" => a.name = it.next().unwrap_or(a.name),
            "--world" => a.world = it.next(),
            "--new" => a.new_world = it.next().map(|n| (n, String::new())),
            "--seed" => {
                let s = it.next().unwrap_or_default();
                if let Some(w) = a.new_world.as_mut() {
                    w.1 = s;
                }
            }
            "--width" => a.width = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.width),
            "--height" => a.height = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.height),
            "--fullscreen" => a.fullscreen = true,
            "--selftest" => a.selftest = true,
            "--help" | "-h" => {
                println!("youlauncher-189 --jar <1.8.9.jar> --saves <dossier saves> [--name Pseudo] [--world Dossier] [--width W --height H] [--fullscreen]");
                std::process::exit(0);
            }
            _ => {}
        }
    }
    a
}

fn main() -> eframe::Result<()> {
    let a = args();
    println!("[YOUlauncher 1.8.9] Moteur Rust natif, sans JVM. Jeu : {:?}, mondes : {}", a.jar, a.saves.display());
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("YOUlauncher 1.8.9 (Rust)")
        .with_inner_size([a.width, a.height])
        .with_min_inner_size([640.0, 400.0]);
    if a.fullscreen {
        viewport = viewport.with_fullscreen(true);
    }
    let options = eframe::NativeOptions { viewport, depth_buffer: 24, vsync: true, renderer: eframe::Renderer::Glow, ..Default::default() };
    eframe::run_native("YOUlauncher 1.8.9", options, Box::new(move |cc| Ok(Box::new(Game::new(cc, a)))))
}

enum Screen {
    Menu,
    Playing,
    Fatal(String),
}

struct Session {
    world: World,
    player: Player,
    renderer: Arc<Mutex<Renderer>>,
    meshed: HashSet<(i32, i32)>,
    stale: HashSet<(i32, i32)>,
    tick_acc: f64,
    last: Instant,
    last_save: Instant,
    paused: bool,
    picker: bool,
    debug: bool,
    hotbar: [State; 9],
    slot: usize,
    last_jump: Option<Instant>,
    jump_was_down: bool,
    render_distance: i32,
    fps: (u32, Instant, u32),
    status: Option<(String, Instant)>,
    break_cooldown: f32,
    unstuck: bool,
    script: Option<Script>,
}

/// `--selftest`: walks, jumps, breaks and places a block, saves, then quits, printing each result.
struct Script {
    t0: Option<Instant>,
    stage: u8,
    start: [f64; 3],
    max_y: f64,
    block: Option<[i32; 3]>,
}

struct Game {
    args: Args,
    atlas: Option<Arc<Atlas>>,
    table: Option<Arc<Table>>,
    icons: Option<egui::TextureHandle>,
    screen: Screen,
    session: Option<Session>,
    new_name: String,
    new_seed: String,
    menu_error: Option<String>,
    worlds: Vec<world::WorldEntry>,
}

impl Game {
    fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Game {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(14, 16, 24);
        cc.egui_ctx.set_visuals(visuals);
        let mut g = Game {
            atlas: None,
            table: None,
            icons: None,
            screen: Screen::Menu,
            session: None,
            new_name: "Nouveau monde".into(),
            new_seed: String::new(),
            menu_error: None,
            worlds: Vec::new(),
            args,
        };
        if cc.gl.is_none() {
            g.screen = Screen::Fatal("OpenGL indisponible sur cet ordinateur.".into());
            return g;
        }
        let Some(jar) = g.args.jar.clone() else {
            g.screen = Screen::Fatal("Aucun fichier de jeu 1.8.9 fourni (--jar). Lance ce moteur depuis YOUlauncher.".into());
            return g;
        };
        let infos: Vec<blocks::Info> = (0..4096u16).map(blocks::info).collect();
        let mut names: Vec<&'static str> = Vec::new();
        for i in &infos {
            for t in i.tex {
                if !names.contains(&t) {
                    names.push(t);
                }
            }
        }
        match Atlas::load(&jar, &names) {
            Ok(atlas) => {
                if !atlas.missing.is_empty() {
                    println!("[YOUlauncher 1.8.9] Textures absentes du jar : {}", atlas.missing.join(", "));
                }
                let table = Table::new(&infos, &atlas);
                let img = egui::ColorImage::from_rgba_unmultiplied([atlas::SIZE as usize, atlas::SIZE as usize], &atlas.rgba);
                g.icons = Some(cc.egui_ctx.load_texture("atlas", img, egui::TextureOptions::NEAREST));
                g.atlas = Some(Arc::new(atlas));
                g.table = Some(Arc::new(table));
            }
            Err(e) => g.screen = Screen::Fatal(format!("{e:#}")),
        }
        g.worlds = world::list(&g.args.saves);
        if let Some(w) = g.args.world.clone() {
            let dir = g.args.saves.join(w);
            g.open_world(&cc.egui_ctx, World::open(&dir));
        } else if let Some((name, seed)) = g.args.new_world.clone() {
            let _ = std::fs::create_dir_all(&g.args.saves);
            let w = World::create(&g.args.saves, &name, seed_from(&seed));
            g.open_world(&cc.egui_ctx, w);
        }
        g
    }

    fn open_world(&mut self, ctx: &egui::Context, w: anyhow::Result<World>) {
        let (Some(atlas), Some(_)) = (&self.atlas, &self.table) else { return };
        match w {
            Ok(world) => {
                let p = world.player();
                println!("[YOUlauncher 1.8.9] Monde « {} » ouvert ({})", world.name, world.dir.display());
                let player = Player::new(p.pos, p.yaw, p.pitch, p.flying);
                self.session = Some(Session {
                    world,
                    player,
                    renderer: Renderer::new(atlas),
                    meshed: HashSet::new(),
                    stale: HashSet::new(),
                    tick_acc: 0.0,
                    last: Instant::now(),
                    last_save: Instant::now(),
                    paused: false,
                    picker: false,
                    debug: self.args.selftest,
                    hotbar: [blocks::st(1, 0), blocks::st(3, 0), blocks::st(4, 0), blocks::st(5, 0), blocks::st(17, 0), blocks::st(20, 0), blocks::st(45, 0), blocks::st(98, 0), blocks::st(89, 0)],
                    slot: 0,
                    last_jump: None,
                    jump_was_down: false,
                    render_distance: 8,
                    fps: (0, Instant::now(), 0),
                    status: None,
                    break_cooldown: 0.0,
                    unstuck: false,
                    script: if self.args.selftest { Some(Script { t0: None, stage: 0, start: [0.0; 3], max_y: 0.0, block: None }) } else { None },
                });
                self.screen = Screen::Playing;
                self.menu_error = None;
                grab(ctx, true);
            }
            Err(e) => self.menu_error = Some(format!("{e:#}")),
        }
    }

    fn save_and_close(&mut self, ctx: &egui::Context) {
        if let Some(mut s) = self.session.take() {
            if let Err(e) = save(&mut s) {
                self.menu_error = Some(format!("Sauvegarde impossible : {e:#}"));
            }
        }
        grab(ctx, false);
        self.screen = Screen::Menu;
        self.worlds = world::list(&self.args.saves);
    }

    fn menu(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("YOUlauncher 1.8.9").size(34.0).strong().color(Color32::from_rgb(140, 200, 255)));
                ui.label(RichText::new("Minecraft 1.8.9 réécrit en Rust — prototype, mode créatif").color(Color32::GRAY));
                ui.label(RichText::new(format!("Joueur : {}", self.args.name)).color(Color32::GRAY));
            });
            ui.add_space(16.0);
            if let Some(e) = &self.menu_error {
                ui.colored_label(Color32::from_rgb(255, 120, 130), e);
            }
            let mut open: Option<PathBuf> = None;
            ui.columns(2, |cols| {
                cols[0].heading("Mondes");
                if self.worlds.is_empty() {
                    cols[0].label(RichText::new("Aucun monde 1.8.9 dans ce dossier.").color(Color32::GRAY));
                }
                egui::ScrollArea::vertical().max_height(360.0).show(&mut cols[0], |ui| {
                    for w in &self.worlds {
                        ui.horizontal(|ui| {
                            let ok = w.problem.is_none();
                            if ui.add_enabled(ok, egui::Button::new("Jouer")).clicked() {
                                open = Some(self.args.saves.join(&w.folder));
                            }
                            ui.label(RichText::new(&w.name).strong());
                            if let Some(p) = &w.problem {
                                ui.label(RichText::new(p).color(Color32::from_rgb(255, 190, 90)).size(12.0));
                            }
                        });
                    }
                });
                cols[1].heading("Nouveau monde");
                cols[1].label("Nom");
                cols[1].text_edit_singleline(&mut self.new_name);
                cols[1].label("Graine (facultative)");
                cols[1].text_edit_singleline(&mut self.new_seed);
                cols[1].label(RichText::new("Terrain généré par YOUlauncher (pas le générateur de Mojang). Le monde s'ouvre aussi dans Minecraft Java 1.8.9.").size(12.0).color(Color32::GRAY));
                if cols[1].add_enabled(!self.new_name.trim().is_empty(), egui::Button::new("Créer et jouer")).clicked() {
                    let seed = seed_from(&self.new_seed);
                    let _ = std::fs::create_dir_all(&self.args.saves);
                    let w = World::create(&self.args.saves, self.new_name.trim(), seed);
                    self.open_world(ctx, w);
                }
            });
            if let Some(dir) = open {
                self.open_world(ctx, World::open(&dir));
            }
            ui.add_space(12.0);
            ui.label(RichText::new(format!("Dossier des mondes : {}", self.args.saves.display())).size(11.0).color(Color32::DARK_GRAY));
        });
    }
}

fn seed_from(s: &str) -> i64 {
    let s = s.trim();
    if s.is_empty() {
        return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64).unwrap_or(1);
    }
    if let Ok(v) = s.parse::<i64>() {
        return v;
    }
    // Same as Java's String.hashCode, as Minecraft does for text seeds.
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)) as i64
}

fn grab(ctx: &egui::Context, on: bool) {
    ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if on { egui::CursorGrab::Confined } else { egui::CursorGrab::None }));
    ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
}

fn save(s: &mut Session) -> anyhow::Result<()> {
    let p = PlayerSave { pos: s.player.pos, yaw: s.player.yaw, pitch: s.player.pitch, flying: s.player.flying };
    s.world.save(&p)?;
    s.last_save = Instant::now();
    Ok(())
}

impl eframe::App for Game {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Some(s) = self.session.as_mut() {
                if let Err(e) = save(s) {
                    eprintln!("[YOUlauncher 1.8.9] Sauvegarde impossible : {e:#}");
                } else {
                    println!("[YOUlauncher 1.8.9] Monde sauvegardé.");
                }
            }
        }
        match &self.screen {
            Screen::Fatal(msg) => {
                let msg = msg.clone();
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(RichText::new("YOUlauncher 1.8.9").size(28.0).strong());
                        ui.add_space(10.0);
                        ui.colored_label(Color32::from_rgb(255, 120, 130), msg);
                    });
                });
            }
            Screen::Menu => self.menu(ctx),
            Screen::Playing => self.play(ctx),
        }
    }
}

impl Game {
    fn play(&mut self, ctx: &egui::Context) {
        let (Some(table), Some(icons)) = (self.table.clone(), self.icons.clone()) else { return };
        let mut quit = false;
        {
            let Some(s) = self.session.as_mut() else { return };
            let now = Instant::now();
            let dt = (now - s.last).as_secs_f64().min(0.25);
            s.last = now;

            // ---- Keyboard and mouse ----
            let captured = !s.paused && !s.picker;
            let (keys, events, wheel, mut primary, mut secondary, middle) = ctx.input(|i| {
                (i.keys_down.clone(), i.events.clone(), i.raw_scroll_delta.y, i.pointer.primary_down(), i.pointer.secondary_pressed(), i.pointer.button_pressed(egui::PointerButton::Middle))
            });
            let pressed = |k: Key| events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, repeat: false, .. } if key == &k));
            if pressed(Key::Escape) {
                if s.picker {
                    s.picker = false;
                } else {
                    s.paused = !s.paused;
                }
                grab(ctx, !s.paused && !s.picker);
            }
            if captured && pressed(Key::E) || s.picker && pressed(Key::E) {
                s.picker = !s.picker;
                grab(ctx, !s.picker);
            }
            if pressed(Key::F3) {
                s.debug = !s.debug;
            }
            if captured {
                for e in &events {
                    if let egui::Event::MouseMoved(d) = e {
                        s.player.yaw += d.x * 0.15;
                        s.player.pitch = (s.player.pitch + d.y * 0.15).clamp(-89.9, 89.9);
                    }
                }
                for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].iter().enumerate() {
                    if pressed(*k) {
                        s.slot = n;
                    }
                }
                if wheel != 0.0 {
                    s.slot = (s.slot as i32 - wheel.signum() as i32).rem_euclid(9) as usize;
                }
            }
            let down = |k: Key| captured && keys.contains(&k);
            // Double jump toggles flight (creative).
            let jump = down(Key::Space);
            if jump && !s.jump_was_down {
                if s.last_jump.is_some_and(|t| t.elapsed().as_millis() < 300) {
                    s.player.flying = !s.player.flying;
                    s.player.vel[1] = 0.0;
                    s.last_jump = None;
                } else {
                    s.last_jump = Some(Instant::now());
                }
            }
            s.jump_was_down = jump;
            let mut input = Input {
                forward: (down(Key::W) || down(Key::Z)) as i32 as f32 - down(Key::S) as i32 as f32,
                strafe: (down(Key::A) || down(Key::Q)) as i32 as f32 - down(Key::D) as i32 as f32,
                jump,
                sneak: captured && ctx.input(|i| i.modifiers.shift),
                sprint: captured && ctx.input(|i| i.modifiers.ctrl),
            };

            // ---- World streaming: load, mesh, unload ----
            let pcx = (s.player.pos[0].floor() as i32) >> 4;
            let pcz = (s.player.pos[2].floor() as i32) >> 4;
            let rd = s.render_distance;
            let mut wanted: Vec<(i32, i32)> = Vec::new();
            for dz in -(rd + 1)..=(rd + 1) {
                for dx in -(rd + 1)..=(rd + 1) {
                    wanted.push((pcx + dx, pcz + dz));
                }
            }
            wanted.sort_by_key(|(x, z)| (x - pcx).pow(2) + (z - pcz).pow(2));
            let mut loads = 0;
            for &(x, z) in &wanted {
                if loads >= 6 {
                    break;
                }
                if !s.world.chunks.contains_key(&(x, z)) {
                    if let Err(e) = s.world.load_chunk(x, z) {
                        eprintln!("[YOUlauncher 1.8.9] Chunk {x},{z} : {e:#}");
                        s.world.chunks.insert((x, z), world::Chunk::empty(x, z));
                    }
                    loads += 1;
                    for n in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                        if s.meshed.contains(&n) {
                            s.stale.insert(n);
                        }
                    }
                }
            }
            let mut meshes = 0;
            let mut uploads = Vec::new();
            for &(x, z) in &wanted {
                if meshes >= 4 {
                    break;
                }
                if (x - pcx).abs() > rd || (z - pcz).abs() > rd {
                    continue;
                }
                let ready = [(x, z), (x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].iter().all(|k| s.world.chunks.contains_key(k));
                if ready && (!s.meshed.contains(&(x, z)) || s.stale.contains(&(x, z))) {
                    uploads.push(((x, z), Some(mesh::build(&s.world, &table, x, z))));
                    s.meshed.insert((x, z));
                    s.stale.remove(&(x, z));
                    meshes += 1;
                }
            }
            let far: Vec<(i32, i32)> = s.world.chunks.keys().copied().filter(|(x, z)| (x - pcx).abs() > rd + 3 || (z - pcz).abs() > rd + 3).collect();
            for (x, z) in far {
                if let Err(e) = s.world.unload_chunk(x, z) {
                    eprintln!("[YOUlauncher 1.8.9] Déchargement {x},{z} : {e:#}");
                }
                if s.meshed.remove(&(x, z)) {
                    uploads.push(((x, z), None));
                }
            }
            let gone: Vec<(i32, i32)> = s.meshed.iter().copied().filter(|(x, z)| (x - pcx).abs() > rd + 1 || (z - pcz).abs() > rd + 1).collect();
            for k in gone {
                s.meshed.remove(&k);
                uploads.push((k, None));
            }

            // ---- Simulation at 20 ticks per second ----
            let spawn_ready = s.world.is_loaded(s.player.pos[0].floor() as i32, s.player.pos[2].floor() as i32) && s.meshed.contains(&(pcx, pcz));
            if spawn_ready && !s.unstuck {
                // Never start inside blocks (a tree on the spawn point…).
                let mut n = 0;
                while s.player.stuck(&table, &s.world) && n < 256 {
                    s.player.pos[1] += 1.0;
                    n += 1;
                }
                s.player.prev = s.player.pos;
                s.unstuck = true;
            }
            if let (Some(sc), true) = (s.script.as_mut(), spawn_ready) {
                let t0 = *sc.t0.get_or_insert_with(Instant::now);
                let e = t0.elapsed().as_secs_f64();
                let p = s.player.pos;
                match sc.stage {
                    0 => {
                        sc.start = p;
                        sc.stage = 1;
                        println!("[selftest] Apparition : {:.2} {:.2} {:.2}", p[0], p[1], p[2]);
                    }
                    1 if e < 2.0 => input.forward = 1.0,
                    1 => {
                        let d = ((p[0] - sc.start[0]).powi(2) + (p[2] - sc.start[2]).powi(2)).sqrt();
                        println!("[selftest] Marche 2 s : {d:.2} blocs (Minecraft : environ 8,6 sur terrain plat)");
                        let (bx, by, bz) = (p[0].floor() as i32, p[1].floor() as i32, (p[2] + 0.5).floor() as i32);
                        println!("[selftest] Devant (pieds, tête) : {}, {}", table.get(s.world.get(bx, by, bz)).info.name, table.get(s.world.get(bx, by + 1, bz)).info.name);
                        sc.start = p;
                        sc.max_y = p[1];
                        sc.stage = 2;
                    }
                    2 if e < 3.5 => {
                        input.jump = e < 2.1;
                        sc.max_y = sc.max_y.max(p[1]);
                    }
                    2 => {
                        println!("[selftest] Saut : {:.3} bloc(s) de hauteur (Minecraft : 1,252)", sc.max_y - sc.start[1]);
                        s.player.pitch = 75.0;
                        sc.stage = 3;
                    }
                    6 if e > 6.0 => {
                        println!("[selftest] Terminé");
                        sc.stage = 7;
                    }
                    _ => {}
                }
            }
            if spawn_ready {
                s.tick_acc += dt;
                while s.tick_acc >= 0.05 {
                    s.player.tick(&table, &s.world, input);
                    s.tick_acc -= 0.05;
                }
            }
            let alpha = s.tick_acc / 0.05;

            // ---- Breaking and placing ----
            let eye = s.player.eye(alpha);
            let dir = s.player.look();
            let hit = player::raycast(&table, &s.world, eye, dir);
            s.break_cooldown = (s.break_cooldown - dt as f32).max(0.0);
            let mut changed: Vec<[i32; 3]> = Vec::new();
            let mut script_save = false;
            if let Some(sc) = s.script.as_mut() {
                match sc.stage {
                    3 => {
                        if let Some(h) = &hit {
                            let b = s.world.get(h.block[0], h.block[1], h.block[2]);
                            println!("[selftest] Bloc visé : {} en {:?}", table.get(b).info.name, h.block);
                            sc.block = Some(h.block);
                            primary = true;
                            sc.stage = 4;
                        }
                    }
                    4 => {
                        let b = sc.block.unwrap_or_default();
                        println!("[selftest] Bloc cassé : {}", if s.world.get(b[0], b[1], b[2]) == AIR { "oui" } else { "NON" });
                        secondary = true;
                        sc.stage = 5;
                    }
                    5 => {
                        let b = sc.block.unwrap_or_default();
                        let got = s.world.get(b[0], b[1], b[2]);
                        println!("[selftest] Bloc posé : {} ({})", if got == s.hotbar[s.slot] { "oui" } else { "NON" }, table.get(got).info.name);
                        script_save = true;
                        sc.stage = 6;
                    }
                    _ => {}
                }
            }
            if script_save {
                match save(s) {
                    Ok(()) => println!("[selftest] Sauvegarde : oui ({})", s.world.dir.display()),
                    Err(e) => println!("[selftest] Sauvegarde : NON ({e:#})"),
                }
            }
            if captured {
                if let Some(h) = &hit {
                    if primary && s.break_cooldown <= 0.0 {
                        let b = h.block;
                        if s.world.get(b[0], b[1], b[2]) >> 4 != 7 || b[1] > 4 {
                            s.world.set(b[0], b[1], b[2], AIR);
                            changed.push(b);
                            // Plants and snow on top fall with their support.
                            let above = s.world.get(b[0], b[1] + 1, b[2]);
                            let ai = &table.get(above).info;
                            if above != AIR && (ai.shape == blocks::Shape::Cross || above >> 4 == 78) {
                                s.world.set(b[0], b[1] + 1, b[2], AIR);
                                changed.push([b[0], b[1] + 1, b[2]]);
                            }
                            s.break_cooldown = 0.2;
                        }
                    }
                    if secondary {
                        let t = [h.block[0] + h.normal[0], h.block[1] + h.normal[1], h.block[2] + h.normal[2]];
                        let cur = s.world.get(t[0], t[1], t[2]);
                        let replaceable = cur == AIR || matches!(cur >> 4, 8..=11 | 31 | 78);
                        let block = s.hotbar[s.slot];
                        let solid = table.get(block).info.solid;
                        if replaceable && (!solid || !player::blocks_player(&s.player, t)) && (0..256).contains(&t[1]) {
                            s.world.set(t[0], t[1], t[2], block);
                            changed.push(t);
                        }
                    }
                    if middle {
                        let picked = s.world.get(h.block[0], h.block[1], h.block[2]);
                        if picked != AIR {
                            s.hotbar[s.slot] = picked;
                        }
                    }
                }
            }
            for b in changed {
                let (cx, cz) = (b[0] >> 4, b[2] >> 4);
                s.stale.insert((cx, cz));
                // Neighbours: faces and shadows at the border.
                for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let n = ((b[0] + dx) >> 4, (b[2] + dz) >> 4);
                    if n != (cx, cz) {
                        s.stale.insert(n);
                    }
                }
            }
            // Rebuild edited chunks right away (no visible delay).
            let stale_now: Vec<(i32, i32)> = s.stale.iter().copied().filter(|k| s.meshed.contains(k)).collect();
            for k in stale_now.into_iter().take(6) {
                uploads.push((k, Some(mesh::build(&s.world, &table, k.0, k.1))));
                s.stale.remove(&k);
            }

            // Autosave every 2 minutes.
            if s.last_save.elapsed().as_secs() >= 120 {
                match save(s) {
                    Ok(()) => s.status = Some(("Monde sauvegardé".into(), Instant::now())),
                    Err(e) => s.status = Some((format!("Sauvegarde impossible : {e:#}"), Instant::now())),
                }
            }

            // ---- Render ----
            let screen = ctx.screen_rect();
            let aspect = screen.width() / screen.height().max(1.0);
            let eye_f = [eye[0] as f32, eye[1] as f32, eye[2] as f32];
            let head = s.world.get(eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32);
            let underwater = matches!(head >> 4, 8 | 9);
            let far = (rd * 16) as f32;
            let proj = render::perspective(70.0, aspect, 0.05, far + 32.0);
            let view = render::look(eye_f, [dir[0] as f32, dir[1] as f32, dir[2] as f32]);
            let sky = if underwater { [0.05, 0.1, 0.35] } else { [0.62, 0.76, 1.0] };
            let fog = if underwater { (0.0, 16.0) } else { (far * 0.6, far) };
            {
                let mut r = s.renderer.lock().expect("renderer");
                r.pending.extend(uploads);
                r.frame = Some(render::Frame {
                    mvp: render::mat_mul(&proj, &view),
                    cam: eye_f,
                    sky,
                    fog,
                    outline: hit.as_ref().map(|h| h.block),
                    underwater,
                });
            }
            let renderer = s.renderer.clone();
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                let rect = ui.max_rect();
                let cb = eframe::egui_glow::CallbackFn::new(move |_info, painter| {
                    renderer.lock().expect("renderer").paint(painter.gl());
                });
                ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });

                // Crosshair.
                let c = rect.center();
                let stroke = egui::Stroke::new(2.0_f32, Color32::from_white_alpha(220));
                ui.painter().line_segment([c - Vec2::new(9.0, 0.0), c + Vec2::new(9.0, 0.0)], stroke);
                ui.painter().line_segment([c - Vec2::new(0.0, 9.0), c + Vec2::new(0.0, 9.0)], stroke);

                // Hotbar.
                let atlas = self.atlas.as_ref().expect("atlas");
                let slot = 44.0;
                let bar = egui::Rect::from_center_size(egui::pos2(c.x, rect.bottom() - 34.0), Vec2::new(slot * 9.0 + 8.0, slot + 8.0));
                ui.painter().rect_filled(bar, 4.0, Color32::from_black_alpha(150));
                for (i, &b) in s.hotbar.iter().enumerate() {
                    let r = egui::Rect::from_min_size(egui::pos2(bar.left() + 4.0 + i as f32 * slot, bar.top() + 4.0), Vec2::splat(slot));
                    if i == s.slot {
                        ui.painter().rect_stroke(r.shrink(1.0), 3.0, egui::Stroke::new(3.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
                    }
                    block_icon(ui.painter(), &icons, atlas, &table, b, r.shrink(8.0));
                }
                let name = table.get(s.hotbar[s.slot]).info.name;
                ui.painter().text(egui::pos2(c.x, bar.top() - 16.0), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(15.0), Color32::WHITE);

                if !spawn_ready {
                    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(20, 22, 30));
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Chargement du monde…", egui::FontId::proportional(24.0), Color32::WHITE);
                }
                if let Some(e) = &s.renderer.lock().expect("renderer").error {
                    ui.painter().text(rect.left_top() + Vec2::new(10.0, 40.0), egui::Align2::LEFT_TOP, format!("Erreur de rendu : {e}"), egui::FontId::monospace(13.0), Color32::RED);
                }
                if let Some((msg, t)) = &s.status {
                    if t.elapsed().as_secs() < 3 {
                        ui.painter().text(rect.left_bottom() + Vec2::new(12.0, -80.0), egui::Align2::LEFT_BOTTOM, msg, egui::FontId::proportional(15.0), Color32::WHITE);
                    }
                }

                // FPS counter.
                s.fps.0 += 1;
                if s.fps.1.elapsed().as_secs_f32() >= 1.0 {
                    s.fps.2 = s.fps.0;
                    s.fps.0 = 0;
                    s.fps.1 = Instant::now();
                }
                if s.debug {
                    let p = s.player.pos;
                    let facing = ["sud (+Z)", "ouest (-X)", "nord (-Z)", "est (+X)"][((s.player.yaw.rem_euclid(360.0) + 45.0) / 90.0) as usize % 4];
                    let target = hit.as_ref().map(|h| {
                        let b = s.world.get(h.block[0], h.block[1], h.block[2]);
                        format!("\nBloc visé : {} {} {} — {} ({}:{})", h.block[0], h.block[1], h.block[2], table.get(b).info.name, b >> 4, b & 15)
                    });
                    let text = format!(
                        "YOUlauncher 1.8.9 (Rust natif, sans JVM)\n{} FPS — chunks : {} chargés, {} affichés\nXYZ : {:.3} / {:.3} / {:.3}\nChunk : {} {}  Direction : {}\nVol : {}  Sol : {}{}",
                        s.fps.2,
                        s.world.chunks.len(),
                        s.meshed.len(),
                        p[0],
                        p[1],
                        p[2],
                        pcx,
                        pcz,
                        facing,
                        if s.player.flying { "oui" } else { "non" },
                        if s.player.on_ground { "oui" } else { "non" },
                        target.unwrap_or_default()
                    );
                    let galley = ui.painter().layout(text, egui::FontId::monospace(13.0), Color32::WHITE, 700.0);
                    let r = egui::Rect::from_min_size(rect.left_top() + Vec2::new(6.0, 6.0), galley.size() + Vec2::splat(8.0));
                    ui.painter().rect_filled(r, 2.0, Color32::from_black_alpha(140));
                    ui.painter().galley(r.min + Vec2::splat(4.0), galley, Color32::WHITE);
                }
            });

            if s.picker {
                egui::Window::new("Choisir un bloc").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.label(RichText::new("Clique un bloc pour le mettre dans l'emplacement sélectionné. E ou Échap pour fermer.").size(12.0));
                    let atlas = self.atlas.as_ref().expect("atlas");
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        egui::Grid::new("blocks").spacing(Vec2::splat(4.0)).show(ui, |ui| {
                            for (i, b) in blocks::palette().into_iter().enumerate() {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
                                ui.painter().rect_filled(r, 3.0, if resp.hovered() { Color32::from_gray(80) } else { Color32::from_gray(45) });
                                block_icon(ui.painter(), &icons, atlas, &table, b, r.shrink(6.0));
                                let resp = resp.on_hover_text(table.get(b).info.name);
                                if resp.clicked() {
                                    s.hotbar[s.slot] = b;
                                }
                                if i % 12 == 11 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                });
            }

            if s.paused {
                egui::Area::new(egui::Id::new("pause")).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    egui::Frame::window(ui.style()).show(ui, |ui| {
                        ui.set_width(320.0);
                        ui.vertical_centered(|ui| {
                            ui.heading("Menu du jeu");
                            ui.add_space(8.0);
                            if ui.add_sized([280.0, 32.0], egui::Button::new("Retour au jeu")).clicked() {
                                s.paused = false;
                                grab(ctx, true);
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label("Distance d'affichage");
                                ui.add(egui::Slider::new(&mut s.render_distance, 2..=16).suffix(" chunks"));
                            });
                            ui.add_space(4.0);
                            if ui.add_sized([280.0, 32.0], egui::Button::new("Sauvegarder")).clicked() {
                                match save(s) {
                                    Ok(()) => s.status = Some(("Monde sauvegardé".into(), Instant::now())),
                                    Err(e) => s.status = Some((format!("Sauvegarde impossible : {e:#}"), Instant::now())),
                                }
                            }
                            if ui.add_sized([280.0, 32.0], egui::Button::new("Sauvegarder et quitter vers le menu")).clicked() {
                                quit = true;
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("ZQSD/WASD : marcher · Espace : sauter (double : voler) · Maj : descendre/s'accroupir · Ctrl : courir · Clic gauche : casser · Clic droit : poser · Clic molette : copier le bloc · 1-9/molette : emplacement · E : blocs · F3 : infos")
                                    .size(11.5)
                                    .color(Color32::GRAY),
                            );
                        });
                    });
                });
            }
        }
        if self.session.as_ref().is_some_and(|s| s.script.as_ref().is_some_and(|sc| sc.stage == 7)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if quit {
            self.save_and_close(ctx);
        }
        ctx.request_repaint();
    }
}

fn block_icon(p: &egui::Painter, icons: &egui::TextureHandle, _atlas: &Atlas, table: &Table, b: State, r: egui::Rect) {
    let rd = table.get(b);
    // Side texture for cubes (grass shows its side), the sprite for plants.
    let tile = if rd.info.shape == blocks::Shape::Cross { rd.tiles[2] } else { rd.tiles[3] };
    let [u0, v0, u1, v1] = Atlas::uv(tile);
    let tint = if rd.info.tint_mask & (1 << 3) != 0 || rd.info.shape == blocks::Shape::Cross { rd.tint } else { [1.0; 3] };
    let col = Color32::from_rgb((tint[0] * 255.0) as u8, (tint[1] * 255.0) as u8, (tint[2] * 255.0) as u8);
    p.image(icons.id(), r, egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1)), col);
}
