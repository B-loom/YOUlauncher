//! The launcher's pages, as the PC launcher's (crates/app/src/pages): the same banner, cards,
//! badges and buttons, with what the phone has.

use egui::{Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2, vec2};


use super::library::{self, Line, Status};
use crate::i18n::{ago, tr, trf};
use super::{Action, Form, Launcher, Page, Quality, release_name};
use crate::icons::{self, Icon};
use crate::theme::{self, ACCENT, ACCENT2, BORDER, MUTED, TEXT};

/// The phone's instance: one, its resources prepared on the PC.
const INSTANCE: &str = "Rust 26.3";
const MINECRAFT: &str = "Minecraft 26.3";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WorldsTab {
    Worlds,
    Captures,
}

/// A page title with its subtitle (app.rs `header`).
fn header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(theme::title(title));
    if !subtitle.is_empty() {
        ui.label(theme::muted(subtitle));
    }
    ui.add_space(14.0);
}

/// A section title in small capitals, with a count (home.rs).
fn section_title(ui: &mut egui::Ui, text: &str, count: Option<usize>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(text.to_uppercase()).font(theme::bold(12.5)).color(MUTED()));
        if let Some(n) = count {
            theme::badge(ui, &n.to_string(), MUTED());
        }
    });
    ui.add_space(6.0);
}

/// A titled card of the settings (settings.rs `group`).
fn group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section(title));
        ui.add_space(6.0);
        body(ui);
    });
    ui.add_space(10.0);
}

/// The player's head: their skin's face, which the PC sent (skin.png), else their initial on the
/// accent gradient (the PC's while the skin is not loaded).
pub fn head(ui: &egui::Ui, rect: Rect, name: &str, face: Option<&egui::TextureHandle>) {
    if let Some(face) = face {
        ui.painter().image(face.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        return;
    }
    theme::gradient_rect(ui.painter(), rect, ACCENT(), ACCENT2(), CornerRadius::same(8));
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(rect.height() * 0.5), Color32::WHITE);
}

/// A square tile with an initial (play.rs `instance_tile`).
fn tile(ui: &mut egui::Ui, text: &str, size: f32, (a, b): (Color32, Color32)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    theme::gradient_rect(ui.painter(), rect, a, b, CornerRadius::same(10));
    let initial = text.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(size * 0.48), Color32::WHITE);
}

const GREEN: (Color32, Color32) = (Color32::from_rgb(80, 180, 90), Color32::from_rgb(40, 110, 70));
const BLUE: (Color32, Color32) = (Color32::from_rgb(70, 150, 230), Color32::from_rgb(40, 80, 160));

/// A light pill on the banner (home.rs `chip`).
fn chip(ui: &mut egui::Ui, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
    let size = galley.size() + vec2(20.0, 10.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(8), Color32::from_white_alpha(38), Stroke::new(1.0_f32, Color32::from_white_alpha(60)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
}

fn played_line(l: &Launcher) -> String {
    trf("Joué {} · {} de jeu", &[&ago(l.saved.last_played), &theme::duration(l.saved.play_secs)])
}

fn now(ui: &egui::Ui) -> f64 {
    ui.ctx().input(|i| i.time)
}

// ---- Accueil ---------------------------------------------------------------------------------

pub fn home(l: &mut Launcher, ui: &mut egui::Ui) {
    hero(l, ui);
    ui.add_space(22.0);
    minecraft_news(l, ui);
    ui.add_space(22.0);
    ui.columns(2, |cols| {
        let (left, right) = cols.split_at_mut(1);
        quick_access(l, &mut left[0]);
        favorite_servers(l, &mut right[0]);
    });
}

/// The banner's scenery (home.rs `scenery`): a sky in the logo's blues over a row of grass blocks,
/// lighter in the light theme.
fn scenery(painter: &egui::Painter, rect: Rect, radius: CornerRadius) {
    let light = theme::is_light();
    let (top, bottom) = if light {
        (Color32::from_rgb(120, 190, 245), Color32::from_rgb(214, 236, 252))
    } else {
        (Color32::from_rgb(14, 26, 52), Color32::from_rgb(30, 74, 120))
    };
    painter.rect_filled(rect, radius, top);
    let bands = 24;
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let band = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + rect.height() * t0),
            Pos2::new(rect.right(), rect.top() + rect.height() * (t0 + 1.0 / bands as f32) + 1.0),
        );
        let corner = if i == bands - 1 { CornerRadius { sw: radius.sw, se: radius.se, nw: 0, ne: 0 } } else { CornerRadius::ZERO };
        painter.rect_filled(band.intersect(rect), corner, theme::lerp_color(top, bottom, t0));
    }
    let sun = Pos2::new(rect.left() + rect.width() * 0.62, rect.top() + rect.height() * 0.32);
    for i in 0..10 {
        let r = 80.0 - i as f32 * 7.0;
        let glow = if light { Color32::from_rgb(255, 244, 200) } else { ACCENT2() };
        painter.circle_filled(sun, r, glow.gamma_multiply(0.04 + i as f32 * 0.006));
    }
    let block = 26.0;
    let ground = rect.bottom() - block * 1.6;
    let mut x = rect.left();
    let mut n = 0u32;
    while x < rect.right() {
        let tall = (n * 7 + n / 3) % 5 < 2;
        let top = if tall { ground - block } else { ground };
        let col = Rect::from_min_max(Pos2::new(x, top), Pos2::new((x + block).min(rect.right()), rect.bottom()));
        let dirt = if light { Color32::from_rgb(150, 108, 72) } else { Color32::from_rgb(92, 64, 44) };
        let grass = if light { Color32::from_rgb(98, 186, 84) } else { Color32::from_rgb(70, 150, 66) };
        let clip = col.intersect(rect);
        let painter = painter.with_clip_rect(rect.shrink(1.0));
        painter.rect_filled(clip, CornerRadius::ZERO, dirt);
        painter.rect_filled(Rect::from_min_size(clip.min, vec2(clip.width(), block * 0.42)), CornerRadius::ZERO, grass);
        painter.rect_filled(Rect::from_min_size(clip.min + vec2(0.0, block * 0.42), vec2(clip.width(), 3.0)), CornerRadius::ZERO, grass.gamma_multiply(0.7));
        x += block;
        n += 1;
    }
}

/// The banner (home.rs `hero`): who plays, the instance, and the big JOUER.
fn hero(l: &mut Launcher, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 300.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(20);
    scenery(&painter, rect, radius);
    theme::gradient_rect(&painter, rect, Color32::from_black_alpha(120), Color32::TRANSPARENT, radius);
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);

    let inner = rect.shrink2(vec2(32.0, 28.0));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    let white = Color32::WHITE;
    let soft = Color32::from_white_alpha(215);
    let name = l.shown_name().to_owned();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Bienvenue,")).size(17.0).color(soft));
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        head(ui, rect, &name, l.shown_face());
        ui.label(RichText::new(&name).font(theme::bold(17.0)).color(white));
    });
    ui.label(
        RichText::new(if l.saved.last_played > 0 {
            trf("Dernière partie {}", &[&ago(l.saved.last_played)])
        } else {
            tr("Tu n'as pas encore joué").to_owned()
        })
        .size(13.0)
        .color(soft),
    );
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        theme::dot(ui, theme::SUCCESS());
        ui.label(RichText::new(tr("PRÊT À JOUER")).font(theme::bold(12.0)).color(soft));
    });
    ui.label(RichText::new(INSTANCE).font(theme::bold(40.0)).color(white));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        chip(ui, MINECRAFT);
        chip(ui, tr("Rust natif · sans JVM"));
    });

    let button = Rect::from_min_size(Pos2::new(rect.right() - 300.0, rect.top() + 118.0), vec2(262.0, 66.0));
    let mut right = ui.new_child(
        UiBuilder::new().max_rect(Rect::from_min_max(button.min, Pos2::new(button.right(), rect.bottom() - 20.0))).layout(Layout::top_down(Align::Center)),
    );
    let play = theme::primary_button(&mut right, tr("▶  JOUER"), button.size(), true);
    l.main_button(&play);
    if play.clicked() {
        l.play(Vec::new());
    }
    right.add_space(10.0);
    right.label(RichText::new(trf("Qualité : {}", &[&l.saved.quality.label()])).size(13.0).color(soft));
}

/// This build's news as picture cards, three a row (home.rs `news`, the PC's Minecraft news).
fn news_cards(l: &mut Launcher, ui: &mut egui::Ui) {
    let mut build = None;
    let mut items = Vec::new();
    for line in &l.news {
        match line {
            Line::Build { title, date } if build.is_none() => build = Some((title.clone(), date.clone())),
            Line::Build { .. } => break,
            Line::Item { headline, text } if build.is_some() => items.push(headline.clone().unwrap_or_else(|| short(text))),
            Line::Item { .. } => {},
        }
    }
    let Some((title, date)) = build else { return };
    section_title(ui, &trf("Nouveautés de la {}", &[&title.to_lowercase()]), Some(items.len()));
    const ICONS: [Icon; 6] = [Icon::Play, Icon::Bell, Icon::Servers, Icon::Star, Icon::Settings, Icon::Worlds];
    let gap = 16.0;
    let per_row = 3usize;
    let card_w = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).max(180.0);
    let shown: Vec<_> = items.into_iter().take(6).collect();
    for (row_index, row) in shown.chunks(per_row).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (n, headline) in row.iter().enumerate() {
                let index = row_index * per_row + n;
                let resp = ui.push_id(("news", index), |ui| news_card(ui, headline, &title, &date, ICONS[index % ICONS.len()], card_w)).inner;
                if l.tip(&resp, tr("Voir toutes les nouveautés")).clicked() {
                    l.news_open = true;
                }
            }
        });
        ui.add_space(gap);
    }
}

/// An item's first words, for a card's title.
fn short(text: &str) -> String {
    let mut out: String = text.split_whitespace().take(8).collect::<Vec<_>>().join(" ");
    if text.split_whitespace().count() > 8 {
        out.push('…');
    }
    out
}

/// home.rs `news_card`: the picture's place takes the accent gradient and an icon.
fn news_card(ui: &mut egui::Ui, headline: &str, build: &str, date: &str, icon: Icon, width: f32) -> egui::Response {
    let image_h = width * 0.52;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, image_h + 92.0), Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    let radius = CornerRadius::same(14);
    let card = rect.translate(vec2(0.0, -3.0 * hover));
    ui.painter().rect_filled(card.translate(vec2(0.0, 4.0)), radius, Color32::from_black_alpha(if theme::is_light() { 14 } else { 50 }));
    ui.painter().rect(card, radius, theme::CARD(), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
    let image = Rect::from_min_size(card.min, vec2(width, image_h));
    let top = CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 };
    theme::gradient_rect(ui.painter(), image, ACCENT().gamma_multiply(0.5), ACCENT2().gamma_multiply(0.5), top);
    icons::paint(ui.painter(), Rect::from_center_size(image.center(), Vec2::splat(image_h * 0.34)), icon, Color32::from_white_alpha(210));
    let galley = ui.painter().layout_no_wrap(build.to_uppercase(), theme::bold(11.0), Color32::WHITE);
    let tag = Rect::from_min_size(image.min + vec2(10.0, 10.0), galley.size() + vec2(14.0, 8.0));
    ui.painter().rect_filled(tag, CornerRadius::same(6), ACCENT());
    ui.painter().galley(tag.center() - galley.size() / 2.0, galley, Color32::WHITE);
    let text_rect = Rect::from_min_max(Pos2::new(card.left() + 14.0, image.bottom() + 12.0), Pos2::new(card.right() - 14.0, card.bottom() - 10.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::Min)));
    // Within the page's own clip (its scrolling), not over the bar below it.
    child.set_clip_rect(text_rect.intersect(ui.clip_rect()));
    child.add(egui::Label::new(RichText::new(headline).font(theme::bold(15.0)).color(TEXT())).wrap().selectable(false));
    child.add(egui::Label::new(theme::small(date)).selectable(false));
    resp
}

fn quick_access(l: &mut Launcher, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        section_title(ui, tr("Accès rapide"), None);
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.link(tr("Toutes les instances")).clicked() {
                l.go(Page::Play, now(ui));
            }
        });
    });
    // play.rs `quick_card`.
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 76.0), Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    ui.painter().rect(rect, 12.0, theme::lerp_color(theme::CARD(), theme::CARD_HOVER(), hover), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
    let inner = Rect::from_min_max(rect.min + Vec2::splat(12.0), rect.max - vec2(56.0, 12.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    tile(&mut child, INSTANCE, 48.0, GREEN);
    child.vertical(|ui| {
        ui.add(egui::Label::new(RichText::new(INSTANCE).font(theme::bold(14.5))).truncate());
        ui.add(egui::Label::new(theme::small(tr("26.3 · Rust natif"))).truncate());
    });
    let play = Rect::from_center_size(Pos2::new(rect.right() - 30.0, rect.center().y), Vec2::splat(34.0));
    ui.painter().circle_filled(play.center(), 17.0, theme::lerp_color(ACCENT().linear_multiply(0.25), ACCENT(), hover));
    icons::paint(ui.painter(), play.shrink(10.0), Icon::Play, Color32::WHITE);
    if l.tip(&resp, tr("Jouer")).clicked() {
        l.play(Vec::new());
    }
}

/// home.rs `favorite_servers`: the game's servers.dat has no stars, its first servers then.
fn favorite_servers(l: &mut Launcher, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        section_title(ui, tr("Tes serveurs"), None);
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.link(tr("Gérer")).clicked() {
                l.go(Page::Servers, now(ui));
            }
        });
    });
    let servers: Vec<(String, String, Status)> = l.library.servers.iter().take(3).map(|s| (s.name.clone(), s.ip.clone(), s.status.clone())).collect();
    if servers.is_empty() {
        ui.label(theme::muted(tr("Ajoute un serveur dans la page Serveurs.")));
        return;
    }
    for (name, ip, status) in servers {
        theme::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (color, text) = status_text(&status);
                theme::dot(ui, color);
                ui.label(RichText::new(&name).font(theme::bold(14.0)));
                ui.label(theme::small(text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Rejoindre")).clicked() {
                        l.play(join(&ip));
                    }
                });
            });
        });
        ui.add_space(6.0);
    }
}

fn status_text(status: &Status) -> (Color32, String) {
    match status {
        Status::Online { online, max, ms } => (theme::SUCCESS(), trf("{}/{} joueurs · {} ms", &[&online, &max, &ms])),
        Status::Offline => (theme::DANGER(), tr("Hors ligne").to_owned()),
        Status::Checking => (MUTED(), tr("Vérification…").to_owned()),
    }
}

fn join(ip: &str) -> Vec<String> {
    vec!["--quickPlayMultiplayer".to_owned(), ip.to_owned()]
}

// ---- Jouer -----------------------------------------------------------------------------------

pub fn play(l: &mut Launcher, ui: &mut egui::Ui) {
    header(ui, tr("Jouer"), tr("Ton instance sur le téléphone : ses mondes, réglages et captures restent dans le dossier de l'application."));
    ui.add_space(6.0);
    // play.rs `instance_row`.
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            tile(ui, INSTANCE, 48.0, GREEN);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(INSTANCE).font(theme::bold(16.0)));
                ui.horizontal(|ui| {
                    theme::badge(ui, MINECRAFT, ACCENT2());
                    theme::badge(ui, tr("Rust natif · sans JVM"), theme::SUCCESS());
                });
                ui.label(theme::small(played_line(l)));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let gear = icons::button(ui, Icon::Settings, tr("Paramètres"));
                if l.tip(&gear, tr("Paramètres")).clicked() {
                    l.go(Page::Settings, now(ui));
                }
                let play = theme::primary_button(ui, "JOUER", vec2(120.0, 40.0), true);
                l.main_button(&play);
                if play.clicked() {
                    l.play(Vec::new());
                }
            });
        });
    });
    ui.add_space(10.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::section(tr("Qualité de l'image")));
                ui.label(theme::muted(format!("{} : {}", l.saved.quality.label(), l.saved.quality.detail())));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr("Changer")).clicked() {
                    l.go(Page::Settings, now(ui));
                }
            });
        });
    });
    ui.add_space(10.0);
    ui.label(theme::small(tr("Un monde se lance aussi depuis Captures et mondes, un serveur depuis Serveurs.")));
}

// ---- Serveurs --------------------------------------------------------------------------------

pub fn servers(l: &mut Launcher, ui: &mut egui::Ui) {
    let empty = l.library.servers.is_empty();
    ui.horizontal(|ui| {
        ui.vertical(|ui| header(ui, tr("Serveurs"), tr("État, joueurs et latence tels que le serveur les annonce.")));
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let add = icons::text_button(ui, Icon::Plus, tr("Ajouter un serveur"));
            if empty {
                l.main_button(&add);
            }
            if add.clicked() {
                add_server(l, now(ui));
            }
            if icons::text_button(ui, Icon::Refresh, tr("Actualiser")).clicked() {
                l.library.refresh();
            }
        });
    });
    ui.add_space(6.0);
    if empty {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(tr("Aucun serveur enregistré.")));
            ui.label(theme::muted(tr("Ajoute un serveur avec son adresse, ou rejoins-en un dans le jeu (Multijoueur) : il apparaît ici.")));
        });
    }
    let rows: Vec<(String, String, Status, Option<egui::TextureId>)> =
        l.library.servers.iter().map(|s| (s.name.clone(), s.ip.clone(), s.status.clone(), s.icon.as_ref().map(|t| t.id()))).collect();
    for (index, (name, ip, status, icon)) in rows.into_iter().enumerate() {
        ui.push_id(("server", index), |ui| {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    match icon {
                        Some(id) => {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                            ui.painter().add(egui::epaint::RectShape::filled(rect, CornerRadius::same(10), Color32::WHITE).with_texture(id, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
                        },
                        None => tile(ui, &name, 48.0, BLUE),
                    }
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&name).font(theme::bold(16.0)));
                        ui.label(theme::small(&ip));
                        ui.horizontal(|ui| {
                            let (color, text) = status_text(&status);
                            theme::dot(ui, color);
                            ui.label(theme::small(text));
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let remove = icons::button(ui, Icon::Trash, tr("Retirer"));
                        if l.tip(&remove, tr("Retirer")).clicked() {
                            l.ask(
                                &trf("Retirer « {} » ?", &[&name]),
                                tr("Il sort de ta liste de serveurs (servers.dat). Tu pourras l'ajouter de nouveau."),
                                tr("Retirer"),
                                Action::RemoveServer { name: name.clone(), ip: ip.clone() },
                            );
                        }
                        let join_button = theme::primary_button(ui, tr("Rejoindre"), vec2(130.0, 40.0), true);
                        l.main_button(&join_button);
                        if join_button.clicked() {
                            l.play(join(&ip));
                        }
                    });
                });
            });
        });
        ui.add_space(8.0);
    }
    ui.add_space(6.0);
    ui.label(theme::small(if l.session.is_some() {
        tr("Avec ta session Microsoft : serveurs en ligne, serveurs sans compte et réseau local.")
    } else {
        tr("Hors ligne : serveurs sans compte et réseau local. Pour les serveurs en ligne, reçois ta session du PC (page Comptes).")
    }));
}

/// The window with the address and the name (form_window).
fn add_server(l: &mut Launcher, _now: f64) {
    l.form = Some(Form::Server { address: String::new(), name: String::new() });
}

/// The server typed in the window, into servers.dat. False: the window stays (a wrong address).
fn submit_server(l: &mut Launcher, ip: &str, name: &str, now: f64) -> bool {
    let ip = ip.trim();
    if horizon_protocol::servers::parse_address(ip).is_none_or(|(host, _)| host.is_empty()) {
        l.toast(trf("« {} » n'est pas une adresse de serveur.", &[&ip]), false, now);
        return false;
    }
    let name = match name.trim() {
        "" => tr("Serveur Minecraft").to_owned(),
        name => name.to_owned(),
    };
    match l.library.add_server(&name, ip) {
        Ok(()) => l.toast(trf("« {} » ajouté à tes serveurs.", &[&name]), true, now),
        Err(e) => l.toast(trf("Serveur non ajouté : {}", &[&e]), false, now),
    }
    true
}

// ---- Captures et mondes ----------------------------------------------------------------------

pub fn worlds(l: &mut Launcher, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| header(ui, tr("Captures et mondes"), tr("Mondes et captures d'écran de ton instance, sur le téléphone.")));
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icons::text_button(ui, Icon::Refresh, tr("Actualiser")).clicked() {
                l.library.refresh();
            }
            if ui.button(tr("Échanger avec la Switch")).on_hover_text(tr("Récupérer les mondes de ta Switch, ou lui envoyer tes mondes et tes packs.")).clicked() {
                l.form = Some(Form::Switch { address: last_switch(), code: String::new() });
            }
            if ui.button(tr("Échanger avec le PC")).on_hover_text(tr("Recevoir des mondes et des packs de ressources du PC, ou lui envoyer tes mondes.")).clicked() {
                l.open_exchange(now(ui));
            }
        });
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let worlds = trf("Mondes ({})", &[&l.library.worlds.len()]);
        let captures = trf("Captures ({})", &[&l.library.captures.len()]);
        ui.selectable_value(&mut l.worlds_tab, WorldsTab::Worlds, RichText::new(worlds).font(theme::bold(14.0)));
        ui.selectable_value(&mut l.worlds_tab, WorldsTab::Captures, RichText::new(captures).font(theme::bold(14.0)));
    });
    ui.add_space(10.0);
    match l.worlds_tab {
        WorldsTab::Worlds => world_list(l, ui),
        WorldsTab::Captures => capture_grid(l, ui),
    }
}

fn world_list(l: &mut Launcher, ui: &mut egui::Ui) {
    if l.library.worlds.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(tr("Aucun monde pour l'instant.")));
            ui.label(theme::muted(tr("Crée ton premier monde dans le jeu : JOUER, puis Solo. Il apparaîtra ici.")));
            ui.add_space(8.0);
            let play = theme::primary_button(ui, "JOUER", vec2(140.0, 40.0), true);
            l.main_button(&play);
            if play.clicked() {
                l.play(Vec::new());
            }
        });
        return;
    }
    let rows: Vec<(String, i64, u64)> = l.library.worlds.iter().map(|w| (w.folder.clone(), w.played, w.bytes)).collect();
    for (index, (folder, played, bytes)) in rows.into_iter().enumerate() {
        ui.push_id(("world", index), |ui| {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    tile(ui, &folder, 48.0, GREEN);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&folder).font(theme::bold(16.0)));
                        let when = if played > 0 { trf("Joué {}", &[&ago(played)]) } else { tr("Monde").to_owned() };
                        ui.label(theme::small(format!("{when} · {}", library::size_text(bytes))));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let play = theme::primary_button(ui, tr("Jouer"), vec2(120.0, 40.0), true);
                        l.main_button(&play);
                        if play.clicked() {
                            l.play(vec!["--quickPlaySingleplayer".to_owned(), folder.clone()]);
                        }
                    });
                });
            });
        });
        ui.add_space(8.0);
    }
}

fn capture_grid(l: &mut Launcher, ui: &mut egui::Ui) {
    if l.library.captures.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(tr("Aucune capture d'écran.")));
            ui.label(theme::muted(tr("Les captures prises dans le jeu apparaissent ici.")));
        });
        return;
    }
    let gap = 12.0;
    let per_row = 4usize;
    let width = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).max(120.0);
    let shots: Vec<(i64, Option<egui::TextureId>)> = l.library.captures.iter().map(|c| (c.taken, c.thumb.as_ref().map(|t| t.id()))).collect();
    let mut open = None;
    for (row_index, row) in shots.chunks(per_row).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (n, (taken, thumb)) in row.iter().enumerate() {
                let index = row_index * per_row + n;
                let image_h = width * 9.0 / 16.0;
                let (rect, resp) = ui.allocate_exact_size(vec2(width, image_h + 30.0), Sense::click());
                let radius = CornerRadius::same(12);
                ui.painter().rect(rect, radius, theme::CARD(), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
                let image = Rect::from_min_size(rect.min, vec2(width, image_h));
                let top = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
                match thumb {
                    Some(id) => {
                        ui.painter().add(egui::epaint::RectShape::filled(image, top, Color32::WHITE).with_texture(*id, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
                    },
                    None => {
                        ui.painter().rect_filled(image, top, theme::TRACK());
                    },
                }
                let date = if *taken > 0 { theme::date(*taken) } else { String::new() };
                ui.painter().text(Pos2::new(rect.left() + 10.0, image.bottom() + 15.0), egui::Align2::LEFT_CENTER, date, egui::FontId::proportional(12.5), MUTED());
                if index == 0 {
                    l.main_button(&resp);
                }
                if resp.clicked() {
                    open = Some(index);
                }
            }
        });
        ui.add_space(gap);
    }
    if let Some(index) = open {
        if let Some(texture) = l.library.open_capture(ui.ctx(), index) {
            l.viewer = Some((index, texture));
        }
    }
}

// ---- Comptes ---------------------------------------------------------------------------------

pub fn accounts(l: &mut Launcher, ui: &mut egui::Ui) {
    header(ui, tr("Comptes"), tr("Le compte avec lequel tu joues sur le téléphone : Microsoft (en ligne) ou hors ligne."));
    let name = l.shown_name().to_owned();
    let session = l.session.clone();
    let online = l.active_session().is_some();
    // accounts.rs: the active account, with the accent's border.
    theme::card().stroke(Stroke::new(1.5_f32, ACCENT())).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
            head(ui, rect, &name, l.shown_face());
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).font(theme::bold(17.0)));
                    theme::badge(ui, tr("Actif"), theme::SUCCESS());
                });
                ui.horizontal(|ui| match (online, &session) {
                    (true, Some(s)) => {
                        theme::badge(ui, "Microsoft", ACCENT2());
                        ui.label(theme::small(trf("En ligne · session du PC, valable encore {} h environ", &[&s.hours_left()])));
                    },
                    _ => {
                        theme::badge(ui, tr("Hors ligne"), theme::WARNING());
                        ui.label(theme::small(tr("Solo, réseau local et serveurs sans compte")));
                    },
                });
            });
        });
    });
    ui.add_space(10.0);

    group(ui, tr("En ligne : compte Microsoft"), |ui| {
        ui.label(theme::muted(
            "Pour les serveurs en ligne : YOUlauncher sur PC envoie au téléphone la session de ton compte (valable environ 24 h). \
             Chaque échange avec le PC la met à jour.",
        ));
        ui.add_space(8.0);
        match &session {
            Some(s) => {
                ui.horizontal(|ui| {
                    theme::badge(ui, "Microsoft", ACCENT2());
                    ui.label(RichText::new(&s.name).font(theme::bold(14.5)));
                    ui.label(theme::small(trf("encore {} h environ", &[&s.hours_left()])));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if online {
                        theme::badge(ui, tr("Utilisé pour jouer"), theme::SUCCESS());
                    } else if ui.add(egui::Button::new(RichText::new(tr("Jouer avec ce compte")).strong()).min_size(vec2(200.0, 34.0))).clicked() {
                        l.use_offline(false, now(ui));
                    }
                    if ui.button(RichText::new(tr("Se déconnecter")).color(theme::DANGER())).clicked() {
                        l.ask(
                            tr("Se déconnecter du compte Microsoft ?"),
                            tr("La session est effacée du téléphone, avec ta tête de skin. Tu joues hors ligne jusqu'à la prochaine session envoyée par le PC."),
                            tr("Se déconnecter"),
                            Action::ForgetSession,
                        );
                    }
                });
            },
            None => {
                ui.label(theme::muted(tr("Aucun compte Microsoft sur le téléphone.")));
            },
        }
        ui.add_space(8.0);
        if let Some(receiver) = l.receiver.as_ref().filter(|r| r.wanted == super::Wanted::Account) {
            let (address, code) = (receiver.address, receiver.code.clone());
            ui.label(RichText::new(tr("En attente de la session du PC…")).font(theme::bold(14.5)));
            ui.label(theme::muted(tr("Sur le PC : YOUlauncher > Comptes > Android > « Envoyer au téléphone ». Entre :")));
            ui.add_space(4.0);
            ui.label(RichText::new(trf("Adresse : {}", &[&address])).font(theme::bold(24.0)));
            ui.label(RichText::new(trf("Code : {}", &[&code])).font(theme::bold(24.0)).color(ACCENT()));
            ui.add_space(8.0);
            let cancel = ui.button(tr("Annuler"));
            l.main_button(&cancel);
            if cancel.clicked() {
                l.receiver = None;
            }
        } else {
            let label = if session.is_some() { tr("Mettre à jour la session") } else { tr("Recevoir la session du PC") };
            let receive = theme::primary_button(ui, label, vec2(280.0, 42.0), true);
            l.main_button(&receive);
            if receive.clicked() {
                l.receive(super::Wanted::Account);
            }
        }
        if let Some((text, good)) = &l.message {
            ui.add_space(6.0);
            ui.label(RichText::new(text).color(if *good { theme::SUCCESS() } else { theme::WARNING() }));
        }
    });

    group(ui, tr("Hors ligne : sans compte"), |ui| {
        ui.label(theme::muted(tr("Pour le solo, le réseau local et les serveurs sans compte. Le compte Microsoft reste gardé.")));
        ui.add_space(6.0);
        // The offline names kept (`names.txt`): pick the one to play under, add, remove.
        let names = offline_names(&l.player);
        for name in &names {
            ui.horizontal(|ui| {
                if *name == l.player {
                    ui.label(RichText::new(name).font(theme::bold(14.5)));
                    theme::badge(ui, tr("Choisi"), theme::SUCCESS());
                } else {
                    if ui.button(RichText::new(name).font(theme::bold(14.5))).clicked() {
                        pick_name(l, name, now(ui));
                    }
                    if ui.small_button(RichText::new(tr("Retirer")).color(theme::DANGER())).clicked() {
                        save_names(&names.iter().filter(|n| *n != name).cloned().collect::<Vec<_>>());
                    }
                }
            });
        }
        if ui.button(tr("Ajouter un pseudo")).clicked() {
            change_name(l, now(ui));
        }
        ui.add_space(6.0);
        if !online {
            theme::badge(ui, tr("Utilisé pour jouer"), theme::SUCCESS());
        } else if ui.add(egui::Button::new(RichText::new(tr("Jouer hors ligne")).strong()).min_size(vec2(200.0, 34.0))).clicked() {
            l.use_offline(true, now(ui));
        }
    });
}

/// The window with the offline name (form_window).
fn change_name(l: &mut Launcher, _now: f64) {
    l.form = Some(Form::Name(String::new()));
}

/// The offline name typed in the window, kept in `name.txt` (game.rs `player_name`). False: the
/// window stays (a name the game refuses).
fn submit_name(l: &mut Launcher, name: &str, now: f64) -> bool {
    let name = name.trim().to_owned();
    if !valid_name(&name) {
        l.toast(tr("Un pseudo : 3 à 16 lettres sans accent, chiffres ou _.").to_owned(), false, now);
        return false;
    }
    add_name(l, &name, now);
    true
}

/// The Switch's address last used (`switch.txt`), else nothing.
fn last_switch() -> String {
    std::fs::read_to_string(crate::system::data_file("switch.txt")).map(|s| s.trim().to_owned()).unwrap_or_default()
}

// ---- Paramètres ------------------------------------------------------------------------------

pub fn settings(l: &mut Launcher, ui: &mut egui::Ui) {
    header(ui, tr("Paramètres"), tr("Réglages du launcher et du jeu sur le téléphone."));
    let mut light = l.saved.light;
    group(ui, tr("Apparence"), |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Thème"));
            let dark = ui.selectable_value(&mut light, false, tr("Sombre"));
            l.main_button(&dark);
            ui.selectable_value(&mut light, true, tr("Clair"));
        });
    });
    l.set_light(ui.ctx(), light);
    if ui.button(tr("Revoir le tutoriel")).clicked() {
        tutorial_go(l, Some(0), now(ui));
    }

    let mut chosen = None;
    group(ui, tr("Qualité de l'image"), |ui| {
        for quality in Quality::ALL {
            if quality_row(ui, quality, quality == l.saved.quality).clicked() {
                chosen = Some(quality);
            }
            ui.add_space(6.0);
        }
        ui.label(theme::small(tr("Le jeu la lit à son lancement. Distance de vue, son et commandes : dans les options du jeu.")));
    });
    if let Some(quality) = chosen {
        l.set_quality(quality, now(ui));
    }

    group(ui, tr("Tes fichiers"), |ui| {
        let moving = l.files_moving();
        let visible = l.files_visible();
        ui.horizontal(|ui| {
            theme::dot(ui, if visible { theme::SUCCESS() } else { theme::WARNING() });
            ui.label(if moving {
                tr("Déplacement de tes mondes et packs vers le dossier YOUlauncher…")
            } else if visible {
                tr("Dans le dossier YOUlauncher du téléphone (Mes fichiers > Stockage interne > YOUlauncher).")
            } else {
                tr("Cachés dans Android/data : les applis de fichiers ne peuvent pas les ouvrir.")
            });
        });
        if !visible && !moving {
            ui.add(egui::Label::new(theme::small(tr("Autorise « Accès à tous les fichiers » pour YOUlauncher : tes mondes, packs et captures iront dans un dossier YOUlauncher visible, et les boutons « Ouvrir le dossier » du jeu marcheront."))).wrap());
            ui.add_space(4.0);
            if ui.button(tr("Autoriser l'accès aux fichiers")).clicked() {
                l.ask_files_access(now(ui));
            }
        }
    });

    group(ui, tr("Moteur Rust"), |ui| {
        ui.label(theme::muted(tr("Horizon, Minecraft 26.3 réécrit en Rust (gitlab.com/horizon-rust/horizon), version du 09/12/2026.")));
        ui.label(theme::muted(tr("Tes mondes, serveurs et réglages restent dans le dossier de l'application à chaque mise à jour.")));
    });

    group(ui, tr("Ressources du jeu"), |ui| {
        let ready = l.resources_ready;
        ui.horizontal(|ui| {
            theme::dot(ui, if ready { theme::SUCCESS() } else { theme::WARNING() });
            ui.label(if ready { tr("Sur le téléphone : préparées sur ton PC depuis ton Minecraft 26.3.") } else { tr("Pas encore sur le téléphone.") });
        });
        ui.add(egui::Label::new(theme::small(tr("Les textures, sons et données du jeu viennent de ton Minecraft sur le PC : YOUlauncher les envoie par le Wi-Fi. Jamais dans l'application."))).wrap());
        ui.add_space(4.0);
        if ui.button(if ready { tr("Recevoir de nouveau les ressources du PC") } else { tr("Recevoir les ressources du PC") }).clicked() {
            l.open_exchange(now(ui));
        }
    });

    group(ui, "YOUlauncher", |ui| {
        ui.label(theme::muted(trf("YOUlauncher pour Android, {}.", &[&release_name()])));
        ui.add_space(6.0);
        update_row(l, ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Voir les nouveautés")).clicked() {
                l.news_open = true;
            }
            if ui.button(RichText::new(tr("Quitter YOUlauncher")).color(theme::DANGER())).clicked() {
                l.ask(tr("Quitter YOUlauncher ?"), tr("L'application se ferme. Tes mondes restent sur le téléphone."), tr("Quitter"), Action::Quit);
            }
        });
    });
}

/// The update from GitHub's releases (update.rs): look, download, then restart YOUlauncher.
fn update_row(l: &mut Launcher, ui: &mut egui::Ui) {
    use crate::update::State;
    let state = l.updater.state();
    if matches!(state, State::Checking) {
        ui.ctx().request_repaint();
    }
    ui.horizontal(|ui| match state {
        State::Idle | State::UpToDate | State::Failed(_) => {
            let text = match &state {
                State::UpToDate => tr("À jour.").to_owned(),
                State::Failed(e) => trf("Mise à jour impossible : {}", &[&e]),
                _ => String::new(),
            };
            if ui.button(tr("Chercher une mise à jour")).clicked() {
                l.updater.check();
            }
            if !text.is_empty() {
                ui.label(theme::small(text));
            }
        },
        State::Checking => {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(theme::small(tr("Recherche sur GitHub…")));
        },
        State::Available { name, size, .. } => {
            if ui.button(RichText::new(trf("Mettre à jour vers la {}", &[&name])).color(ACCENT())).clicked() {
                l.updater.install();
            }
            ui.label(theme::small(super::library::size_text(size)));
        },
        State::Installed(name) => {
            ui.add(egui::Label::new(RichText::new(trf("✓ {} téléchargée par le navigateur : ouvre le fichier pour l'installer (tes mondes sont gardés).", &[&name])).color(theme::SUCCESS())).wrap());
        },
    });
}

/// One choice of quality: its name and what it gives, the chosen one in the accent.
fn quality_row(ui: &mut egui::Ui, quality: Quality, chosen: bool) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    let fill = if chosen { ACCENT().gamma_multiply(0.12) } else { theme::lerp_color(theme::WIDGET(), theme::WIDGET_HOVER(), hover) };
    let stroke = if chosen { Stroke::new(1.5_f32, ACCENT()) } else { Stroke::new(1.0_f32, BORDER()) };
    ui.painter().rect(rect, CornerRadius::same(10), fill, stroke, StrokeKind::Inside);
    let radio = Pos2::new(rect.left() + 22.0, rect.center().y);
    ui.painter().circle_stroke(radio, 8.0, Stroke::new(1.5_f32, if chosen { ACCENT() } else { MUTED() }));
    if chosen {
        ui.painter().circle_filled(radio, 4.5, ACCENT());
    }
    let x = rect.left() + 42.0;
    ui.painter().text(Pos2::new(x, rect.top() + 18.0), egui::Align2::LEFT_CENTER, quality.label(), theme::bold(14.5), TEXT());
    let detail = ui.painter().layout(quality.detail().to_owned(), egui::FontId::proportional(12.5), MUTED(), rect.right() - x - 14.0);
    ui.painter().with_clip_rect(rect).galley(Pos2::new(x, rect.top() + 29.0), detail, MUTED());
    resp
}

// ---- Windows ---------------------------------------------------------------------------------

/// The news of every build (changelog.rs, the PC's "Nouveautés de YOUlauncher" window), opened by
/// itself after an update.
pub fn news_window(l: &mut Launcher, ctx: &egui::Context) {
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("changelog")).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.label(theme::section(trf("Nouveautés de YOUlauncher Android, {}", &[&release_name()])));
        ui.add_space(8.0);
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            if l.news_scroll != 0.0 {
                ui.scroll_with_delta(vec2(0.0, l.news_scroll));
            }
            for line in &l.news {
                match line {
                    Line::Build { title, date } => {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(title).font(theme::bold(15.0)).color(ACCENT()));
                            ui.label(theme::small(date));
                        });
                    },
                    Line::Item { text, .. } => {
                        ui.horizontal_top(|ui| {
                            ui.label("•");
                            ui.add(egui::Label::new(text.as_str()).wrap());
                        });
                    },
                }
            }
        });
        ui.add_space(10.0);
        ui.label(theme::small(tr("Tes mondes, serveurs et réglages sont gardés.")));
        ui.add_space(8.0);
        let button = ui.button(RichText::new(tr("Fermer")).strong());
        if l.pad {
            button.request_focus();
        }
        if button.clicked() {
            close = true;
        }
    });
    if close || response.should_close() {
        l.news_open = false;
        l.focus_main = true;
    }
}

// ---- The game starting --------------------------------------------------------------------------

/// After Jouer, as on the Switch: the banner's scenery, the logo and what is happening. The game
/// takes this thread and the screen once the launcher closes, so this is the launcher's last
/// picture: it stays on the screen until the game's own loading screen replaces it.
pub fn loading(l: &Launcher, ctx: &egui::Context) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG())).show(ctx, |ui| {
        let rect = ui.max_rect();
        scenery(ui.painter(), rect, CornerRadius::ZERO);
        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(120));
        let column = Rect::from_center_size(rect.center(), vec2(520.0, 300.0));
        ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
            ui.vertical_centered(|ui| {
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
                ui.painter().image(l.logo.id(), logo, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                ui.add_space(16.0);
                ui.label(RichText::new(tr("Le jeu se lance…")).font(theme::bold(30.0)).color(Color32::WHITE));
                ui.add_space(6.0);
                ui.label(RichText::new(trf("{} · moteur Rust", &[&MINECRAFT])).size(15.0).color(Color32::from_white_alpha(200)));
                ui.add_space(18.0);
                ui.add(egui::Spinner::new().size(34.0).color(Color32::WHITE));
                ui.add_space(14.0);
                ui.label(RichText::new(tr("Chargement du jeu : quelques secondes.")).size(13.5).color(Color32::from_white_alpha(190)));
            });
        });
    });
}

// ---- The first start --------------------------------------------------------------------------

/// The first start's steps (the PC's pages/setup.rs, for the phone): the theme, the picture's
/// quality, Minecraft on the player's PC, the game's resources from it, and the summary. No
/// account: Comptes, when the player wants one.
pub const SETUP_STEPS: usize = 5;
pub const SETUP_MINECRAFT: usize = 2;
pub const SETUP_RESOURCES: usize = 3;

pub fn setup_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some(step) = l.setup else { return };
    let mut light = None;
    let mut quality = None;
    let (mut next, mut back, mut later) = (false, false, false);
    let can_go_on = (step != SETUP_MINECRAFT || l.saved.minecraft.is_some()) && (step != SETUP_RESOURCES || l.resources_ready);
    egui::Modal::new(egui::Id::new("first-setup")).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            ui.painter().image(l.logo.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr("Bienvenue sur YOUlauncher")).font(theme::bold(22.0)).color(TEXT()));
                ui.label(theme::small(trf("Premier lancement sur le téléphone · étape {} / {}", &[&(step + 1), &SETUP_STEPS])));
            });
        });
        ui.add_space(6.0);
        steps_bar(ui, step);
        ui.add_space(14.0);
        let room = (ctx.screen_rect().height() - 200.0).max(160.0);
        egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| match step {
            0 => {
                ui.label(theme::section(tr("Apparence")));
                ui.label(theme::muted(tr("Clair ou sombre ? Tu pourras changer dans Paramètres.")));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for (is_light, name) in [(false, tr("Sombre")), (true, tr("Clair"))] {
                        if theme_card(ui, is_light, name, l.saved.light == is_light).clicked() {
                            light = Some(is_light);
                        }
                    }
                });
            },
            1 => {
                ui.label(theme::section(tr("Qualité de l'image")));
                ui.label(theme::muted(tr("Plus jolie ou plus fluide : le jeu la lit à son lancement.")));
                ui.add_space(10.0);
                for q in Quality::ALL {
                    if quality_row(ui, q, q == l.saved.quality).clicked() {
                        quality = Some(q);
                    }
                    ui.add_space(6.0);
                }
            },
            SETUP_MINECRAFT => minecraft_step(l, ui),
            SETUP_RESOURCES => resources_step(l, ui),
            _ => {
                ui.label(theme::section(tr("C'est prêt")));
                ui.add_space(6.0);
                let line = |ui: &mut egui::Ui, k: &str, v: String| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).color(MUTED()));
                        ui.label(RichText::new(v).strong());
                    });
                };
                line(ui, tr("Thème :"), if l.saved.light { tr("clair") } else { tr("sombre") }.to_owned());
                line(ui, tr("Qualité de l'image :"), l.saved.quality.label().to_owned());
                line(ui, tr("Minecraft Java Edition :"), match &l.saved.minecraft {
                    Some(who) => trf("✓ vérifié ({})", &[&who]),
                    None => tr("pas encore vérifié").to_owned(),
                });
                line(ui, tr("Ressources du jeu :"), if l.resources_ready { tr("✓ reçues du PC") } else { tr("pas encore reçues") }.to_owned());
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(theme::muted(
                        "Pour les serveurs en ligne, ajoute ton compte Microsoft quand tu veux : Comptes, ta tête en bas à gauche. \
                         Sans compte, tu joues en solo et sur les serveurs hors ligne.",
                    ))
                    .wrap(),
                );
                ui.label(theme::muted(tr("Tout reste modifiable dans Paramètres.")));
            },
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            if step > 0 && ui.button(tr("Précédent")).clicked() {
                back = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let last = step + 1 == SETUP_STEPS;
                let go_on = theme::primary_button(ui, if last { tr("Commencer") } else { tr("Suivant") }, vec2(150.0, 38.0), can_go_on);
                if l.pad && can_go_on {
                    go_on.request_focus();
                }
                if go_on.clicked() {
                    next = true;
                }
                if !last && ui.button(tr("Plus tard")).clicked() {
                    later = true;
                }
            });
        });
    });
    if let Some(is_light) = light {
        l.set_light(ctx, is_light);
    }
    if let Some(q) = quality {
        l.set_quality(q, ctx.input(|i| i.time));
    }
    if next {
        l.setup_next(step);
    } else if back {
        l.setup = Some(step - 1);
    } else if later {
        l.setup_end();
    }
}

/// The setup's Minecraft step: YOUlauncher on the PC sends what it found of Minecraft Java Edition
/// (crates/core/src/switch.rs `minecraft_proof`), with the address and the code shown here.
fn minecraft_step(l: &mut Launcher, ui: &mut egui::Ui) {
    // Listens for the PC; once: a failure (no Wi-Fi) stays shown until "Réessayer".
    let listening = l.receiver.as_ref().is_some_and(|r| r.wanted == super::Wanted::Minecraft);
    if l.saved.minecraft.is_none() && !listening && l.message.is_none() {
        l.receive(super::Wanted::Minecraft);
    }
    ui.label(theme::section(tr("Minecraft sur ton PC")));
    ui.add(
        egui::Label::new(theme::muted(
            "YOUlauncher vérifie, une seule fois, que Minecraft Java Edition est sur ton PC : le launcher officiel ne le \
             télécharge que pour un compte qui possède le jeu. Aucun compte n'est ajouté au téléphone.",
        ))
        .wrap(),
    );
    ui.add_space(12.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(who) = &l.saved.minecraft {
            ui.label(RichText::new(tr("✓ Minecraft Java Edition est sur ton PC")).font(theme::bold(18.0)).color(theme::SUCCESS()));
            ui.label(theme::muted(trf("Profil Minecraft : {}", &[&who])));
            return;
        }
        ui.label(RichText::new(tr("Sur le PC : YOUlauncher > Comptes > Android, puis entre :")).font(theme::bold(14.5)));
        ui.add_space(6.0);
        match l.receiver.as_ref().filter(|r| r.wanted == super::Wanted::Minecraft) {
            Some(receiver) => {
                ui.label(RichText::new(trf("Adresse : {}", &[&receiver.address])).font(theme::bold(24.0)));
                ui.label(RichText::new(trf("Code : {}", &[&receiver.code])).font(theme::bold(24.0)).color(ACCENT()));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::small(tr("En attente du PC…")));
                });
            },
            None => {
                ui.label(theme::muted(tr("Préparation…")));
            },
        }
        if let Some((text, good)) = l.message.clone() {
            ui.add_space(6.0);
            ui.label(RichText::new(&text).color(if good { theme::SUCCESS() } else { theme::WARNING() }));
            if !good && ui.button(tr("Réessayer")).clicked() {
                l.message = None;
            }
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new(tr("Le téléphone et le PC sur le même Wi-Fi.")).size(12.5).color(MUTED()));
}

/// The setup's resources step: YOUlauncher on the PC sends the game's files it prepares from the
/// player's own Minecraft 26.3 (transfer.rs `resources`), with the address and the code shown here.
fn resources_step(l: &mut Launcher, ui: &mut egui::Ui) {
    ui.label(theme::section(tr("Les ressources du jeu")));
    ui.add(
        egui::Label::new(theme::muted(tr(
            "Les textures, sons et données de Minecraft 26.3 viennent de ton jeu sur le PC : YOUlauncher les prépare et les envoie \
             au téléphone par le Wi-Fi (environ 750 Mo). Elles ne sont jamais dans l'application.",
        )))
        .wrap(),
    );
    ui.add_space(12.0);
    if l.resources_ready {
        l.exchange = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("✓ Les ressources du jeu sont sur le téléphone")).font(theme::bold(18.0)).color(theme::SUCCESS()));
        });
        return;
    }
    if l.exchange.is_none() && !l.exchange_log.iter().any(|(_, good)| !good) {
        l.open_exchange(now(ui));
    }
    let Some(exchange) = &l.exchange else {
        ui.label(RichText::new(tr("Le téléphone n'est pas connecté au Wi-Fi.")).color(theme::WARNING()));
        if ui.button(tr("Réessayer")).clicked() {
            l.exchange_log.clear();
        }
        return;
    };
    let (address, code) = (exchange.address, exchange.code.clone());
    let doing = exchange.doing();
    let events = exchange.take_events();
    if events.iter().any(|(_, good)| *good) {
        l.resources_ready = l.paths.resources_ready();
        l.library.refresh();
    }
    l.exchange_log.extend(events);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(tr("Sur le PC : YOUlauncher > Comptes > Nintendo Switch > « Envoyer les ressources (Android)… », puis entre :")).font(theme::bold(14.5)));
        ui.add_space(6.0);
        ui.label(RichText::new(trf("Adresse : {}", &[&address])).font(theme::bold(24.0)));
        ui.label(RichText::new(trf("Code : {}", &[&code])).font(theme::bold(24.0)).color(ACCENT()));
        ui.add_space(4.0);
        match &doing {
            Some(doing) => {
                let text = match doing.fraction() {
                    Some(f) => format!("{} · {} %", doing.what, (f * 100.0).round() as u32),
                    None => format!("{}…", doing.what),
                };
                ui.add(egui::ProgressBar::new(doing.fraction().unwrap_or(0.0)).text(text).desired_width(ui.available_width()));
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::small(tr("En attente du PC…")));
                });
            }
        }
        for (text, good) in l.exchange_log.iter().rev().take(3) {
            ui.label(RichText::new(text).color(if *good { theme::SUCCESS() } else { theme::WARNING() }));
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new(tr("Le téléphone et le PC sur le même Wi-Fi.")).size(12.5).color(MUTED()));
}

fn steps_bar(ui: &mut egui::Ui, step: usize) {
    let gap = 6.0;
    let w = (ui.available_width() - gap * (SETUP_STEPS as f32 - 1.0)) / SETUP_STEPS as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for i in 0..SETUP_STEPS {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover());
            if i <= step {
                theme::gradient_rect(ui.painter(), rect, ACCENT(), ACCENT2(), CornerRadius::same(3));
            } else {
                ui.painter().rect_filled(rect, CornerRadius::same(3), theme::TRACK());
            }
        }
    });
}

/// A small picture of the launcher in that theme (setup.rs `theme_card`).
fn theme_card(ui: &mut egui::Ui, light: bool, name: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(300.0, 170.0), Sense::click());
    let (bg, side, card, text) = if light {
        (Color32::from_rgb(242, 244, 248), Color32::WHITE, Color32::WHITE, Color32::from_rgb(21, 26, 38))
    } else {
        (Color32::from_rgb(13, 17, 26), Color32::from_rgb(17, 22, 33), Color32::from_rgb(23, 29, 43), Color32::from_rgb(232, 236, 243))
    };
    let p = ui.painter();
    let frame = rect.shrink(4.0);
    p.rect_filled(frame, CornerRadius::same(14), bg);
    let rail = Rect::from_min_size(frame.min, vec2(34.0, frame.height() - 34.0));
    p.rect_filled(rail, CornerRadius { nw: 14, ne: 0, sw: 0, se: 0 }, side);
    for i in 0..4 {
        let icon = Rect::from_min_size(rail.min + vec2(9.0, 12.0 + i as f32 * 22.0), Vec2::splat(16.0));
        p.rect_filled(icon, CornerRadius::same(5), if i == 0 { ACCENT() } else { text.gamma_multiply(0.25) });
    }
    let banner = Rect::from_min_max(frame.min + vec2(44.0, 10.0), Pos2::new(frame.right() - 10.0, frame.top() + 76.0));
    theme::gradient_rect(p, banner, Color32::from_rgb(46, 150, 70), Color32::from_rgb(28, 120, 205), CornerRadius::same(10));
    for i in 0..3 {
        let c = Rect::from_min_size(Pos2::new(banner.left() + i as f32 * 70.0, banner.bottom() + 8.0), vec2(62.0, 44.0));
        p.rect(c, CornerRadius::same(8), card, Stroke::new(1.0_f32, text.gamma_multiply(0.12)), StrokeKind::Inside);
    }
    let label = Rect::from_min_max(Pos2::new(frame.left(), frame.bottom() - 34.0), frame.max);
    p.text(label.center(), egui::Align2::CENTER_CENTER, name, theme::bold(15.0), text);
    let stroke = if selected { Stroke::new(2.5_f32, ACCENT()) } else { Stroke::new(1.0_f32, BORDER()) };
    p.rect_stroke(rect.shrink(2.0), CornerRadius::same(16), stroke, StrokeKind::Inside);
    resp
}

/// A question before something that cannot be undone (app.rs `confirm_dialog`).
pub fn confirm_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some(confirm) = &l.confirm else { return };
    let (title, text, yes) = (confirm.title.clone(), confirm.text.clone(), confirm.yes.clone());
    let mut answer = None;
    let response = egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(theme::section(&title));
        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::muted(&text)).wrap());
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let no = ui.add(egui::Button::new(tr("Annuler")).min_size(vec2(120.0, 34.0)));
            let yes_button = ui.add(egui::Button::new(RichText::new(&yes).color(theme::DANGER()).strong()).min_size(vec2(120.0, 34.0)));
            if no.clicked() {
                answer = Some(false);
            }
            if yes_button.clicked() {
                answer = Some(true);
            }
        });
    });
    if response.should_close() && answer.is_none() {
        answer = Some(false);
    }
    if let Some(yes) = answer {
        if let Some(confirm) = l.confirm.take() {
            if yes {
                l.act(confirm.action, ctx.input(|i| i.time));
            }
        }
        l.focus_main = true;
    }
}

/// Waiting for the PC (transfer.rs): the address and the code to enter there, and what came.
pub fn exchange_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some(exchange) = &l.exchange else { return };
    let (address, code) = (exchange.address, exchange.code.clone());
    let events = exchange.take_events();
    let doing = exchange.doing();
    if events.iter().any(|(_, good)| *good) {
        l.library.refresh();
        // A fresher session may have come with the files (transfer.rs).
        l.session = super::Session::load();
        l.resources_ready = l.paths.resources_ready();
    }
    l.exchange_log.extend(events);
    ctx.request_repaint_after(std::time::Duration::from_millis(300));
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("exchange")).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.label(theme::section(tr("Échanger avec le PC")));
        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::muted(tr("Mondes, packs de ressources et ressources du jeu, par le Wi-Fi. Le téléphone et le PC sur le même réseau."))).wrap());
        ui.add_space(10.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Sur le PC : YOUlauncher > Comptes > Android, puis entre :")).strong());
            ui.add_space(6.0);
            ui.label(RichText::new(trf("Adresse : {}", &[&address])).font(theme::bold(24.0)));
            ui.label(RichText::new(trf("Code : {}", &[&code])).font(theme::bold(24.0)).color(theme::SUCCESS()));
            ui.add_space(6.0);
            ui.label(theme::small(tr("« Envoyer des packs… » et « Envoyer un monde… » les mettent ici ; « Récupérer un monde… » enregistre un de tes mondes sur le PC ; « Envoyer les ressources (Android)… » met les ressources du jeu sur le téléphone.")));
        });
        ui.add_space(8.0);
        match &doing {
            Some(doing) => {
                let text = match doing.fraction() {
                    Some(f) => format!("{} · {} %", doing.what, (f * 100.0).round() as u32),
                    None => format!("{}…", doing.what),
                };
                let bar = egui::ProgressBar::new(doing.fraction().unwrap_or(0.0)).text(text).desired_width(ui.available_width());
                ui.add(if doing.fraction().is_none() { bar.animate(true) } else { bar });
            },
            None if l.exchange_log.is_empty() => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(16.0));
                    ui.label(theme::muted(tr("En attente du PC…")));
                });
            },
            None => {},
        }
        for (text, good) in l.exchange_log.iter().rev().take(5) {
            let color = if *good { theme::SUCCESS() } else { theme::DANGER() };
            ui.label(RichText::new(if *good { format!("✓ {text}") } else { text.clone() }).color(color));
        }
        ui.add_space(10.0);
        let done = ui.add(egui::Button::new(tr("Terminer")).min_size(vec2(140.0, 34.0)));
        if l.pad {
            done.request_focus();
        }
        if done.clicked() {
            close = true;
        }
    });
    if close || response.should_close() {
        l.close_exchange();
    }
}

/// A screenshot over the page: B closes it, left and right show the others.
pub fn viewer_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some((index, texture)) = &l.viewer else { return };
    let (index, id, size) = (*index, texture.id(), texture.size_vec2());
    let count = l.library.captures.len();
    let taken = l.library.captures.get(index).map_or(0, |c| c.taken);
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("capture")).show(ctx, |ui| {
        let fit = (900.0 / size.x).min(470.0 / size.y);
        let (rect, resp) = ui.allocate_exact_size(size * fit, Sense::click());
        ui.painter().add(egui::epaint::RectShape::filled(rect, CornerRadius::same(10), Color32::WHITE).with_texture(id, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(theme::small(trf("Capture {} sur {}{}", &[&(index + 1), &count, &if taken > 0 { format!(" · {}", theme::date(taken)) } else { String::new() }])));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new(tr("Fermer")).strong()).clicked() {
                    close = true;
                }
            });
        });
        if resp.clicked() {
            close = true;
        }
    });
    if close || response.should_close() {
        l.viewer = None;
        l.focus_main = true;
    }
}


/// A text to type, with Android's keyboard (a server, the offline name, a Switch to reach).
pub fn form_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some(form) = &mut l.form else { return };
    let mut ok = false;
    let mut cancel = false;
    let response = egui::Modal::new(egui::Id::new("form")).show(ctx, |ui| {
        ui.set_width(460.0);
        let field = |ui: &mut egui::Ui, label: &str, hint: &str, text: &mut String, first: bool| {
            ui.label(RichText::new(label).strong());
            let edit = ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
            if first && !ui.ctx().memory(|m| m.focused().is_some()) && text.is_empty() {
                edit.request_focus();
            }
            ui.add_space(8.0);
            edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
        };
        let entered = match form {
            Form::Server { address, name } => {
                ui.label(theme::section(tr("Ajouter un serveur")));
                ui.add_space(8.0);
                let a = field(ui, tr("Adresse du serveur"), tr("exemple.fr ou 192.168.1.1:25565"), address, true);
                let b = field(ui, tr("Nom du serveur"), tr("Serveur Minecraft"), name, false);
                a || b
            }
            Form::Name(name) => {
                ui.label(theme::section(tr("Ton pseudo")));
                ui.add_space(8.0);
                field(ui, tr("Pseudo hors ligne"), tr("3 à 16 lettres, chiffres ou _"), name, true)
            }
            Form::Switch { address, code } => {
                ui.label(theme::section(tr("Échanger avec la Switch")));
                ui.add(egui::Label::new(theme::muted(tr("Sur la Switch : YOUlauncher > Captures et mondes > « Échanger avec le PC ». Entre l'adresse et le code qu'elle affiche."))).wrap());
                ui.add_space(8.0);
                let a = field(ui, tr("Adresse de la Switch"), "192.168.1.50", address, true);
                let b = field(ui, tr("Code"), "0000", code, false);
                a || b
            }
        };
        ok |= entered;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(tr("Annuler")).min_size(vec2(120.0, 38.0))).clicked() {
                cancel = true;
            }
            let label = if matches!(form, Form::Switch { .. }) { tr("Se connecter") } else { tr("Valider") };
            if theme::primary_button(ui, label, vec2(150.0, 38.0), true).clicked() {
                ok = true;
            }
        });
    });
    if cancel || (response.should_close() && !ok) {
        l.form = None;
        return;
    }
    if !ok {
        return;
    }
    let now = ctx.input(|i| i.time);
    let done = match l.form.take() {
        Some(Form::Server { address, name }) => {
            let done = submit_server(l, &address, &name, now);
            if !done {
                l.form = Some(Form::Server { address, name });
            }
            done
        }
        Some(Form::Name(name)) => {
            let done = submit_name(l, &name, now);
            if !done {
                l.form = Some(Form::Name(name));
            }
            done
        }
        Some(Form::Switch { address, code }) => {
            let _ = std::fs::write(crate::system::data_file("switch.txt"), address.trim());
            l.open_switch(address, code);
            true
        }
        None => true,
    };
    let _ = done;
}

/// Connected to a Switch (switch_link.rs): its worlds to take, the phone's worlds and packs to
/// send, the transfer under way and what came of it.
pub fn switch_window(l: &mut Launcher, ctx: &egui::Context) {
    let Some(link) = l.switch.clone() else { return };
    let state = link.state();
    if state.log.iter().any(|(_, good)| *good) {
        l.library.refresh();
    }
    let busy = state.doing.is_some();
    let saves = l.game_dir.join("saves");
    let packs: Vec<std::path::PathBuf> = std::fs::read_dir(l.game_dir.join("resourcepacks"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")))
        .collect();
    let mine: Vec<(String, u64)> = l.library.worlds.iter().map(|w| (w.folder.clone(), w.bytes)).collect();
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("switch")).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.horizontal(|ui| {
            ui.label(theme::section(tr("Échanger avec la Switch")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::small(trf("Switch {}", &[&link.address])));
            });
        });
        ui.add_space(6.0);
        match &state.doing {
            Some((what, done, total)) => {
                let fraction = (*total > 0).then(|| (*done as f64 / *total as f64).min(1.0) as f32);
                let text = match fraction {
                    Some(f) => format!("{what} · {} %", (f * 100.0).round() as u32),
                    None => format!("{what}…"),
                };
                let bar = egui::ProgressBar::new(fraction.unwrap_or(0.0)).text(text).desired_width(ui.available_width());
                ui.add(if fraction.is_none() { bar.animate(true) } else { bar });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            None => {
                for (text, good) in state.log.iter().rev().take(2) {
                    ui.label(RichText::new(if *good { format!("✓ {text}") } else { text.clone() }).color(if *good { theme::SUCCESS() } else { theme::DANGER() }));
                }
            }
        }
        ui.add_space(6.0);
        let room = (ui.ctx().screen_rect().height() - 220.0).max(140.0);
        egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
            ui.label(RichText::new(tr("Sur la Switch")).font(theme::bold(14.0)).color(MUTED()));
            match &state.worlds {
                Some(worlds) if worlds.is_empty() => {
                    ui.label(theme::muted(tr("Aucun monde sur la Switch.")));
                }
                Some(worlds) => {
                    for world in worlds {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&world.folder).strong());
                            ui.label(theme::small(library::size_text(world.bytes)));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add_enabled(!busy, egui::Button::new(tr("Récupérer"))).clicked() {
                                    link.fetch_world(world.folder.clone(), saves.clone());
                                }
                            });
                        });
                    }
                }
                None if busy => {}
                None => {
                    if ui.button(tr("Réessayer")).clicked() {
                        link.list();
                    }
                }
            }
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Sur le téléphone")).font(theme::bold(14.0)).color(MUTED()));
            if mine.is_empty() {
                ui.label(theme::muted(tr("Aucun monde sur le téléphone.")));
            }
            for (folder, bytes) in &mine {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(folder).strong());
                    ui.label(theme::small(library::size_text(*bytes)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled(!busy && state.worlds.is_some(), egui::Button::new(tr("Envoyer à la Switch"))).clicked() {
                            link.send_world(saves.join(folder));
                        }
                    });
                });
            }
            for pack in &packs {
                let name = pack.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.horizontal(|ui| {
                    theme::badge(ui, "Pack", ACCENT2());
                    ui.label(RichText::new(&name).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled(!busy && state.worlds.is_some(), egui::Button::new(tr("Envoyer à la Switch"))).clicked() {
                            link.send_pack(pack.clone());
                        }
                    });
                });
            }
        });
        ui.add_space(10.0);
        if ui.add_enabled(!busy, egui::Button::new(tr("Terminer")).min_size(vec2(140.0, 36.0))).clicked() {
            close = true;
        }
    });
    if (close || response.should_close()) && !busy {
        l.close_switch();
    }
}

#[allow(non_snake_case)]
fn NAME_FILE() -> std::path::PathBuf {
    crate::system::data_file("name.txt")
}
#[allow(non_snake_case)]
fn NAMES_FILE() -> std::path::PathBuf {
    crate::system::data_file("names.txt")
}

/// The offline names kept in `names.txt`, one a line, `current` (`name.txt`) among them.
fn offline_names(current: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_to_string(NAMES_FILE())
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|n| valid_name(n))
        .collect();
    if !names.iter().any(|n| n == current) {
        names.insert(0, current.to_owned());
    }
    names.dedup();
    names
}

fn save_names(names: &[String]) {
    let _ = std::fs::write(NAMES_FILE(), names.join("\n"));
}

/// 3 to 16 letters without accents, digits or `_`: the names the game takes.
fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Plays offline under `name`, one of the names kept: it becomes `name.txt`'s.
fn pick_name(l: &mut Launcher, name: &str, now: f64) {
    match std::fs::write(NAME_FILE(), name) {
        Ok(()) => {
            l.player = name.to_owned();
            l.use_offline(true, now);
        }
        Err(e) => l.toast(trf("Pseudo non enregistré : {}", &[&e]), false, now),
    }
}

/// A new offline name: kept with the others, and the one played under from now on.
fn add_name(l: &mut Launcher, name: &str, now: f64) {
    let mut names = offline_names(&l.player);
    if !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
        save_names(&names);
    }
    pick_name(l, name, now);
}

/// The tutorial's pages: a title, its text in French (`tr` gives the other languages), and the
/// launcher's page it talks about, shown behind it.
const TUTORIAL: [(&str, &str, Page); 5] = [
    ("Lancer le jeu", "Sur l'accueil, touche JOUER. Dans le jeu, les boutons à l'écran servent à bouger, sauter, casser et poser ; le crayon les déplace.", Page::Home),
    ("Minecraft sur ton PC", "Le téléphone joue avec les ressources préparées par YOUlauncher sur ton PC, depuis ton Minecraft 26.3. Sur le PC, lance une fois « YOUlauncher Rust 26.3 » depuis le launcher Minecraft officiel.", Page::Play),
    ("Changer de compte", "Comptes : reçois ta session Microsoft du PC pour les serveurs en ligne, ou choisis un pseudo hors ligne (Joueur1, Joueur2…).", Page::Accounts),
    ("Échanger avec le PC", "Captures et mondes > Échanger avec le PC : packs, mondes et captures passent par le Wi-Fi, avec l'adresse et le code affichés. Tes fichiers sont aussi dans le dossier YOUlauncher du téléphone.", Page::Worlds),
    ("Mises à jour", "Paramètres > Chercher une mise à jour. Une mise à jour marquée obligatoire doit être installée avant de jouer. Ce tutoriel se rouvre dans Paramètres.", Page::Settings),
];

/// Goes to the tutorial's page `page` (its launcher page behind it), or ends it (None).
pub fn tutorial_go(l: &mut Launcher, page: Option<usize>, now: f64) {
    match page {
        Some(page) if page < TUTORIAL.len() => {
            l.tutorial = Some(page);
            l.go(TUTORIAL[page].2, now);
        }
        _ => l.tutorial_end(),
    }
}

/// The tutorial: a small window in a corner, a page at a time, over the launcher's page it
/// talks about (the user asked to see the page, not a big window over it). It opens once, and
/// again from Paramètres.
pub fn tutorial_window(l: &mut Launcher, ctx: &egui::Context) {
    let page = l.tutorial.unwrap_or(0).min(TUTORIAL.len() - 1);
    let (title, text, shown) = TUTORIAL[page];
    let now = ctx.input(|i| i.time);
    if l.page != shown {
        l.go(shown, now);
    }
    let last = page + 1 == TUTORIAL.len();
    let mut next = None;
    egui::Window::new("tutorial")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0))
        .fixed_size(vec2(380.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(theme::CARD()).stroke(Stroke::new(2.0_f32, ACCENT())).inner_margin(egui::Margin::same(16)))
        .show(ctx, |ui| {
            ui.label(theme::small(format!("{} {} / {}", tr("Tutoriel"), page + 1, TUTORIAL.len())));
            ui.label(RichText::new(tr(title)).font(theme::bold(18.0)));
            ui.add_space(4.0);
            ui.add(egui::Label::new(tr(text)).wrap());
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if page > 0 && ui.button(tr("Précédent")).clicked() {
                    next = Some(Some(page - 1));
                }
                if ui.button(RichText::new(if last { tr("Terminer") } else { tr("Suivant") }).strong()).clicked() {
                    next = Some(if last { None } else { Some(page + 1) });
                }
                if !last && ui.button(tr("Passer")).clicked() {
                    next = Some(None);
                }
            });
        });
    if let Some(page) = next {
        tutorial_go(l, page, now);
    }
}

/// The Minecraft news as picture cards, three a row (home.rs `news`, the PC's): Mojang's patch
/// notes (mcnews.rs). Before they come (or offline), this build's news.
fn minecraft_news(l: &mut Launcher, ui: &mut egui::Ui) {
    if l.mc_news.is_empty() {
        news_cards(l, ui);
        return;
    }
    section_title(ui, tr("Actualités Minecraft"), Some(l.mc_news.len()));
    let gap = 16.0;
    let per_row = 3usize;
    let card_w = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).max(180.0);
    for (row_index, row) in l.mc_news.chunks(per_row).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (n, card) in row.iter().enumerate() {
                ui.push_id(("mc-news", row_index * per_row + n), |ui| minecraft_card(ui, card, card_w));
            }
        });
        ui.add_space(gap);
    }
}

/// One patch note's card: its picture (or the accent gradient), RELEASE or SNAPSHOT, title, day.
fn minecraft_card(ui: &mut egui::Ui, card: &super::NewsCard, width: f32) -> egui::Response {
    let image_h = width * 0.52;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, image_h + 80.0), Sense::hover());
    let radius = CornerRadius::same(14);
    ui.painter().rect_filled(rect.translate(vec2(0.0, 4.0)), radius, Color32::from_black_alpha(if theme::is_light() { 14 } else { 50 }));
    ui.painter().rect(rect, radius, theme::CARD(), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
    let image = Rect::from_min_size(rect.min, vec2(width, image_h));
    let top = CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 };
    match &card.picture {
        Some(texture) => {
            // Cover the place, cropping the picture's longer side.
            let [tw, th] = texture.size().map(|v| v as f32);
            let (want, have) = (image.width() / image.height(), tw / th.max(1.0));
            let uv = if have > want {
                let cut = (1.0 - want / have) / 2.0;
                Rect::from_min_max(Pos2::new(cut, 0.0), Pos2::new(1.0 - cut, 1.0))
            } else {
                let cut = (1.0 - have / want) / 2.0;
                Rect::from_min_max(Pos2::new(0.0, cut), Pos2::new(1.0, 1.0 - cut))
            };
            egui::Image::new((texture.id(), image.size())).uv(uv).corner_radius(top).paint_at(ui, image);
        }
        None => theme::gradient_rect(ui.painter(), image, ACCENT().gamma_multiply(0.5), ACCENT2().gamma_multiply(0.5), top),
    }
    let snapshot = card.kind == "snapshot";
    let label = if snapshot { "SNAPSHOT" } else { "RELEASE" };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), theme::bold(11.0), Color32::WHITE);
    let tag = Rect::from_min_size(image.min + vec2(10.0, 10.0), galley.size() + vec2(14.0, 8.0));
    let fill = if snapshot { Color32::from_rgb(0xF5, 0xA6, 0x23) } else { Color32::from_rgb(0x4C, 0xAF, 0x50) };
    ui.painter().rect_filled(tag, CornerRadius::same(6), fill);
    ui.painter().galley(tag.center() - galley.size() / 2.0, galley, Color32::WHITE);
    let text_rect = Rect::from_min_max(Pos2::new(rect.left() + 14.0, image.bottom() + 10.0), Pos2::new(rect.right() - 14.0, rect.bottom() - 8.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(text_rect.intersect(ui.clip_rect()));
    child.add(egui::Label::new(RichText::new(&card.title).font(theme::bold(15.0)).color(TEXT())).truncate().selectable(false));
    child.add(egui::Label::new(theme::small(&card.day)).selectable(false));
    resp
}
