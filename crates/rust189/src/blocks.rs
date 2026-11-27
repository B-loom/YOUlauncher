//! Minecraft 1.8.9 blocks: numeric id + metadata (`state = id << 4 | meta`), how each one looks
//! and behaves. Textures are those of the player's own 1.8.9 client jar.

pub type State = u16;

pub const AIR: State = 0;

pub const fn st(id: u16, meta: u16) -> State {
    id << 4 | meta
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Air,
    Cube,
    /// Plants: two crossed quads.
    Cross,
    Liquid,
    /// Axis-aligned box spanning the full width, from y0 to y1 (slabs, snow, carpet).
    Box(f32, f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tint {
    None,
    Grass,
    Foliage,
    Color(u32),
}

/// Faces: down, up, north (-z), south (+z), west (-x), east (+x).
pub const DOWN: usize = 0;
pub const UP: usize = 1;

#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub name: &'static str,
    pub shape: Shape,
    /// Hides the faces of neighbours.
    pub opaque: bool,
    /// Players collide with it.
    pub solid: bool,
    /// Alpha-tested (leaves, glass, plants).
    pub cutout: bool,
    /// Drawn blended after everything else (water, ice, stained glass).
    pub translucent: bool,
    pub tint: Tint,
    pub tex: [&'static str; 6],
    /// Tint only these faces (grass top).
    pub tint_mask: u8,
    /// Not a real 1.8.9 rendering: shown with a simplified shape.
    pub simplified: bool,
}

const GRASS_COLOR: u32 = 0x91bd59;
const FOLIAGE_COLOR: u32 = 0x77ab2f;

fn all(name: &'static str, tex: &'static str) -> Info {
    Info { name, shape: Shape::Cube, opaque: true, solid: true, cutout: false, translucent: false, tint: Tint::None, tex: [tex; 6], tint_mask: 0x3f, simplified: false }
}
fn tbs(name: &'static str, top: &'static str, bottom: &'static str, side: &'static str) -> Info {
    let mut i = all(name, side);
    i.tex[DOWN] = bottom;
    i.tex[UP] = top;
    i
}
fn column(name: &'static str, end: &'static str, side: &'static str) -> Info {
    tbs(name, end, end, side)
}
fn cutout(mut i: Info) -> Info {
    i.opaque = false;
    i.cutout = true;
    i
}
fn cross(name: &'static str, tex: &'static str) -> Info {
    Info { name, shape: Shape::Cross, opaque: false, solid: false, cutout: true, translucent: false, tint: Tint::None, tex: [tex; 6], tint_mask: 0x3f, simplified: false }
}
fn boxed(mut i: Info, y0: f32, y1: f32) -> Info {
    i.shape = Shape::Box(y0, y1);
    i.opaque = false;
    i
}
fn simplified(mut i: Info) -> Info {
    i.simplified = true;
    i
}
fn front(mut i: Info, face: usize, tex: &'static str) -> Info {
    i.tex[face] = tex;
    i
}
/// Horizontal facing from the usual 1.8 metadata (2 north, 3 south, 4 west, 5 east).
fn facing_2345(meta: u16) -> usize {
    match meta & 7 {
        2 => 2,
        4 => 4,
        5 => 5,
        _ => 3,
    }
}

const COLORS_FR: [&str; 16] = ["blanc", "orange", "magenta", "bleu clair", "jaune", "vert clair", "rose", "gris", "gris clair", "cyan", "violet", "bleu", "marron", "vert", "rouge", "noir"];

/// Static strings for coloured blocks (texture names must be `'static`).
macro_rules! by_color {
    ($meta:expr, $prefix:literal) => {
        match $meta & 15 {
            0 => concat!($prefix, "white"),
            1 => concat!($prefix, "orange"),
            2 => concat!($prefix, "magenta"),
            3 => concat!($prefix, "light_blue"),
            4 => concat!($prefix, "yellow"),
            5 => concat!($prefix, "lime"),
            6 => concat!($prefix, "pink"),
            7 => concat!($prefix, "gray"),
            8 => concat!($prefix, "silver"),
            9 => concat!($prefix, "cyan"),
            10 => concat!($prefix, "purple"),
            11 => concat!($prefix, "blue"),
            12 => concat!($prefix, "brown"),
            13 => concat!($prefix, "green"),
            14 => concat!($prefix, "red"),
            _ => concat!($prefix, "black"),
        }
    };
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

const WOODS_FR: [&str; 6] = ["chêne", "sapin", "bouleau", "acajou", "acacia", "chêne noir"];

fn planks(meta: u16) -> &'static str {
    match meta % 6 {
        0 => "planks_oak",
        1 => "planks_spruce",
        2 => "planks_birch",
        3 => "planks_jungle",
        4 => "planks_acacia",
        _ => "planks_big_oak",
    }
}

fn log(kind: usize, meta: u16) -> Info {
    let (side, top) = match kind {
        0 => ("log_oak", "log_oak_top"),
        1 => ("log_spruce", "log_spruce_top"),
        2 => ("log_birch", "log_birch_top"),
        3 => ("log_jungle", "log_jungle_top"),
        4 => ("log_acacia", "log_acacia_top"),
        _ => ("log_big_oak", "log_big_oak_top"),
    };
    let mut i = column(leak(format!("Bûche de {}", WOODS_FR[kind])), top, side);
    match (meta >> 2) & 3 {
        1 => i.tex = [side, side, side, side, top, top],
        2 => i.tex = [side, side, top, top, side, side],
        3 => i.tex = [side; 6],
        _ => {}
    }
    i
}

fn leaves(kind: usize) -> Info {
    let tex = match kind {
        0 => "leaves_oak",
        1 => "leaves_spruce",
        2 => "leaves_birch",
        3 => "leaves_jungle",
        4 => "leaves_acacia",
        _ => "leaves_big_oak",
    };
    let mut i = cutout(all(leak(format!("Feuilles de {}", WOODS_FR[kind])), tex));
    i.tint = match kind {
        1 => Tint::Color(0x619961),
        2 => Tint::Color(0x80a755),
        _ => Tint::Foliage,
    };
    i
}

fn unknown(id: u16) -> Info {
    simplified(all(leak(format!("Bloc {id} (pas encore pris en charge)")), "#unknown"))
}

/// Everything about one block state. Cached per state by the renderer.
pub fn info(state: State) -> Info {
    let (id, meta) = (state >> 4, state & 15);
    match id {
        0 => Info { shape: Shape::Air, opaque: false, solid: false, ..all("Air", "#unknown") },
        1 => match meta {
            1 => all("Granite", "stone_granite"),
            2 => all("Granite poli", "stone_granite_smooth"),
            3 => all("Diorite", "stone_diorite"),
            4 => all("Diorite polie", "stone_diorite_smooth"),
            5 => all("Andésite", "stone_andesite"),
            6 => all("Andésite polie", "stone_andesite_smooth"),
            _ => all("Pierre", "stone"),
        },
        2 => {
            let mut i = tbs("Bloc d'herbe", "grass_top", "dirt", "grass_side");
            i.tint = Tint::Grass;
            i.tint_mask = 1 << UP;
            i
        }
        3 => match meta {
            1 => all("Terre stérile", "dirt"),
            2 => tbs("Podzol", "dirt_podzol_top", "dirt", "dirt_podzol_side"),
            _ => all("Terre", "dirt"),
        },
        4 => all("Pierre taillée", "cobblestone"),
        5 => all(leak(format!("Planches de {}", WOODS_FR[(meta % 6) as usize])), planks(meta)),
        6 => cross(
            leak(format!("Pousse de {}", WOODS_FR[(meta & 7).min(5) as usize])),
            match meta & 7 {
                1 => "sapling_spruce",
                2 => "sapling_birch",
                3 => "sapling_jungle",
                4 => "sapling_acacia",
                5 => "sapling_roofed_oak",
                _ => "sapling_oak",
            },
        ),
        7 => all("Bedrock", "bedrock"),
        8 | 9 => Info {
            shape: Shape::Liquid,
            opaque: false,
            solid: false,
            translucent: true,
            ..all("Eau", "water_still")
        },
        10 | 11 => Info { shape: Shape::Liquid, opaque: false, solid: false, ..all("Lave", "lava_still") },
        12 => {
            if meta == 1 {
                all("Sable rouge", "red_sand")
            } else {
                all("Sable", "sand")
            }
        }
        13 => all("Gravier", "gravel"),
        14 => all("Minerai d'or", "gold_ore"),
        15 => all("Minerai de fer", "iron_ore"),
        16 => all("Minerai de charbon", "coal_ore"),
        17 => log((meta & 3) as usize, meta),
        18 => leaves((meta & 3) as usize),
        19 => all("Éponge", if meta == 1 { "sponge_wet" } else { "sponge" }),
        20 => cutout(all("Verre", "glass")),
        21 => all("Minerai de lapis-lazuli", "lapis_ore"),
        22 => all("Bloc de lapis-lazuli", "lapis_block"),
        23 => front(tbs("Distributeur", "furnace_top", "furnace_top", "furnace_side"), facing_2345(meta), "dispenser_front_horizontal"),
        24 => match meta {
            1 => tbs("Grès sculpté", "sandstone_top", "sandstone_bottom", "sandstone_carved"),
            2 => tbs("Grès lisse", "sandstone_top", "sandstone_bottom", "sandstone_smooth"),
            _ => tbs("Grès", "sandstone_top", "sandstone_bottom", "sandstone_normal"),
        },
        25 => all("Bloc musical", "noteblock"),
        30 => cross("Toile d'araignée", "web"),
        31 => {
            let mut i = match meta {
                0 => cross("Buisson mort", "deadbush"),
                2 => cross("Fougère", "fern"),
                _ => cross("Hautes herbes", "tallgrass"),
            };
            if meta != 0 {
                i.tint = Tint::Grass;
            }
            i
        }
        32 => cross("Buisson mort", "deadbush"),
        35 => all(leak(format!("Laine {}", COLORS_FR[meta as usize])), by_color!(meta, "wool_colored_")),
        37 => cross("Pissenlit", "flower_dandelion"),
        38 => match meta {
            1 => cross("Orchidée bleue", "flower_blue_orchid"),
            2 => cross("Allium", "flower_allium"),
            3 => cross("Houstonie bleue", "flower_houstonia"),
            4 => cross("Tulipe rouge", "flower_tulip_red"),
            5 => cross("Tulipe orange", "flower_tulip_orange"),
            6 => cross("Tulipe blanche", "flower_tulip_white"),
            7 => cross("Tulipe rose", "flower_tulip_pink"),
            8 => cross("Marguerite", "flower_oxeye_daisy"),
            _ => cross("Coquelicot", "flower_rose"),
        },
        39 => cross("Champignon brun", "mushroom_brown"),
        40 => cross("Champignon rouge", "mushroom_red"),
        41 => all("Bloc d'or", "gold_block"),
        42 => all("Bloc de fer", "iron_block"),
        43 => match meta & 7 {
            1 => tbs("Double dalle de grès", "sandstone_top", "sandstone_bottom", "sandstone_normal"),
            2 => all("Double dalle de bois", "planks_oak"),
            3 => all("Double dalle de pierre taillée", "cobblestone"),
            4 => all("Double dalle de briques", "brick"),
            5 => all("Double dalle de briques de pierre", "stonebrick"),
            6 => all("Double dalle de briques du Nether", "nether_brick"),
            7 => column("Double dalle de quartz", "quartz_block_top", "quartz_block_side"),
            _ => column("Double dalle de pierre", "stone_slab_top", "stone_slab_side"),
        },
        44 => {
            let base = match meta & 7 {
                1 => tbs("Dalle de grès", "sandstone_top", "sandstone_bottom", "sandstone_normal"),
                2 => all("Dalle de bois", "planks_oak"),
                3 => all("Dalle de pierre taillée", "cobblestone"),
                4 => all("Dalle de briques", "brick"),
                5 => all("Dalle de briques de pierre", "stonebrick"),
                6 => all("Dalle de briques du Nether", "nether_brick"),
                7 => column("Dalle de quartz", "quartz_block_top", "quartz_block_side"),
                _ => column("Dalle de pierre", "stone_slab_top", "stone_slab_side"),
            };
            if meta & 8 != 0 {
                boxed(base, 0.5, 1.0)
            } else {
                boxed(base, 0.0, 0.5)
            }
        }
        45 => all("Briques", "brick"),
        46 => tbs("TNT", "tnt_top", "tnt_bottom", "tnt_side"),
        47 => tbs("Bibliothèque", "planks_oak", "planks_oak", "bookshelf"),
        48 => all("Pierre moussue", "cobblestone_mossy"),
        49 => all("Obsidienne", "obsidian"),
        50 => cross("Torche", "torch_on"),
        52 => cutout(all("Générateur de monstres", "mob_spawner")),
        53 | 67 | 108 | 109 | 114 | 128 | 134 | 135 | 136 | 156 | 163 | 164 | 180 => {
            let (name, tex) = match id {
                53 => ("Escalier en chêne", "planks_oak"),
                67 => ("Escalier en pierre taillée", "cobblestone"),
                108 => ("Escalier en briques", "brick"),
                109 => ("Escalier en briques de pierre", "stonebrick"),
                114 => ("Escalier en briques du Nether", "nether_brick"),
                128 => ("Escalier en grès", "sandstone_normal"),
                134 => ("Escalier en sapin", "planks_spruce"),
                135 => ("Escalier en bouleau", "planks_birch"),
                136 => ("Escalier en acajou", "planks_jungle"),
                156 => ("Escalier en quartz", "quartz_block_side"),
                163 => ("Escalier en acacia", "planks_acacia"),
                164 => ("Escalier en chêne noir", "planks_big_oak"),
                _ => ("Escalier en grès rouge", "red_sandstone_normal"),
            };
            simplified(all(name, tex))
        }
        54 | 146 => simplified(all("Coffre", "planks_oak")),
        56 => all("Minerai de diamant", "diamond_ore"),
        57 => all("Bloc de diamant", "diamond_block"),
        58 => Info { tex: ["planks_oak", "crafting_table_top", "crafting_table_front", "crafting_table_side", "crafting_table_side", "crafting_table_front"], ..all("Établi", "crafting_table_side") },
        59 => cross("Blé", leak(format!("wheat_stage_{}", meta.min(7)))),
        60 => boxed(tbs("Terre labourée", if meta > 0 { "farmland_wet" } else { "farmland_dry" }, "dirt", "dirt"), 0.0, 0.9375),
        61 => front(tbs("Four", "furnace_top", "furnace_top", "furnace_side"), facing_2345(meta), "furnace_front_off"),
        62 => front(tbs("Four allumé", "furnace_top", "furnace_top", "furnace_side"), facing_2345(meta), "furnace_front_on"),
        73 | 74 => all("Minerai de redstone", "redstone_ore"),
        78 => boxed(all("Neige", "snow"), 0.0, ((meta & 7) + 1) as f32 / 8.0),
        79 => Info { opaque: false, translucent: true, ..all("Glace", "ice") },
        80 => all("Bloc de neige", "snow"),
        81 => simplified(tbs("Cactus", "cactus_top", "cactus_bottom", "cactus_side")),
        82 => all("Argile", "clay"),
        83 => cross("Canne à sucre", "reeds"),
        84 => tbs("Jukebox", "jukebox_top", "jukebox_side", "jukebox_side"),
        86 | 91 => {
            let face = match meta & 3 {
                0 => 3,
                1 => 4,
                2 => 2,
                _ => 5,
            };
            if id == 86 {
                front(column("Citrouille", "pumpkin_top", "pumpkin_side"), face, "pumpkin_face_off")
            } else {
                front(column("Citrouille-lanterne", "pumpkin_top", "pumpkin_side"), face, "pumpkin_face_on")
            }
        }
        87 => all("Netherrack", "netherrack"),
        88 => all("Sable des âmes", "soul_sand"),
        89 => all("Pierre lumineuse", "glowstone"),
        95 => Info { opaque: false, translucent: true, ..all(leak(format!("Verre teinté {}", COLORS_FR[meta as usize])), by_color!(meta, "glass_")) },
        97 => all("Pierre infestée", "stone"),
        98 => match meta {
            1 => all("Briques de pierre moussues", "stonebrick_mossy"),
            2 => all("Briques de pierre craquelées", "stonebrick_cracked"),
            3 => all("Briques de pierre sculptées", "stonebrick_carved"),
            _ => all("Briques de pierre", "stonebrick"),
        },
        103 => column("Pastèque", "melon_top", "melon_side"),
        110 => tbs("Mycélium", "mycelium_top", "dirt", "mycelium_side"),
        112 => all("Briques du Nether", "nether_brick"),
        121 => all("Pierre de l'End", "end_stone"),
        126 => {
            let base = all(leak(format!("Dalle de {}", WOODS_FR[(meta & 7).min(5) as usize])), planks(meta & 7));
            if meta & 8 != 0 {
                boxed(base, 0.5, 1.0)
            } else {
                boxed(base, 0.0, 0.5)
            }
        }
        125 => all(leak(format!("Double dalle de {}", WOODS_FR[(meta & 7).min(5) as usize])), planks(meta & 7)),
        129 => all("Minerai d'émeraude", "emerald_ore"),
        133 => all("Bloc d'émeraude", "emerald_block"),
        152 => all("Bloc de redstone", "redstone_block"),
        153 => all("Minerai de quartz du Nether", "quartz_ore"),
        155 => match meta {
            1 => column("Quartz sculpté", "quartz_block_chiseled_top", "quartz_block_chiseled"),
            2..=4 => column("Pilier de quartz", "quartz_block_lines_top", "quartz_block_lines"),
            _ => tbs("Bloc de quartz", "quartz_block_top", "quartz_block_bottom", "quartz_block_side"),
        },
        159 => all(leak(format!("Argile teinte {}", COLORS_FR[meta as usize])), by_color!(meta, "hardened_clay_stained_")),
        161 => leaves(4 + (meta & 1) as usize),
        162 => log(4 + (meta & 1) as usize, meta),
        165 => Info { opaque: false, translucent: true, ..all("Bloc de slime", "slime") },
        168 => match meta {
            1 => all("Briques de prismarine", "prismarine_bricks"),
            2 => all("Prismarine sombre", "prismarine_dark"),
            _ => all("Prismarine", "prismarine_rough"),
        },
        169 => all("Lanterne aquatique", "sea_lantern"),
        170 => column("Botte de foin", "hay_block_top", "hay_block_side"),
        171 => boxed(all(leak(format!("Tapis {}", COLORS_FR[meta as usize])), by_color!(meta, "wool_colored_")), 0.0, 0.0625),
        172 => all("Argile durcie", "hardened_clay"),
        173 => all("Bloc de charbon", "coal_block"),
        174 => all("Glace compacte", "ice_packed"),
        175 => {
            let mut i = cross(
                "Grande plante",
                match (meta & 8 != 0, meta & 7) {
                    (true, _) => "double_plant_grass_top",
                    (false, 0) => "double_plant_sunflower_bottom",
                    (false, 1) => "double_plant_syringa_bottom",
                    (false, 3) => "double_plant_fern_bottom",
                    (false, 4) => "double_plant_rose_bottom",
                    (false, 5) => "double_plant_paeonia_bottom",
                    _ => "double_plant_grass_bottom",
                },
            );
            if meta & 8 != 0 || matches!(meta & 7, 2 | 3) {
                i.tint = Tint::Grass;
            }
            i
        }
        179 => tbs("Grès rouge", "red_sandstone_top", "red_sandstone_bottom", "red_sandstone_normal"),
        _ => unknown(id),
    }
}

/// Colour multiplier of a tint (biome colours of plains, as 1.8.9 uses by default).
pub fn tint_rgb(t: Tint) -> [f32; 3] {
    let c = match t {
        Tint::None => return [1.0; 3],
        Tint::Grass => GRASS_COLOR,
        Tint::Foliage => FOLIAGE_COLOR,
        Tint::Color(c) => c,
    };
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// Blocks offered in the block picker (E).
pub fn palette() -> Vec<State> {
    let mut v = vec![st(1, 0), st(1, 1), st(1, 3), st(1, 5), st(2, 0), st(3, 0), st(4, 0), st(48, 0), st(7, 0), st(12, 0), st(12, 1), st(13, 0)];
    v.extend((0..6).map(|m| st(5, m)));
    v.extend((0..4).map(|m| st(17, m)));
    v.extend((0..2).map(|m| st(162, m)));
    v.extend((0..4).map(|m| st(18, m)));
    v.extend((0..2).map(|m| st(161, m)));
    v.extend([st(20, 0), st(45, 0), st(98, 0), st(98, 1), st(98, 2), st(98, 3), st(24, 0), st(24, 1), st(24, 2), st(179, 0), st(49, 0), st(87, 0), st(88, 0), st(89, 0), st(112, 0), st(121, 0)]);
    v.extend([st(14, 0), st(15, 0), st(16, 0), st(21, 0), st(56, 0), st(73, 0), st(129, 0), st(41, 0), st(42, 0), st(57, 0), st(22, 0), st(133, 0), st(152, 0), st(173, 0), st(155, 0)]);
    v.extend((0..16).map(|m| st(35, m)));
    v.extend((0..16).map(|m| st(159, m)));
    v.extend((0..16).map(|m| st(95, m)));
    v.extend([st(172, 0), st(82, 0), st(79, 0), st(174, 0), st(80, 0), st(46, 0), st(47, 0), st(58, 0), st(61, 2), st(86, 0), st(91, 0), st(103, 0), st(170, 0), st(168, 0), st(169, 0), st(165, 0), st(19, 0), st(25, 0), st(84, 0), st(110, 0)]);
    v.extend([st(44, 0), st(44, 3), st(44, 4), st(44, 5), st(126, 0), st(171, 0), st(78, 0)]);
    v.extend([st(37, 0), st(38, 0), st(38, 1), st(38, 2), st(38, 4), st(38, 8), st(31, 1), st(31, 2), st(6, 0), st(39, 0), st(40, 0), st(83, 0), st(50, 0), st(30, 0)]);
    v.extend([st(9, 0), st(11, 0)]);
    v
}
