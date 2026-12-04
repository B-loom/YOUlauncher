//! "Accueil": the big PLAY button for the last instance, a banner that can show the player's
//! own picture, quick access, favourite servers and Minecraft news.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::jobs::Resume;

use crate::app::{App, Page, ServerState};
use crate::images::Source;
use crate::pages::play;
use crate::theme::{self, ACCENT, ACCENT2, BORDER, MUTED, TEXT};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    hero(app, ui);
    ui.add_space(16.0);
    stats(app, ui);
    ui.add_space(18.0);

    ui.columns(2, |cols| {
        let (left, right) = cols.split_at_mut(1);
        quick_access(app, &mut left[0]);
        left[0].add_space(16.0);
        favorite_servers(app, &mut left[0]);
        news(app, &mut right[0]);
    });
}

fn last_instance(app: &App) -> Option<youlauncher_core::instance::Instance> {
    let last = app.core.settings().last_instance;
    last.and_then(|id| app.instance(&id).cloned()).or_else(|| app.instances.first().cloned())
}

fn hero(app: &mut App, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 230.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(16);
    painter.rect_filled(rect, radius, Color32::from_rgb(16, 18, 32));
    let background = app.core.settings().home_background;
    let tex = background
        .as_ref()
        .and_then(|p| app.images.get(&app.core, ui.ctx(), &format!("bg:{p}"), Source::File(p.into()), 1600));
    if let Some(t) = tex {
        // Cover-fit the picture.
        let size = t.size_vec2();
        let scale = (rect.width() / size.x).max(rect.height() / size.y);
        let shown = size * scale;
        let uv_w = rect.width() / shown.x;
        let uv_h = rect.height() / shown.y;
        let uv = Rect::from_min_max(Pos2::new((1.0 - uv_w) / 2.0, (1.0 - uv_h) / 2.0), Pos2::new((1.0 + uv_w) / 2.0, (1.0 + uv_h) / 2.0));
        painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(t.id(), uv));
        theme::gradient_rect(&painter, rect, Color32::from_black_alpha(220), Color32::from_black_alpha(40), radius);
    } else {
        // Default scenery: a deep gradient, a perspective grid and two glows.
        theme::gradient_rect(&painter, rect, Color32::from_rgb(28, 18, 64), Color32::from_rgb(6, 40, 66), radius);
        let horizon = rect.top() + rect.height() * 0.62;
        let grid = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(124, 92, 255, 46));
        for i in 0..7 {
            let t = i as f32 / 6.0;
            let y = horizon + (rect.bottom() - horizon) * t * t;
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid);
        }
        let vanish = Pos2::new(rect.center().x + rect.width() * 0.18, horizon);
        for i in -10..=10 {
            let x = vanish.x + i as f32 * rect.width() / 9.0;
            painter.line_segment([vanish, Pos2::new(x, rect.bottom())], grid);
        }
        // A soft glowing sun on the horizon.
        let sun = Pos2::new(rect.right() - 170.0, horizon - 30.0);
        for i in 0..12 {
            let r = 90.0 - i as f32 * 6.0;
            painter.circle_filled(sun, r, ACCENT2.gamma_multiply(0.035 + i as f32 * 0.004));
        }
        painter.circle_filled(sun, 26.0, theme::lerp_color(ACCENT, ACCENT2, 0.5).gamma_multiply(0.85));
    }
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);

    let inner = rect.shrink2(Vec2::new(30.0, 26.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    let name = app.accounts.active().map(|a| a.name.clone());
    ui.label(RichText::new(match &name {
        Some(n) => format!("Bon retour, {n}"),
        None => crate::i18n::t("Bienvenue sur YOUlauncher").into(),
    })
    .font(theme::bold(30.0))
    .color(Color32::WHITE));
    let inst = last_instance(app);
    match &inst {
        Some(i) => ui.label(RichText::new(format!("{}  ·  Minecraft {}  ·  {}", i.name, i.shown_version(), i.loader_label())).size(15.0).color(Color32::from_white_alpha(200))),
        None => ui.label(RichText::new(crate::i18n::t("Crée une instance pour commencer à jouer.")).size(15.0).color(Color32::from_white_alpha(200))),
    };
    ui.add_space(18.0);
    match inst {
        Some(i) => {
            let running = app.core.running_games().iter().any(|g| g.instance_id == i.id);
            let busy = app.core.jobs.is_busy(&Resume::Instance { id: i.id.clone() });
            let label = if running { crate::i18n::t("EN JEU") } else if busy { crate::i18n::t("PRÉPARATION…") } else { "JOUER" };
            if theme::primary_button(&mut ui, label, Vec2::new(230.0, 58.0), !running && !busy).clicked() {
                app.launch(i, None);
            }
        }
        None => {
            if theme::primary_button(&mut ui, crate::i18n::t("CRÉER UNE INSTANCE"), Vec2::new(260.0, 58.0), true).clicked() {
                play::open_new(app, None);
            }
        }
    }
}

fn stat_card(ui: &mut egui::Ui, width: f32, title: &str, value: &str, sub: &str, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 78.0), egui::Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
    ui.painter().rect(rect, 12.0, theme::lerp_color(theme::CARD, theme::CARD_HOVER, hover), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    ui.painter().rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 14.0), Vec2::new(3.0, 50.0)), 2.0, color);
    ui.painter().text(rect.min + Vec2::new(18.0, 12.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(12.0), MUTED);
    ui.painter().text(rect.min + Vec2::new(18.0, 30.0), egui::Align2::LEFT_TOP, value, theme::bold(17.0), TEXT);
    ui.painter().text(rect.min + Vec2::new(18.0, 54.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(12.0), MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn stats(app: &mut App, ui: &mut egui::Ui) {
    let w = (ui.available_width() - 30.0) / 3.0;
    ui.horizontal(|ui| {
        let (value, sub, color) = match app.accounts.active() {
            Some(a) => (a.name.clone(), a.kind_label().to_string(), if a.kind == youlauncher_core::accounts::AccountKind::Microsoft { theme::SUCCESS } else { theme::WARNING }),
            None => (crate::i18n::t("Aucun compte").into(), crate::i18n::t("Ajoute un compte pour jouer").into(), theme::DANGER),
        };
        if stat_card(ui, w, crate::i18n::t("COMPTE ACTIF"), &value, &sub, color).clicked() {
            app.go(Page::Accounts);
        }
        let running = app.core.jobs.running();
        let (value, sub) = if running.is_empty() {
            ("Aucun".to_string(), format!("{} dans l'historique", app.core.jobs.history().len()))
        } else {
            let f = running.iter().map(|j| j.fraction()).sum::<f32>() / running.len() as f32;
            (format!("{} en cours · {:.0} %", running.len(), f * 100.0), running[0].stage())
        };
        if stat_card(ui, w, crate::i18n::t("TÉLÉCHARGEMENTS"), &value, &sub, ACCENT2).clicked() {
            app.go(Page::Downloads);
        }
        let last = last_instance(app);
        let (value, sub) = match (app.core.running_games().first(), &last) {
            (Some(g), _) => (format!("{} en jeu", g.instance_name), format!("depuis {}", theme::duration(g.started.elapsed().as_secs()))),
            (None, Some(i)) => (format!("Minecraft {}", i.shown_version()), format!("{} · joué {}", i.name, theme::ago(i.last_played.unwrap_or(0)))),
            (None, None) => ("—".into(), crate::i18n::t("Aucune partie pour l'instant").into()),
        };
        if stat_card(ui, w, crate::i18n::t("DERNIÈRE VERSION JOUÉE"), &value, &sub, ACCENT).clicked() {
            app.go(Page::Play);
        }
    });
}

fn quick_access(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(theme::section(crate::i18n::t("Accès rapide")));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.link(crate::i18n::t("Toutes les instances")).clicked() {
                app.go(Page::Play);
            }
        });
    });
    ui.add_space(6.0);
    if app.instances.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Tes instances apparaîtront ici.")));
        return;
    }
    let width = ui.available_width();
    let card_w = ((width - 10.0) / 2.0).max(150.0);
    let instances: Vec<_> = app.instances.iter().take(6).cloned().collect();
    for pair in instances.chunks(2) {
        ui.horizontal(|ui| {
            for inst in pair {
                ui.push_id(&inst.id, |ui| play::quick_card(app, ui, inst, card_w));
            }
        });
        ui.add_space(4.0);
    }
}

fn favorite_servers(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(theme::section(crate::i18n::t("Serveurs favoris")));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.link(crate::i18n::t("Gérer")).clicked() {
                app.go(Page::Servers);
            }
        });
    });
    ui.add_space(6.0);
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
                        theme::SUCCESS,
                        format!("{}/{} joueurs{}", st.online, st.max, st.latency_ms.map(|l| format!(" · {l} ms")).unwrap_or_default()),
                    ),
                    Some(ServerState::Offline(_)) => (theme::DANGER, crate::i18n::t("Hors ligne").into()),
                    _ => (MUTED, crate::i18n::t("Vérification…").into()),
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
        ui.add_space(4.0);
    }
}

fn news(app: &mut App, ui: &mut egui::Ui) {
    ui.label(theme::section(crate::i18n::t("Actualités Minecraft")));
    ui.add_space(6.0);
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
            for e in entries {
                theme::card().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(84.0, 84.0), egui::Sense::hover());
                        let tex = e.image_url().and_then(|u| app.images.get(&app.core, ui.ctx(), &format!("news:{u}"), Source::Url(u.clone()), 192));
                        match tex {
                            Some(t) => ui.painter().add(egui::epaint::RectShape::filled(rect, 8.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))),
                            None => ui.painter().add(egui::epaint::RectShape::filled(rect, 8.0, theme::FIELD)),
                        };
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&e.title).font(theme::bold(14.0)));
                            ui.horizontal(|ui| {
                                theme::badge(ui, youlauncher_core::manifest::kind_label(&e.kind), if e.kind == "release" { theme::SUCCESS } else { theme::WARNING });
                                ui.label(theme::small(theme::iso_day(e.day())));
                            });
                            let text: String = e.short_text.chars().take(160).collect();
                            ui.label(RichText::new(text).size(12.5).color(MUTED));
                        });
                    });
                });
                ui.add_space(4.0);
            }
        }
    }
}
