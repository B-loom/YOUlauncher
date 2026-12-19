//! YOUlauncher: Horizon's menu look (`horizon-game`'s look.rs, the same tokens), for the
//! platforms that start the game without `horizon_game::main`: the Switch and Android. Without it
//! their settings pages kept vanilla's buttons and sliders, unlike the PC's flat rows.
use crate::menu_style::{Fonts, MenuStyle, Motion, OverlayColours, SettingsColours, Sizes, Surfaces};
use horizon_theme as theme;

/// Give the menus Horizon's look; call it once, before the game starts. A second call keeps the
/// first look.
pub fn give() {
    let (blocks, dark) = (theme::BLOCKS_DARK, theme::DARK);
    horizon_client::menu_style::install(MenuStyle {
        settings: SettingsColours {
            page: blocks.page,
            ink: blocks.ink,
            ink_soft: blocks.ink_soft,
            muted: blocks.muted,
            outline: blocks.outline,
            accent: blocks.accent,
            face: blocks.face,
            // The face's hover, lighter than `face`: the settings screen's own shade.
            face_hover: 0x6a50e6,
            success: blocks.success,
            warn: blocks.warn,
            danger: blocks.danger,
        },
        overlay: OverlayColours {
            page: dark.page,
            backdrop_muted: theme::BACKDROP_MUTED,
            ink: dark.ink,
            ink_soft: dark.ink_soft,
            rule: dark.rule,
            accent: dark.accent,
            on_accent: dark.on_accent,
            lit: theme::night::NIGHT.accent,
            lit_edge: theme::night::NIGHT.accent_hi,
        },
        sizes: Sizes {
            caption: theme::CAPTION.px,
            label: theme::LABEL.px,
            ui: theme::UI.px,
            body: theme::BODY.px,
            title: theme::TITLE.px,
            display: theme::DISPLAY.px,
            micro: theme::MICRO.px,
            radius: theme::RADIUS,
            radius_plate: theme::RADIUS_PLATE,
            control_large: theme::CONTROL_LARGE,
        },
        fonts: Some(Fonts {
            regular: theme::fonts::GEIST_REGULAR,
            medium: theme::fonts::GEIST_MEDIUM,
            semibold: theme::fonts::GEIST_SEMIBOLD,
            mono: theme::fonts::GEIST_MONO,
        }),
        surfaces: Surfaces::Flat,
        motion: Motion {
            ms: theme::MOVE.ms,
            curve: theme::MOVE.curve,
        },
    });
}
