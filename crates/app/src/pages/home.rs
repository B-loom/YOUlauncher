//! "Accueil": a banner with the instance to play, its big PLAY button and a menu to change it
//! (the player's own picture can stand behind it), then Minecraft news as picture cards, quick
//! access and favourite servers.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::instance::Instance;
use youlauncher_core::jobs::Resume;

use crate::app::{App, Page, ServerState};
use crate::images::Source;
use crate::pages::play;
use crate::theme::{self, ACCENT, ACCENT2, BORDER, MUTED, TEXT};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    hero(app, ui);
    ui.add_space(22.0);
    news(app, ui);
    ui.add_space(22.0);
    ui.columns(2, |cols| {
        let (left, right) = cols.split_at_mut(1);
        quick_access(app, &mut left[0]);
        favorite_servers(app, &mut right[0]);
    });
}

fn last_instance(app: &App) -> Option<Instance> {
    let last = app.core.settings().last_instance;
    last.and_then(|id| app.instance(&id).cloned()).or_else(|| app.instances.first().cloned())
}

/// The banner's own scenery when the player chose no picture: a sky in the logo's blues over a
/// row of grass blocks, lighter in the light theme.
fn scenery(painter: &egui::Painter, rect: Rect, radius: CornerRadius) {
    let light = theme::is_light();
    let (top, bottom) = if light {
        (Color32::from_rgb(120, 190, 245), Color32::from_rgb(214, 236, 252))
    } else {
        (Color32::from_rgb(14, 26, 52), Color32::from_rgb(30, 74, 120))
    };
    // A vertical gradient: the horizontal one turned by drawing thin bands.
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
    // A soft sun.
    let sun = Pos2::new(rect.left() + rect.width() * 0.62, rect.top() + rect.height() * 0.32);
    for i in 0..10 {
        let r = 80.0 - i as f32 * 7.0;
        let glow = if light { Color32::from_rgb(255, 244, 200) } else { ACCENT2() };
        painter.circle_filled(sun, r, glow.gamma_multiply(0.04 + i as f32 * 0.006));
    }
    // Grass blocks along the bottom, of two heights, like a horizon of hills.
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
        painter.with_clip_rect(rect.shrink(1.0)).rect_filled(clip, CornerRadius::ZERO, dirt);
        painter.with_clip_rect(rect.shrink(1.0)).rect_filled(
            Rect::from_min_size(clip.min, Vec2::new(clip.width(), block * 0.42)),
            CornerRadius::ZERO,
            grass,
        );
        painter.with_clip_rect(rect.shrink(1.0)).rect_filled(
            Rect::from_min_size(clip.min + Vec2::new(0.0, block * 0.42), Vec2::new(clip.width(), 3.0)),
            CornerRadius::ZERO,
            grass.gamma_multiply(0.7),
        );
        x += block;
        n += 1;
    }
}

fn hero(app: &mut App, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 300.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(20);
    let background = app.core.settings().home_background;
    let tex = background
        .as_ref()
        .and_then(|p| app.images.get(&app.core, ui.ctx(), &format!("bg:{p}"), Source::File(p.into()), 1600));
    if let Some(t) = tex {
        // Cover-fit the picture, darkened on the left where the text is.
        let size = t.size_vec2();
        let scale = (rect.width() / size.x).max(rect.height() / size.y);
        let shown = size * scale;
        let uv_w = rect.width() / shown.x;
        let uv_h = rect.height() / shown.y;
        let uv = Rect::from_min_max(Pos2::new((1.0 - uv_w) / 2.0, (1.0 - uv_h) / 2.0), Pos2::new((1.0 + uv_w) / 2.0, (1.0 + uv_h) / 2.0));
        painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(t.id(), uv));
        theme::gradient_rect(&painter, rect, Color32::from_black_alpha(200), Color32::from_black_alpha(30), radius);
    } else {
        scenery(&painter, rect, radius);
        theme::gradient_rect(&painter, rect, Color32::from_black_alpha(120), Color32::TRANSPARENT, radius);
    }
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);

    let inner = rect.shrink2(Vec2::new(32.0, 28.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    let white = Color32::WHITE;
    let soft = Color32::from_white_alpha(215);
    let account = app.accounts.active().cloned();
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::t("Bienvenue,")).size(17.0).color(soft));
        if account.is_some() {
            let (head, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
            app.paint_head(ui, head, account.as_ref());
        }
        let name = account.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| crate::i18n::t("joueur").into());
        ui.label(RichText::new(name).font(theme::bold(17.0)).color(white));
    });
    let inst = last_instance(app);
    let running = inst.as_ref().is_some_and(|i| app.core.running_games().iter().any(|g| g.instance_id == i.id));
    let busy = inst.as_ref().is_some_and(|i| app.core.jobs.is_busy(&Resume::Instance { id: i.id.clone() }));
    ui.label(RichText::new(match &inst {
        Some(i) => format!("{} {}", crate::i18n::t("Dernière partie"), theme::ago(i.last_played.unwrap_or(0))),
        None => crate::i18n::t("Tu n'as pas encore joué").into(),
    }).size(13.0).color(soft));
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        let (color, text) = if running {
            (theme::SUCCESS(), crate::i18n::t("EN JEU"))
        } else if busy {
            (ACCENT2(), crate::i18n::t("PRÉPARATION"))
        } else {
            (theme::SUCCESS(), crate::i18n::t("PRÊT À JOUER"))
        };
        theme::dot(ui, color);
        ui.label(RichText::new(text).font(theme::bold(12.0)).color(soft));
    });
    ui.label(RichText::new(inst.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| "YOUlauncher".into())).font(theme::bold(40.0)).color(white));
    ui.add_space(6.0);
    if let Some(i) = &inst {
        ui.horizontal(|ui| {
            chip(ui, &format!("Minecraft {}", i.shown_version()));
            chip(ui, crate::i18n::t("Rust natif · sans JVM"));
        });
    }

    // The button, bottom right, and the menu to play another instance.
    let button = Rect::from_min_size(Pos2::new(rect.right() - 300.0, rect.top() + 118.0), Vec2::new(262.0, 66.0));
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(button.min, Pos2::new(button.right(), rect.bottom() - 20.0))).layout(Layout::top_down(Align::Center)));
    match inst.clone() {
        Some(i) => {
            let label = if running { crate::i18n::t("EN JEU") } else if busy { crate::i18n::t("PRÉPARATION…") } else { "▶  JOUER" };
            if theme::primary_button(&mut right, label, button.size(), !running && !busy).clicked() {
                app.launch(i, None);
            }
        }
        None => {
            if theme::primary_button(&mut right, crate::i18n::t("CRÉER UNE INSTANCE"), button.size(), true).clicked() {
                play::open_new(app, None);
            }
        }
    }
    if app.instances.len() > 1 {
        right.add_space(10.0);
        let current = inst.as_ref().map(|i| i.id.clone());
        let mut chosen = current.clone();
        egui::ComboBox::from_id_salt("home-instance")
            .width(240.0)
            .selected_text(RichText::new(crate::i18n::t("Changer d'instance")).color(white))
            .show_ui(&mut right, |ui| {
                for i in &app.instances {
                    ui.selectable_value(&mut chosen, Some(i.id.clone()), format!("{} · {}", i.name, i.shown_version()));
                }
            });
        if chosen != current {
            if let Err(e) = app.core.update_settings(|s| s.last_instance = chosen.clone()) {
                app.report(crate::i18n::t("Réglages"), &e);
            }
        }
    }
}

/// A light pill on the banner.
fn chip(ui: &mut egui::Ui, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
    let size = galley.size() + Vec2::new(20.0, 10.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(8), Color32::from_white_alpha(38), Stroke::new(1.0_f32, Color32::from_white_alpha(60)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
}

/// A section title in small capitals, with a count.
fn section_title(ui: &mut egui::Ui, text: &str, count: Option<usize>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(text.to_uppercase()).font(theme::bold(12.5)).color(MUTED()));
        if let Some(n) = count {
            theme::badge(ui, &n.to_string(), MUTED());
        }
    });
    ui.add_space(6.0);
}

fn quick_access(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        section_title(ui, crate::i18n::t("Accès rapide"), None);
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.link(crate::i18n::t("Toutes les instances")).clicked() {
                app.go(Page::Play);
            }
        });
    });
    if app.instances.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Tes instances apparaîtront ici.")));
        return;
    }
    let card_w = ui.available_width();
    let instances: Vec<_> = app.instances.iter().take(4).cloned().collect();
    for inst in &instances {
        ui.push_id(&inst.id, |ui| play::quick_card(app, ui, inst, card_w));
        ui.add_space(6.0);
    }
}

fn favorite_servers(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        section_title(ui, crate::i18n::t("Serveurs favoris"), None);
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.link(crate::i18n::t("Gérer")).clicked() {
                app.go(Page::Servers);
            }
        });
    });
    let favorites: Vec<_> = app.servers.list.iter().filter(|s| s.favorite).cloned().collect();
    if favorites.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Marque un serveur d'une étoile dans la page Serveurs.")));
        return;
    }
    for s in favorites {
        if !app.statuses.contains_key(&s.id) {
            app.ping_server(s.id);
        }
        theme::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (color, text) = match app.statuses.get(&s.id) {
                    Some(ServerState::Online(st)) => (
                        theme::SUCCESS(),
                        format!("{}/{} joueurs{}", st.online, st.max, st.latency_ms.map(|l| format!(" · {l} ms")).unwrap_or_default()),
                    ),
                    Some(ServerState::Offline(_)) => (theme::DANGER(), crate::i18n::t("Hors ligne").into()),
                    _ => (MUTED(), crate::i18n::t("Vérification…").into()),
                };
                theme::dot(ui, color);
                ui.label(RichText::new(&s.name).font(theme::bold(14.0)));
                ui.label(theme::small(text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let inst = s.instance.as_ref().and_then(|id| app.instance(id).cloned());
                    if ui.add_enabled(inst.is_some(), egui::Button::new("Rejoindre")).on_disabled_hover_text(crate::i18n::t("Choisis une instance pour ce serveur dans la page Serveurs")).clicked() {
                        if let Some(i) = inst {
                            app.launch(i, Some((s.address.clone(), s.port)));
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
    }
}

/// Minecraft news as picture cards, three a row.
fn news(app: &mut App, ui: &mut egui::Ui) {
    let count = app.news.as_ref().and_then(|n| n.as_ref().ok()).map(Vec::len);
    section_title(ui, crate::i18n::t("Actualités Minecraft"), count);
    match app.news.clone() {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(crate::i18n::t("Chargement…")));
            });
        }
        Some(Err(e)) => {
            ui.label(theme::muted(e));
            if ui.button(crate::i18n::t("Réessayer")).clicked() {
                app.news = None;
                app.load_news();
            }
        }
        Some(Ok(entries)) => {
            let gap = 16.0;
            let per_row = 3usize;
            let card_w = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).max(180.0);
            for row in entries.chunks(per_row) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (n, e) in row.iter().enumerate() {
                        ui.push_id(("news", n, &e.title), |ui| news_card(app, ui, e, card_w));
                    }
                });
                ui.add_space(gap);
            }
        }
    }
}

fn news_card(app: &mut App, ui: &mut egui::Ui, e: &youlauncher_core::news::Entry, width: f32) {
    let image_h = width * 0.52;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, image_h + 92.0), egui::Sense::hover());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
    let radius = CornerRadius::same(14);
    let lift = Vec2::new(0.0, -3.0 * hover);
    let card = rect.translate(lift);
    ui.painter().rect_filled(card.translate(Vec2::new(0.0, 4.0)), radius, Color32::from_black_alpha(if theme::is_light() { 14 } else { 50 }));
    ui.painter().rect(card, radius, theme::CARD(), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
    let image = Rect::from_min_size(card.min, Vec2::new(width, image_h));
    let top = CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 };
    let tex = e.image_url().and_then(|u| app.images.get(&app.core, ui.ctx(), &format!("news:{u}"), Source::Url(u.clone()), 512));
    match tex {
        Some(t) => {
            let size = t.size_vec2();
            let scale = (image.width() / size.x).max(image.height() / size.y);
            let shown = size * scale;
            let (uw, uh) = (image.width() / shown.x, image.height() / shown.y);
            let uv = Rect::from_min_max(Pos2::new((1.0 - uw) / 2.0, (1.0 - uh) / 2.0), Pos2::new((1.0 + uw) / 2.0, (1.0 + uh) / 2.0));
            ui.painter().add(egui::epaint::RectShape::filled(image, top, Color32::WHITE).with_texture(t.id(), uv));
        }
        None => {
            theme::gradient_rect(ui.painter(), image, ACCENT().gamma_multiply(0.5), ACCENT2().gamma_multiply(0.5), top);
        }
    }
    let kind = youlauncher_core::manifest::kind_label(&e.kind);
    let tag_color = if e.kind == "release" { ACCENT() } else { theme::WARNING() };
    let galley = ui.painter().layout_no_wrap(kind.to_uppercase(), theme::bold(11.0), Color32::WHITE);
    let tag = Rect::from_min_size(image.min + Vec2::new(10.0, 10.0), galley.size() + Vec2::new(14.0, 8.0));
    ui.painter().rect_filled(tag, CornerRadius::same(6), tag_color);
    ui.painter().galley(tag.center() - galley.size() / 2.0, galley, Color32::WHITE);
    let text_rect = Rect::from_min_max(Pos2::new(card.left() + 14.0, image.bottom() + 12.0), Pos2::new(card.right() - 14.0, card.bottom() - 10.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(text_rect);
    child.add(egui::Label::new(RichText::new(&e.title).font(theme::bold(15.0)).color(TEXT())).wrap().selectable(false));
    child.add(egui::Label::new(theme::small(theme::iso_day(e.day()))).selectable(false));
    resp.on_hover_text(e.short_text.chars().take(300).collect::<String>());
}
