//! The window: top bar, sidebar, the current page, notifications and confirmations. Pages
//! never block: work runs on the engine's runtime and comes back as an [`Action`] applied to
//! the app at the start of the next frame.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::accounts::{self, Accounts, AccountKind};
use youlauncher_core::instance::{self, Instance};
use youlauncher_core::jobs::{Cancelled, Job, Resume};
use youlauncher_core::launch::{self, RunningGame};
use youlauncher_core::manifest::{self, Manifest};
use youlauncher_core::servers::{self, Servers, Status};
use youlauncher_core::{news, Core};

use crate::icons::{self, Icon};
use crate::images::{Images, Source};
use crate::pages;
use crate::theme::{self, ACCENT, BORDER, MUTED, TEXT};

pub type Action = Box<dyn FnOnce(&mut App) + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Play,
    Versions,
    Mods,
    Modpacks,
    Accounts,
    Servers,
    Worlds,
    Downloads,
    Settings,
}

pub const NAV: [(Page, &str, Icon); 10] = [
    (Page::Home, "Accueil", Icon::Home),
    (Page::Play, "Jouer", Icon::Play),
    (Page::Versions, "Versions", Icon::Versions),
    (Page::Mods, "Mods", Icon::Mods),
    (Page::Modpacks, "Modpacks", Icon::Modpacks),
    (Page::Accounts, "Comptes", Icon::Account),
    (Page::Servers, "Serveurs", Icon::Servers),
    (Page::Worlds, "Captures et mondes", Icon::Worlds),
    (Page::Downloads, "Téléchargements", Icon::Download),
    (Page::Settings, "Paramètres", Icon::Settings),
];

impl Page {
    /// The page named on the command line (`--page mods`), by its French label or a short id.
    pub fn from_arg(name: &str) -> Option<Page> {
        let n = name.to_lowercase();
        let ids = ["accueil", "jouer", "versions", "mods", "modpacks", "comptes", "serveurs", "mondes", "telechargements", "parametres"];
        ids.iter().position(|id| *id == n).map(|i| NAV[i].0).or_else(|| NAV.iter().find(|(_, label, _)| label.to_lowercase() == n).map(|(p, _, _)| *p))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Error,
}

pub struct Notice {
    pub level: Level,
    pub text: String,
    pub shown_at: f64,
    pub unix: i64,
}

pub enum ServerState {
    Checking,
    Online(Status),
    Offline(String),
}

pub struct Confirm {
    pub title: String,
    pub text: String,
    pub button: String,
    pub action: Box<dyn FnOnce(&mut App)>,
}

pub struct App {
    pub core: Arc<Core>,
    pub ctx: egui::Context,
    tx: Sender<Action>,
    rx: Receiver<Action>,
    pub page: Page,
    page_since: f64,
    pub images: Images,
    pub notices: Vec<Notice>,
    unread: usize,
    show_notices: bool,
    pub confirm: Option<Confirm>,

    pub instances: Vec<Instance>,
    pub accounts: Accounts,
    pub manifest: Option<Manifest>,
    pub manifest_offline: bool,
    pub manifest_error: Option<String>,
    pub installed_versions: HashSet<String>,
    pub servers: Servers,
    pub statuses: HashMap<u64, ServerState>,
    pub news: Option<Result<Vec<news::Entry>, String>>,
    pub last_game: Option<Arc<RunningGame>>,

    pub play: pages::play::State,
    pub versions: pages::versions::State,
    pub horizon: pages::horizon::State,
    pub mods: pages::mods::State,
    pub modpacks: pages::modpacks::State,
    pub accounts_page: pages::accounts::State,
    pub servers_page: pages::servers::State,
    pub worlds: pages::worlds::State,
    pub settings_page: pages::settings::State,
    /// A newer YOUlauncher on GitHub, shown in a window until downloaded or put off.
    pub update: Option<youlauncher_core::updates::Update>,
    /// The update is downloading.
    update_busy: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, core: Arc<Core>, page: Page) -> App {
        theme::install(&cc.egui_ctx);
        youlauncher_core::i18n::apply(&core.settings().language);
        let (tx, rx) = channel();
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            tx,
            rx,
            page,
            page_since: 0.0,
            images: Images::new(),
            notices: Vec::new(),
            unread: 0,
            show_notices: false,
            confirm: None,
            instances: Vec::new(),
            accounts: Accounts::default(),
            manifest: None,
            manifest_offline: false,
            manifest_error: None,
            installed_versions: HashSet::new(),
            servers: Servers::load(&core),
            statuses: HashMap::new(),
            news: None,
            last_game: None,
            play: Default::default(),
            versions: Default::default(),
            horizon: Default::default(),
            mods: Default::default(),
            modpacks: Default::default(),
            accounts_page: Default::default(),
            servers_page: Default::default(),
            worlds: Default::default(),
            settings_page: Default::default(),
            update: None,
            update_busy: false,
            core,
        };
        app.reload_instances();
        app.reload_accounts();
        app.refresh_installed();
        app.load_manifest();
        app.load_news();
        app.check_update();
        let pending = app.core.jobs.pending().len();
        if pending > 0 {
            app.notify(Level::Info, format!("{pending} installation(s) interrompue(s) : reprends-les dans Téléchargements."));
        }
        app.apply_animation_setting();
        app
    }

    // ---- background work -------------------------------------------------------------

    /// Runs `fut` on the engine and applies `then` to the app with its output.
    pub fn run<T: Send + 'static>(&self, fut: impl Future<Output = T> + Send + 'static, then: impl FnOnce(&mut App, T) + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.core.spawn(async move {
            let value = fut.await;
            let _ = tx.send(Box::new(move |app: &mut App| then(app, value)));
            ctx.request_repaint();
        });
    }

    /// Like [`run`](Self::run), shown on the Downloads page while it works.
    pub fn job<T, F, Fut>(&self, title: impl Into<String>, resume: Option<Resume>, work: F, then: impl FnOnce(&mut App, anyhow::Result<T>) + Send + 'static)
    where
        T: Send + 'static,
        F: FnOnce(Arc<Core>, Arc<Job>) -> Fut + Send + 'static,
        Fut: Future<Output = anyhow::Result<T>> + Send + 'static,
    {
        let core = self.core.clone();
        let job = core.jobs.start(title, resume);
        self.ctx.request_repaint();
        self.run(
            async move {
                let result = work(core.clone(), job.clone()).await;
                core.jobs.finish(&job, &result);
                result
            },
            then,
        );
    }

    pub fn notify(&mut self, level: Level, text: impl Into<String>) {
        let shown_at = self.ctx.input(|i| i.time);
        self.notices.insert(0, Notice { level, text: text.into(), shown_at, unix: youlauncher_core::util::now_unix() });
        self.notices.truncate(50);
        self.unread += 1;
        self.ctx.request_repaint();
    }

    /// Reports a failed operation; a cancellation is not an error.
    pub fn report(&mut self, what: &str, e: &anyhow::Error) {
        if e.downcast_ref::<Cancelled>().is_some() {
            self.notify(Level::Info, format!("{what} : annulé"));
        } else {
            self.notify(Level::Error, format!("{what} : {e:#}"));
        }
    }

    pub fn ask(&mut self, title: impl Into<String>, text: impl Into<String>, button: impl Into<String>, action: impl FnOnce(&mut App) + 'static) {
        self.confirm = Some(Confirm { title: title.into(), text: text.into(), button: button.into(), action: Box::new(action) });
    }

    pub fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_since = self.ctx.input(|i| i.time);
        }
    }

    // ---- shared data -------------------------------------------------------------------

    pub fn reload_instances(&mut self) {
        self.instances = instance::list(&self.core.dirs);
    }
    pub fn reload_accounts(&mut self) {
        self.accounts = Accounts::load(&self.core);
    }
    pub fn refresh_installed(&mut self) {
        self.installed_versions = manifest::installed(&self.core).into_iter().collect();
    }
    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }
    pub fn apply_animation_setting(&self) {
        let on = self.core.settings().animations;
        self.ctx.style_mut(|s| s.animation_time = if on { 0.16 } else { 0.0 });
    }

    pub fn load_manifest(&mut self) {
        self.manifest_error = None;
        let core = self.core.clone();
        self.run(async move { manifest::load(&core).await }, |app, r| match r {
            Ok((m, offline)) => {
                app.manifest = Some(m);
                app.manifest_offline = offline;
            }
            Err(e) => app.manifest_error = Some(format!("{e:#}")),
        });
    }

    pub fn load_news(&mut self) {
        let core = self.core.clone();
        self.run(async move { news::latest(&core, 6).await }, |app, r| app.news = Some(r.map_err(|e| format!("{e:#}"))));
    }

    pub fn ping_server(&mut self, id: u64) {
        let Some(s) = self.servers.list.iter().find(|s| s.id == id) else { return };
        let (host, port) = (s.address.clone(), s.port);
        self.statuses.insert(id, ServerState::Checking);
        self.run(async move { servers::ping(&host, port).await }, move |app, r| {
            // The icon may have changed since the last ping.
            app.images.forget(&format!("server:{id}"));
            let state = match r {
                Ok(s) => ServerState::Online(s),
                Err(e) => ServerState::Offline(format!("{e:#}")),
            };
            app.statuses.insert(id, state);
        });
    }

    /// Prepares and starts an instance with the active account.
    pub fn launch(&mut self, inst: Instance, server: Option<(String, u16)>) {
        // The Rust engines play solo without an account; Java Edition always needs one.
        let account = self.accounts.active().cloned();
        if account.is_none() && !inst.is_native() {
            self.notify(Level::Error, crate::i18n::t("Ajoute ou choisis un compte avant de jouer."));
            self.go(Page::Accounts);
            return;
        }
        if self.core.running_games().iter().any(|g| g.instance_id == inst.id) {
            self.notify(Level::Info, format!("{} est déjà lancé.", inst.name));
            return;
        }
        let resume = Resume::Instance { id: inst.id.clone() };
        if self.core.jobs.is_busy(&resume) {
            self.notify(Level::Info, format!("{} est déjà en préparation.", inst.name));
            self.go(Page::Downloads);
            return;
        }
        let name = inst.name.clone();
        self.job(
            format!("Lancement de {name}"),
            Some(resume),
            move |core, job| async move {
                job.set_stage(crate::i18n::t("Session du compte…"));
                let session = match &account {
                    Some(a) => accounts::session(&core, a).await?,
                    None => accounts::local_session("Joueur"),
                };
                launch::launch(&core, &job, &inst, session, launch::Options { server }).await
            },
            move |app, r| {
                app.reload_accounts();
                app.reload_instances();
                app.refresh_installed();
                pages::horizon::invalidate(app);
                match r {
                    Ok(game) => {
                        app.last_game = Some(game);
                        app.notify(Level::Success, format!("{name} est lancé."));
                        if app.core.settings().minimize_on_launch {
                            app.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    }
                    Err(e) => app.report(&format!("Lancement de {name}"), &e),
                }
            },
        );
    }

    /// Installs (or repairs) everything an instance needs without starting it.
    pub fn install_instance(&mut self, inst: Instance, verify: youlauncher_core::download::Verify) {
        let resume = Resume::Instance { id: inst.id.clone() };
        if self.core.jobs.is_busy(&resume) {
            self.go(Page::Downloads);
            return;
        }
        let name = inst.name.clone();
        let repair = verify == youlauncher_core::download::Verify::Full;
        self.job(
            if repair { format!("Réparation de {name}") } else { format!("Installation de {name}") },
            Some(resume),
            {
                let microsoft = self.accounts.active().is_some_and(|a| a.kind == AccountKind::Microsoft);
                move |core, job| async move {
                    if inst.is_multi() {
                        return youlauncher_core::multi::prepare(&core, &job, verify).await.map(|_| ());
                    }
                    if inst.is_rust189() {
                        return youlauncher_core::rust189::prepare(&core, &job, verify).await.map(|_| ());
                    }
                    if inst.is_rustcraft() {
                        return youlauncher_core::rustcraft::prepare(&core, &job, verify).await.map(|_| ());
                    }
                    if inst.is_pomme() {
                        return youlauncher_core::pomme::prepare(&core, &job, &inst.minecraft, verify).await.map(|_| ());
                    }
                    match inst.horizon_build() {
                        // Horizon: its resources, prepared once from the player's Minecraft.
                        Some(id) => {
                            let build = youlauncher_core::horizon::load(&core, id)?;
                            youlauncher_core::horizon::prepare(&core, &job, &build, microsoft).await.map(|_| ())
                        }
                        None => youlauncher_core::install::prepare(&core, &job, &inst, verify).await.map(|_| ()),
                    }
                }
            },
            move |app, r| {
                app.refresh_installed();
                pages::horizon::invalidate(app);
                match r {
                    Ok(()) => app.notify(Level::Success, format!("{name} est prêt.")),
                    Err(e) => app.report(&format!("Installation de {name}"), &e),
                }
            },
        );
    }

    // ---- frame -------------------------------------------------------------------------

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top")
            .exact_height(56.0)
            .frame(egui::Frame::new().fill(theme::SIDEBAR).inner_margin(Margin::symmetric(18, 0)).stroke(Stroke::new(1.0_f32, BORDER)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    logo(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.account_chip(ui);
                        ui.add_space(6.0);
                        self.bell(ui);
                        self.downloads_indicator(ui);
                        ui.add_space(6.0);
                        theme::badge(ui, &format!("v{}", youlauncher_core::VERSION), MUTED).on_hover_text(
                            crate::i18n::t("Version de YOUlauncher. Une nouvelle version est proposée au démarrage dès qu'elle sort sur GitHub."),
                        );
                    });
                });
            });
    }

    fn account_chip(&mut self, ui: &mut egui::Ui) {
        let account = self.accounts.active().cloned();
        let label = account.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| crate::i18n::t("Aucun compte").into());
        let sub = account.as_ref().map(|a| match a.kind {
            AccountKind::Microsoft => "Microsoft",
            AccountKind::Offline => crate::i18n::t("Hors ligne"),
        });
        let galley = ui.painter().layout_no_wrap(label.clone(), theme::bold(14.0), TEXT);
        let width = galley.size().x.max(70.0) + 64.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 40.0), egui::Sense::click());
        let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
        ui.painter().rect(rect, 20.0, theme::lerp_color(theme::CARD, theme::CARD_HOVER, hover), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let head = Rect::from_center_size(Pos2::new(rect.left() + 22.0, rect.center().y), Vec2::splat(28.0));
        self.paint_head(ui, head, account.as_ref());
        ui.painter().galley(Pos2::new(rect.left() + 44.0, rect.top() + 4.0), galley, TEXT);
        if let Some(sub) = sub {
            let color = if sub == "Microsoft" { theme::SUCCESS } else { theme::WARNING };
            ui.painter().text(Pos2::new(rect.left() + 44.0, rect.bottom() - 6.0), egui::Align2::LEFT_BOTTOM, sub, egui::FontId::proportional(11.5), color);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.go(Page::Accounts);
        }
    }

    /// The account's skin face, or its initial on an accent square.
    pub fn paint_head(&mut self, ui: &egui::Ui, rect: Rect, account: Option<&accounts::Account>) {
        let tex = account
            .and_then(|a| a.skin_url.clone())
            .and_then(|url| self.images.get(&self.core, ui.ctx(), &format!("face:{url}"), Source::SkinFace(url.clone()), 64));
        match tex {
            Some(t) => {
                ui.painter().image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                theme::gradient_rect(ui.painter(), rect, ACCENT, theme::ACCENT2, CornerRadius::same(6));
                let initial = account.and_then(|a| a.name.chars().next()).unwrap_or('?').to_uppercase().to_string();
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(rect.height() * 0.5), Color32::WHITE);
            }
        }
    }

    fn bell(&mut self, ui: &mut egui::Ui) {
        let resp = icons::button(ui, Icon::Bell, "Notifications");
        if self.unread > 0 {
            let c = resp.rect.right_top() + Vec2::new(-8.0, 8.0);
            ui.painter().circle_filled(c, 7.5, theme::DANGER);
            let n = self.unread.min(9).to_string();
            ui.painter().text(c, egui::Align2::CENTER_CENTER, n, egui::FontId::proportional(10.0), Color32::WHITE);
        }
        if resp.clicked() {
            self.show_notices = !self.show_notices;
            self.unread = 0;
        }
        if self.show_notices {
            let pos = resp.rect.left_bottom() + Vec2::new(-300.0, 8.0);
            let mut close = false;
            egui::Area::new(egui::Id::new("notices")).fixed_pos(pos).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(320.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::section("Notifications"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(crate::i18n::t("Fermer")).clicked() {
                                close = true;
                            }
                            if !self.notices.is_empty() && ui.small_button("Effacer").clicked() {
                                self.notices.clear();
                            }
                        });
                    });
                    ui.separator();
                    if self.notices.is_empty() {
                        ui.label(theme::muted(crate::i18n::t("Rien de nouveau.")));
                    }
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for n in &self.notices {
                            ui.horizontal_top(|ui| {
                                theme::dot(ui, level_color(n.level));
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&n.text).size(13.5));
                                    ui.label(theme::small(theme::ago(n.unix)));
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
            if close {
                self.show_notices = false;
            }
        }
    }

    fn downloads_indicator(&mut self, ui: &mut egui::Ui) {
        let running = self.core.jobs.running();
        if running.is_empty() {
            return;
        }
        let f = running.iter().map(|j| j.fraction()).sum::<f32>() / running.len() as f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(150.0, 36.0), egui::Sense::click());
        ui.painter().rect(rect, 10.0, theme::CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)), Icon::Download, theme::ACCENT2);
        ui.painter().text(
            Pos2::new(rect.left() + 34.0, rect.top() + 9.0),
            egui::Align2::LEFT_TOP,
            format!("{} en cours · {:.0} %", running.len(), f * 100.0),
            egui::FontId::proportional(12.0),
            TEXT,
        );
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 34.0, rect.bottom() - 11.0), Vec2::new(rect.width() - 46.0, 4.0));
        ui.painter().rect_filled(bar, 2.0, Color32::from_rgb(32, 37, 52));
        theme::gradient_rect(ui.painter(), Rect::from_min_size(bar.min, Vec2::new(bar.width() * f.clamp(0.02, 1.0), bar.height())), ACCENT, theme::ACCENT2, CornerRadius::same(2));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.go(Page::Downloads);
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(232.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SIDEBAR).inner_margin(Margin { left: 12, right: 12, top: 16, bottom: 12 }).stroke(Stroke::new(1.0_f32, BORDER)))
            .show(ctx, |ui| {
                let item_h = 42.0;
                let top = ui.cursor().top();
                let selected = NAV.iter().position(|(p, _, _)| *p == self.page).unwrap_or(0) as f32;
                let y = ui.ctx().animate_value_with_time(egui::Id::new("nav-highlight"), top + selected * (item_h + 4.0 + ui.spacing().item_spacing.y), ui.style().animation_time * 1.4);
                let width = ui.available_width();
                let highlight = Rect::from_min_size(Pos2::new(ui.cursor().left(), y), Vec2::new(width, item_h));
                ui.painter().rect_filled(highlight, 10.0, ACCENT.linear_multiply(0.16));
                theme::gradient_rect(ui.painter(), Rect::from_min_size(highlight.min + Vec2::new(0.0, 9.0), Vec2::new(3.0, item_h - 18.0)), ACCENT, theme::ACCENT2, CornerRadius::same(2));
                for (page, label, icon) in NAV {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, item_h), egui::Sense::click());
                    let active = page == self.page;
                    let hover = ui.ctx().animate_bool(resp.id, resp.hovered() && !active);
                    if hover > 0.0 {
                        ui.painter().rect_filled(rect, 10.0, Color32::from_white_alpha((8.0 * hover) as u8));
                    }
                    let color = if active { Color32::WHITE } else { theme::lerp_color(MUTED, TEXT, hover) };
                    icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(18.0)), icon, if active { theme::ACCENT2 } else { color });
                    let font = if active { theme::bold(14.5) } else { egui::FontId::proportional(14.5) };
                    ui.painter().text(Pos2::new(rect.left() + 46.0, rect.center().y), egui::Align2::LEFT_CENTER, crate::i18n::t(label), font, color);
                    if page == Page::Downloads {
                        let n = self.core.jobs.running().len();
                        if n > 0 {
                            let c = Pos2::new(rect.right() - 18.0, rect.center().y);
                            ui.painter().circle_filled(c, 9.0, ACCENT);
                            ui.painter().text(c, egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
                        }
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.go(page);
                    }
                    ui.add_space(4.0);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if let Some(game) = self.core.running_games().first() {
                        theme::card().inner_margin(Margin::same(10)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                theme::dot(ui, theme::SUCCESS);
                                ui.label(RichText::new(format!("{} en jeu", game.instance_name)).size(13.0));
                            });
                            ui.label(theme::small(format!("depuis {}", theme::duration(game.started.elapsed().as_secs()))));
                        });
                    }
                });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        if !self.core.settings().notifications {
            return;
        }
        let now = ctx.input(|i| i.time);
        let live: Vec<&Notice> = self.notices.iter().filter(|n| now - n.shown_at < 6.0).take(3).collect();
        if live.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        egui::Area::new(egui::Id::new("toasts")).anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            for n in live {
                let age = (now - n.shown_at) as f32;
                let alpha = (age / 0.2).min(1.0).min((6.0 - age) / 0.4).clamp(0.0, 1.0);
                ui.set_opacity(alpha);
                theme::card().stroke(Stroke::new(1.0_f32, level_color(n.level).linear_multiply(0.6))).show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.horizontal_top(|ui| {
                        theme::dot(ui, level_color(n.level));
                        ui.label(RichText::new(&n.text).size(13.5));
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    /// `fr` or `en`, as the interface's language is now.
    pub fn tr<'a>(&self, fr: &'a str, en: &'a str) -> &'a str {
        youlauncher_core::i18n::pick(fr, en)
    }

    /// Asks GitHub for a newer release, once at start; offline or failing, nothing is shown.
    pub fn check_update(&mut self) {
        let core = self.core.clone();
        self.run(async move { youlauncher_core::updates::check(&core).await }, |app, r| {
            if let Ok(Some(update)) = r {
                app.update = Some(update);
            }
        });
    }

    /// "A new version is available": download it (the portable zip beside this copy, or the
    /// installer), see its page, or later.
    fn update_dialog(&mut self, ctx: &egui::Context) {
        let Some(update) = self.update.clone() else { return };
        let mut later = false;
        let mut download = false;
        egui::Modal::new(egui::Id::new("update")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(theme::section(self.tr("Nouvelle version disponible", "New version available")));
            ui.add_space(6.0);
            ui.label(format!("YOUlauncher {} → {}", youlauncher_core::VERSION, update.version));
            if !update.notes.trim().is_empty() {
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.label(theme::small(update.notes.trim()));
                });
            }
            ui.add_space(12.0);
            if self.update_busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.tr("Téléchargement… (suivi dans Téléchargements)", crate::i18n::t("Downloading… (see Downloads)")));
                });
                return;
            }
            ui.horizontal(|ui| {
                let label = if update.file.is_some() {
                    self.tr("Télécharger et installer", "Download and install")
                } else {
                    self.tr("Ouvrir la page de téléchargement", "Open the download page")
                };
                if ui.add(egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(ACCENT)).clicked() {
                    download = true;
                }
                if ui.button(self.tr("Plus tard", "Later")).clicked() {
                    later = true;
                }
            });
        });
        if later {
            self.update = None;
        }
        if download {
            if update.file.is_none() {
                let _ = open::that_detached(&update.page);
                self.update = None;
                return;
            }
            self.update_busy = true;
            let title = format!("YOUlauncher {}", update.version);
            let ctx = ctx.clone();
            self.job(title, None, move |core, job| async move { youlauncher_core::updates::download(&core, &job, &update).await }, move |app, r| {
                app.update_busy = false;
                match r.and_then(|program| youlauncher_core::updates::start(&program)) {
                    // The new copy (or the installer) runs: this one closes.
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => {
                        app.update = None;
                        app.report(crate::i18n::t("Mise à jour"), &e);
                    }
                }
            });
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let (title, text, button) = (c.title.clone(), c.text.clone(), c.button.clone());
        let mut decision = None;
        egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(theme::section(&title));
            ui.add_space(6.0);
            ui.label(theme::muted(&text));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(&button).color(Color32::WHITE)).fill(theme::DANGER)).clicked() {
                    decision = Some(true);
                }
                if ui.button(crate::i18n::t("Annuler")).clicked() {
                    decision = Some(false);
                }
            });
        });
        match decision {
            Some(true) => {
                if let Some(c) = self.confirm.take() {
                    (c.action)(self);
                }
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }
}

pub fn level_color(level: Level) -> Color32 {
    match level {
        Level::Info => theme::ACCENT2,
        Level::Success => theme::SUCCESS,
        Level::Error => theme::DANGER,
    }
}

fn logo(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
    // A faceted "Y" mark: two blades meeting over a stem, in the accent gradient.
    theme::gradient_rect(ui.painter(), rect, ACCENT, theme::ACCENT2, CornerRadius::same(8));
    let c = rect.center();
    let s = Stroke::new(3.0_f32, Color32::WHITE);
    ui.painter().line_segment([c + Vec2::new(-7.0, -8.0), c + Vec2::new(0.0, 0.0)], s);
    ui.painter().line_segment([c + Vec2::new(7.0, -8.0), c + Vec2::new(0.0, 0.0)], s);
    ui.painter().line_segment([c, c + Vec2::new(0.0, 9.0)], s);
    ui.add_space(4.0);
    ui.label(RichText::new("YOU").font(theme::bold(20.0)).color(Color32::WHITE));
    ui.add_space(-8.0);
    ui.label(RichText::new("launcher").font(egui::FontId::proportional(20.0)).color(theme::ACCENT2));
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(action) = self.rx.try_recv() {
            action(self);
        }
        self.images.poll(ctx);
        // Repaint on a timer only while something moves; otherwise egui sleeps until input.
        if !self.core.jobs.running().is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        } else if !self.core.running_games().is_empty() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        self.top_bar(ctx);
        self.sidebar(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 28, right: 20, top: 22, bottom: 12 }))
            .show(ctx, |ui| {
                let t = ((ctx.input(|i| i.time) - self.page_since) as f32 / ui.style().animation_time.max(0.001) / 1.4).clamp(0.0, 1.0);
                if t < 1.0 {
                    ctx.request_repaint();
                }
                ui.set_opacity(0.25 + 0.75 * t);
                ui.add_space((1.0 - t) * 10.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(self.page).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 8.0);
                    match self.page {
                        Page::Home => pages::home::show(self, ui),
                        Page::Play => pages::play::show(self, ui),
                        Page::Versions => pages::versions::show(self, ui),
                        Page::Mods => pages::mods::show(self, ui),
                        Page::Modpacks => pages::modpacks::show(self, ui),
                        Page::Accounts => pages::accounts::show(self, ui),
                        Page::Servers => pages::servers::show(self, ui),
                        Page::Worlds => pages::worlds::show(self, ui),
                        Page::Downloads => pages::downloads::show(self, ui),
                        Page::Settings => pages::settings::show(self, ui),
                    }
                    ui.add_space(24.0);
                });
            });
        pages::play::dialogs(self, ctx);
        self.toasts(ctx);
        self.confirm_dialog(ctx);
        self.update_dialog(ctx);
    }
}

/// A page title with an optional subtitle.
pub fn header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(theme::title(title));
    if !subtitle.is_empty() {
        ui.label(theme::muted(subtitle));
    }
    ui.add_space(14.0);
}
