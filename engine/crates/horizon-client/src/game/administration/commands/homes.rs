//! YOUlauncher's homes: `/sethome [name]`, `/home [name]`, `/delhome [name]` and `/homes`, for every
//! player of a world created with the Homes option (Create New World, Game tab). Each player's homes
//! are kept by name in the world folder's `youlauncher_homes.json`, whose presence turns the option
//! on (`horizon_command::vanilla::set_homes_commands`).
use std::collections::BTreeMap;
use std::path::Path;

use super::{Arg, Context, Dim, Game, R, Target, TeleportMotion, err};
use horizon_client::text::Text;
use serde_json::{Value, json};

/// The world folder's homes file: `{"homes": {player: {name: {dimension, pos, rot}}}}`.
pub(in crate::game) const FILE: &str = "youlauncher_homes.json";
/// Homes one player may keep.
const MAX_HOMES: usize = 20;
/// The world owner's homes, under whichever name (offline profile, Microsoft account) they play.
const OWNER: &str = "@owner";

/// Whether the world in `dir` has the homes option.
pub(in crate::game) fn enabled(dir: &Path) -> bool {
    dir.join(FILE).is_file()
}

/// The file a new world with the option starts with.
pub fn create(dir: &Path) -> std::io::Result<()> {
    std::fs::write(dir.join(FILE), "{\"homes\": {}}\n")
}

fn read(dir: &Path) -> Value {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({ "homes": {} }))
}

fn write(dir: &Path, value: &Value) -> R<()> {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    // Written beside, then moved over the old file: a crash never leaves half a file.
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, dir.join(FILE)))
        .map_err(|e| err("youlauncher.homes.error", &[&e]))
}

impl Game<'_> {
    /// Whether the command's player is the world's owner: the player in place is a LAN guest
    /// during its own turn (`lan_acting_uuid`).
    pub(super) fn acting_is_owner(&self) -> bool {
        let owner = self.lan.as_ref().and_then(|h| h.owner.as_ref()).map(|o| o.uuid);
        self.lan_acting_uuid.is_none_or(|uuid| Some(uuid) == owner)
    }

    pub(super) fn cmd_home(&mut self, id: &str, ctx: &Context) -> R<i32> {
        let target = self
            .source_entity()
            .filter(|t| matches!(t, Target::Player | Target::Guest(_)))
            .ok_or_else(|| err("permissions.requires.player", &[]))?;
        // The world's owner keeps one set whatever name they play under; a LAN guest, theirs.
        let owner = self.acting_is_owner() && target == Target::Player;
        let player = if owner { OWNER.to_owned() } else { self.target_name(target).plain() };
        let name = match ctx.get("name") {
            Some(Arg::Str(name)) => name.clone(),
            _ => "home".to_owned(),
        };
        let dir = self.world_root.clone();
        let mut data = read(&dir);
        let all = data["homes"].as_object_mut().expect("read gives an object");
        if owner && !all.contains_key(OWNER) {
            // Homes set before (under each name the owner played as) become the owner's.
            let mut adopted = serde_json::Map::new();
            for homes in all.values().filter_map(Value::as_object) {
                for (home, at) in homes {
                    adopted.entry(home.clone()).or_insert_with(|| at.clone());
                }
            }
            all.insert(OWNER.to_owned(), Value::Object(adopted));
        }
        let homes = all.entry(player.clone()).or_insert_with(|| json!({}));
        let homes = homes.as_object_mut().ok_or_else(|| err("youlauncher.homes.error", &[&"homes"]))?;
        match id {
            "home.set" => {
                if !homes.contains_key(&name) && homes.len() >= MAX_HOMES {
                    return Err(err("youlauncher.homes.full", &[&MAX_HOMES]));
                }
                let pos = self.source_position();
                let rot = self.source_rotation();
                homes.insert(
                    name.clone(),
                    json!({
                        "dimension": self.source_level().id(),
                        "pos": pos,
                        "rot": rot,
                    }),
                );
                write(&dir, &data)?;
                self.feedback(Text::translate(
                    "youlauncher.homes.set",
                    &[
                        Text::literal(name),
                        Text::literal(format!("{:.0} {:.0} {:.0}", pos[0], pos[1], pos[2])),
                    ],
                ));
                Ok(1)
            }
            "home.del" => {
                if homes.remove(&name).is_none() {
                    return Err(err("youlauncher.homes.unknown", &[&name]));
                }
                write(&dir, &data)?;
                self.feedback(Text::translate(
                    "youlauncher.homes.deleted",
                    &[Text::literal(name)],
                ));
                Ok(1)
            }
            "home.details" => {
                let names: BTreeMap<&String, &Value> = homes.iter().collect();
                if names.is_empty() {
                    self.feedback(Text::translate("youlauncher.homes.none", &[]));
                    return Ok(0);
                }
                self.feedback(Text::translate(
                    "youlauncher.homes.details",
                    &[Text::literal(names.len().to_string())],
                ));
                for (name, home) in &names {
                    let dimension = home["dimension"].as_str().unwrap_or("minecraft:overworld");
                    let place = match dimension {
                        "minecraft:overworld" => Text::translate("youlauncher.homes.overworld", &[]),
                        "minecraft:the_nether" => Text::translate("youlauncher.homes.nether", &[]),
                        "minecraft:the_end" => Text::translate("youlauncher.homes.end", &[]),
                        other => Text::literal(other.to_owned()),
                    };
                    let pos: [f64; 3] = serde_json::from_value(home["pos"].clone()).unwrap_or_default();
                    self.feedback(Text::translate(
                        "youlauncher.homes.line",
                        &[
                            Text::literal((*name).clone()),
                            place,
                            Text::literal(format!("{:.0} {:.0} {:.0}", pos[0], pos[1], pos[2])),
                        ],
                    ));
                }
                Ok(names.len() as i32)
            }
            "home.list" => {
                let names: BTreeMap<&String, &Value> = homes.iter().collect();
                if names.is_empty() {
                    self.feedback(Text::translate("youlauncher.homes.none", &[]));
                    return Ok(0);
                }
                let list = names.keys().map(|n| n.as_str()).collect::<Vec<_>>().join(", ");
                self.feedback(Text::translate(
                    "youlauncher.homes.list",
                    &[Text::literal(names.len().to_string()), Text::literal(list)],
                ));
                Ok(names.len() as i32)
            }
            _ => {
                let home = homes
                    .get(&name)
                    .cloned()
                    .ok_or_else(|| err("youlauncher.homes.unknown", &[&name]))?;
                let pos: [f64; 3] = serde_json::from_value(home["pos"].clone())
                    .map_err(|_| err("youlauncher.homes.unknown", &[&name]))?;
                let rot: Option<[f32; 2]> = serde_json::from_value(home["rot"].clone()).ok();
                let level = Dim::from_id(home["dimension"].as_str().unwrap_or("minecraft:overworld"));
                if !self.teleport_across(target, level, pos, rot, true, TeleportMotion::Stop)? {
                    self.teleport_to(target, pos, rot, true);
                    self.tp_lands(target);
                }
                self.feedback(Text::translate(
                    "youlauncher.homes.teleported",
                    &[Text::literal(name)],
                ));
                Ok(1)
            }
        }
    }
}
