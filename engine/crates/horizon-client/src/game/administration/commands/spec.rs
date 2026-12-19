//! YOUlauncher's `/spec`: the world's owner switches to spectator and back, with cheats or without
//! (to show a world to viewers). LAN guests can't: it would be a cheat in someone else's world.
use std::sync::Mutex;

use super::{Context, Game, GameMode, R, Target, err};
use horizon_client::text::Text;

/// The world folder's file that turns `/spec` off (Create New World > YOUlauncher).
pub(in crate::game) const OFF_FILE: &str = "youlauncher_no_spec";

/// The mode `/spec` left, to go back to; survival when the game was restarted in spectator.
static BEFORE: Mutex<Option<GameMode>> = Mutex::new(None);

impl Game<'_> {
    pub(super) fn cmd_spec(&mut self, _ctx: &Context) -> R<i32> {
        if self.source_entity() != Some(Target::Player) || !self.acting_is_owner() {
            return Err(err("youlauncher.spec.owner", &[]));
        }
        if self.world_root.join(OFF_FILE).is_file() {
            return Err(err("youlauncher.spec.off", &[]));
        }
        let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
        let mode = if self.mode == GameMode::Spectator {
            before.take().unwrap_or(GameMode::Survival)
        } else {
            *before = Some(self.mode);
            GameMode::Spectator
        };
        if !self.set_game_mode(mode) {
            return Ok(0);
        }
        let name = Text::translate(&format!("gameMode.{}", mode.name()), &[]);
        self.feedback(Text::translate("commands.gamemode.success.self", &[name]));
        Ok(1)
    }
}
