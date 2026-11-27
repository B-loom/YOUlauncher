//! 1.8 names and numbers against 26.3's: blocks and items through the game's datafixers, the rest
//! (mob and object types, biomes, attributes, effects, windows, sounds) as tables.
use horizon_core::nbt::Tag;
use horizon_world::datafix::{self, dynamic as d, schema::Ty};
use horizon_world::registry::BlockRegistry;

/// The 1.13 block states 1.8 ones flattened to are read at the chunk flattening's DataVersion.
const FLATTENED: i32 = 1466;
/// 1.8 saves have no DataVersion: the datafixers read them as 99.
const LEGACY: i32 = 99;

/// The 26.3 block state of each 1.8 one (`id << 4 | data`), the block entity type 26.3 draws it with
/// (-1: none) and its block: 4096 entries each.
pub fn blocks(
    registry: &BlockRegistry,
    builtin: &crate::registry::Builtin,
) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let mut states = vec![0; 4096];
    let mut block_entities = vec![-1; 4096];
    let mut blocks = vec![0; 4096];
    let block_ids = builtin.get("minecraft:block");
    let block_entity_ids = builtin.get("minecraft:block_entity_type");
    for legacy in 0..4096 {
        let mut tag = datafix::legacy_block_state(legacy as i32);
        datafix::update(Ty::BlockState, &mut tag, FLATTENED, datafix::CURRENT);
        let name = d::as_str(tag.get("Name")).unwrap_or_default();
        let state = registry
            .saved_state_id(&tag)
            .or_else(|| registry.default_state(&name))
            .map_or(0, |s| s.0 as i32);
        states[legacy] = state;
        blocks[legacy] = block_ids.and_then(|ids| ids.id(&name)).unwrap_or(0);
        if let Some(kind) = block_entity(&name) {
            block_entities[legacy] = block_entity_ids
                .and_then(|ids| ids.id(&format!("minecraft:{kind}")))
                .unwrap_or(-1);
        }
    }
    (states, block_entities, blocks)
}

/// The block entity a block needs to be drawn at all (chests, signs, beds ... are drawn by their
/// block entity's renderer), by the block's 26.3 name.
fn block_entity(name: &str) -> Option<&'static str> {
    let path = name.strip_prefix("minecraft:").unwrap_or(name);
    Some(match path {
        "chest" => "chest",
        "trapped_chest" => "trapped_chest",
        "ender_chest" => "ender_chest",
        "enchanting_table" => "enchanting_table",
        "beacon" => "beacon",
        "end_portal" => "end_portal",
        "spawner" => "mob_spawner",
        "daylight_detector" => "daylight_detector",
        "brewing_stand" => "brewing_stand",
        "furnace" => "furnace",
        "hopper" => "hopper",
        "dispenser" => "dispenser",
        "dropper" => "dropper",
        "jukebox" => "jukebox",
        "comparator" => "comparator",
        "command_block" => "command_block",
        p if p.ends_with("_bed") => "bed",
        p if p.ends_with("_sign") => "sign",
        p if p.ends_with("_banner") => "banner",
        p if p.ends_with("_skull") || p.ends_with("_head") => "skull",
        _ => return None,
    })
}

/// The 26.3 item name of a 1.8 stack of `id` with `damage`, through the item datafixers.
pub fn item_name(id: i16, damage: i16) -> Option<String> {
    if id <= 0 {
        return None;
    }
    let mut tag = Tag::compound([
        ("id", Tag::Short(id)),
        ("Count", Tag::Byte(1)),
        ("Damage", Tag::Short(damage)),
    ]);
    datafix::update(Ty::ItemStack, &mut tag, LEGACY, datafix::CURRENT);
    d::as_str(tag.get("id")).filter(|n| n != "minecraft:air")
}

/// A 1.8 (id, damage) for a 26.3 item name: every 1.8 item and block is tried once.
pub fn legacy_item(name: &str) -> Option<(i16, i16)> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static DOWN: OnceLock<HashMap<String, (i16, i16)>> = OnceLock::new();
    DOWN.get_or_init(|| {
        let mut down = HashMap::new();
        let ids = (1..=197).chain(256..=453).chain(2256..=2267);
        for id in ids {
            for damage in 0..16 {
                if let Some(name) = item_name(id, damage) {
                    down.entry(name).or_insert((id, damage));
                }
            }
        }
        down
    })
    .get(name)
    .copied()
}

/// The 26.3 entity type of a 1.8 mob type; `variant` is the metadata value that picks among the types
/// 1.8 kept in one (skeleton 13, zombie 13, guardian 16, horse 19, ocelot 18).
pub fn mob(kind: u8, variant: i32) -> &'static str {
    match kind {
        50 => "creeper",
        51 if variant == 1 => "wither_skeleton",
        51 => "skeleton",
        52 => "spider",
        53 => "giant",
        54 if variant == 1 => "zombie_villager",
        54 => "zombie",
        55 => "slime",
        56 => "ghast",
        57 => "zombified_piglin",
        58 => "enderman",
        59 => "cave_spider",
        60 => "silverfish",
        61 => "blaze",
        62 => "magma_cube",
        63 => "ender_dragon",
        64 => "wither",
        65 => "bat",
        66 => "witch",
        67 => "endermite",
        68 if variant & 4 != 0 => "elder_guardian",
        68 => "guardian",
        90 => "pig",
        91 => "sheep",
        92 => "cow",
        93 => "chicken",
        94 => "squid",
        95 => "wolf",
        96 => "mooshroom",
        97 => "snow_golem",
        98 if variant != 0 => "cat",
        98 => "ocelot",
        99 => "iron_golem",
        100 => match variant {
            1 => "donkey",
            2 => "mule",
            3 => "zombie_horse",
            4 => "skeleton_horse",
            _ => "horse",
        },
        101 => "rabbit",
        120 => "villager",
        _ => "pig",
    }
}

/// The metadata index that picks a mob's 26.3 type, by its 1.8 mob type.
pub fn mob_variant_index(kind: u8) -> Option<u8> {
    match kind {
        51 | 54 => Some(13),
        68 => Some(16),
        98 => Some(18),
        100 => Some(19),
        _ => None,
    }
}

/// The 26.3 entity type of a 1.8 object type (`data` picks the minecart).
pub fn object(kind: u8, data: i32) -> Option<&'static str> {
    Some(match kind {
        1 => "oak_boat",
        2 => "item",
        10 => match data {
            1 => "chest_minecart",
            2 => "furnace_minecart",
            3 => "tnt_minecart",
            4 => "spawner_minecart",
            5 => "hopper_minecart",
            6 => "command_block_minecart",
            _ => "minecart",
        },
        50 => "tnt",
        51 => "end_crystal",
        60 => "arrow",
        61 => "snowball",
        62 => "egg",
        63 => "fireball",
        64 => "small_fireball",
        65 => "ender_pearl",
        66 => "wither_skull",
        70 => "falling_block",
        71 => "item_frame",
        72 => "eye_of_ender",
        73 => "splash_potion",
        75 => "experience_bottle",
        76 => "firework_rocket",
        77 => "leash_knot",
        78 => "armor_stand",
        90 => "fishing_bobber",
        _ => return None,
    })
}

/// The 26.3 biome of a 1.8 biome id.
pub fn biome(id: u8) -> &'static str {
    match id {
        0 => "ocean",
        2 | 17 | 130 => "desert",
        3 | 20 => "windswept_hills",
        4 | 18 => "forest",
        5 | 19 | 133 => "taiga",
        6 | 134 => "swamp",
        7 => "river",
        8 => "nether_wastes",
        9 => "the_end",
        10 => "frozen_ocean",
        11 => "frozen_river",
        12 | 13 => "snowy_plains",
        14 | 15 => "mushroom_fields",
        16 => "beach",
        21 | 22 | 149 => "jungle",
        23 | 151 => "sparse_jungle",
        24 => "deep_ocean",
        25 => "stony_shore",
        26 => "snowy_beach",
        27 | 28 => "birch_forest",
        29 | 157 => "dark_forest",
        30 | 31 | 158 => "snowy_taiga",
        32 | 33 => "old_growth_pine_taiga",
        34 => "windswept_forest",
        35 => "savanna",
        36 => "savanna_plateau",
        37 | 39 | 167 => "badlands",
        38 | 166 => "wooded_badlands",
        129 => "sunflower_plains",
        131 | 162 => "windswept_gravelly_hills",
        132 => "flower_forest",
        140 => "ice_spikes",
        155 | 156 => "old_growth_birch_forest",
        160 | 161 => "old_growth_spruce_taiga",
        163 | 164 => "windswept_savanna",
        165 => "eroded_badlands",
        _ => "plains",
    }
}

/// The 26.3 attribute of a 1.8 one.
pub fn attribute(name: &str) -> Option<&'static str> {
    Some(match name {
        "generic.maxHealth" => "max_health",
        "generic.followRange" => "follow_range",
        "generic.knockbackResistance" => "knockback_resistance",
        "generic.movementSpeed" => "movement_speed",
        "generic.attackDamage" => "attack_damage",
        "horse.jumpStrength" => "jump_strength",
        "zombie.spawnReinforcements" => "spawn_reinforcements",
        _ => return None,
    })
}

/// The 26.3 effect of a 1.8 effect id (1-based).
pub fn effect(id: u8) -> Option<&'static str> {
    const EFFECTS: [&str; 23] = [
        "speed",
        "slowness",
        "haste",
        "mining_fatigue",
        "strength",
        "instant_health",
        "instant_damage",
        "jump_boost",
        "nausea",
        "regeneration",
        "resistance",
        "fire_resistance",
        "water_breathing",
        "invisibility",
        "blindness",
        "night_vision",
        "hunger",
        "weakness",
        "poison",
        "wither",
        "health_boost",
        "absorption",
        "saturation",
    ];
    EFFECTS.get(usize::from(id).checked_sub(1)?).copied()
}

/// The 26.3 menu of a 1.8 window type with `slots` container slots.
pub fn menu(kind: &str, slots: u8) -> Option<&'static str> {
    Some(match kind {
        "minecraft:chest" | "minecraft:container" => match slots.div_ceil(9) {
            0 | 1 => "generic_9x1",
            2 => "generic_9x2",
            3 => "generic_9x3",
            4 => "generic_9x4",
            5 => "generic_9x5",
            _ => "generic_9x6",
        },
        "minecraft:crafting_table" => "crafting",
        "minecraft:furnace" => "furnace",
        "minecraft:dispenser" | "minecraft:dropper" => "generic_3x3",
        "minecraft:enchanting_table" => "enchantment",
        "minecraft:brewing_stand" => "brewing_stand",
        "minecraft:villager" => "merchant",
        "minecraft:beacon" => "beacon",
        "minecraft:anvil" => "anvil",
        "minecraft:hopper" => "hopper",
        _ => return None,
    })
}

/// The 26.3 sound event (and its source) of a 1.8 sound name.
pub fn sound(name: &str) -> Option<(String, i32)> {
    let mapped = match name {
        "random.click" => "ui.button.click",
        "random.orb" => "entity.experience_orb.pickup",
        "random.pop" => "entity.item.pickup",
        "random.levelup" => "entity.player.levelup",
        "random.bow" => "entity.arrow.shoot",
        "random.bowhit" => "entity.arrow.hit",
        "random.successful_hit" => "entity.arrow.hit_player",
        "random.break" => "entity.item.break",
        "random.explode" => "entity.generic.explode",
        "random.fizz" => "block.fire.extinguish",
        "random.door_open" => "block.wooden_door.open",
        "random.door_close" => "block.wooden_door.close",
        "random.chestopen" => "block.chest.open",
        "random.chestclosed" => "block.chest.close",
        "random.anvil_land" => "block.anvil.land",
        "random.anvil_use" => "block.anvil.use",
        "random.anvil_break" => "block.anvil.destroy",
        "random.eat" => "entity.generic.eat",
        "random.burp" => "entity.player.burp",
        "random.drink" => "entity.generic.drink",
        "random.splash" => "entity.generic.splash",
        "random.wood_click" => "block.wooden_button.click_on",
        "random.hurt" | "random.classic_hurt" | "game.player.hurt" => "entity.player.hurt",
        "game.player.die" => "entity.player.death",
        "game.player.hurt.fall.big" | "game.hostile.hurt.fall.big" | "game.neutral.hurt.fall.big" => {
            "entity.player.big_fall"
        }
        "game.player.hurt.fall.small"
        | "game.hostile.hurt.fall.small"
        | "game.neutral.hurt.fall.small" => "entity.player.small_fall",
        "game.neutral.hurt" | "game.hostile.hurt" => "entity.generic.hurt",
        "game.neutral.die" | "game.hostile.die" => "entity.generic.death",
        "game.player.swim" | "game.neutral.swim" | "game.hostile.swim" => "entity.player.swim",
        "game.player.swim.splash" | "game.neutral.swim.splash" | "game.hostile.swim.splash" => {
            "entity.player.splash"
        }
        "note.pling" => "block.note_block.pling",
        "note.harp" => "block.note_block.harp",
        "note.bass" | "note.bassattack" => "block.note_block.bass",
        "note.bd" => "block.note_block.basedrum",
        "note.snare" => "block.note_block.snare",
        "note.hat" => "block.note_block.hat",
        "creeper.primed" => "entity.creeper.primed",
        "mob.creeper.say" => "entity.creeper.hurt",
        "mob.enderdragon.growl" => "entity.ender_dragon.growl",
        "mob.enderdragon.wings" => "entity.ender_dragon.flap",
        "mob.endermen.portal" => "entity.enderman.teleport",
        "mob.villager.yes" => "entity.villager.yes",
        "mob.villager.no" => "entity.villager.no",
        "mob.villager.haggle" => "entity.villager.trade",
        "mob.villager.idle" => "entity.villager.ambient",
        "mob.cat.meow" => "entity.cat.ambient",
        "mob.wolf.bark" => "entity.wolf.ambient",
        "mob.horse.idle" => "entity.horse.ambient",
        "mob.blaze.hit" => "entity.blaze.hurt",
        "mob.ghast.fireball" => "entity.ghast.shoot",
        "mob.irongolem.throw" => "entity.iron_golem.attack",
        "mob.guardian.curse" => "entity.elder_guardian.curse",
        "liquid.water" => "block.water.ambient",
        "liquid.lava" => "block.lava.ambient",
        "liquid.lavapop" => "block.lava.pop",
        "fire.fire" => "block.fire.ambient",
        "fire.ignite" => "item.flintandsteel.use",
        "tile.piston.out" => "block.piston.extend",
        "tile.piston.in" => "block.piston.contract",
        "portal.portal" => "block.portal.ambient",
        "portal.travel" => "block.portal.travel",
        "portal.trigger" => "block.portal.trigger",
        "ambient.weather.rain" => "weather.rain",
        "ambient.weather.thunder" => "entity.lightning_bolt.thunder",
        "ambient.cave.cave" => "ambient.cave",
        "dig.cloth" => "block.wool.break",
        "step.cloth" => "block.wool.step",
        "step.ladder" => "block.ladder.step",
        _ => "",
    };
    let mapped = if !mapped.is_empty() {
        mapped.to_owned()
    } else if let Some(rest) = name.strip_prefix("mob.") {
        let (mob, sound) = rest.split_once('.')?;
        let sound = match sound {
            "say" | "idle" => "ambient",
            other => other,
        };
        format!("entity.{mob}.{sound}")
    } else if let Some(block) = name.strip_prefix("dig.") {
        format!("block.{block}.break")
    } else if let Some(block) = name.strip_prefix("step.") {
        format!("block.{block}.step")
    } else {
        return None;
    };
    let source = if mapped.starts_with("block.") {
        4
    } else if mapped.starts_with("entity.player") {
        7
    } else if mapped.starts_with("entity.") {
        6
    } else if mapped.starts_with("weather.") {
        3
    } else if mapped.starts_with("ambient.") {
        8
    } else {
        0
    };
    Some((mapped, source))
}

/// Whether a 1.8 item's damage value is wear (tools, weapons, armour) rather than a variant.
pub fn durable(id: i16) -> bool {
    matches!(id, 256..=259 | 261 | 267..=279 | 283..=286 | 290..=294 | 298..=317 | 346 | 359 | 398)
}
