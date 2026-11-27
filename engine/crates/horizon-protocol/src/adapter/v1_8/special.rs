//! Blocks 1.8 completed with their block entity, which 26.3 tells apart by block state: the skull's
//! type and rotation, the flower pot's plant and the banner's base colour.
use super::{ConnState, World};
use horizon_core::nbt::Tag;
use horizon_world::datafix::dynamic as d;

/// The 1.8 blocks kept by position for this ([`ConnState::special`]): skull, flower pot, banners.
pub(super) fn is_special(legacy: usize) -> bool {
    matches!(legacy >> 4, 140 | 144 | 176 | 177)
}

const DYES: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];
const FACINGS: [&str; 6] = ["down", "up", "north", "south", "west", "east"];

/// The 26.3 state the block at `pos` takes from its 1.8 block entity of `action`.
pub(super) fn state(
    world: &World,
    s: &ConnState,
    pos: [i32; 3],
    action: u8,
    tag: &Tag,
) -> Option<i32> {
    let legacy = s.special.get(&(pos[0] >> 4, pos[2] >> 4))?.get(&pos).copied()?;
    let (block, data) = (legacy >> 4, usize::from(legacy & 15));
    let name = match (action, block) {
        (4, 144) => {
            let kind = d::as_int(tag.get("SkullType"), 0).clamp(0, 4) as usize;
            let floor = [
                "skeleton_skull",
                "wither_skeleton_skull",
                "zombie_head",
                "player_head",
                "creeper_head",
            ][kind];
            if data & 7 == 1 {
                let rotation = d::as_int(tag.get("Rot"), 0) & 15;
                format!("minecraft:{floor}[rotation={rotation}]")
            } else {
                let wall = floor
                    .replace("_skull", "_wall_skull")
                    .replace("_head", "_wall_head");
                format!("minecraft:{wall}[facing={}]", FACINGS[(data & 7).clamp(2, 5)])
            }
        }
        (5, 140) => {
            let item = match tag.get("Item") {
                Some(Tag::String(s)) => s.to_string_lossy(),
                other => format!("{}", d::as_int(other, 0)),
            };
            let data = d::as_int(tag.get("Data"), 0);
            format!("minecraft:{}", potted(&item, data)?)
        }
        (6, 176 | 177) => {
            let base = d::as_int(tag.get("Base"), 0).clamp(0, 15) as usize;
            let color = DYES[15 - base];
            if block == 176 {
                format!("minecraft:{color}_banner[rotation={data}]")
            } else {
                format!("minecraft:{color}_wall_banner[facing={}]", FACINGS[data.clamp(2, 5)])
            }
        }
        _ => return None,
    };
    world.state(&name)
}

/// The potted plant block of a 1.8 flower pot's item and data.
fn potted(item: &str, data: i32) -> Option<&'static str> {
    let item = item.strip_prefix("minecraft:").unwrap_or(item);
    Some(match (item, data) {
        ("sapling" | "6", 0) => "potted_oak_sapling",
        ("sapling" | "6", 1) => "potted_spruce_sapling",
        ("sapling" | "6", 2) => "potted_birch_sapling",
        ("sapling" | "6", 3) => "potted_jungle_sapling",
        ("sapling" | "6", 4) => "potted_acacia_sapling",
        ("sapling" | "6", 5) => "potted_dark_oak_sapling",
        ("tallgrass" | "31", 2) => "potted_fern",
        ("deadbush" | "32", _) => "potted_dead_bush",
        ("yellow_flower" | "37", _) => "potted_dandelion",
        ("red_flower" | "38", 1) => "potted_blue_orchid",
        ("red_flower" | "38", 2) => "potted_allium",
        ("red_flower" | "38", 3) => "potted_azure_bluet",
        ("red_flower" | "38", 4) => "potted_red_tulip",
        ("red_flower" | "38", 5) => "potted_orange_tulip",
        ("red_flower" | "38", 6) => "potted_white_tulip",
        ("red_flower" | "38", 7) => "potted_pink_tulip",
        ("red_flower" | "38", 8) => "potted_oxeye_daisy",
        ("red_flower" | "38", _) => "potted_poppy",
        ("brown_mushroom" | "39", _) => "potted_brown_mushroom",
        ("red_mushroom" | "40", _) => "potted_red_mushroom",
        ("cactus" | "81", _) => "potted_cactus",
        _ => return None,
    })
}
