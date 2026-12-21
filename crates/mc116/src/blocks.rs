//! Minecraft 1.16.1 block definitions, physics/lighting properties, and verified
//! `assets/minecraft/textures/block/<name>.png` stems from `minecraft-1.16.1-client-obf.jar`.

use serde::{Deserialize, Serialize};

/// Cardinal cube face orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Face {
    Top,
    Bottom,
    North,
    South,
    East,
    West,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Top,
        Face::Bottom,
        Face::North,
        Face::South,
        Face::East,
        Face::West,
    ];
}

/// Biome tint multiplier channel applied to a block face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TintKind {
    None,
    Grass,
    Foliage,
    Water,
}

/// Compact 1.16.1 block ID enum used in chunk sections, meshing, and raycasting.
#[repr(u16)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockId {
    #[default]
    Air = 0,
    Stone = 1,
    Granite = 2,
    Diorite = 3,
    Andesite = 4,
    GrassBlock = 5,
    Dirt = 6,
    CoarseDirt = 7,
    Podzol = 8,
    Cobblestone = 9,
    OakPlanks = 10,
    SprucePlanks = 11,
    BirchPlanks = 12,
    JunglePlanks = 13,
    AcaciaPlanks = 14,
    DarkOakPlanks = 15,
    OakLog = 16,
    SpruceLog = 17,
    BirchLog = 18,
    JungleLog = 19,
    AcaciaLog = 20,
    DarkOakLog = 21,
    OakLeaves = 22,
    SpruceLeaves = 23,
    BirchLeaves = 24,
    JungleLeaves = 25,
    AcaciaLeaves = 26,
    DarkOakLeaves = 27,
    Bedrock = 28,
    Water = 29,
    Lava = 30,
    Sand = 31,
    RedSand = 32,
    Gravel = 33,
    SnowBlock = 34,
    Snow = 35,
    Ice = 36,
    PackedIce = 37,
    Sandstone = 38,
    CutSandstone = 39,
    ChiseledSandstone = 40,
    SmoothSandstone = 41,
    Furnace = 42,
    BlastFurnace = 43,
    Campfire = 44,
    Chest = 45,
    MobSpawner = 46,
    Obsidian = 47,
    CryingObsidian = 48,
    Netherrack = 49,
    MagmaBlock = 50,
    Prismarine = 51,
    PrismarineBricks = 52,
    DarkPrismarine = 53,
    SeaLantern = 54,
    Clay = 55,
    Terracotta = 56,
    Cactus = 57,
    SugarCane = 58,
    Grass = 59,
    Glass = 60,
    CraftingTable = 61,
    Torch = 62,
    CoalOre = 63,
    IronOre = 64,
    GoldOre = 65,
    DiamondOre = 66,
    RedstoneOre = 67,
    LapisOre = 68,
    Brick = 69,
    StoneBricks = 70,
    Bookshelf = 71,
    HayBlock = 72,
    MossyCobblestone = 73,
    Sponge = 74,
    DeadBush = 75,
    Pumpkin = 76,
    CarvedPumpkin = 77,
    Melon = 78,
    Mycelium = 79,
    SmoothStone = 80,
    CobblestoneSlab = 81,
}

pub const BLOCK_COUNT: usize = 82;

pub const ALL_BLOCKS: [BlockId; BLOCK_COUNT] = [
    BlockId::Air,
    BlockId::Stone,
    BlockId::Granite,
    BlockId::Diorite,
    BlockId::Andesite,
    BlockId::GrassBlock,
    BlockId::Dirt,
    BlockId::CoarseDirt,
    BlockId::Podzol,
    BlockId::Cobblestone,
    BlockId::OakPlanks,
    BlockId::SprucePlanks,
    BlockId::BirchPlanks,
    BlockId::JunglePlanks,
    BlockId::AcaciaPlanks,
    BlockId::DarkOakPlanks,
    BlockId::OakLog,
    BlockId::SpruceLog,
    BlockId::BirchLog,
    BlockId::JungleLog,
    BlockId::AcaciaLog,
    BlockId::DarkOakLog,
    BlockId::OakLeaves,
    BlockId::SpruceLeaves,
    BlockId::BirchLeaves,
    BlockId::JungleLeaves,
    BlockId::AcaciaLeaves,
    BlockId::DarkOakLeaves,
    BlockId::Bedrock,
    BlockId::Water,
    BlockId::Lava,
    BlockId::Sand,
    BlockId::RedSand,
    BlockId::Gravel,
    BlockId::SnowBlock,
    BlockId::Snow,
    BlockId::Ice,
    BlockId::PackedIce,
    BlockId::Sandstone,
    BlockId::CutSandstone,
    BlockId::ChiseledSandstone,
    BlockId::SmoothSandstone,
    BlockId::Furnace,
    BlockId::BlastFurnace,
    BlockId::Campfire,
    BlockId::Chest,
    BlockId::MobSpawner,
    BlockId::Obsidian,
    BlockId::CryingObsidian,
    BlockId::Netherrack,
    BlockId::MagmaBlock,
    BlockId::Prismarine,
    BlockId::PrismarineBricks,
    BlockId::DarkPrismarine,
    BlockId::SeaLantern,
    BlockId::Clay,
    BlockId::Terracotta,
    BlockId::Cactus,
    BlockId::SugarCane,
    BlockId::Grass,
    BlockId::Glass,
    BlockId::CraftingTable,
    BlockId::Torch,
    BlockId::CoalOre,
    BlockId::IronOre,
    BlockId::GoldOre,
    BlockId::DiamondOre,
    BlockId::RedstoneOre,
    BlockId::LapisOre,
    BlockId::Brick,
    BlockId::StoneBricks,
    BlockId::Bookshelf,
    BlockId::HayBlock,
    BlockId::MossyCobblestone,
    BlockId::Sponge,
    BlockId::DeadBush,
    BlockId::Pumpkin,
    BlockId::CarvedPumpkin,
    BlockId::Melon,
    BlockId::Mycelium,
    BlockId::SmoothStone,
    BlockId::CobblestoneSlab,
];

impl BlockId {
    #[inline]
    pub const fn all_blocks() -> &'static [BlockId] {
        &ALL_BLOCKS
    }

    #[inline]
    pub const fn as_u16(self) -> u16 {
        self as u16
    }

    #[inline]
    pub fn from_u16(raw: u16) -> Self {
        ALL_BLOCKS.get(raw as usize).copied().unwrap_or(BlockId::Air)
    }

    #[inline]
    pub const fn is_liquid(self) -> bool {
        matches!(self, BlockId::Water | BlockId::Lava)
    }

    #[inline]
    pub const fn is_solid(self) -> bool {
        !matches!(
            self,
            BlockId::Air
                | BlockId::Water
                | BlockId::Lava
                | BlockId::SugarCane
                | BlockId::Grass
                | BlockId::Torch
                | BlockId::DeadBush
        )
    }

    #[inline]
    pub const fn is_opaque(self) -> bool {
        !matches!(
            self,
            BlockId::Air
                | BlockId::Water
                | BlockId::Lava
                | BlockId::Ice
                | BlockId::Glass
                | BlockId::OakLeaves
                | BlockId::SpruceLeaves
                | BlockId::BirchLeaves
                | BlockId::JungleLeaves
                | BlockId::AcaciaLeaves
                | BlockId::DarkOakLeaves
                | BlockId::MobSpawner
                | BlockId::Campfire
                | BlockId::Chest
                | BlockId::Cactus
                | BlockId::SugarCane
                | BlockId::Grass
                | BlockId::Torch
                | BlockId::DeadBush
                | BlockId::Snow
                | BlockId::CobblestoneSlab
        )
    }

    #[inline]
    pub const fn is_transparent(self) -> bool {
        !self.is_opaque()
    }

    #[inline]
    pub const fn is_breakable(self) -> bool {
        !matches!(self, BlockId::Air | BlockId::Bedrock | BlockId::Water | BlockId::Lava)
    }

    #[inline]
    pub const fn light_emission(self) -> u8 {
        match self {
            BlockId::Lava | BlockId::SeaLantern | BlockId::Campfire => 15,
            BlockId::Torch => 14,
            BlockId::Furnace | BlockId::BlastFurnace => 13,
            BlockId::CryingObsidian => 10,
            BlockId::RedstoneOre => 9,
            BlockId::MagmaBlock => 3,
            _ => 0,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            BlockId::Air => "air",
            BlockId::Stone => "stone",
            BlockId::Granite => "granite",
            BlockId::Diorite => "diorite",
            BlockId::Andesite => "andesite",
            BlockId::GrassBlock => "grass_block",
            BlockId::Dirt => "dirt",
            BlockId::CoarseDirt => "coarse_dirt",
            BlockId::Podzol => "podzol",
            BlockId::Cobblestone => "cobblestone",
            BlockId::OakPlanks => "oak_planks",
            BlockId::SprucePlanks => "spruce_planks",
            BlockId::BirchPlanks => "birch_planks",
            BlockId::JunglePlanks => "jungle_planks",
            BlockId::AcaciaPlanks => "acacia_planks",
            BlockId::DarkOakPlanks => "dark_oak_planks",
            BlockId::OakLog => "oak_log",
            BlockId::SpruceLog => "spruce_log",
            BlockId::BirchLog => "birch_log",
            BlockId::JungleLog => "jungle_log",
            BlockId::AcaciaLog => "acacia_log",
            BlockId::DarkOakLog => "dark_oak_log",
            BlockId::OakLeaves => "oak_leaves",
            BlockId::SpruceLeaves => "spruce_leaves",
            BlockId::BirchLeaves => "birch_leaves",
            BlockId::JungleLeaves => "jungle_leaves",
            BlockId::AcaciaLeaves => "acacia_leaves",
            BlockId::DarkOakLeaves => "dark_oak_leaves",
            BlockId::Bedrock => "bedrock",
            BlockId::Water => "water",
            BlockId::Lava => "lava",
            BlockId::Sand => "sand",
            BlockId::RedSand => "red_sand",
            BlockId::Gravel => "gravel",
            BlockId::SnowBlock => "snow_block",
            BlockId::Snow => "snow",
            BlockId::Ice => "ice",
            BlockId::PackedIce => "packed_ice",
            BlockId::Sandstone => "sandstone",
            BlockId::CutSandstone => "cut_sandstone",
            BlockId::ChiseledSandstone => "chiseled_sandstone",
            BlockId::SmoothSandstone => "smooth_sandstone",
            BlockId::Furnace => "furnace",
            BlockId::BlastFurnace => "blast_furnace",
            BlockId::Campfire => "campfire",
            BlockId::Chest => "chest",
            BlockId::MobSpawner => "spawner",
            BlockId::Obsidian => "obsidian",
            BlockId::CryingObsidian => "crying_obsidian",
            BlockId::Netherrack => "netherrack",
            BlockId::MagmaBlock => "magma_block",
            BlockId::Prismarine => "prismarine",
            BlockId::PrismarineBricks => "prismarine_bricks",
            BlockId::DarkPrismarine => "dark_prismarine",
            BlockId::SeaLantern => "sea_lantern",
            BlockId::Clay => "clay",
            BlockId::Terracotta => "terracotta",
            BlockId::Cactus => "cactus",
            BlockId::SugarCane => "sugar_cane",
            BlockId::Grass => "grass",
            BlockId::Glass => "glass",
            BlockId::CraftingTable => "crafting_table",
            BlockId::Torch => "torch",
            BlockId::CoalOre => "coal_ore",
            BlockId::IronOre => "iron_ore",
            BlockId::GoldOre => "gold_ore",
            BlockId::DiamondOre => "diamond_ore",
            BlockId::RedstoneOre => "redstone_ore",
            BlockId::LapisOre => "lapis_ore",
            BlockId::Brick => "bricks",
            BlockId::StoneBricks => "stone_bricks",
            BlockId::Bookshelf => "bookshelf",
            BlockId::HayBlock => "hay_block",
            BlockId::MossyCobblestone => "mossy_cobblestone",
            BlockId::Sponge => "sponge",
            BlockId::DeadBush => "dead_bush",
            BlockId::Pumpkin => "pumpkin",
            BlockId::CarvedPumpkin => "carved_pumpkin",
            BlockId::Melon => "melon",
            BlockId::Mycelium => "mycelium",
            BlockId::SmoothStone => "smooth_stone",
            BlockId::CobblestoneSlab => "cobblestone_slab",
        }
    }

    /// Exact PNG stem under `assets/minecraft/textures/block/<stem>.png` in 1.16.1 `client.jar`.
    /// Every stem returned for non-air blocks was verified against `minecraft-1.16.1-client-obf.jar`.
    pub const fn texture_name(self, face: Face) -> &'static str {
        match self {
            BlockId::Air => "stone",
            BlockId::Stone => "stone",
            BlockId::Granite => "granite",
            BlockId::Diorite => "diorite",
            BlockId::Andesite => "andesite",
            BlockId::GrassBlock => match face {
                Face::Top => "grass_block_top",
                Face::Bottom => "dirt",
                _ => "grass_block_side",
            },
            BlockId::Dirt => "dirt",
            BlockId::CoarseDirt => "coarse_dirt",
            BlockId::Podzol => match face {
                Face::Top => "podzol_top",
                Face::Bottom => "dirt",
                _ => "podzol_side",
            },
            BlockId::Cobblestone => "cobblestone",
            BlockId::OakPlanks => "oak_planks",
            BlockId::SprucePlanks => "spruce_planks",
            BlockId::BirchPlanks => "birch_planks",
            BlockId::JunglePlanks => "jungle_planks",
            BlockId::AcaciaPlanks => "acacia_planks",
            BlockId::DarkOakPlanks => "dark_oak_planks",
            BlockId::OakLog => match face {
                Face::Top | Face::Bottom => "oak_log_top",
                _ => "oak_log",
            },
            BlockId::SpruceLog => match face {
                Face::Top | Face::Bottom => "spruce_log_top",
                _ => "spruce_log",
            },
            BlockId::BirchLog => match face {
                Face::Top | Face::Bottom => "birch_log_top",
                _ => "birch_log",
            },
            BlockId::JungleLog => match face {
                Face::Top | Face::Bottom => "jungle_log_top",
                _ => "jungle_log",
            },
            BlockId::AcaciaLog => match face {
                Face::Top | Face::Bottom => "acacia_log_top",
                _ => "acacia_log",
            },
            BlockId::DarkOakLog => match face {
                Face::Top | Face::Bottom => "dark_oak_log_top",
                _ => "dark_oak_log",
            },
            BlockId::OakLeaves => "oak_leaves",
            BlockId::SpruceLeaves => "spruce_leaves",
            BlockId::BirchLeaves => "birch_leaves",
            BlockId::JungleLeaves => "jungle_leaves",
            BlockId::AcaciaLeaves => "acacia_leaves",
            BlockId::DarkOakLeaves => "dark_oak_leaves",
            BlockId::Bedrock => "bedrock",
            BlockId::Water => "water_still",
            BlockId::Lava => "lava_still",
            BlockId::Sand => "sand",
            BlockId::RedSand => "red_sand",
            BlockId::Gravel => "gravel",
            BlockId::SnowBlock | BlockId::Snow => "snow",
            BlockId::Ice => "ice",
            BlockId::PackedIce => "packed_ice",
            BlockId::Sandstone => match face {
                Face::Top => "sandstone_top",
                Face::Bottom => "sandstone_bottom",
                _ => "sandstone",
            },
            BlockId::CutSandstone => match face {
                Face::Top => "sandstone_top",
                Face::Bottom => "sandstone_bottom",
                _ => "cut_sandstone",
            },
            BlockId::ChiseledSandstone => match face {
                Face::Top => "sandstone_top",
                Face::Bottom => "sandstone_bottom",
                _ => "chiseled_sandstone",
            },
            BlockId::SmoothSandstone => "sandstone_top",
            BlockId::Furnace => match face {
                Face::Top | Face::Bottom => "furnace_top",
                Face::North => "furnace_front",
                _ => "furnace_side",
            },
            BlockId::BlastFurnace => match face {
                Face::Top | Face::Bottom => "blast_furnace_top",
                Face::North => "blast_furnace_front",
                _ => "blast_furnace_side",
            },
            BlockId::Campfire => match face {
                Face::Top => "campfire_fire",
                Face::Bottom => "campfire_log",
                _ => "campfire_log_lit",
            },
            // Chest is entity-rendered in 1.16.1 (no PNG under textures/block/); use oak_planks stem.
            BlockId::Chest => "oak_planks",
            BlockId::MobSpawner => "spawner",
            BlockId::Obsidian => "obsidian",
            BlockId::CryingObsidian => "crying_obsidian",
            BlockId::Netherrack => "netherrack",
            BlockId::MagmaBlock => "magma",
            BlockId::Prismarine => "prismarine",
            BlockId::PrismarineBricks => "prismarine_bricks",
            BlockId::DarkPrismarine => "dark_prismarine",
            BlockId::SeaLantern => "sea_lantern",
            BlockId::Clay => "clay",
            BlockId::Terracotta => "terracotta",
            BlockId::Cactus => match face {
                Face::Top => "cactus_top",
                Face::Bottom => "cactus_bottom",
                _ => "cactus_side",
            },
            BlockId::SugarCane => "sugar_cane",
            BlockId::Grass => "grass",
            BlockId::Glass => "glass",
            BlockId::CraftingTable => match face {
                Face::Top => "crafting_table_top",
                Face::Bottom => "oak_planks",
                Face::North | Face::South => "crafting_table_front",
                _ => "crafting_table_side",
            },
            BlockId::Torch => "torch",
            BlockId::CoalOre => "coal_ore",
            BlockId::IronOre => "iron_ore",
            BlockId::GoldOre => "gold_ore",
            BlockId::DiamondOre => "diamond_ore",
            BlockId::RedstoneOre => "redstone_ore",
            BlockId::LapisOre => "lapis_ore",
            BlockId::Brick => "bricks",
            BlockId::StoneBricks => "stone_bricks",
            BlockId::Bookshelf => match face {
                Face::Top | Face::Bottom => "oak_planks",
                _ => "bookshelf",
            },
            BlockId::HayBlock => match face {
                Face::Top | Face::Bottom => "hay_block_top",
                _ => "hay_block_side",
            },
            BlockId::MossyCobblestone => "mossy_cobblestone",
            BlockId::Sponge => "sponge",
            BlockId::DeadBush => "dead_bush",
            BlockId::Pumpkin => match face {
                Face::Top | Face::Bottom => "pumpkin_top",
                _ => "pumpkin_side",
            },
            BlockId::CarvedPumpkin => match face {
                Face::Top | Face::Bottom => "pumpkin_top",
                Face::North => "carved_pumpkin",
                _ => "pumpkin_side",
            },
            BlockId::Melon => match face {
                Face::Top | Face::Bottom => "melon_top",
                _ => "melon_side",
            },
            BlockId::Mycelium => match face {
                Face::Top => "mycelium_top",
                Face::Bottom => "dirt",
                _ => "mycelium_side",
            },
            BlockId::SmoothStone => "smooth_stone",
            BlockId::CobblestoneSlab => "cobblestone",
        }
    }

    #[inline]
    pub const fn tint(self, face: Face) -> TintKind {
        match self {
            BlockId::GrassBlock => match face {
                Face::Top => TintKind::Grass,
                _ => TintKind::None,
            },
            BlockId::Grass | BlockId::SugarCane => TintKind::Grass,
            BlockId::OakLeaves
            | BlockId::SpruceLeaves
            | BlockId::BirchLeaves
            | BlockId::JungleLeaves
            | BlockId::AcaciaLeaves
            | BlockId::DarkOakLeaves => TintKind::Foliage,
            BlockId::Water => TintKind::Water,
            _ => TintKind::None,
        }
    }

    /// Approximate representative RGB color for fallback rendering / minimaps / solid atlases.
    pub const fn avg_rgb(self) -> [u8; 3] {
        match self {
            BlockId::Air => [0, 0, 0],
            BlockId::Stone => [125, 125, 125],
            BlockId::Granite => [149, 103, 86],
            BlockId::Diorite => [188, 188, 188],
            BlockId::Andesite => [136, 136, 136],
            BlockId::GrassBlock => [102, 148, 66],
            BlockId::Dirt => [134, 96, 67],
            BlockId::CoarseDirt => [119, 85, 59],
            BlockId::Podzol => [92, 62, 34],
            BlockId::Cobblestone => [122, 122, 122],
            BlockId::OakPlanks => [162, 130, 78],
            BlockId::SprucePlanks => [114, 84, 48],
            BlockId::BirchPlanks => [192, 175, 121],
            BlockId::JunglePlanks => [160, 115, 80],
            BlockId::AcaciaPlanks => [168, 90, 50],
            BlockId::DarkOakPlanks => [66, 43, 20],
            BlockId::OakLog => [109, 85, 50],
            BlockId::SpruceLog => [58, 37, 16],
            BlockId::BirchLog => [216, 215, 210],
            BlockId::JungleLog => [85, 67, 25],
            BlockId::AcaciaLog => [103, 96, 86],
            BlockId::DarkOakLog => [60, 46, 26],
            BlockId::OakLeaves => [62, 118, 38],
            BlockId::SpruceLeaves => [46, 78, 46],
            BlockId::BirchLeaves => [94, 136, 64],
            BlockId::JungleLeaves => [58, 128, 32],
            BlockId::AcaciaLeaves => [82, 126, 38],
            BlockId::DarkOakLeaves => [46, 94, 24],
            BlockId::Bedrock => [85, 85, 85],
            BlockId::Water => [52, 92, 206],
            BlockId::Lava => [216, 98, 22],
            BlockId::Sand => [219, 207, 163],
            BlockId::RedSand => [190, 102, 33],
            BlockId::Gravel => [131, 127, 126],
            BlockId::SnowBlock | BlockId::Snow => [244, 248, 250],
            BlockId::Ice => [145, 183, 253],
            BlockId::PackedIce => [141, 180, 250],
            BlockId::Sandstone => [216, 203, 155],
            BlockId::CutSandstone => [218, 206, 160],
            BlockId::ChiseledSandstone => [216, 202, 154],
            BlockId::SmoothSandstone => [223, 214, 170],
            BlockId::Furnace => [110, 110, 110],
            BlockId::BlastFurnace => [84, 84, 86],
            BlockId::Campfire => [186, 102, 36],
            BlockId::Chest => [164, 114, 42],
            BlockId::MobSpawner => [38, 60, 74],
            BlockId::Obsidian => [20, 18, 29],
            BlockId::CryingObsidian => [72, 24, 132],
            BlockId::Netherrack => [102, 42, 42],
            BlockId::MagmaBlock => [142, 63, 31],
            BlockId::Prismarine => [99, 156, 151],
            BlockId::PrismarineBricks => [99, 171, 158],
            BlockId::DarkPrismarine => [51, 91, 75],
            BlockId::SeaLantern => [172, 199, 190],
            BlockId::Clay => [160, 166, 179],
            BlockId::Terracotta => [152, 94, 67],
            BlockId::Cactus => [85, 125, 44],
            BlockId::SugarCane => [148, 192, 101],
            BlockId::Grass => [92, 146, 52],
            BlockId::Glass => [204, 232, 242],
            BlockId::CraftingTable => [124, 78, 44],
            BlockId::Torch => [238, 198, 92],
            BlockId::CoalOre => [105, 105, 105],
            BlockId::IronOre => [136, 130, 127],
            BlockId::GoldOre => [143, 140, 125],
            BlockId::DiamondOre => [120, 146, 148],
            BlockId::RedstoneOre => [136, 104, 104],
            BlockId::LapisOre => [106, 116, 140],
            BlockId::Brick => [150, 97, 83],
            BlockId::StoneBricks => [122, 121, 122],
            BlockId::Bookshelf => [118, 92, 58],
            BlockId::HayBlock => [166, 139, 32],
            BlockId::MossyCobblestone => [109, 118, 100],
            BlockId::Sponge => [195, 192, 74],
            BlockId::DeadBush => [124, 88, 48],
            BlockId::Pumpkin => [198, 118, 24],
            BlockId::CarvedPumpkin => [162, 92, 20],
            BlockId::Melon => [112, 146, 38],
            BlockId::Mycelium => [111, 98, 101],
            BlockId::SmoothStone => [158, 158, 158],
            BlockId::CobblestoneSlab => [122, 122, 122],
        }
    }
}
