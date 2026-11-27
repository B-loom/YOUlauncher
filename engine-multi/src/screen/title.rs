//! YOUlauncher's title screen: Solo (the Rust 1.19.2 world server, `youlauncher-world`, started on
//! this computer), Multijoueur (the server list), Options and Quitter, under the logo, as
//! Minecraft's own title screen lays them out.
use std::sync::Arc;

use crate::format::{Component, ComponentType};
use crate::render;
use crate::render::hud::{Hud, HudContext};
use crate::screen::{Screen, ScreenSystem};
use crate::ui;
use parking_lot::RwLock;

pub struct TitleMenu {
    elements: Option<Elements>,
    message: Option<Component>,
}

struct Elements {
    logo: ui::logo::Logo,
    _buttons: Vec<ui::ButtonRef>,
    _texts: Vec<ui::TextRef>,
    _message: Option<ui::ImageRef>,
}

impl TitleMenu {
    /// `message`: why the last game ended (a disconnection), shown above the buttons.
    pub fn new(message: Option<Component>) -> Self {
        Self {
            elements: None,
            message,
        }
    }
}

fn button(
    ui_container: &mut ui::Container,
    label: &str,
    x: f64,
    y: f64,
    width: f64,
    click: impl Fn(&crate::Game) + 'static,
) -> ui::ButtonRef {
    let b = ui::ButtonBuilder::new()
        .position(x, y)
        .size(width, 40.0)
        .alignment(ui::VAttach::Middle, ui::HAttach::Center)
        .create(ui_container);
    {
        let mut btn = b.borrow_mut();
        let txt = ui::TextBuilder::new()
            .text(label)
            .alignment(ui::VAttach::Middle, ui::HAttach::Center)
            .attach(&mut *btn);
        btn.add_text(txt);
        btn.add_click_func(move |_, game| {
            click(game);
            true
        });
    }
    b
}

/// Join `address`, as the server list does, and come back here with the reason if it fails.
pub fn join(game: &crate::Game, address: &str) {
    game.screen_sys
        .clone()
        .replace_screen(Box::new(super::connecting::Connecting::new(address)));
    let hud_context = Arc::new(RwLock::new(HudContext::new()));
    let result = game.connect_to(address, hud_context.clone());
    game.screen_sys.clone().pop_screen();
    match result {
        Ok(()) => game
            .screen_sys
            .clone()
            .add_screen(Box::new(Hud::new(hud_context))),
        Err(error) => game
            .screen_sys
            .clone()
            .add_screen(Box::new(TitleMenu::new(Some(Component::new(
                ComponentType::new(&error.to_string(), None),
            ))))),
    }
}

impl Screen for TitleMenu {
    fn on_active(
        &mut self,
        _screen_sys: &ScreenSystem,
        renderer: Arc<render::Renderer>,
        ui_container: &mut ui::Container,
    ) {
        let logo = ui::logo::Logo::new(renderer.resources.clone(), ui_container);
        let mut buttons = Vec::new();
        buttons.push(button(ui_container, "Solo", 0.0, 20.0, 400.0, |game| {
            match crate::solo::start() {
                Ok(address) => join(game, &address),
                Err(error) => game
                    .screen_sys
                    .clone()
                    .replace_screen(Box::new(TitleMenu::new(Some(Component::new(
                        ComponentType::new(&error, None),
                    ))))),
            }
        }));
        buttons.push(button(ui_container, "Multijoueur", 0.0, 70.0, 400.0, |game| {
            game.screen_sys
                .clone()
                .replace_screen(Box::new(super::ServerList::new(None)));
        }));
        buttons.push(button(ui_container, "Options...", -102.0, 130.0, 196.0, |game| {
            game.screen_sys
                .clone()
                .add_screen(Box::new(super::SettingsMenu::new(game.settings.clone(), false)));
        }));
        buttons.push(button(ui_container, "Quitter le jeu", 102.0, 130.0, 196.0, |game| {
            crate::solo::stop();
            game.set_should_close();
        }));
        let texts = vec![
            ui::TextBuilder::new()
                .text("Minecraft 1.19.2 - YOUlauncher, en Rust")
                .position(5.0, 5.0)
                .draw_index(1)
                .alignment(ui::VAttach::Bottom, ui::HAttach::Left)
                .create(ui_container),
            ui::TextBuilder::new()
                .text("Sans lien avec Mojang")
                .position(5.0, 5.0)
                .colour((255, 200, 200, 255))
                .draw_index(1)
                .alignment(ui::VAttach::Bottom, ui::HAttach::Right)
                .create(ui_container),
        ];
        let message = self.message.as_ref().map(|reason| {
            let (width, height) =
                ui::Formatted::compute_size(renderer.clone(), reason, 600.0, 1.0, 1.0, 1.0);
            let background = ui::ImageBuilder::new()
                .texture("leafish:solid")
                .position(0.0, -60.0)
                .size(width + 8.0, height + 8.0)
                .colour((0, 0, 0, 150))
                .alignment(ui::VAttach::Middle, ui::HAttach::Center)
                .draw_index(10)
                .create(ui_container);
            ui::FormattedBuilder::new()
                .text(reason.clone())
                .position(0.0, 4.0)
                .max_width(600.0)
                .alignment(ui::VAttach::Top, ui::HAttach::Center)
                .attach(&mut *background.borrow_mut());
            background
        });
        self.elements = Some(Elements {
            logo,
            _buttons: buttons,
            _texts: texts,
            _message: message,
        });
    }

    fn on_deactive(
        &mut self,
        _screen_sys: &ScreenSystem,
        _renderer: Arc<render::Renderer>,
        _ui_container: &mut ui::Container,
    ) {
        self.elements = None;
    }

    fn tick(
        &mut self,
        _screen_sys: &ScreenSystem,
        renderer: Arc<render::Renderer>,
        _ui_container: &mut ui::Container,
        _delta: f64,
    ) {
        if let Some(elements) = self.elements.as_mut() {
            elements.logo.tick(renderer);
        }
    }

    fn clone_screen(&self) -> Box<dyn Screen> {
        Box::new(TitleMenu::new(self.message.clone()))
    }
}
