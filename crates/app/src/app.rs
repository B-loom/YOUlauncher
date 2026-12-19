//! The window: the icon rail, the current page, notifications and confirmations. Pages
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
    Accounts,
    Servers,
    Worlds,
    Downloads,
    Settings,
}

/// The rail's pages, top to bottom. The account and the settings sit at its bottom.
pub const NAV: [(Page, &str, Icon); 7] = [
    (Page::Home, "Accueil", Icon::Home),
    (Page::Play, "Jouer", Icon::Play),
    (Page::Versions, "Versions officielles", Icon::Versions),
    (Page::Mods, "Mods", Icon::Mods),
    (Page::Servers, "Serveurs", Icon::Servers),
    (Page::Worlds, "Captures et mondes", Icon::Worlds),
    (Page::Downloads, "Téléchargements", Icon::Download),
];

/// The rail's width.
const RAIL: f32 = 78.0;

impl Page {
    /// The page named on the command line (`--page mods`), by a short id or its French label.
    pub fn from_arg(name: &str) -> Option<Page> {
        let n = name.to_lowercase();
        let ids = [
            ("accueil", Page::Home),
            ("jouer", Page::Play),
            ("versions", Page::Versions),
            ("mods", Page::Mods),
            ("comptes", Page::Accounts),
            ("serveurs", Page::Servers),
            ("mondes", Page::Worlds),
            ("telechargements", Page::Downloads),
            ("parametres", Page::Settings),
        ];
        ids.iter().find(|(id, _)| *id == n).map(|(_, p)| *p).or_else(|| NAV.iter().find(|(_, label, _)| label.to_lowercase() == n).map(|(p, _, _)| *p))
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
    pub setup: Option<pages::setup::State>,
    /// The tutorial window (`pages::tutorial`), after the setup.
    pub tutorial: Option<pages::tutorial::State>,
    /// This version's news, shown once after an update (`pages::changelog`).
    pub changelog: Option<pages::changelog::State>,
    pub horizon: pages::horizon::State,
    pub mods: pages::mods::State,
    pub accounts_page: pages::accounts::State,
    pub servers_page: pages::servers::State,
    pub worlds: pages::worlds::State,
    pub settings_page: pages::settings::State,
    /// A newer YOUlauncher on GitHub, shown in a window until downloaded or put off.
    pub update: Option<youlauncher_core::updates::Update>,
    /// The update is downloading.
    update_busy: bool,
    /// The logo, in the rail.
    logo: egui::TextureHandle,
    /// "Preparing the Rust engine takes a while" is shown for this instance's install.
    pub long_install: Option<String>,
    /// A running job's progress text and when it last changed: 30 s without a change, the
    /// "nothing is frozen" note (`stall_note`).
    stall: Option<(String, f64)>,
    /// The bundled engine is being installed (`install_bundled_engine`).
    pub engine_installing: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, core: Arc<Core>, page: Page) -> App {
        theme::install(&cc.egui_ctx, core.settings().light_theme);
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
            setup: None,
            tutorial: None,
            changelog: None,
            horizon: Default::default(),
            mods: Default::default(),
            accounts_page: Default::default(),
            servers_page: Default::default(),
            worlds: Default::default(),
            settings_page: Default::default(),
            update: None,
            update_busy: false,
            logo: load_logo(&cc.egui_ctx),
            long_install: None,
            stall: None,
            engine_installing: false,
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
        if !app.core.settings().setup_done {
            app.setup = Some(pages::setup::State::new(&app.core));
        } else if !app.core.settings().tutorial_done {
            app.tutorial = Some(pages::tutorial::State::default());
        }
        pages::changelog::at_start(&mut app);
        app.install_bundled_engine();
        app
    }

    /// Installs the engine shipped beside the executable (`horizon::install_bundled`), so the
    /// Rust 26.3 engine is there for everyone without importing it by hand.
    fn install_bundled_engine(&mut self) {
        self.engine_installing = true;
        let core = self.core.clone();
        self.run(
            async move { tokio::task::spawn_blocking(move || youlauncher_core::horizon::install_bundled(&core)).await },
            |app, r| {
                app.engine_installing = false;
                match r {
                    Ok(Ok(Some(build))) => {
                        app.reload_instances();
                        app.notify(Level::Success, format!("{} {}", build.label(), crate::i18n::t("installé.")));
                        app.sync_official_launcher();
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(e)) => app.report(crate::i18n::t("Moteur Rust"), &e),
                    Err(e) => app.notify(Level::Error, format!("Moteur Rust : {e}")),
                }
            },
        );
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
    /// The logo's texture.
    pub fn logo_texture(&self) -> egui::TextureHandle {
        self.logo.clone()
    }

    /// Adds or refreshes "YOUlauncher Rust 26.3" in the official launcher when the settings ask
    /// for it (`Settings::horizon_in_official`), for the last Rust 26.3 instance played (one made
    /// for 26.3 servers). Nothing happens until such an instance is ready.
    pub fn sync_official_launcher(&mut self) {
        if !self.core.settings().horizon_in_official {
            return;
        }
        let last = self.core.settings().last_instance;
        let pick = |i: &&Instance| i.horizon_build().is_some() && i.servers.is_none();
        let Some(inst) = last.and_then(|id| self.instance(&id).filter(pick).cloned()).or_else(|| self.instances.iter().find(pick).cloned()) else {
            return;
        };
        let core = self.core.clone();
        self.run(
            async move { tokio::task::spawn_blocking(move || youlauncher_core::horizon::add_to_official_launcher(&core, &inst)).await },
            |app, r| {
                if let Ok(Ok(_)) = r {
                    app.notify(Level::Info, crate::i18n::t("« YOUlauncher Rust 26.3 » est à jour dans le launcher officiel."));
                }
            },
        );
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
        if self.update.as_ref().is_some_and(|u| u.required) {
            self.notify(Level::Error, crate::i18n::t("Mise à jour obligatoire : installe-la avant de jouer."));
            return;
        }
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
        // A first launch prepares the Rust engine's resources: say it takes long.
        let unprepared = inst
            .horizon_build()
            .and_then(|id| youlauncher_core::horizon::load(&self.core, id).ok())
            .is_some_and(|build| !youlauncher_core::horizon::resources_dir(&self.core, &build).join("assets").is_dir());
        if unprepared {
            self.long_install = Some(name.clone());
        }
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
        if inst.horizon_build().is_some() {
            self.long_install = Some(name.clone());
        }
        self.job(
            if repair { format!("Réparation de {name}") } else { format!("Installation de {name}") },
            Some(resume),
            {
                let microsoft = self.accounts.active().is_some_and(|a| a.kind == AccountKind::Microsoft);
                move |core, job| async move {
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
                    Ok(()) => {
                        app.notify(Level::Success, format!("{name} est prêt."));
                        app.sync_official_launcher();
                    }
                    Err(e) => app.report(&format!("Installation de {name}"), &e),
                }
            },
        );
    }

    // ---- frame -------------------------------------------------------------------------

    /// The window's own title bar (the system's is off, main.rs `with_decorations(false)`): the
    /// logo and name, a strip to drag the window by (double click: maximize), the minimize,
    /// maximize and close buttons; and the window's edges, which resize it.
    fn title_bar(&mut self, ctx: &egui::Context) {
        const HEIGHT: f32 = 32.0;
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if !maximized {
            resize_edges(ctx);
        }
        egui::TopBottomPanel::top("title_bar")
            .exact_height(HEIGHT)
            .frame(egui::Frame::new().fill(theme::SIDEBAR()).stroke(Stroke::new(1.0_f32, BORDER())))
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                // The strip under everything else: what no button takes moves the window.
                let drag = ui.interact(bar, egui::Id::new("title_bar_drag"), egui::Sense::click_and_drag());
                if drag.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                } else if drag.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                let logo = self.logo.clone();
                let icon = Rect::from_center_size(Pos2::new(bar.left() + 20.0, bar.center().y), Vec2::splat(18.0));
                ui.painter().image(logo.id(), icon, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                ui.painter().text(
                    Pos2::new(icon.right() + 8.0, bar.center().y),
                    egui::Align2::LEFT_CENTER,
                    "YOUlauncher",
                    egui::FontId::proportional(13.0),
                    theme::MUTED(),
                );
                // Right to left: close, maximize or restore, minimize.
                let mut right = bar.right();
                let mut button = |ui: &mut egui::Ui, glyph: Glyph, close: bool| {
                    let rect = Rect::from_min_max(Pos2::new(right - 46.0, bar.top()), Pos2::new(right, bar.bottom()));
                    right -= 46.0;
                    let resp = ui.interact(rect, egui::Id::new(("title_button", glyph as u8)), egui::Sense::click());
                    if resp.hovered() {
                        let fill = if close { Color32::from_rgb(0xE8, 0x11, 0x23) } else { theme::BORDER() };
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
                    }
                    let color = if resp.hovered() && close { Color32::WHITE } else { theme::TEXT() };
                    draw_glyph(ui.painter(), rect.center(), glyph, color);
                    resp.clicked()
                };
                if button(ui, Glyph::Close, true) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if button(ui, if maximized { Glyph::Restore } else { Glyph::Maximize }, false) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                if button(ui, Glyph::Minimize, false) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            });
    }

    /// The narrow bar on the left: the logo, one icon per page (its name on hover), and at the
    /// bottom the downloads, notifications, settings and the account.
    fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(RAIL)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SIDEBAR()).inner_margin(Margin { left: 0, right: 0, top: 14, bottom: 14 }).stroke(Stroke::new(1.0_f32, BORDER())))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let logo = self.logo.clone();
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::click());
                    ui.painter().image(logo.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    if resp.on_hover_text(format!("YOUlauncher {}", youlauncher_core::VERSION)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.go(Page::Home);
                    }
                    ui.add_space(10.0);
                    let (line, _) = ui.allocate_exact_size(Vec2::new(36.0, 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(line, 0.0, BORDER());
                    ui.add_space(10.0);
                    let playing = !self.core.running_games().is_empty();
                    for (page, label, icon) in NAV {
                        let badge = match page {
                            Page::Downloads => Some(self.core.jobs.running().len()).filter(|n| *n > 0).map(|n| (n.to_string(), ACCENT())),
                            Page::Play if playing => Some((String::new(), theme::SUCCESS())),
                            _ => None,
                        };
                        if self.rail_item(ui, icon, crate::i18n::t(label), page == self.page, badge).clicked() {
                            self.go(page);
                        }
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    let account = self.accounts.active().cloned();
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
                    let head = rect.shrink(2.0);
                    self.paint_head(ui, head, account.as_ref());
                    if self.page == Page::Accounts {
                        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(2.0_f32, ACCENT()), StrokeKind::Inside);
                    }
                    let status = match account.as_ref().map(|a| a.kind) {
                        Some(AccountKind::Microsoft) => theme::SUCCESS(),
                        Some(AccountKind::Offline) => theme::WARNING(),
                        None => MUTED(),
                    };
                    ui.painter().circle_filled(rect.right_bottom() - Vec2::splat(3.0), 6.0, theme::SIDEBAR());
                    ui.painter().circle_filled(rect.right_bottom() - Vec2::splat(3.0), 4.0, status);
                    let tip = account.as_ref().map(|a| format!("{} · {}", a.name, a.kind_label())).unwrap_or_else(|| crate::i18n::t("Aucun compte : ajoute-en un").into());
                    if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.go(Page::Accounts);
                    }
                    ui.add_space(8.0);
                    if self.rail_item(ui, Icon::Settings, crate::i18n::t("Paramètres"), self.page == Page::Settings, None).clicked() {
                        self.go(Page::Settings);
                    }
                    let unread = Some(self.unread).filter(|n| *n > 0).map(|n| (n.min(9).to_string(), theme::DANGER()));
                    let bell = self.rail_item(ui, Icon::Bell, "Notifications", self.show_notices, unread);
                    if bell.clicked() {
                        self.show_notices = !self.show_notices;
                        self.unread = 0;
                    }
                    self.notices_popup(ui, bell.rect);
                });
            });
    }

    /// One icon of the rail: a rounded square, filled with the accent when its page is open.
    fn rail_item(&self, ui: &mut egui::Ui, icon: Icon, label: &str, active: bool, badge: Option<(String, Color32)>) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(RAIL, 52.0), egui::Sense::click());
        let square = Rect::from_center_size(rect.center(), Vec2::splat(44.0));
        let hover = ui.ctx().animate_bool(resp.id, resp.hovered() && !active);
        let on = ui.ctx().animate_bool(resp.id.with("on"), active);
        if on > 0.0 {
            ui.painter().rect_filled(square, CornerRadius::same(12), ACCENT().gamma_multiply(0.16 * on));
            let bar = Rect::from_min_size(Pos2::new(rect.left(), square.top() + 10.0), Vec2::new(3.0, square.height() - 20.0));
            theme::gradient_rect(ui.painter(), bar, ACCENT(), theme::ACCENT2(), CornerRadius::same(2));
        }
        if hover > 0.0 {
            ui.painter().rect_filled(square, CornerRadius::same(12), theme::veil((10.0 * hover) as u8));
        }
        let color = if active { ACCENT() } else { theme::lerp_color(MUTED(), TEXT(), hover) };
        icons::paint(ui.painter(), Rect::from_center_size(square.center(), Vec2::splat(21.0)), icon, color);
        if let Some((text, color)) = badge {
            let c = square.right_top() + Vec2::new(-6.0, 7.0);
            if text.is_empty() {
                ui.painter().circle_filled(c, 5.0, color);
            } else {
                ui.painter().circle_filled(c, 8.0, color);
                ui.painter().text(c, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(10.0), Color32::WHITE);
            }
        }
        resp.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// The account's skin face (a Microsoft account's, an offline profile's own skin, else the
    /// skin of the Minecraft account of that name), or its initial on an accent square.
    pub fn paint_head(&mut self, ui: &egui::Ui, rect: Rect, account: Option<&accounts::Account>) {
        let source = account.and_then(|a| {
            if let Some(url) = &a.skin_url {
                return Some((format!("face:{url}"), Source::SkinFace(url.clone())));
            }
            let own = accounts::skin_path(&self.core, &a.uuid);
            if own.is_file() {
                return Some((format!("face-file:{}", a.uuid), Source::SkinFaceFile(own)));
            }
            accounts::valid_name(&a.name).then(|| (format!("face-name:{}", a.name), Source::SkinFaceOfName(a.name.clone())))
        });
        let tex = source.and_then(|(key, source)| self.images.get(&self.core, ui.ctx(), &key, source, 64));
        match tex {
            Some(t) => {
                ui.painter().image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                theme::gradient_rect(ui.painter(), rect, ACCENT(), theme::ACCENT2(), CornerRadius::same(8));
                let initial = account.and_then(|a| a.name.chars().next()).unwrap_or('?').to_uppercase().to_string();
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(rect.height() * 0.5), Color32::WHITE);
            }
        }
    }

    /// The notifications, beside the bell.
    fn notices_popup(&mut self, ui: &mut egui::Ui, bell: Rect) {
        if !self.show_notices {
            return;
        }
        let pos = Pos2::new(bell.right() + 10.0, (bell.bottom() - 420.0).max(10.0));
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
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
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

    /// While something downloads: a thin bar along the top of the page, with what it is.
    fn downloads_strip(&mut self, ui: &mut egui::Ui) {
        let running = self.core.jobs.running();
        if running.is_empty() {
            return;
        }
        let f = running.iter().map(|j| j.fraction()).sum::<f32>() / running.len() as f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::click());
        ui.painter().rect(rect, 10.0, theme::CARD(), Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), Vec2::splat(16.0)), Icon::Download, theme::ACCENT2());
        ui.painter().text(
            Pos2::new(rect.left() + 38.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{} · {:.0} %  —  {}", running[0].title, f * 100.0, running[0].stage()),
            egui::FontId::proportional(12.5),
            TEXT(),
        );
        let bar = Rect::from_min_size(Pos2::new(rect.right() - 220.0, rect.center().y - 3.0), Vec2::new(200.0, 6.0));
        ui.painter().rect_filled(bar, 3.0, theme::TRACK());
        theme::gradient_rect(ui.painter(), Rect::from_min_size(bar.min, Vec2::new(bar.width() * f.clamp(0.02, 1.0), bar.height())), ACCENT(), theme::ACCENT2(), CornerRadius::same(3));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.go(Page::Downloads);
        }
        ui.add_space(12.0);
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
            if update.required {
                ui.add_space(4.0);
                ui.label(RichText::new(self.tr("Mise à jour obligatoire : installe-la avant de jouer.", "Required update: install it before playing.")).color(theme::WARNING()).strong());
            }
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
                if ui.add(egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(ACCENT())).clicked() {
                    download = true;
                }
                // A required update has no "later": the launcher plays only once it is installed.
                if !update.required && ui.button(self.tr("Plus tard", "Later")).clicked() {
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
                        // A required one stays, to try again.
                        if !app.update.as_ref().is_some_and(|u| u.required) {
                            app.update = None;
                        }
                        app.report(crate::i18n::t("Mise à jour"), &e);
                    }
                }
            });
        }
    }

    /// "The Rust engine takes a long time to install": shown at each install of a Rust 26.3
    /// instance, while it lasts, so a long wait is not taken for a freeze.
    /// While a job's progress stays still for 30 s (the Rust engine preparing Minecraft's
    /// resources, the first launch: tens of thousands of files), a small note in the corner says
    /// it is not frozen.
    fn stall_note(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(job) = self.core.jobs.running().into_iter().next() else {
            self.stall = None;
            return;
        };
        let state = format!("{}|{}|{:.4}", job.title, job.stage(), job.fraction());
        let since = match &self.stall {
            Some((last, since)) if *last == state => *since,
            _ => {
                self.stall = Some((state, now));
                now
            }
        };
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        if now - since < 30.0 {
            return;
        }
        egui::Window::new("stall-note")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(100.0, -20.0))
            .fixed_size(Vec2::new(380.0, 0.0))
            .frame(egui::Frame::window(&ctx.style()).stroke(egui::Stroke::new(1.5, ACCENT())).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(crate::i18n::t("Pas d'inquiétude, rien n'est bloqué")).strong());
                });
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::muted(crate::i18n::t(
                    "Si ça a l'air figé, c'est normal : YOUlauncher prépare les ressources de Minecraft à partir de ton jeu officiel (des dizaines de milliers de fichiers, une seule fois). Laisse-le finir sans le fermer.",
                ))).wrap());
            });
    }

    fn long_install_dialog(&mut self, ctx: &egui::Context) {
        let Some(name) = self.long_install.clone() else { return };
        let busy = self.instances.iter().find(|i| i.name == name).is_some_and(|i| self.core.jobs.is_busy(&Resume::Instance { id: i.id.clone() }));
        let mut close = false;
        egui::Modal::new(egui::Id::new("long-install")).show(ctx, |ui| {
            ui.set_width(470.0);
            ui.horizontal(|ui| {
                if busy {
                    ui.spinner();
                }
                ui.label(theme::section(crate::i18n::t("Installation du moteur Rust")));
            });
            ui.add_space(6.0);
            ui.label(format!("« {name} »"));
            ui.add_space(4.0);
            ui.label(theme::muted(crate::i18n::t(
                "Le moteur Rust d'Horizon prépare ses ressources à partir de ton Minecraft officiel : des dizaines de milliers de fichiers. Ça prend beaucoup de temps (plusieurs minutes, parfois plus de 10 sur un disque lent). Sois patient : YOUlauncher n'est pas bloqué, ne le ferme pas.",
            )));
            if let Some(job) = self.core.jobs.running().into_iter().find(|j| j.title.contains(&name)) {
                ui.add_space(8.0);
                ui.label(theme::small(job.stage()));
                theme::progress(ui, job.fraction(), ui.available_width());
            } else if !busy {
                ui.add_space(8.0);
                ui.label(RichText::new(crate::i18n::t("Terminé.")).color(theme::SUCCESS()));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button(if busy { crate::i18n::t("Continuer en arrière-plan") } else { crate::i18n::t("Fermer") }).clicked() {
                    close = true;
                }
                if busy && ui.button(crate::i18n::t("Voir les téléchargements")).clicked() {
                    close = true;
                    self.go(Page::Downloads);
                }
            });
        });
        if close {
            self.long_install = None;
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
                if ui.add(egui::Button::new(RichText::new(&button).color(Color32::WHITE)).fill(theme::DANGER())).clicked() {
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
        Level::Info => theme::ACCENT2(),
        Level::Success => theme::SUCCESS(),
        Level::Error => theme::DANGER(),
    }
}

/// The logo as a texture (`crate::LOGO_PNG`).
fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let image = image::load_from_memory(crate::LOGO_PNG).expect("the logo is a PNG").into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    ctx.load_texture("youlauncher-logo", egui::ColorImage::from_rgba_unmultiplied(size, &image.into_raw()), egui::TextureOptions::LINEAR)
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

        self.title_bar(ctx);
        self.rail(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG()).inner_margin(Margin { left: 30, right: 22, top: 24, bottom: 12 }))
            .show(ctx, |ui| {
                let t = ((ctx.input(|i| i.time) - self.page_since) as f32 / ui.style().animation_time.max(0.001) / 1.4).clamp(0.0, 1.0);
                if t < 1.0 {
                    ctx.request_repaint();
                }
                ui.set_opacity(0.25 + 0.75 * t);
                ui.add_space((1.0 - t) * 10.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(self.page).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 8.0);
                    if self.page != Page::Downloads {
                        self.downloads_strip(ui);
                    }
                    match self.page {
                        Page::Home => pages::home::show(self, ui),
                        Page::Play => pages::play::show(self, ui),
                        Page::Versions => pages::versions::show(self, ui),
                        Page::Mods => pages::mods::show(self, ui),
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
        pages::versions::dialogs(self, ctx);
        self.long_install_dialog(ctx);
        self.stall_note(ctx);
        pages::setup::show(self, ctx);
        pages::tutorial::show(self, ctx);
        pages::changelog::show(self, ctx);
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

/// The title bar's buttons (`App::title_bar`).
#[derive(Clone, Copy)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// A title bar button's symbol, drawn with lines (the fonts have no such glyphs).
fn draw_glyph(painter: &egui::Painter, c: Pos2, glyph: Glyph, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    match glyph {
        Glyph::Minimize => {
            painter.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)], stroke);
        }
        Glyph::Maximize => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        Glyph::Restore => {
            painter.rect_stroke(Rect::from_center_size(c + Vec2::new(-1.5, 1.5), Vec2::splat(8.0)), CornerRadius::ZERO, stroke, StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 2.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y - 4.5)], stroke);
            painter.line_segment([Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 2.5)], stroke);
        }
        Glyph::Close => {
            painter.line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], stroke);
            painter.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], stroke);
        }
    }
}

/// Without the system's frame, the window's edges and corners resize it: the pointer within a few
/// points of one shows the resize cursor, and a press there starts the system's resize.
fn resize_edges(ctx: &egui::Context) {
    use egui::{CursorIcon, ResizeDirection as D};
    const BAND: f32 = 5.0;
    let screen = ctx.screen_rect();
    let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (left, right) = (at.x - screen.left() < BAND, screen.right() - at.x < BAND);
    let (top, bottom) = (at.y - screen.top() < BAND, screen.bottom() - at.y < BAND);
    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => D::NorthWest,
        (_, true, true, _) => D::NorthEast,
        (true, _, _, true) => D::SouthWest,
        (_, true, _, true) => D::SouthEast,
        (true, ..) => D::West,
        (_, true, ..) => D::East,
        (_, _, true, _) => D::North,
        (.., true) => D::South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        D::North | D::South => CursorIcon::ResizeVertical,
        D::East | D::West => CursorIcon::ResizeHorizontal,
        D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
        D::NorthEast | D::SouthWest => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}
