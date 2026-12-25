//! Minecraft 1.16.1 block definitions, physics/lighting/shape properties, and verified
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

/// Geometric shape category used by the mesher and face-culling logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockShape {
    FullCube,
    SlabBottom,
    Stairs,
    Fence,
    Wall,
    ThinPane,
    Path15,
    SnowLayer,
    Carpet,
    CrossPlant,
    Torch,
    Lantern,
    Bed,
    Chest,
    Campfire,
    Door,
    Trapdoor,
    Bell,
    Fluid,
    Air,
}

/// Compact 1.16.1 block ID enum used in chunk sections, meshing, and raycasting.
///
/// Discriminants `0..=81` are strictly preserved for backward compatibility with existing
/// chunk/preview/light/diff code. New Vanilla 1.16.1 structure & terrain blocks start at `82`.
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

    // --- Ice & Stone/Polished/Brick variants ---
    BlueIce = 82,
    PolishedGranite = 83,
    PolishedDiorite = 84,
    PolishedAndesite = 85,
    MossyStoneBricks = 86,
    CrackedStoneBricks = 87,
    ChiseledStoneBricks = 88,

    // --- Wood & Stripped Logs / Woods ---
    SpruceWood = 89,
    AcaciaWood = 90,
    OakWood = 91,
    BirchWood = 92,
    JungleWood = 93,
    DarkOakWood = 94,
    StrippedOakLog = 95,
    StrippedSpruceLog = 96,
    StrippedBirchLog = 97,
    StrippedJungleLog = 98,
    StrippedAcaciaLog = 99,
    StrippedDarkOakLog = 100,
    StrippedOakWood = 101,
    StrippedSpruceWood = 102,

    // --- Slabs ---
    OakSlab = 103,
    SpruceSlab = 104,
    BirchSlab = 105,
    JungleSlab = 106,
    AcaciaSlab = 107,
    DarkOakSlab = 108,
    StoneSlab = 109,
    SmoothStoneSlab = 110,
    SandstoneSlab = 111,
    SmoothSandstoneSlab = 112,
    RedSandstoneSlab = 113,
    MossyCobblestoneSlab = 114,
    StoneBrickSlab = 115,
    DioriteSlab = 116,
    GraniteSlab = 117,
    AndesiteSlab = 118,
    BrickSlab = 119,
    NetherBrickSlab = 120,
    QuartzSlab = 121,

    // --- Stairs ---
    OakStairs = 122,
    SpruceStairs = 123,
    BirchStairs = 124,
    JungleStairs = 125,
    AcaciaStairs = 126,
    DarkOakStairs = 127,
    CobblestoneStairs = 128,
    MossyCobblestoneStairs = 129,
    StoneBrickStairs = 130,
    DioriteStairs = 131,
    GraniteStairs = 132,
    AndesiteStairs = 133,
    SandstoneStairs = 134,
    SmoothSandstoneStairs = 135,
    RedSandstoneStairs = 136,
    BrickStairs = 137,
    NetherBrickStairs = 138,
    QuartzStairs = 139,

    // --- Fences & Fence Gates ---
    OakFence = 140,
    SpruceFence = 141,
    BirchFence = 142,
    JungleFence = 143,
    AcaciaFence = 144,
    DarkOakFence = 145,
    NetherBrickFence = 146,
    OakFenceGate = 147,
    SpruceFenceGate = 148,
    BirchFenceGate = 149,
    JungleFenceGate = 150,
    AcaciaFenceGate = 151,
    DarkOakFenceGate = 152,

    // --- Walls ---
    CobblestoneWall = 153,
    MossyCobblestoneWall = 154,
    StoneBrickWall = 155,
    DioriteWall = 156,
    GraniteWall = 157,
    AndesiteWall = 158,
    SandstoneWall = 159,
    RedSandstoneWall = 160,
    BrickWall = 161,
    NetherBrickWall = 162,
    BlackstoneWall = 163,

    // --- Doors & Trapdoors ---
    OakDoor = 164,
    SpruceDoor = 165,
    BirchDoor = 166,
    JungleDoor = 167,
    AcaciaDoor = 168,
    DarkOakDoor = 169,
    IronDoor = 170,
    OakTrapdoor = 171,
    SpruceTrapdoor = 172,
    BirchTrapdoor = 173,
    JungleTrapdoor = 174,
    AcaciaTrapdoor = 175,
    DarkOakTrapdoor = 176,
    IronTrapdoor = 177,

    // --- Village Terrain, Workstations & Props ---
    GrassPath = 178,
    Farmland = 179,
    Barrel = 180,
    Bell = 181,
    BrewingStand = 182,
    CartographyTable = 183,
    Cauldron = 184,
    Composter = 185,
    FletchingTable = 186,
    Grindstone = 187,
    Lectern = 188,
    Loom = 189,
    SmithingTable = 190,
    Smoker = 191,
    Stonecutter = 192,
    Lantern = 193,
    SoulLantern = 194,
    Chain = 195,
    IronBars = 196,
    Ladder = 197,
    Cobweb = 198,
    GlassPane = 199,
    WhiteStainedGlassPane = 200,
    OrangeStainedGlassPane = 201,
    YellowStainedGlassPane = 202,
    RedstoneTorch = 203,
    SoulTorch = 204,
    OakWallSign = 205,
    SpruceWallSign = 206,
    WhiteWallBanner = 207,
    BrownWallBanner = 208,
    OakPressurePlate = 209,
    SprucePressurePlate = 210,
    AcaciaPressurePlate = 211,
    StonePressurePlate = 212,
    JungleButton = 213,
    StoneButton = 214,

    // --- Beds ---
    WhiteBed = 215,
    OrangeBed = 216,
    YellowBed = 217,
    LimeBed = 218,
    GreenBed = 219,
    CyanBed = 220,
    BlueBed = 221,
    PurpleBed = 222,
    RedBed = 223,

    // --- Carpets ---
    WhiteCarpet = 224,
    OrangeCarpet = 225,
    YellowCarpet = 226,
    LimeCarpet = 227,
    GreenCarpet = 228,
    LightGrayCarpet = 229,
    BlueCarpet = 230,
    PurpleCarpet = 231,
    RedCarpet = 232,

    // --- Wool (all 16 colors) ---
    WhiteWool = 233,
    OrangeWool = 234,
    MagentaWool = 235,
    LightBlueWool = 236,
    YellowWool = 237,
    LimeWool = 238,
    PinkWool = 239,
    GrayWool = 240,
    LightGrayWool = 241,
    CyanWool = 242,
    PurpleWool = 243,
    BlueWool = 244,
    BrownWool = 245,
    GreenWool = 246,
    RedWool = 247,
    BlackWool = 248,

    // --- Colored Terracotta (all 16 colors) ---
    WhiteTerracotta = 249,
    OrangeTerracotta = 250,
    MagentaTerracotta = 251,
    LightBlueTerracotta = 252,
    YellowTerracotta = 253,
    LimeTerracotta = 254,
    PinkTerracotta = 255,
    GrayTerracotta = 256,
    LightGrayTerracotta = 257,
    CyanTerracotta = 258,
    PurpleTerracotta = 259,
    BlueTerracotta = 260,
    BrownTerracotta = 261,
    GreenTerracotta = 262,
    RedTerracotta = 263,
    BlackTerracotta = 264,

    // --- Glazed Terracotta (village variants) ---
    WhiteGlazedTerracotta = 265,
    OrangeGlazedTerracotta = 266,
    LightBlueGlazedTerracotta = 267,
    YellowGlazedTerracotta = 268,
    LimeGlazedTerracotta = 269,
    PurpleGlazedTerracotta = 270,

    // --- Crops, Plants, Flowers, Saplings, Pots ---
    Wheat = 271,
    Carrots = 272,
    Potatoes = 273,
    Beetroots = 274,
    MelonStem = 275,
    PumpkinStem = 276,
    Bamboo = 277,
    SweetBerryBush = 278,
    TallGrass = 279,
    Fern = 280,
    LargeFern = 281,
    Vine = 282,
    LilyPad = 283,
    SeaPickle = 284,
    Seagrass = 285,
    TallSeagrass = 286,
    Kelp = 287,
    Dandelion = 288,
    Poppy = 289,
    BlueOrchid = 290,
    Allium = 291,
    AzureBluet = 292,
    RedTulip = 293,
    OrangeTulip = 294,
    WhiteTulip = 295,
    PinkTulip = 296,
    OxeyeDaisy = 297,
    Cornflower = 298,
    LilyOfTheValley = 299,
    Sunflower = 300,
    Lilac = 301,
    RoseBush = 302,
    Peony = 303,
    BrownMushroom = 304,
    RedMushroom = 305,
    BrownMushroomBlock = 306,
    RedMushroomBlock = 307,
    MushroomStem = 308,
    OakSapling = 309,
    SpruceSapling = 310,
    BirchSapling = 311,
    JungleSapling = 312,
    AcaciaSapling = 313,
    DarkOakSapling = 314,
    FlowerPot = 315,
    PottedCactus = 316,
    PottedDandelion = 317,
    PottedDeadBush = 318,
    PottedPoppy = 319,
    PottedSpruceSapling = 320,

    // --- Ruined Portals, Nether, Quartz, Red Sandstone, Temples, Monuments, Ores & Metal ---
    GildedBlackstone = 321,
    Blackstone = 322,
    PolishedBlackstone = 323,
    PolishedBlackstoneBricks = 324,
    CrackedPolishedBlackstoneBricks = 325,
    ChiseledPolishedBlackstone = 326,
    NetherBricks = 327,
    CrackedNetherBricks = 328,
    ChiseledNetherBricks = 329,
    QuartzBlock = 330,
    ChiseledQuartzBlock = 331,
    QuartzPillar = 332,
    Glowstone = 333,
    SoulSand = 334,
    SoulSoil = 335,
    Basalt = 336,
    PolishedBasalt = 337,
    NetherGoldOre = 338,
    NetherQuartzOre = 339,
    GoldBlock = 340,
    IronBlock = 341,
    EmeraldBlock = 342,
    EmeraldOre = 343,
    DiamondBlock = 344,
    CoalBlock = 345,
    LapisBlock = 346,
    RedstoneBlock = 347,
    WetSponge = 348,
    RedSandstone = 349,
    CutRedSandstone = 350,
    ChiseledRedSandstone = 351,
    SmoothRedSandstone = 352,
    BoneBlock = 353,
    JackOLantern = 354,
    Tnt = 355,
    Dispenser = 356,
    Piston = 357,
    StickyPiston = 358,
    Lever = 359,
    TripwireHook = 360,
    Tripwire = 361,
    Repeater = 362,
    Comparator = 363,
    WhiteStainedGlass = 364,
    OrangeStainedGlass = 365,
    YellowStainedGlass = 366,
}

pub const BLOCK_COUNT: usize = 367;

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
    BlockId::BlueIce,
    BlockId::PolishedGranite,
    BlockId::PolishedDiorite,
    BlockId::PolishedAndesite,
    BlockId::MossyStoneBricks,
    BlockId::CrackedStoneBricks,
    BlockId::ChiseledStoneBricks,
    BlockId::SpruceWood,
    BlockId::AcaciaWood,
    BlockId::OakWood,
    BlockId::BirchWood,
    BlockId::JungleWood,
    BlockId::DarkOakWood,
    BlockId::StrippedOakLog,
    BlockId::StrippedSpruceLog,
    BlockId::StrippedBirchLog,
    BlockId::StrippedJungleLog,
    BlockId::StrippedAcaciaLog,
    BlockId::StrippedDarkOakLog,
    BlockId::StrippedOakWood,
    BlockId::StrippedSpruceWood,
    BlockId::OakSlab,
    BlockId::SpruceSlab,
    BlockId::BirchSlab,
    BlockId::JungleSlab,
    BlockId::AcaciaSlab,
    BlockId::DarkOakSlab,
    BlockId::StoneSlab,
    BlockId::SmoothStoneSlab,
    BlockId::SandstoneSlab,
    BlockId::SmoothSandstoneSlab,
    BlockId::RedSandstoneSlab,
    BlockId::MossyCobblestoneSlab,
    BlockId::StoneBrickSlab,
    BlockId::DioriteSlab,
    BlockId::GraniteSlab,
    BlockId::AndesiteSlab,
    BlockId::BrickSlab,
    BlockId::NetherBrickSlab,
    BlockId::QuartzSlab,
    BlockId::OakStairs,
    BlockId::SpruceStairs,
    BlockId::BirchStairs,
    BlockId::JungleStairs,
    BlockId::AcaciaStairs,
    BlockId::DarkOakStairs,
    BlockId::CobblestoneStairs,
    BlockId::MossyCobblestoneStairs,
    BlockId::StoneBrickStairs,
    BlockId::DioriteStairs,
    BlockId::GraniteStairs,
    BlockId::AndesiteStairs,
    BlockId::SandstoneStairs,
    BlockId::SmoothSandstoneStairs,
    BlockId::RedSandstoneStairs,
    BlockId::BrickStairs,
    BlockId::NetherBrickStairs,
    BlockId::QuartzStairs,
    BlockId::OakFence,
    BlockId::SpruceFence,
    BlockId::BirchFence,
    BlockId::JungleFence,
    BlockId::AcaciaFence,
    BlockId::DarkOakFence,
    BlockId::NetherBrickFence,
    BlockId::OakFenceGate,
    BlockId::SpruceFenceGate,
    BlockId::BirchFenceGate,
    BlockId::JungleFenceGate,
    BlockId::AcaciaFenceGate,
    BlockId::DarkOakFenceGate,
    BlockId::CobblestoneWall,
    BlockId::MossyCobblestoneWall,
    BlockId::StoneBrickWall,
    BlockId::DioriteWall,
    BlockId::GraniteWall,
    BlockId::AndesiteWall,
    BlockId::SandstoneWall,
    BlockId::RedSandstoneWall,
    BlockId::BrickWall,
    BlockId::NetherBrickWall,
    BlockId::BlackstoneWall,
    BlockId::OakDoor,
    BlockId::SpruceDoor,
    BlockId::BirchDoor,
    BlockId::JungleDoor,
    BlockId::AcaciaDoor,
    BlockId::DarkOakDoor,
    BlockId::IronDoor,
    BlockId::OakTrapdoor,
    BlockId::SpruceTrapdoor,
    BlockId::BirchTrapdoor,
    BlockId::JungleTrapdoor,
    BlockId::AcaciaTrapdoor,
    BlockId::DarkOakTrapdoor,
    BlockId::IronTrapdoor,
    BlockId::GrassPath,
    BlockId::Farmland,
    BlockId::Barrel,
    BlockId::Bell,
    BlockId::BrewingStand,
    BlockId::CartographyTable,
    BlockId::Cauldron,
    BlockId::Composter,
    BlockId::FletchingTable,
    BlockId::Grindstone,
    BlockId::Lectern,
    BlockId::Loom,
    BlockId::SmithingTable,
    BlockId::Smoker,
    BlockId::Stonecutter,
    BlockId::Lantern,
    BlockId::SoulLantern,
    BlockId::Chain,
    BlockId::IronBars,
    BlockId::Ladder,
    BlockId::Cobweb,
    BlockId::GlassPane,
    BlockId::WhiteStainedGlassPane,
    BlockId::OrangeStainedGlassPane,
    BlockId::YellowStainedGlassPane,
    BlockId::RedstoneTorch,
    BlockId::SoulTorch,
    BlockId::OakWallSign,
    BlockId::SpruceWallSign,
    BlockId::WhiteWallBanner,
    BlockId::BrownWallBanner,
    BlockId::OakPressurePlate,
    BlockId::SprucePressurePlate,
    BlockId::AcaciaPressurePlate,
    BlockId::StonePressurePlate,
    BlockId::JungleButton,
    BlockId::StoneButton,
    BlockId::WhiteBed,
    BlockId::OrangeBed,
    BlockId::YellowBed,
    BlockId::LimeBed,
    BlockId::GreenBed,
    BlockId::CyanBed,
    BlockId::BlueBed,
    BlockId::PurpleBed,
    BlockId::RedBed,
    BlockId::WhiteCarpet,
    BlockId::OrangeCarpet,
    BlockId::YellowCarpet,
    BlockId::LimeCarpet,
    BlockId::GreenCarpet,
    BlockId::LightGrayCarpet,
    BlockId::BlueCarpet,
    BlockId::PurpleCarpet,
    BlockId::RedCarpet,
    BlockId::WhiteWool,
    BlockId::OrangeWool,
    BlockId::MagentaWool,
    BlockId::LightBlueWool,
    BlockId::YellowWool,
    BlockId::LimeWool,
    BlockId::PinkWool,
    BlockId::GrayWool,
    BlockId::LightGrayWool,
    BlockId::CyanWool,
    BlockId::PurpleWool,
    BlockId::BlueWool,
    BlockId::BrownWool,
    BlockId::GreenWool,
    BlockId::RedWool,
    BlockId::BlackWool,
    BlockId::WhiteTerracotta,
    BlockId::OrangeTerracotta,
    BlockId::MagentaTerracotta,
    BlockId::LightBlueTerracotta,
    BlockId::YellowTerracotta,
    BlockId::LimeTerracotta,
    BlockId::PinkTerracotta,
    BlockId::GrayTerracotta,
    BlockId::LightGrayTerracotta,
    BlockId::CyanTerracotta,
    BlockId::PurpleTerracotta,
    BlockId::BlueTerracotta,
    BlockId::BrownTerracotta,
    BlockId::GreenTerracotta,
    BlockId::RedTerracotta,
    BlockId::BlackTerracotta,
    BlockId::WhiteGlazedTerracotta,
    BlockId::OrangeGlazedTerracotta,
    BlockId::LightBlueGlazedTerracotta,
    BlockId::YellowGlazedTerracotta,
    BlockId::LimeGlazedTerracotta,
    BlockId::PurpleGlazedTerracotta,
    BlockId::Wheat,
    BlockId::Carrots,
    BlockId::Potatoes,
    BlockId::Beetroots,
    BlockId::MelonStem,
    BlockId::PumpkinStem,
    BlockId::Bamboo,
    BlockId::SweetBerryBush,
    BlockId::TallGrass,
    BlockId::Fern,
    BlockId::LargeFern,
    BlockId::Vine,
    BlockId::LilyPad,
    BlockId::SeaPickle,
    BlockId::Seagrass,
    BlockId::TallSeagrass,
    BlockId::Kelp,
    BlockId::Dandelion,
    BlockId::Poppy,
    BlockId::BlueOrchid,
    BlockId::Allium,
    BlockId::AzureBluet,
    BlockId::RedTulip,
    BlockId::OrangeTulip,
    BlockId::WhiteTulip,
    BlockId::PinkTulip,
    BlockId::OxeyeDaisy,
    BlockId::Cornflower,
    BlockId::LilyOfTheValley,
    BlockId::Sunflower,
    BlockId::Lilac,
    BlockId::RoseBush,
    BlockId::Peony,
    BlockId::BrownMushroom,
    BlockId::RedMushroom,
    BlockId::BrownMushroomBlock,
    BlockId::RedMushroomBlock,
    BlockId::MushroomStem,
    BlockId::OakSapling,
    BlockId::SpruceSapling,
    BlockId::BirchSapling,
    BlockId::JungleSapling,
    BlockId::AcaciaSapling,
    BlockId::DarkOakSapling,
    BlockId::FlowerPot,
    BlockId::PottedCactus,
    BlockId::PottedDandelion,
    BlockId::PottedDeadBush,
    BlockId::PottedPoppy,
    BlockId::PottedSpruceSapling,
    BlockId::GildedBlackstone,
    BlockId::Blackstone,
    BlockId::PolishedBlackstone,
    BlockId::PolishedBlackstoneBricks,
    BlockId::CrackedPolishedBlackstoneBricks,
    BlockId::ChiseledPolishedBlackstone,
    BlockId::NetherBricks,
    BlockId::CrackedNetherBricks,
    BlockId::ChiseledNetherBricks,
    BlockId::QuartzBlock,
    BlockId::ChiseledQuartzBlock,
    BlockId::QuartzPillar,
    BlockId::Glowstone,
    BlockId::SoulSand,
    BlockId::SoulSoil,
    BlockId::Basalt,
    BlockId::PolishedBasalt,
    BlockId::NetherGoldOre,
    BlockId::NetherQuartzOre,
    BlockId::GoldBlock,
    BlockId::IronBlock,
    BlockId::EmeraldBlock,
    BlockId::EmeraldOre,
    BlockId::DiamondBlock,
    BlockId::CoalBlock,
    BlockId::LapisBlock,
    BlockId::RedstoneBlock,
    BlockId::WetSponge,
    BlockId::RedSandstone,
    BlockId::CutRedSandstone,
    BlockId::ChiseledRedSandstone,
    BlockId::SmoothRedSandstone,
    BlockId::BoneBlock,
    BlockId::JackOLantern,
    BlockId::Tnt,
    BlockId::Dispenser,
    BlockId::Piston,
    BlockId::StickyPiston,
    BlockId::Lever,
    BlockId::TripwireHook,
    BlockId::Tripwire,
    BlockId::Repeater,
    BlockId::Comparator,
    BlockId::WhiteStainedGlass,
    BlockId::OrangeStainedGlass,
    BlockId::YellowStainedGlass,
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

    /// Map a Vanilla Minecraft 1.16.1 resource ID (e.g. `"minecraft:oak_stairs"`, `"oak_stairs"`,
    /// or `"minecraft:wall_torch[facing=north]"`) to its corresponding `BlockId`.
    ///
    /// Cleanly handles `wall_`/`_wall` variants, technical structure markers, infested stones,
    /// double plants, potted plants, and blockstate suffixes so `StructureTemplate` placement
    /// never silently drops visible structure blocks to `Air`.
    pub fn from_mc_name(raw_name: &str) -> Self {
        let stripped = raw_name
            .trim()
            .strip_prefix("minecraft:")
            .unwrap_or(raw_name.trim());
        let name = match stripped.split_once('[') {
            Some((base, _)) => base,
            None => stripped,
        };

        if let Some(id) = Self::from_mc_exact(name) {
            return id;
        }

        // Clean `wall_` prefix fallback (e.g. `wall_torch` -> `torch`, `*_wall_sign`, `*_wall_banner`).
        if let Some(rest) = name.strip_prefix("wall_") {
            if let Some(id) = Self::from_mc_exact(rest) {
                return id;
            }
        }
        if let Some(wood) = name.strip_suffix("_wall_sign") {
            return match wood {
                "spruce" | "dark_oak" => BlockId::SpruceWallSign,
                _ => BlockId::OakWallSign,
            };
        }
        if let Some(color) = name.strip_suffix("_wall_banner") {
            return match color {
                "brown" | "black" | "gray" => BlockId::BrownWallBanner,
                _ => BlockId::WhiteWallBanner,
            };
        }
        if let Some(plant) = name.strip_prefix("potted_") {
            if let Some(id) = Self::from_mc_exact(plant) {
                return id;
            }
            return BlockId::FlowerPot;
        }
        if let Some(base) = name.strip_prefix("infested_") {
            if let Some(id) = Self::from_mc_exact(base) {
                return id;
            }
            return BlockId::Stone;
        }
        if let Some(base) = name.strip_suffix("_wall") {
            if let Some(id) = Self::from_mc_exact(base) {
                return id;
            }
            return BlockId::CobblestoneWall;
        }
        if let Some(color) = name.strip_suffix("_glazed_terracotta") {
            return match color {
                "white" => BlockId::WhiteGlazedTerracotta,
                "orange" => BlockId::OrangeGlazedTerracotta,
                "light_blue" => BlockId::LightBlueGlazedTerracotta,
                "yellow" => BlockId::YellowGlazedTerracotta,
                "lime" => BlockId::LimeGlazedTerracotta,
                "purple" => BlockId::PurpleGlazedTerracotta,
                "magenta" => BlockId::MagentaTerracotta,
                "pink" => BlockId::PinkTerracotta,
                "gray" => BlockId::GrayTerracotta,
                "light_gray" => BlockId::LightGrayTerracotta,
                "cyan" => BlockId::CyanTerracotta,
                "blue" => BlockId::BlueTerracotta,
                "brown" => BlockId::BrownTerracotta,
                "green" => BlockId::GreenTerracotta,
                "red" => BlockId::RedTerracotta,
                "black" => BlockId::BlackTerracotta,
                _ => BlockId::Terracotta,
            };
        }
        if name.ends_with("_stained_glass_pane") {
            return BlockId::GlassPane;
        }
        if name.ends_with("_stained_glass") {
            return BlockId::Glass;
        }
        if name.ends_with("_carpet") {
            return BlockId::WhiteCarpet;
        }
        if name.ends_with("_bed") {
            return BlockId::RedBed;
        }
        if name.ends_with("_banner") {
            return BlockId::WhiteWallBanner;
        }
        if name.ends_with("_sign") {
            return BlockId::OakWallSign;
        }
        if name.ends_with("_pressure_plate") {
            return BlockId::OakPressurePlate;
        }
        if name.ends_with("_button") {
            return BlockId::StoneButton;
        }

        BlockId::Air
    }

    fn from_mc_exact(name: &str) -> Option<Self> {
        let id = match name {
            // Air & technical structure placeholders
            "air" | "cave_air" | "void_air" | "jigsaw" | "structure_block" | "structure_void" | "barrier" => BlockId::Air,

            // Base terrain & stone
            "stone" => BlockId::Stone,
            "granite" => BlockId::Granite,
            "polished_granite" => BlockId::PolishedGranite,
            "diorite" => BlockId::Diorite,
            "polished_diorite" => BlockId::PolishedDiorite,
            "andesite" => BlockId::Andesite,
            "polished_andesite" => BlockId::PolishedAndesite,
            "grass_block" => BlockId::GrassBlock,
            "dirt" => BlockId::Dirt,
            "coarse_dirt" => BlockId::CoarseDirt,
            "podzol" => BlockId::Podzol,
            "mycelium" => BlockId::Mycelium,
            "grass_path" => BlockId::GrassPath,
            "farmland" => BlockId::Farmland,
            "cobblestone" => BlockId::Cobblestone,
            "mossy_cobblestone" => BlockId::MossyCobblestone,
            "smooth_stone" => BlockId::SmoothStone,
            "bricks" => BlockId::Brick,
            "stone_bricks" => BlockId::StoneBricks,
            "mossy_stone_bricks" => BlockId::MossyStoneBricks,
            "cracked_stone_bricks" => BlockId::CrackedStoneBricks,
            "chiseled_stone_bricks" => BlockId::ChiseledStoneBricks,
            "bedrock" => BlockId::Bedrock,
            "water" => BlockId::Water,
            "lava" => BlockId::Lava,
            "sand" => BlockId::Sand,
            "red_sand" => BlockId::RedSand,
            "gravel" => BlockId::Gravel,
            "clay" => BlockId::Clay,
            "snow_block" => BlockId::SnowBlock,
            "snow" => BlockId::Snow,
            "ice" | "frosted_ice" => BlockId::Ice,
            "packed_ice" => BlockId::PackedIce,
            "blue_ice" => BlockId::BlueIce,
            "sandstone" => BlockId::Sandstone,
            "cut_sandstone" => BlockId::CutSandstone,
            "chiseled_sandstone" => BlockId::ChiseledSandstone,
            "smooth_sandstone" => BlockId::SmoothSandstone,
            "red_sandstone" => BlockId::RedSandstone,
            "cut_red_sandstone" => BlockId::CutRedSandstone,
            "chiseled_red_sandstone" => BlockId::ChiseledRedSandstone,
            "smooth_red_sandstone" => BlockId::SmoothRedSandstone,

            // Planks, logs, woods, stripped, leaves
            "oak_planks" => BlockId::OakPlanks,
            "spruce_planks" => BlockId::SprucePlanks,
            "birch_planks" => BlockId::BirchPlanks,
            "jungle_planks" => BlockId::JunglePlanks,
            "acacia_planks" => BlockId::AcaciaPlanks,
            "dark_oak_planks" => BlockId::DarkOakPlanks,
            "oak_log" => BlockId::OakLog,
            "spruce_log" => BlockId::SpruceLog,
            "birch_log" => BlockId::BirchLog,
            "jungle_log" => BlockId::JungleLog,
            "acacia_log" => BlockId::AcaciaLog,
            "dark_oak_log" => BlockId::DarkOakLog,
            "oak_wood" => BlockId::OakWood,
            "spruce_wood" => BlockId::SpruceWood,
            "birch_wood" => BlockId::BirchWood,
            "jungle_wood" => BlockId::JungleWood,
            "acacia_wood" => BlockId::AcaciaWood,
            "dark_oak_wood" => BlockId::DarkOakWood,
            "stripped_oak_log" => BlockId::StrippedOakLog,
            "stripped_spruce_log" => BlockId::StrippedSpruceLog,
            "stripped_birch_log" => BlockId::StrippedBirchLog,
            "stripped_jungle_log" => BlockId::StrippedJungleLog,
            "stripped_acacia_log" => BlockId::StrippedAcaciaLog,
            "stripped_dark_oak_log" => BlockId::StrippedDarkOakLog,
            "stripped_oak_wood" => BlockId::StrippedOakWood,
            "stripped_spruce_wood" => BlockId::StrippedSpruceWood,
            "stripped_birch_wood" => BlockId::StrippedBirchLog,
            "stripped_jungle_wood" => BlockId::StrippedJungleLog,
            "stripped_acacia_wood" => BlockId::StrippedAcaciaLog,
            "stripped_dark_oak_wood" => BlockId::StrippedDarkOakLog,
            "oak_leaves" => BlockId::OakLeaves,
            "spruce_leaves" => BlockId::SpruceLeaves,
            "birch_leaves" => BlockId::BirchLeaves,
            "jungle_leaves" => BlockId::JungleLeaves,
            "acacia_leaves" => BlockId::AcaciaLeaves,
            "dark_oak_leaves" => BlockId::DarkOakLeaves,

            // Slabs
            "oak_slab" => BlockId::OakSlab,
            "spruce_slab" => BlockId::SpruceSlab,
            "birch_slab" => BlockId::BirchSlab,
            "jungle_slab" => BlockId::JungleSlab,
            "acacia_slab" => BlockId::AcaciaSlab,
            "dark_oak_slab" => BlockId::DarkOakSlab,
            "cobblestone_slab" => BlockId::CobblestoneSlab,
            "mossy_cobblestone_slab" => BlockId::MossyCobblestoneSlab,
            "stone_slab" => BlockId::StoneSlab,
            "smooth_stone_slab" => BlockId::SmoothStoneSlab,
            "stone_brick_slab" | "mossy_stone_brick_slab" => BlockId::StoneBrickSlab,
            "sandstone_slab" | "cut_sandstone_slab" => BlockId::SandstoneSlab,
            "smooth_sandstone_slab" => BlockId::SmoothSandstoneSlab,
            "red_sandstone_slab" | "cut_red_sandstone_slab" | "smooth_red_sandstone_slab" => BlockId::RedSandstoneSlab,
            "diorite_slab" | "polished_diorite_slab" => BlockId::DioriteSlab,
            "granite_slab" | "polished_granite_slab" => BlockId::GraniteSlab,
            "andesite_slab" | "polished_andesite_slab" => BlockId::AndesiteSlab,
            "brick_slab" => BlockId::BrickSlab,
            "nether_brick_slab" | "red_nether_brick_slab" => BlockId::NetherBrickSlab,
            "quartz_slab" | "smooth_quartz_slab" => BlockId::QuartzSlab,
            "blackstone_slab" | "polished_blackstone_slab" | "polished_blackstone_brick_slab" => BlockId::StoneSlab,

            // Stairs
            "oak_stairs" => BlockId::OakStairs,
            "spruce_stairs" => BlockId::SpruceStairs,
            "birch_stairs" => BlockId::BirchStairs,
            "jungle_stairs" => BlockId::JungleStairs,
            "acacia_stairs" => BlockId::AcaciaStairs,
            "dark_oak_stairs" => BlockId::DarkOakStairs,
            "cobblestone_stairs" => BlockId::CobblestoneStairs,
            "mossy_cobblestone_stairs" => BlockId::MossyCobblestoneStairs,
            "stone_brick_stairs" | "mossy_stone_brick_stairs" => BlockId::StoneBrickStairs,
            "diorite_stairs" | "polished_diorite_stairs" => BlockId::DioriteStairs,
            "granite_stairs" | "polished_granite_stairs" => BlockId::GraniteStairs,
            "andesite_stairs" | "polished_andesite_stairs" => BlockId::AndesiteStairs,
            "sandstone_stairs" => BlockId::SandstoneStairs,
            "smooth_sandstone_stairs" => BlockId::SmoothSandstoneStairs,
            "red_sandstone_stairs" | "smooth_red_sandstone_stairs" => BlockId::RedSandstoneStairs,
            "brick_stairs" => BlockId::BrickStairs,
            "nether_brick_stairs" | "red_nether_brick_stairs" => BlockId::NetherBrickStairs,
            "quartz_stairs" | "smooth_quartz_stairs" => BlockId::QuartzStairs,
            "blackstone_stairs" | "polished_blackstone_stairs" | "polished_blackstone_brick_stairs" => BlockId::CobblestoneStairs,

            // Fences & Fence Gates
            "oak_fence" => BlockId::OakFence,
            "spruce_fence" => BlockId::SpruceFence,
            "birch_fence" => BlockId::BirchFence,
            "jungle_fence" => BlockId::JungleFence,
            "acacia_fence" => BlockId::AcaciaFence,
            "dark_oak_fence" => BlockId::DarkOakFence,
            "nether_brick_fence" => BlockId::NetherBrickFence,
            "oak_fence_gate" => BlockId::OakFenceGate,
            "spruce_fence_gate" => BlockId::SpruceFenceGate,
            "birch_fence_gate" => BlockId::BirchFenceGate,
            "jungle_fence_gate" => BlockId::JungleFenceGate,
            "acacia_fence_gate" => BlockId::AcaciaFenceGate,
            "dark_oak_fence_gate" => BlockId::DarkOakFenceGate,

            // Walls
            "cobblestone_wall" => BlockId::CobblestoneWall,
            "mossy_cobblestone_wall" => BlockId::MossyCobblestoneWall,
            "stone_brick_wall" | "mossy_stone_brick_wall" => BlockId::StoneBrickWall,
            "diorite_wall" => BlockId::DioriteWall,
            "granite_wall" => BlockId::GraniteWall,
            "andesite_wall" => BlockId::AndesiteWall,
            "sandstone_wall" => BlockId::SandstoneWall,
            "red_sandstone_wall" => BlockId::RedSandstoneWall,
            "brick_wall" => BlockId::BrickWall,
            "nether_brick_wall" | "red_nether_brick_wall" => BlockId::NetherBrickWall,
            "blackstone_wall" | "polished_blackstone_wall" | "polished_blackstone_brick_wall" => BlockId::BlackstoneWall,

            // Doors & Trapdoors
            "oak_door" => BlockId::OakDoor,
            "spruce_door" => BlockId::SpruceDoor,
            "birch_door" => BlockId::BirchDoor,
            "jungle_door" => BlockId::JungleDoor,
            "acacia_door" => BlockId::AcaciaDoor,
            "dark_oak_door" => BlockId::DarkOakDoor,
            "iron_door" => BlockId::IronDoor,
            "oak_trapdoor" => BlockId::OakTrapdoor,
            "spruce_trapdoor" => BlockId::SpruceTrapdoor,
            "birch_trapdoor" => BlockId::BirchTrapdoor,
            "jungle_trapdoor" => BlockId::JungleTrapdoor,
            "acacia_trapdoor" => BlockId::AcaciaTrapdoor,
            "dark_oak_trapdoor" => BlockId::DarkOakTrapdoor,
            "iron_trapdoor" => BlockId::IronTrapdoor,

            // Workstations, containers, utility & props
            "furnace" => BlockId::Furnace,
            "blast_furnace" => BlockId::BlastFurnace,
            "smoker" => BlockId::Smoker,
            "campfire" | "soul_campfire" => BlockId::Campfire,
            "chest" | "trapped_chest" | "ender_chest" => BlockId::Chest,
            "barrel" => BlockId::Barrel,
            "bell" => BlockId::Bell,
            "brewing_stand" => BlockId::BrewingStand,
            "cartography_table" => BlockId::CartographyTable,
            "cauldron" => BlockId::Cauldron,
            "composter" => BlockId::Composter,
            "crafting_table" => BlockId::CraftingTable,
            "fletching_table" => BlockId::FletchingTable,
            "grindstone" => BlockId::Grindstone,
            "lectern" => BlockId::Lectern,
            "loom" => BlockId::Loom,
            "smithing_table" => BlockId::SmithingTable,
            "stonecutter" => BlockId::Stonecutter,
            "bookshelf" => BlockId::Bookshelf,
            "hay_block" => BlockId::HayBlock,
            "spawner" => BlockId::MobSpawner,
            "torch" | "wall_torch" => BlockId::Torch,
            "redstone_torch" | "redstone_wall_torch" => BlockId::RedstoneTorch,
            "soul_torch" | "soul_wall_torch" => BlockId::SoulTorch,
            "lantern" => BlockId::Lantern,
            "soul_lantern" => BlockId::SoulLantern,
            "chain" => BlockId::Chain,
            "iron_bars" => BlockId::IronBars,
            "ladder" => BlockId::Ladder,
            "cobweb" => BlockId::Cobweb,
            "glass" => BlockId::Glass,
            "white_stained_glass" => BlockId::WhiteStainedGlass,
            "orange_stained_glass" => BlockId::OrangeStainedGlass,
            "yellow_stained_glass" => BlockId::YellowStainedGlass,
            "glass_pane" => BlockId::GlassPane,
            "white_stained_glass_pane" => BlockId::WhiteStainedGlassPane,
            "orange_stained_glass_pane" => BlockId::OrangeStainedGlassPane,
            "yellow_stained_glass_pane" => BlockId::YellowStainedGlassPane,
            "oak_wall_sign" | "oak_sign" => BlockId::OakWallSign,
            "spruce_wall_sign" | "spruce_sign" => BlockId::SpruceWallSign,
            "white_wall_banner" | "white_banner" => BlockId::WhiteWallBanner,
            "brown_wall_banner" | "brown_banner" => BlockId::BrownWallBanner,
            "oak_pressure_plate" => BlockId::OakPressurePlate,
            "spruce_pressure_plate" => BlockId::SprucePressurePlate,
            "acacia_pressure_plate" => BlockId::AcaciaPressurePlate,
            "stone_pressure_plate" => BlockId::StonePressurePlate,
            "jungle_button" => BlockId::JungleButton,
            "stone_button" => BlockId::StoneButton,

            // Beds
            "white_bed" => BlockId::WhiteBed,
            "orange_bed" => BlockId::OrangeBed,
            "yellow_bed" => BlockId::YellowBed,
            "lime_bed" => BlockId::LimeBed,
            "green_bed" => BlockId::GreenBed,
            "cyan_bed" => BlockId::CyanBed,
            "blue_bed" => BlockId::BlueBed,
            "purple_bed" => BlockId::PurpleBed,
            "red_bed" => BlockId::RedBed,

            // Carpets
            "white_carpet" => BlockId::WhiteCarpet,
            "orange_carpet" => BlockId::OrangeCarpet,
            "yellow_carpet" => BlockId::YellowCarpet,
            "lime_carpet" => BlockId::LimeCarpet,
            "green_carpet" => BlockId::GreenCarpet,
            "light_gray_carpet" => BlockId::LightGrayCarpet,
            "blue_carpet" => BlockId::BlueCarpet,
            "purple_carpet" => BlockId::PurpleCarpet,
            "red_carpet" => BlockId::RedCarpet,

            // Wool
            "white_wool" => BlockId::WhiteWool,
            "orange_wool" => BlockId::OrangeWool,
            "magenta_wool" => BlockId::MagentaWool,
            "light_blue_wool" => BlockId::LightBlueWool,
            "yellow_wool" => BlockId::YellowWool,
            "lime_wool" => BlockId::LimeWool,
            "pink_wool" => BlockId::PinkWool,
            "gray_wool" => BlockId::GrayWool,
            "light_gray_wool" => BlockId::LightGrayWool,
            "cyan_wool" => BlockId::CyanWool,
            "purple_wool" => BlockId::PurpleWool,
            "blue_wool" => BlockId::BlueWool,
            "brown_wool" => BlockId::BrownWool,
            "green_wool" => BlockId::GreenWool,
            "red_wool" => BlockId::RedWool,
            "black_wool" => BlockId::BlackWool,

            // Terracotta
            "terracotta" => BlockId::Terracotta,
            "white_terracotta" => BlockId::WhiteTerracotta,
            "orange_terracotta" => BlockId::OrangeTerracotta,
            "magenta_terracotta" => BlockId::MagentaTerracotta,
            "light_blue_terracotta" => BlockId::LightBlueTerracotta,
            "yellow_terracotta" => BlockId::YellowTerracotta,
            "lime_terracotta" => BlockId::LimeTerracotta,
            "pink_terracotta" => BlockId::PinkTerracotta,
            "gray_terracotta" => BlockId::GrayTerracotta,
            "light_gray_terracotta" => BlockId::LightGrayTerracotta,
            "cyan_terracotta" => BlockId::CyanTerracotta,
            "purple_terracotta" => BlockId::PurpleTerracotta,
            "blue_terracotta" => BlockId::BlueTerracotta,
            "brown_terracotta" => BlockId::BrownTerracotta,
            "green_terracotta" => BlockId::GreenTerracotta,
            "red_terracotta" => BlockId::RedTerracotta,
            "black_terracotta" => BlockId::BlackTerracotta,

            // Glazed terracotta
            "white_glazed_terracotta" => BlockId::WhiteGlazedTerracotta,
            "orange_glazed_terracotta" => BlockId::OrangeGlazedTerracotta,
            "light_blue_glazed_terracotta" => BlockId::LightBlueGlazedTerracotta,
            "yellow_glazed_terracotta" => BlockId::YellowGlazedTerracotta,
            "lime_glazed_terracotta" => BlockId::LimeGlazedTerracotta,
            "purple_glazed_terracotta" => BlockId::PurpleGlazedTerracotta,

            // Crops, flora, flowers, saplings, pots
            "wheat" => BlockId::Wheat,
            "carrots" => BlockId::Carrots,
            "potatoes" => BlockId::Potatoes,
            "beetroots" => BlockId::Beetroots,
            "melon_stem" | "attached_melon_stem" => BlockId::MelonStem,
            "pumpkin_stem" | "attached_pumpkin_stem" => BlockId::PumpkinStem,
            "pumpkin" => BlockId::Pumpkin,
            "carved_pumpkin" => BlockId::CarvedPumpkin,
            "jack_o_lantern" => BlockId::JackOLantern,
            "melon" => BlockId::Melon,
            "cactus" => BlockId::Cactus,
            "sugar_cane" => BlockId::SugarCane,
            "bamboo" | "bamboo_sapling" => BlockId::Bamboo,
            "sweet_berry_bush" => BlockId::SweetBerryBush,
            "grass" => BlockId::Grass,
            "tall_grass" => BlockId::TallGrass,
            "fern" => BlockId::Fern,
            "large_fern" => BlockId::LargeFern,
            "dead_bush" => BlockId::DeadBush,
            "vine" => BlockId::Vine,
            "lily_pad" => BlockId::LilyPad,
            "sea_pickle" => BlockId::SeaPickle,
            "seagrass" => BlockId::Seagrass,
            "tall_seagrass" => BlockId::TallSeagrass,
            "kelp" | "kelp_plant" => BlockId::Kelp,
            "dandelion" => BlockId::Dandelion,
            "poppy" => BlockId::Poppy,
            "blue_orchid" => BlockId::BlueOrchid,
            "allium" => BlockId::Allium,
            "azure_bluet" => BlockId::AzureBluet,
            "red_tulip" => BlockId::RedTulip,
            "orange_tulip" => BlockId::OrangeTulip,
            "white_tulip" => BlockId::WhiteTulip,
            "pink_tulip" => BlockId::PinkTulip,
            "oxeye_daisy" => BlockId::OxeyeDaisy,
            "cornflower" => BlockId::Cornflower,
            "lily_of_the_valley" => BlockId::LilyOfTheValley,
            "sunflower" => BlockId::Sunflower,
            "lilac" => BlockId::Lilac,
            "rose_bush" => BlockId::RoseBush,
            "peony" => BlockId::Peony,
            "brown_mushroom" => BlockId::BrownMushroom,
            "red_mushroom" => BlockId::RedMushroom,
            "brown_mushroom_block" => BlockId::BrownMushroomBlock,
            "red_mushroom_block" => BlockId::RedMushroomBlock,
            "mushroom_stem" => BlockId::MushroomStem,
            "oak_sapling" => BlockId::OakSapling,
            "spruce_sapling" => BlockId::SpruceSapling,
            "birch_sapling" => BlockId::BirchSapling,
            "jungle_sapling" => BlockId::JungleSapling,
            "acacia_sapling" => BlockId::AcaciaSapling,
            "dark_oak_sapling" => BlockId::DarkOakSapling,
            "flower_pot" => BlockId::FlowerPot,
            "potted_cactus" => BlockId::PottedCactus,
            "potted_dandelion" => BlockId::PottedDandelion,
            "potted_dead_bush" => BlockId::PottedDeadBush,
            "potted_poppy" => BlockId::PottedPoppy,
            "potted_spruce_sapling" => BlockId::PottedSpruceSapling,

            // Ruined portals, nether, quartz, prismarine, ores, metals, redstone
            "obsidian" => BlockId::Obsidian,
            "crying_obsidian" => BlockId::CryingObsidian,
            "netherrack" => BlockId::Netherrack,
            "magma_block" => BlockId::MagmaBlock,
            "gilded_blackstone" => BlockId::GildedBlackstone,
            "blackstone" => BlockId::Blackstone,
            "polished_blackstone" => BlockId::PolishedBlackstone,
            "polished_blackstone_bricks" => BlockId::PolishedBlackstoneBricks,
            "cracked_polished_blackstone_bricks" => BlockId::CrackedPolishedBlackstoneBricks,
            "chiseled_polished_blackstone" => BlockId::ChiseledPolishedBlackstone,
            "nether_bricks" | "red_nether_bricks" => BlockId::NetherBricks,
            "cracked_nether_bricks" => BlockId::CrackedNetherBricks,
            "chiseled_nether_bricks" => BlockId::ChiseledNetherBricks,
            "quartz_block" | "smooth_quartz" | "quartz_bricks" => BlockId::QuartzBlock,
            "chiseled_quartz_block" => BlockId::ChiseledQuartzBlock,
            "quartz_pillar" => BlockId::QuartzPillar,
            "glowstone" => BlockId::Glowstone,
            "soul_sand" => BlockId::SoulSand,
            "soul_soil" => BlockId::SoulSoil,
            "basalt" => BlockId::Basalt,
            "polished_basalt" => BlockId::PolishedBasalt,
            "nether_gold_ore" => BlockId::NetherGoldOre,
            "nether_quartz_ore" => BlockId::NetherQuartzOre,
            "prismarine" => BlockId::Prismarine,
            "prismarine_bricks" => BlockId::PrismarineBricks,
            "dark_prismarine" => BlockId::DarkPrismarine,
            "sea_lantern" => BlockId::SeaLantern,
            "sponge" => BlockId::Sponge,
            "wet_sponge" => BlockId::WetSponge,
            "coal_ore" => BlockId::CoalOre,
            "iron_ore" => BlockId::IronOre,
            "gold_ore" => BlockId::GoldOre,
            "diamond_ore" => BlockId::DiamondOre,
            "redstone_ore" => BlockId::RedstoneOre,
            "lapis_ore" => BlockId::LapisOre,
            "emerald_ore" => BlockId::EmeraldOre,
            "gold_block" => BlockId::GoldBlock,
            "iron_block" => BlockId::IronBlock,
            "emerald_block" => BlockId::EmeraldBlock,
            "diamond_block" => BlockId::DiamondBlock,
            "coal_block" => BlockId::CoalBlock,
            "lapis_block" => BlockId::LapisBlock,
            "redstone_block" => BlockId::RedstoneBlock,
            "bone_block" => BlockId::BoneBlock,
            "tnt" => BlockId::Tnt,
            "dispenser" => BlockId::Dispenser,
            "piston" => BlockId::Piston,
            "sticky_piston" => BlockId::StickyPiston,
            "lever" => BlockId::Lever,
            "tripwire_hook" => BlockId::TripwireHook,
            "tripwire" => BlockId::Tripwire,
            "repeater" => BlockId::Repeater,
            "comparator" => BlockId::Comparator,

            _ => return None,
        };
        Some(id)
    }

    /// Geometric shape used for rendering sub-boxes and honest face culling.
    #[inline]
    pub const fn shape(self) -> BlockShape {
        match self {
            BlockId::Air => BlockShape::Air,
            BlockId::Water | BlockId::Lava => BlockShape::Fluid,
            BlockId::Snow => BlockShape::SnowLayer,
            BlockId::GrassPath | BlockId::Farmland => BlockShape::Path15,
            BlockId::Campfire => BlockShape::Campfire,
            BlockId::Chest => BlockShape::Chest,
            BlockId::Bell => BlockShape::Bell,
            BlockId::Torch | BlockId::RedstoneTorch | BlockId::SoulTorch => BlockShape::Torch,
            BlockId::Lantern | BlockId::SoulLantern => BlockShape::Lantern,

            BlockId::CobblestoneSlab
            | BlockId::OakSlab
            | BlockId::SpruceSlab
            | BlockId::BirchSlab
            | BlockId::JungleSlab
            | BlockId::AcaciaSlab
            | BlockId::DarkOakSlab
            | BlockId::StoneSlab
            | BlockId::SmoothStoneSlab
            | BlockId::SandstoneSlab
            | BlockId::SmoothSandstoneSlab
            | BlockId::RedSandstoneSlab
            | BlockId::MossyCobblestoneSlab
            | BlockId::StoneBrickSlab
            | BlockId::DioriteSlab
            | BlockId::GraniteSlab
            | BlockId::AndesiteSlab
            | BlockId::BrickSlab
            | BlockId::NetherBrickSlab
            | BlockId::QuartzSlab => BlockShape::SlabBottom,

            BlockId::OakStairs
            | BlockId::SpruceStairs
            | BlockId::BirchStairs
            | BlockId::JungleStairs
            | BlockId::AcaciaStairs
            | BlockId::DarkOakStairs
            | BlockId::CobblestoneStairs
            | BlockId::MossyCobblestoneStairs
            | BlockId::StoneBrickStairs
            | BlockId::DioriteStairs
            | BlockId::GraniteStairs
            | BlockId::AndesiteStairs
            | BlockId::SandstoneStairs
            | BlockId::SmoothSandstoneStairs
            | BlockId::RedSandstoneStairs
            | BlockId::BrickStairs
            | BlockId::NetherBrickStairs
            | BlockId::QuartzStairs => BlockShape::Stairs,

            BlockId::OakFence
            | BlockId::SpruceFence
            | BlockId::BirchFence
            | BlockId::JungleFence
            | BlockId::AcaciaFence
            | BlockId::DarkOakFence
            | BlockId::NetherBrickFence
            | BlockId::OakFenceGate
            | BlockId::SpruceFenceGate
            | BlockId::BirchFenceGate
            | BlockId::JungleFenceGate
            | BlockId::AcaciaFenceGate
            | BlockId::DarkOakFenceGate => BlockShape::Fence,

            BlockId::CobblestoneWall
            | BlockId::MossyCobblestoneWall
            | BlockId::StoneBrickWall
            | BlockId::DioriteWall
            | BlockId::GraniteWall
            | BlockId::AndesiteWall
            | BlockId::SandstoneWall
            | BlockId::RedSandstoneWall
            | BlockId::BrickWall
            | BlockId::NetherBrickWall
            | BlockId::BlackstoneWall => BlockShape::Wall,

            BlockId::GlassPane
            | BlockId::WhiteStainedGlassPane
            | BlockId::OrangeStainedGlassPane
            | BlockId::YellowStainedGlassPane
            | BlockId::IronBars
            | BlockId::Chain
            | BlockId::Ladder
            | BlockId::Vine
            | BlockId::OakWallSign
            | BlockId::SpruceWallSign
            | BlockId::WhiteWallBanner
            | BlockId::BrownWallBanner => BlockShape::ThinPane,

            BlockId::OakDoor
            | BlockId::SpruceDoor
            | BlockId::BirchDoor
            | BlockId::JungleDoor
            | BlockId::AcaciaDoor
            | BlockId::DarkOakDoor
            | BlockId::IronDoor => BlockShape::Door,

            BlockId::OakTrapdoor
            | BlockId::SpruceTrapdoor
            | BlockId::BirchTrapdoor
            | BlockId::JungleTrapdoor
            | BlockId::AcaciaTrapdoor
            | BlockId::DarkOakTrapdoor
            | BlockId::IronTrapdoor => BlockShape::Trapdoor,

            BlockId::WhiteBed
            | BlockId::OrangeBed
            | BlockId::YellowBed
            | BlockId::LimeBed
            | BlockId::GreenBed
            | BlockId::CyanBed
            | BlockId::BlueBed
            | BlockId::PurpleBed
            | BlockId::RedBed => BlockShape::Bed,

            BlockId::WhiteCarpet
            | BlockId::OrangeCarpet
            | BlockId::YellowCarpet
            | BlockId::LimeCarpet
            | BlockId::GreenCarpet
            | BlockId::LightGrayCarpet
            | BlockId::BlueCarpet
            | BlockId::PurpleCarpet
            | BlockId::RedCarpet
            | BlockId::OakPressurePlate
            | BlockId::SprucePressurePlate
            | BlockId::AcaciaPressurePlate
            | BlockId::StonePressurePlate
            | BlockId::JungleButton
            | BlockId::StoneButton
            | BlockId::LilyPad
            | BlockId::Repeater
            | BlockId::Comparator
            | BlockId::Tripwire => BlockShape::Carpet,

            BlockId::Grass
            | BlockId::TallGrass
            | BlockId::Fern
            | BlockId::LargeFern
            | BlockId::DeadBush
            | BlockId::SugarCane
            | BlockId::Bamboo
            | BlockId::SweetBerryBush
            | BlockId::Cobweb
            | BlockId::BrewingStand
            | BlockId::Wheat
            | BlockId::Carrots
            | BlockId::Potatoes
            | BlockId::Beetroots
            | BlockId::MelonStem
            | BlockId::PumpkinStem
            | BlockId::SeaPickle
            | BlockId::Seagrass
            | BlockId::TallSeagrass
            | BlockId::Kelp
            | BlockId::Dandelion
            | BlockId::Poppy
            | BlockId::BlueOrchid
            | BlockId::Allium
            | BlockId::AzureBluet
            | BlockId::RedTulip
            | BlockId::OrangeTulip
            | BlockId::WhiteTulip
            | BlockId::PinkTulip
            | BlockId::OxeyeDaisy
            | BlockId::Cornflower
            | BlockId::LilyOfTheValley
            | BlockId::Sunflower
            | BlockId::Lilac
            | BlockId::RoseBush
            | BlockId::Peony
            | BlockId::BrownMushroom
            | BlockId::RedMushroom
            | BlockId::OakSapling
            | BlockId::SpruceSapling
            | BlockId::BirchSapling
            | BlockId::JungleSapling
            | BlockId::AcaciaSapling
            | BlockId::DarkOakSapling
            | BlockId::FlowerPot
            | BlockId::PottedCactus
            | BlockId::PottedDandelion
            | BlockId::PottedDeadBush
            | BlockId::PottedPoppy
            | BlockId::PottedSpruceSapling
            | BlockId::Lever
            | BlockId::TripwireHook => BlockShape::CrossPlant,

            _ => BlockShape::FullCube,
        }
    }

    #[inline]
    pub const fn is_liquid(self) -> bool {
        matches!(self, BlockId::Water | BlockId::Lava)
    }

    #[inline]
    pub const fn is_solid(self) -> bool {
        !matches!(
            self.shape(),
            BlockShape::Air | BlockShape::Fluid | BlockShape::CrossPlant | BlockShape::Torch
        ) && !matches!(
            self,
            BlockId::OakPressurePlate
                | BlockId::SprucePressurePlate
                | BlockId::AcaciaPressurePlate
                | BlockId::StonePressurePlate
                | BlockId::JungleButton
                | BlockId::StoneButton
                | BlockId::OakWallSign
                | BlockId::SpruceWallSign
                | BlockId::WhiteWallBanner
                | BlockId::BrownWallBanner
                | BlockId::Vine
                | BlockId::Tripwire
        )
    }

    #[inline]
    pub const fn is_opaque(self) -> bool {
        if !matches!(self.shape(), BlockShape::FullCube) {
            return false;
        }
        !matches!(
            self,
            BlockId::Ice
                | BlockId::Glass
                | BlockId::WhiteStainedGlass
                | BlockId::OrangeStainedGlass
                | BlockId::YellowStainedGlass
                | BlockId::OakLeaves
                | BlockId::SpruceLeaves
                | BlockId::BirchLeaves
                | BlockId::JungleLeaves
                | BlockId::AcaciaLeaves
                | BlockId::DarkOakLeaves
                | BlockId::MobSpawner
                | BlockId::Cactus
                | BlockId::Cauldron
                | BlockId::Composter
                | BlockId::Lectern
                | BlockId::Grindstone
                | BlockId::Stonecutter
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
            BlockId::Lava
            | BlockId::SeaLantern
            | BlockId::Campfire
            | BlockId::Lantern
            | BlockId::Glowstone
            | BlockId::JackOLantern => 15,
            BlockId::Torch => 14,
            BlockId::Furnace | BlockId::BlastFurnace | BlockId::Smoker => 13,
            BlockId::CryingObsidian | BlockId::SoulLantern | BlockId::SoulTorch => 10,
            BlockId::RedstoneOre => 9,
            BlockId::RedstoneTorch => 7,
            BlockId::SeaPickle => 6,
            BlockId::MagmaBlock => 3,
            BlockId::BrewingStand | BlockId::BrownMushroom => 1,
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
            BlockId::BlueIce => "blue_ice",
            BlockId::PolishedGranite => "polished_granite",
            BlockId::PolishedDiorite => "polished_diorite",
            BlockId::PolishedAndesite => "polished_andesite",
            BlockId::MossyStoneBricks => "mossy_stone_bricks",
            BlockId::CrackedStoneBricks => "cracked_stone_bricks",
            BlockId::ChiseledStoneBricks => "chiseled_stone_bricks",
            BlockId::SpruceWood => "spruce_wood",
            BlockId::AcaciaWood => "acacia_wood",
            BlockId::OakWood => "oak_wood",
            BlockId::BirchWood => "birch_wood",
            BlockId::JungleWood => "jungle_wood",
            BlockId::DarkOakWood => "dark_oak_wood",
            BlockId::StrippedOakLog => "stripped_oak_log",
            BlockId::StrippedSpruceLog => "stripped_spruce_log",
            BlockId::StrippedBirchLog => "stripped_birch_log",
            BlockId::StrippedJungleLog => "stripped_jungle_log",
            BlockId::StrippedAcaciaLog => "stripped_acacia_log",
            BlockId::StrippedDarkOakLog => "stripped_dark_oak_log",
            BlockId::StrippedOakWood => "stripped_oak_wood",
            BlockId::StrippedSpruceWood => "stripped_spruce_wood",
            BlockId::OakSlab => "oak_slab",
            BlockId::SpruceSlab => "spruce_slab",
            BlockId::BirchSlab => "birch_slab",
            BlockId::JungleSlab => "jungle_slab",
            BlockId::AcaciaSlab => "acacia_slab",
            BlockId::DarkOakSlab => "dark_oak_slab",
            BlockId::StoneSlab => "stone_slab",
            BlockId::SmoothStoneSlab => "smooth_stone_slab",
            BlockId::SandstoneSlab => "sandstone_slab",
            BlockId::SmoothSandstoneSlab => "smooth_sandstone_slab",
            BlockId::RedSandstoneSlab => "red_sandstone_slab",
            BlockId::MossyCobblestoneSlab => "mossy_cobblestone_slab",
            BlockId::StoneBrickSlab => "stone_brick_slab",
            BlockId::DioriteSlab => "diorite_slab",
            BlockId::GraniteSlab => "granite_slab",
            BlockId::AndesiteSlab => "andesite_slab",
            BlockId::BrickSlab => "brick_slab",
            BlockId::NetherBrickSlab => "nether_brick_slab",
            BlockId::QuartzSlab => "quartz_slab",
            BlockId::OakStairs => "oak_stairs",
            BlockId::SpruceStairs => "spruce_stairs",
            BlockId::BirchStairs => "birch_stairs",
            BlockId::JungleStairs => "jungle_stairs",
            BlockId::AcaciaStairs => "acacia_stairs",
            BlockId::DarkOakStairs => "dark_oak_stairs",
            BlockId::CobblestoneStairs => "cobblestone_stairs",
            BlockId::MossyCobblestoneStairs => "mossy_cobblestone_stairs",
            BlockId::StoneBrickStairs => "stone_brick_stairs",
            BlockId::DioriteStairs => "diorite_stairs",
            BlockId::GraniteStairs => "granite_stairs",
            BlockId::AndesiteStairs => "andesite_stairs",
            BlockId::SandstoneStairs => "sandstone_stairs",
            BlockId::SmoothSandstoneStairs => "smooth_sandstone_stairs",
            BlockId::RedSandstoneStairs => "red_sandstone_stairs",
            BlockId::BrickStairs => "brick_stairs",
            BlockId::NetherBrickStairs => "nether_brick_stairs",
            BlockId::QuartzStairs => "quartz_stairs",
            BlockId::OakFence => "oak_fence",
            BlockId::SpruceFence => "spruce_fence",
            BlockId::BirchFence => "birch_fence",
            BlockId::JungleFence => "jungle_fence",
            BlockId::AcaciaFence => "acacia_fence",
            BlockId::DarkOakFence => "dark_oak_fence",
            BlockId::NetherBrickFence => "nether_brick_fence",
            BlockId::OakFenceGate => "oak_fence_gate",
            BlockId::SpruceFenceGate => "spruce_fence_gate",
            BlockId::BirchFenceGate => "birch_fence_gate",
            BlockId::JungleFenceGate => "jungle_fence_gate",
            BlockId::AcaciaFenceGate => "acacia_fence_gate",
            BlockId::DarkOakFenceGate => "dark_oak_fence_gate",
            BlockId::CobblestoneWall => "cobblestone_wall",
            BlockId::MossyCobblestoneWall => "mossy_cobblestone_wall",
            BlockId::StoneBrickWall => "stone_brick_wall",
            BlockId::DioriteWall => "diorite_wall",
            BlockId::GraniteWall => "granite_wall",
            BlockId::AndesiteWall => "andesite_wall",
            BlockId::SandstoneWall => "sandstone_wall",
            BlockId::RedSandstoneWall => "red_sandstone_wall",
            BlockId::BrickWall => "brick_wall",
            BlockId::NetherBrickWall => "nether_brick_wall",
            BlockId::BlackstoneWall => "blackstone_wall",
            BlockId::OakDoor => "oak_door",
            BlockId::SpruceDoor => "spruce_door",
            BlockId::BirchDoor => "birch_door",
            BlockId::JungleDoor => "jungle_door",
            BlockId::AcaciaDoor => "acacia_door",
            BlockId::DarkOakDoor => "dark_oak_door",
            BlockId::IronDoor => "iron_door",
            BlockId::OakTrapdoor => "oak_trapdoor",
            BlockId::SpruceTrapdoor => "spruce_trapdoor",
            BlockId::BirchTrapdoor => "birch_trapdoor",
            BlockId::JungleTrapdoor => "jungle_trapdoor",
            BlockId::AcaciaTrapdoor => "acacia_trapdoor",
            BlockId::DarkOakTrapdoor => "dark_oak_trapdoor",
            BlockId::IronTrapdoor => "iron_trapdoor",
            BlockId::GrassPath => "grass_path",
            BlockId::Farmland => "farmland",
            BlockId::Barrel => "barrel",
            BlockId::Bell => "bell",
            BlockId::BrewingStand => "brewing_stand",
            BlockId::CartographyTable => "cartography_table",
            BlockId::Cauldron => "cauldron",
            BlockId::Composter => "composter",
            BlockId::FletchingTable => "fletching_table",
            BlockId::Grindstone => "grindstone",
            BlockId::Lectern => "lectern",
            BlockId::Loom => "loom",
            BlockId::SmithingTable => "smithing_table",
            BlockId::Smoker => "smoker",
            BlockId::Stonecutter => "stonecutter",
            BlockId::Lantern => "lantern",
            BlockId::SoulLantern => "soul_lantern",
            BlockId::Chain => "chain",
            BlockId::IronBars => "iron_bars",
            BlockId::Ladder => "ladder",
            BlockId::Cobweb => "cobweb",
            BlockId::GlassPane => "glass_pane",
            BlockId::WhiteStainedGlassPane => "white_stained_glass_pane",
            BlockId::OrangeStainedGlassPane => "orange_stained_glass_pane",
            BlockId::YellowStainedGlassPane => "yellow_stained_glass_pane",
            BlockId::RedstoneTorch => "redstone_torch",
            BlockId::SoulTorch => "soul_torch",
            BlockId::OakWallSign => "oak_wall_sign",
            BlockId::SpruceWallSign => "spruce_wall_sign",
            BlockId::WhiteWallBanner => "white_wall_banner",
            BlockId::BrownWallBanner => "brown_wall_banner",
            BlockId::OakPressurePlate => "oak_pressure_plate",
            BlockId::SprucePressurePlate => "spruce_pressure_plate",
            BlockId::AcaciaPressurePlate => "acacia_pressure_plate",
            BlockId::StonePressurePlate => "stone_pressure_plate",
            BlockId::JungleButton => "jungle_button",
            BlockId::StoneButton => "stone_button",
            BlockId::WhiteBed => "white_bed",
            BlockId::OrangeBed => "orange_bed",
            BlockId::YellowBed => "yellow_bed",
            BlockId::LimeBed => "lime_bed",
            BlockId::GreenBed => "green_bed",
            BlockId::CyanBed => "cyan_bed",
            BlockId::BlueBed => "blue_bed",
            BlockId::PurpleBed => "purple_bed",
            BlockId::RedBed => "red_bed",
            BlockId::WhiteCarpet => "white_carpet",
            BlockId::OrangeCarpet => "orange_carpet",
            BlockId::YellowCarpet => "yellow_carpet",
            BlockId::LimeCarpet => "lime_carpet",
            BlockId::GreenCarpet => "green_carpet",
            BlockId::LightGrayCarpet => "light_gray_carpet",
            BlockId::BlueCarpet => "blue_carpet",
            BlockId::PurpleCarpet => "purple_carpet",
            BlockId::RedCarpet => "red_carpet",
            BlockId::WhiteWool => "white_wool",
            BlockId::OrangeWool => "orange_wool",
            BlockId::MagentaWool => "magenta_wool",
            BlockId::LightBlueWool => "light_blue_wool",
            BlockId::YellowWool => "yellow_wool",
            BlockId::LimeWool => "lime_wool",
            BlockId::PinkWool => "pink_wool",
            BlockId::GrayWool => "gray_wool",
            BlockId::LightGrayWool => "light_gray_wool",
            BlockId::CyanWool => "cyan_wool",
            BlockId::PurpleWool => "purple_wool",
            BlockId::BlueWool => "blue_wool",
            BlockId::BrownWool => "brown_wool",
            BlockId::GreenWool => "green_wool",
            BlockId::RedWool => "red_wool",
            BlockId::BlackWool => "black_wool",
            BlockId::WhiteTerracotta => "white_terracotta",
            BlockId::OrangeTerracotta => "orange_terracotta",
            BlockId::MagentaTerracotta => "magenta_terracotta",
            BlockId::LightBlueTerracotta => "light_blue_terracotta",
            BlockId::YellowTerracotta => "yellow_terracotta",
            BlockId::LimeTerracotta => "lime_terracotta",
            BlockId::PinkTerracotta => "pink_terracotta",
            BlockId::GrayTerracotta => "gray_terracotta",
            BlockId::LightGrayTerracotta => "light_gray_terracotta",
            BlockId::CyanTerracotta => "cyan_terracotta",
            BlockId::PurpleTerracotta => "purple_terracotta",
            BlockId::BlueTerracotta => "blue_terracotta",
            BlockId::BrownTerracotta => "brown_terracotta",
            BlockId::GreenTerracotta => "green_terracotta",
            BlockId::RedTerracotta => "red_terracotta",
            BlockId::BlackTerracotta => "black_terracotta",
            BlockId::WhiteGlazedTerracotta => "white_glazed_terracotta",
            BlockId::OrangeGlazedTerracotta => "orange_glazed_terracotta",
            BlockId::LightBlueGlazedTerracotta => "light_blue_glazed_terracotta",
            BlockId::YellowGlazedTerracotta => "yellow_glazed_terracotta",
            BlockId::LimeGlazedTerracotta => "lime_glazed_terracotta",
            BlockId::PurpleGlazedTerracotta => "purple_glazed_terracotta",
            BlockId::Wheat => "wheat",
            BlockId::Carrots => "carrots",
            BlockId::Potatoes => "potatoes",
            BlockId::Beetroots => "beetroots",
            BlockId::MelonStem => "melon_stem",
            BlockId::PumpkinStem => "pumpkin_stem",
            BlockId::Bamboo => "bamboo",
            BlockId::SweetBerryBush => "sweet_berry_bush",
            BlockId::TallGrass => "tall_grass",
            BlockId::Fern => "fern",
            BlockId::LargeFern => "large_fern",
            BlockId::Vine => "vine",
            BlockId::LilyPad => "lily_pad",
            BlockId::SeaPickle => "sea_pickle",
            BlockId::Seagrass => "seagrass",
            BlockId::TallSeagrass => "tall_seagrass",
            BlockId::Kelp => "kelp",
            BlockId::Dandelion => "dandelion",
            BlockId::Poppy => "poppy",
            BlockId::BlueOrchid => "blue_orchid",
            BlockId::Allium => "allium",
            BlockId::AzureBluet => "azure_bluet",
            BlockId::RedTulip => "red_tulip",
            BlockId::OrangeTulip => "orange_tulip",
            BlockId::WhiteTulip => "white_tulip",
            BlockId::PinkTulip => "pink_tulip",
            BlockId::OxeyeDaisy => "oxeye_daisy",
            BlockId::Cornflower => "cornflower",
            BlockId::LilyOfTheValley => "lily_of_the_valley",
            BlockId::Sunflower => "sunflower",
            BlockId::Lilac => "lilac",
            BlockId::RoseBush => "rose_bush",
            BlockId::Peony => "peony",
            BlockId::BrownMushroom => "brown_mushroom",
            BlockId::RedMushroom => "red_mushroom",
            BlockId::BrownMushroomBlock => "brown_mushroom_block",
            BlockId::RedMushroomBlock => "red_mushroom_block",
            BlockId::MushroomStem => "mushroom_stem",
            BlockId::OakSapling => "oak_sapling",
            BlockId::SpruceSapling => "spruce_sapling",
            BlockId::BirchSapling => "birch_sapling",
            BlockId::JungleSapling => "jungle_sapling",
            BlockId::AcaciaSapling => "acacia_sapling",
            BlockId::DarkOakSapling => "dark_oak_sapling",
            BlockId::FlowerPot => "flower_pot",
            BlockId::PottedCactus => "potted_cactus",
            BlockId::PottedDandelion => "potted_dandelion",
            BlockId::PottedDeadBush => "potted_dead_bush",
            BlockId::PottedPoppy => "potted_poppy",
            BlockId::PottedSpruceSapling => "potted_spruce_sapling",
            BlockId::GildedBlackstone => "gilded_blackstone",
            BlockId::Blackstone => "blackstone",
            BlockId::PolishedBlackstone => "polished_blackstone",
            BlockId::PolishedBlackstoneBricks => "polished_blackstone_bricks",
            BlockId::CrackedPolishedBlackstoneBricks => "cracked_polished_blackstone_bricks",
            BlockId::ChiseledPolishedBlackstone => "chiseled_polished_blackstone",
            BlockId::NetherBricks => "nether_bricks",
            BlockId::CrackedNetherBricks => "cracked_nether_bricks",
            BlockId::ChiseledNetherBricks => "chiseled_nether_bricks",
            BlockId::QuartzBlock => "quartz_block",
            BlockId::ChiseledQuartzBlock => "chiseled_quartz_block",
            BlockId::QuartzPillar => "quartz_pillar",
            BlockId::Glowstone => "glowstone",
            BlockId::SoulSand => "soul_sand",
            BlockId::SoulSoil => "soul_soil",
            BlockId::Basalt => "basalt",
            BlockId::PolishedBasalt => "polished_basalt",
            BlockId::NetherGoldOre => "nether_gold_ore",
            BlockId::NetherQuartzOre => "nether_quartz_ore",
            BlockId::GoldBlock => "gold_block",
            BlockId::IronBlock => "iron_block",
            BlockId::EmeraldBlock => "emerald_block",
            BlockId::EmeraldOre => "emerald_ore",
            BlockId::DiamondBlock => "diamond_block",
            BlockId::CoalBlock => "coal_block",
            BlockId::LapisBlock => "lapis_block",
            BlockId::RedstoneBlock => "redstone_block",
            BlockId::WetSponge => "wet_sponge",
            BlockId::RedSandstone => "red_sandstone",
            BlockId::CutRedSandstone => "cut_red_sandstone",
            BlockId::ChiseledRedSandstone => "chiseled_red_sandstone",
            BlockId::SmoothRedSandstone => "smooth_red_sandstone",
            BlockId::BoneBlock => "bone_block",
            BlockId::JackOLantern => "jack_o_lantern",
            BlockId::Tnt => "tnt",
            BlockId::Dispenser => "dispenser",
            BlockId::Piston => "piston",
            BlockId::StickyPiston => "sticky_piston",
            BlockId::Lever => "lever",
            BlockId::TripwireHook => "tripwire_hook",
            BlockId::Tripwire => "tripwire",
            BlockId::Repeater => "repeater",
            BlockId::Comparator => "comparator",
            BlockId::WhiteStainedGlass => "white_stained_glass",
            BlockId::OrangeStainedGlass => "orange_stained_glass",
            BlockId::YellowStainedGlass => "yellow_stained_glass",
        }
    }

    /// Exact PNG stem under `assets/minecraft/textures/block/<stem>.png` in 1.16.1 `client.jar`.
    /// Every stem returned for non-air blocks was verified against `minecraft-1.16.1-client-obf.jar`.
    pub const fn texture_name(self, face: Face) -> &'static str {
        match self {
            BlockId::Air | BlockId::Stone => "stone",
            BlockId::Granite => "granite",
            BlockId::Diorite => "diorite",
            BlockId::Andesite => "andesite",
            BlockId::PolishedGranite => "polished_granite",
            BlockId::PolishedDiorite => "polished_diorite",
            BlockId::PolishedAndesite => "polished_andesite",
            BlockId::GrassBlock => match face {
                Face::Top => "grass_block_top",
                Face::Bottom => "dirt",
                _ => "grass_block_side",
            },
            BlockId::GrassPath => match face {
                Face::Top => "grass_path_top",
                Face::Bottom => "dirt",
                _ => "grass_path_side",
            },
            BlockId::Farmland => match face {
                Face::Top => "farmland_moist",
                _ => "dirt",
            },
            BlockId::Dirt => "dirt",
            BlockId::CoarseDirt => "coarse_dirt",
            BlockId::Podzol => match face {
                Face::Top => "podzol_top",
                Face::Bottom => "dirt",
                _ => "podzol_side",
            },
            BlockId::Cobblestone | BlockId::CobblestoneSlab | BlockId::CobblestoneStairs | BlockId::CobblestoneWall => "cobblestone",
            BlockId::OakPlanks | BlockId::OakSlab | BlockId::OakStairs | BlockId::OakFence | BlockId::OakFenceGate | BlockId::OakWallSign | BlockId::OakPressurePlate => "oak_planks",
            BlockId::SprucePlanks | BlockId::SpruceSlab | BlockId::SpruceStairs | BlockId::SpruceFence | BlockId::SpruceFenceGate | BlockId::SpruceWallSign | BlockId::SprucePressurePlate => "spruce_planks",
            BlockId::BirchPlanks | BlockId::BirchSlab | BlockId::BirchStairs | BlockId::BirchFence | BlockId::BirchFenceGate => "birch_planks",
            BlockId::JunglePlanks | BlockId::JungleSlab | BlockId::JungleStairs | BlockId::JungleFence | BlockId::JungleFenceGate | BlockId::JungleButton => "jungle_planks",
            BlockId::AcaciaPlanks | BlockId::AcaciaSlab | BlockId::AcaciaStairs | BlockId::AcaciaFence | BlockId::AcaciaFenceGate | BlockId::AcaciaPressurePlate => "acacia_planks",
            BlockId::DarkOakPlanks | BlockId::DarkOakSlab | BlockId::DarkOakStairs | BlockId::DarkOakFence | BlockId::DarkOakFenceGate => "dark_oak_planks",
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
            BlockId::OakWood => "oak_log",
            BlockId::SpruceWood => "spruce_log",
            BlockId::BirchWood => "birch_log",
            BlockId::JungleWood => "jungle_log",
            BlockId::AcaciaWood => "acacia_log",
            BlockId::DarkOakWood => "dark_oak_log",
            BlockId::StrippedOakLog => match face {
                Face::Top | Face::Bottom => "stripped_oak_log_top",
                _ => "stripped_oak_log",
            },
            BlockId::StrippedSpruceLog => match face {
                Face::Top | Face::Bottom => "stripped_spruce_log_top",
                _ => "stripped_spruce_log",
            },
            BlockId::StrippedBirchLog => match face {
                Face::Top | Face::Bottom => "stripped_birch_log_top",
                _ => "stripped_birch_log",
            },
            BlockId::StrippedJungleLog => match face {
                Face::Top | Face::Bottom => "stripped_jungle_log_top",
                _ => "stripped_jungle_log",
            },
            BlockId::StrippedAcaciaLog => match face {
                Face::Top | Face::Bottom => "stripped_acacia_log_top",
                _ => "stripped_acacia_log",
            },
            BlockId::StrippedDarkOakLog => match face {
                Face::Top | Face::Bottom => "stripped_dark_oak_log_top",
                _ => "stripped_dark_oak_log",
            },
            BlockId::StrippedOakWood => "stripped_oak_log",
            BlockId::StrippedSpruceWood => "stripped_spruce_log",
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
            BlockId::BlueIce => "blue_ice",
            BlockId::Sandstone | BlockId::SandstoneSlab | BlockId::SandstoneStairs | BlockId::SandstoneWall => match face {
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
            BlockId::SmoothSandstone | BlockId::SmoothSandstoneSlab | BlockId::SmoothSandstoneStairs => "sandstone_top",
            BlockId::RedSandstone | BlockId::RedSandstoneSlab | BlockId::RedSandstoneStairs | BlockId::RedSandstoneWall => match face {
                Face::Top => "red_sandstone_top",
                Face::Bottom => "red_sandstone_bottom",
                _ => "red_sandstone",
            },
            BlockId::CutRedSandstone => match face {
                Face::Top => "red_sandstone_top",
                Face::Bottom => "red_sandstone_bottom",
                _ => "cut_red_sandstone",
            },
            BlockId::ChiseledRedSandstone => match face {
                Face::Top => "red_sandstone_top",
                Face::Bottom => "red_sandstone_bottom",
                _ => "chiseled_red_sandstone",
            },
            BlockId::SmoothRedSandstone => "red_sandstone_top",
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
            BlockId::Smoker => match face {
                Face::Top => "smoker_top",
                Face::Bottom => "smoker_bottom",
                Face::North => "smoker_front",
                _ => "smoker_side",
            },
            BlockId::Campfire => match face {
                Face::Top => "campfire_fire",
                Face::Bottom => "campfire_log",
                _ => "campfire_log_lit",
            },
            // Chest is entity-rendered in 1.16.1 (no PNG under textures/block/); use oak_planks stem.
            BlockId::Chest => "oak_planks",
            BlockId::Barrel => match face {
                Face::Top => "barrel_top",
                Face::Bottom => "barrel_bottom",
                _ => "barrel_side",
            },
            BlockId::Bell => match face {
                Face::Top => "bell_top",
                Face::Bottom => "bell_bottom",
                _ => "bell_side",
            },
            BlockId::BrewingStand => "brewing_stand",
            BlockId::CartographyTable => match face {
                Face::Top => "cartography_table_top",
                Face::Bottom => "dark_oak_planks",
                Face::South => "cartography_table_side1",
                Face::West => "cartography_table_side2",
                _ => "cartography_table_side3",
            },
            BlockId::Cauldron => match face {
                Face::Top => "cauldron_top",
                Face::Bottom => "cauldron_bottom",
                _ => "cauldron_side",
            },
            BlockId::Composter => match face {
                Face::Top => "composter_top",
                Face::Bottom => "composter_bottom",
                _ => "composter_side",
            },
            BlockId::FletchingTable => match face {
                Face::Top => "fletching_table_top",
                Face::Bottom => "birch_planks",
                Face::North | Face::South => "fletching_table_front",
                _ => "fletching_table_side",
            },
            BlockId::Grindstone => match face {
                Face::North | Face::South => "grindstone_round",
                Face::East | Face::West => "grindstone_pivot",
                _ => "grindstone_side",
            },
            BlockId::Lectern => match face {
                Face::Top => "lectern_top",
                Face::Bottom => "oak_planks",
                Face::North => "lectern_front",
                _ => "lectern_sides",
            },
            BlockId::Loom => match face {
                Face::Top => "loom_top",
                Face::Bottom => "loom_bottom",
                Face::North => "loom_front",
                _ => "loom_side",
            },
            BlockId::SmithingTable => match face {
                Face::Top => "smithing_table_top",
                Face::Bottom => "smithing_table_bottom",
                Face::North | Face::South => "smithing_table_front",
                _ => "smithing_table_side",
            },
            BlockId::Stonecutter => match face {
                Face::Top => "stonecutter_top",
                Face::Bottom => "stonecutter_bottom",
                _ => "stonecutter_side",
            },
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
            BlockId::TallGrass => "tall_grass_top",
            BlockId::Fern => "fern",
            BlockId::LargeFern => "large_fern_top",
            BlockId::Glass => "glass",
            BlockId::WhiteStainedGlass => "white_stained_glass",
            BlockId::OrangeStainedGlass => "orange_stained_glass",
            BlockId::YellowStainedGlass => "yellow_stained_glass",
            BlockId::GlassPane => match face {
                Face::Top | Face::Bottom => "glass_pane_top",
                _ => "glass",
            },
            BlockId::WhiteStainedGlassPane => match face {
                Face::Top | Face::Bottom => "white_stained_glass_pane_top",
                _ => "white_stained_glass",
            },
            BlockId::OrangeStainedGlassPane => match face {
                Face::Top | Face::Bottom => "orange_stained_glass_pane_top",
                _ => "orange_stained_glass",
            },
            BlockId::YellowStainedGlassPane => match face {
                Face::Top | Face::Bottom => "yellow_stained_glass_pane_top",
                _ => "yellow_stained_glass",
            },
            BlockId::CraftingTable => match face {
                Face::Top => "crafting_table_top",
                Face::Bottom => "oak_planks",
                Face::North | Face::South => "crafting_table_front",
                _ => "crafting_table_side",
            },
            BlockId::Torch => "torch",
            BlockId::RedstoneTorch => "redstone_torch",
            BlockId::SoulTorch => "soul_torch",
            BlockId::Lantern => "lantern",
            BlockId::SoulLantern => "soul_lantern",
            BlockId::Chain => "chain",
            BlockId::IronBars => "iron_bars",
            BlockId::Ladder => "ladder",
            BlockId::Cobweb => "cobweb",
            BlockId::CoalOre => "coal_ore",
            BlockId::IronOre => "iron_ore",
            BlockId::GoldOre => "gold_ore",
            BlockId::DiamondOre => "diamond_ore",
            BlockId::RedstoneOre => "redstone_ore",
            BlockId::LapisOre => "lapis_ore",
            BlockId::EmeraldOre => "emerald_ore",
            BlockId::Brick | BlockId::BrickSlab | BlockId::BrickStairs | BlockId::BrickWall => "bricks",
            BlockId::StoneBricks | BlockId::StoneBrickSlab | BlockId::StoneBrickStairs | BlockId::StoneBrickWall => "stone_bricks",
            BlockId::MossyStoneBricks => "mossy_stone_bricks",
            BlockId::CrackedStoneBricks => "cracked_stone_bricks",
            BlockId::ChiseledStoneBricks => "chiseled_stone_bricks",
            BlockId::Bookshelf => match face {
                Face::Top | Face::Bottom => "oak_planks",
                _ => "bookshelf",
            },
            BlockId::HayBlock => match face {
                Face::Top | Face::Bottom => "hay_block_top",
                _ => "hay_block_side",
            },
            BlockId::MossyCobblestone | BlockId::MossyCobblestoneSlab | BlockId::MossyCobblestoneStairs | BlockId::MossyCobblestoneWall => "mossy_cobblestone",
            BlockId::Sponge => "sponge",
            BlockId::WetSponge => "wet_sponge",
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
            BlockId::JackOLantern => match face {
                Face::Top | Face::Bottom => "pumpkin_top",
                Face::North => "jack_o_lantern",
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
            BlockId::SmoothStoneSlab => match face {
                Face::Top | Face::Bottom => "smooth_stone",
                _ => "smooth_stone_slab_side",
            },
            BlockId::StoneSlab | BlockId::StonePressurePlate | BlockId::StoneButton => "stone",
            BlockId::DioriteSlab | BlockId::DioriteStairs | BlockId::DioriteWall => "diorite",
            BlockId::GraniteSlab | BlockId::GraniteStairs | BlockId::GraniteWall => "granite",
            BlockId::AndesiteSlab | BlockId::AndesiteStairs | BlockId::AndesiteWall => "andesite",

            // Doors & Trapdoors
            BlockId::OakDoor => "oak_door_bottom",
            BlockId::SpruceDoor => "spruce_door_bottom",
            BlockId::BirchDoor => "birch_door_bottom",
            BlockId::JungleDoor => "jungle_door_bottom",
            BlockId::AcaciaDoor => "acacia_door_bottom",
            BlockId::DarkOakDoor => "dark_oak_door_bottom",
            BlockId::IronDoor => "iron_door_bottom",
            BlockId::OakTrapdoor => "oak_trapdoor",
            BlockId::SpruceTrapdoor => "spruce_trapdoor",
            BlockId::BirchTrapdoor => "birch_trapdoor",
            BlockId::JungleTrapdoor => "jungle_trapdoor",
            BlockId::AcaciaTrapdoor => "acacia_trapdoor",
            BlockId::DarkOakTrapdoor => "dark_oak_trapdoor",
            BlockId::IronTrapdoor => "iron_trapdoor",

            // Beds (entity-rendered in 1.16.1; map to matching wool texture)
            BlockId::WhiteBed => "white_wool",
            BlockId::OrangeBed => "orange_wool",
            BlockId::YellowBed => "yellow_wool",
            BlockId::LimeBed => "lime_wool",
            BlockId::GreenBed => "green_wool",
            BlockId::CyanBed => "cyan_wool",
            BlockId::BlueBed => "blue_wool",
            BlockId::PurpleBed => "purple_wool",
            BlockId::RedBed => "red_wool",

            // Carpets
            BlockId::WhiteCarpet | BlockId::WhiteWallBanner => "white_wool",
            BlockId::OrangeCarpet => "orange_wool",
            BlockId::YellowCarpet => "yellow_wool",
            BlockId::LimeCarpet => "lime_wool",
            BlockId::GreenCarpet => "green_wool",
            BlockId::LightGrayCarpet => "light_gray_wool",
            BlockId::BlueCarpet => "blue_wool",
            BlockId::PurpleCarpet => "purple_wool",
            BlockId::RedCarpet => "red_wool",
            BlockId::BrownWallBanner => "brown_wool",

            // Wool
            BlockId::WhiteWool => "white_wool",
            BlockId::OrangeWool => "orange_wool",
            BlockId::MagentaWool => "magenta_wool",
            BlockId::LightBlueWool => "light_blue_wool",
            BlockId::YellowWool => "yellow_wool",
            BlockId::LimeWool => "lime_wool",
            BlockId::PinkWool => "pink_wool",
            BlockId::GrayWool => "gray_wool",
            BlockId::LightGrayWool => "light_gray_wool",
            BlockId::CyanWool => "cyan_wool",
            BlockId::PurpleWool => "purple_wool",
            BlockId::BlueWool => "blue_wool",
            BlockId::BrownWool => "brown_wool",
            BlockId::GreenWool => "green_wool",
            BlockId::RedWool => "red_wool",
            BlockId::BlackWool => "black_wool",

            // Terracotta
            BlockId::WhiteTerracotta => "white_terracotta",
            BlockId::OrangeTerracotta => "orange_terracotta",
            BlockId::MagentaTerracotta => "magenta_terracotta",
            BlockId::LightBlueTerracotta => "light_blue_terracotta",
            BlockId::YellowTerracotta => "yellow_terracotta",
            BlockId::LimeTerracotta => "lime_terracotta",
            BlockId::PinkTerracotta => "pink_terracotta",
            BlockId::GrayTerracotta => "gray_terracotta",
            BlockId::LightGrayTerracotta => "light_gray_terracotta",
            BlockId::CyanTerracotta => "cyan_terracotta",
            BlockId::PurpleTerracotta => "purple_terracotta",
            BlockId::BlueTerracotta => "blue_terracotta",
            BlockId::BrownTerracotta => "brown_terracotta",
            BlockId::GreenTerracotta => "green_terracotta",
            BlockId::RedTerracotta => "red_terracotta",
            BlockId::BlackTerracotta => "black_terracotta",

            // Glazed Terracotta
            BlockId::WhiteGlazedTerracotta => "white_glazed_terracotta",
            BlockId::OrangeGlazedTerracotta => "orange_glazed_terracotta",
            BlockId::LightBlueGlazedTerracotta => "light_blue_glazed_terracotta",
            BlockId::YellowGlazedTerracotta => "yellow_glazed_terracotta",
            BlockId::LimeGlazedTerracotta => "lime_glazed_terracotta",
            BlockId::PurpleGlazedTerracotta => "purple_glazed_terracotta",

            // Crops, flora, flowers, saplings, pots
            BlockId::Wheat => "wheat_stage7",
            BlockId::Carrots => "carrots_stage3",
            BlockId::Potatoes => "potatoes_stage3",
            BlockId::Beetroots => "beetroots_stage3",
            BlockId::MelonStem => "melon_stem",
            BlockId::PumpkinStem => "pumpkin_stem",
            BlockId::Bamboo => "bamboo_stalk",
            BlockId::SweetBerryBush => "sweet_berry_bush_stage3",
            BlockId::Vine => "vine",
            BlockId::LilyPad => "lily_pad",
            BlockId::SeaPickle => "sea_pickle",
            BlockId::Seagrass => "seagrass",
            BlockId::TallSeagrass => "tall_seagrass_top",
            BlockId::Kelp => "kelp",
            BlockId::Dandelion | BlockId::PottedDandelion => "dandelion",
            BlockId::Poppy | BlockId::PottedPoppy => "poppy",
            BlockId::BlueOrchid => "blue_orchid",
            BlockId::Allium => "allium",
            BlockId::AzureBluet => "azure_bluet",
            BlockId::RedTulip => "red_tulip",
            BlockId::OrangeTulip => "orange_tulip",
            BlockId::WhiteTulip => "white_tulip",
            BlockId::PinkTulip => "pink_tulip",
            BlockId::OxeyeDaisy => "oxeye_daisy",
            BlockId::Cornflower => "cornflower",
            BlockId::LilyOfTheValley => "lily_of_the_valley",
            BlockId::Sunflower => "sunflower_front",
            BlockId::Lilac => "lilac_top",
            BlockId::RoseBush => "rose_bush_top",
            BlockId::Peony => "peony_top",
            BlockId::BrownMushroom => "brown_mushroom",
            BlockId::RedMushroom => "red_mushroom",
            BlockId::BrownMushroomBlock => "brown_mushroom_block",
            BlockId::RedMushroomBlock => "red_mushroom_block",
            BlockId::MushroomStem => "mushroom_stem",
            BlockId::OakSapling => "oak_sapling",
            BlockId::SpruceSapling | BlockId::PottedSpruceSapling => "spruce_sapling",
            BlockId::BirchSapling => "birch_sapling",
            BlockId::JungleSapling => "jungle_sapling",
            BlockId::AcaciaSapling => "acacia_sapling",
            BlockId::DarkOakSapling => "dark_oak_sapling",
            BlockId::FlowerPot => "flower_pot",
            BlockId::PottedCactus => "cactus_side",
            BlockId::PottedDeadBush => "dead_bush",

            // Ruined portals, nether, quartz, metals, redstone
            BlockId::GildedBlackstone => "gilded_blackstone",
            BlockId::Blackstone | BlockId::BlackstoneWall => match face {
                Face::Top | Face::Bottom => "blackstone_top",
                _ => "blackstone",
            },
            BlockId::PolishedBlackstone => "polished_blackstone",
            BlockId::PolishedBlackstoneBricks => "polished_blackstone_bricks",
            BlockId::CrackedPolishedBlackstoneBricks => "cracked_polished_blackstone_bricks",
            BlockId::ChiseledPolishedBlackstone => "chiseled_polished_blackstone",
            BlockId::NetherBricks | BlockId::NetherBrickSlab | BlockId::NetherBrickStairs | BlockId::NetherBrickFence | BlockId::NetherBrickWall => "nether_bricks",
            BlockId::CrackedNetherBricks => "cracked_nether_bricks",
            BlockId::ChiseledNetherBricks => "chiseled_nether_bricks",
            BlockId::QuartzBlock | BlockId::QuartzSlab | BlockId::QuartzStairs => match face {
                Face::Top => "quartz_block_top",
                Face::Bottom => "quartz_block_bottom",
                _ => "quartz_block_side",
            },
            BlockId::ChiseledQuartzBlock => match face {
                Face::Top | Face::Bottom => "chiseled_quartz_block_top",
                _ => "chiseled_quartz_block",
            },
            BlockId::QuartzPillar => match face {
                Face::Top | Face::Bottom => "quartz_pillar_top",
                _ => "quartz_pillar",
            },
            BlockId::Glowstone => "glowstone",
            BlockId::SoulSand => "soul_sand",
            BlockId::SoulSoil => "soul_soil",
            BlockId::Basalt => match face {
                Face::Top | Face::Bottom => "basalt_top",
                _ => "basalt_side",
            },
            BlockId::PolishedBasalt => match face {
                Face::Top | Face::Bottom => "polished_basalt_top",
                _ => "polished_basalt_side",
            },
            BlockId::NetherGoldOre => "nether_gold_ore",
            BlockId::NetherQuartzOre => "nether_quartz_ore",
            BlockId::GoldBlock => "gold_block",
            BlockId::IronBlock => "iron_block",
            BlockId::EmeraldBlock => "emerald_block",
            BlockId::DiamondBlock => "diamond_block",
            BlockId::CoalBlock => "coal_block",
            BlockId::LapisBlock => "lapis_block",
            BlockId::RedstoneBlock => "redstone_block",
            BlockId::BoneBlock => match face {
                Face::Top | Face::Bottom => "bone_block_top",
                _ => "bone_block_side",
            },
            BlockId::Tnt => match face {
                Face::Top => "tnt_top",
                Face::Bottom => "tnt_bottom",
                _ => "tnt_side",
            },
            BlockId::Dispenser => match face {
                Face::Top | Face::Bottom => "furnace_top",
                Face::North => "dispenser_front",
                _ => "furnace_side",
            },
            BlockId::Piston => match face {
                Face::Top => "piston_top",
                Face::Bottom => "piston_bottom",
                _ => "piston_side",
            },
            BlockId::StickyPiston => match face {
                Face::Top => "piston_top_sticky",
                Face::Bottom => "piston_bottom",
                _ => "piston_side",
            },
            BlockId::Lever => "lever",
            BlockId::TripwireHook => "tripwire_hook",
            BlockId::Tripwire => "tripwire",
            BlockId::Repeater => "repeater",
            BlockId::Comparator => "comparator",
        }
    }

    #[inline]
    pub const fn tint(self, face: Face) -> TintKind {
        match self {
            BlockId::GrassBlock => match face {
                Face::Top => TintKind::Grass,
                _ => TintKind::None,
            },
            BlockId::Grass
            | BlockId::TallGrass
            | BlockId::Fern
            | BlockId::LargeFern
            | BlockId::SugarCane => TintKind::Grass,
            BlockId::OakLeaves
            | BlockId::SpruceLeaves
            | BlockId::BirchLeaves
            | BlockId::JungleLeaves
            | BlockId::AcaciaLeaves
            | BlockId::DarkOakLeaves
            | BlockId::Vine => TintKind::Foliage,
            BlockId::Water => TintKind::Water,
            // LilyPad (0x208030) and mature Melon/Pumpkin stems (0xE0C71C) use constant
            // BlockColors.java tints rather than biome grass colormaps in 1.16.1.
            _ => TintKind::None,
        }
    }

    /// Approximate representative RGB color for fallback rendering / minimaps / solid atlases.
    pub const fn avg_rgb(self) -> [u8; 3] {
        match self {
            BlockId::Air => [0, 0, 0],
            BlockId::Stone | BlockId::StoneSlab | BlockId::StoneButton | BlockId::StonePressurePlate => [125, 125, 125],
            BlockId::Granite | BlockId::GraniteSlab | BlockId::GraniteStairs | BlockId::GraniteWall => [149, 103, 86],
            BlockId::PolishedGranite => [154, 106, 89],
            BlockId::Diorite | BlockId::DioriteSlab | BlockId::DioriteStairs | BlockId::DioriteWall => [188, 188, 188],
            BlockId::PolishedDiorite => [194, 194, 194],
            BlockId::Andesite | BlockId::AndesiteSlab | BlockId::AndesiteStairs | BlockId::AndesiteWall => [136, 136, 136],
            BlockId::PolishedAndesite => [132, 134, 133],
            BlockId::GrassBlock => [102, 148, 66],
            BlockId::GrassPath => [148, 121, 65],
            BlockId::Farmland => [81, 44, 15],
            BlockId::Dirt => [134, 96, 67],
            BlockId::CoarseDirt => [119, 85, 59],
            BlockId::Podzol => [92, 62, 34],
            BlockId::Cobblestone | BlockId::CobblestoneSlab | BlockId::CobblestoneStairs | BlockId::CobblestoneWall => [122, 122, 122],
            BlockId::OakPlanks | BlockId::OakSlab | BlockId::OakStairs | BlockId::OakFence | BlockId::OakFenceGate | BlockId::OakDoor | BlockId::OakTrapdoor | BlockId::OakWallSign | BlockId::OakPressurePlate => [162, 130, 78],
            BlockId::SprucePlanks | BlockId::SpruceSlab | BlockId::SpruceStairs | BlockId::SpruceFence | BlockId::SpruceFenceGate | BlockId::SpruceDoor | BlockId::SpruceTrapdoor | BlockId::SpruceWallSign | BlockId::SprucePressurePlate => [114, 84, 48],
            BlockId::BirchPlanks | BlockId::BirchSlab | BlockId::BirchStairs | BlockId::BirchFence | BlockId::BirchFenceGate | BlockId::BirchDoor | BlockId::BirchTrapdoor => [192, 175, 121],
            BlockId::JunglePlanks | BlockId::JungleSlab | BlockId::JungleStairs | BlockId::JungleFence | BlockId::JungleFenceGate | BlockId::JungleDoor | BlockId::JungleTrapdoor | BlockId::JungleButton => [160, 115, 80],
            BlockId::AcaciaPlanks | BlockId::AcaciaSlab | BlockId::AcaciaStairs | BlockId::AcaciaFence | BlockId::AcaciaFenceGate | BlockId::AcaciaDoor | BlockId::AcaciaTrapdoor | BlockId::AcaciaPressurePlate => [168, 90, 50],
            BlockId::DarkOakPlanks | BlockId::DarkOakSlab | BlockId::DarkOakStairs | BlockId::DarkOakFence | BlockId::DarkOakFenceGate | BlockId::DarkOakDoor | BlockId::DarkOakTrapdoor => [66, 43, 20],
            BlockId::OakLog | BlockId::OakWood | BlockId::StrippedOakLog | BlockId::StrippedOakWood => [109, 85, 50],
            BlockId::SpruceLog | BlockId::SpruceWood | BlockId::StrippedSpruceLog | BlockId::StrippedSpruceWood => [58, 37, 16],
            BlockId::BirchLog | BlockId::BirchWood | BlockId::StrippedBirchLog => [216, 215, 210],
            BlockId::JungleLog | BlockId::JungleWood | BlockId::StrippedJungleLog => [85, 67, 25],
            BlockId::AcaciaLog | BlockId::AcaciaWood | BlockId::StrippedAcaciaLog => [103, 96, 86],
            BlockId::DarkOakLog | BlockId::DarkOakWood | BlockId::StrippedDarkOakLog => [60, 46, 26],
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
            BlockId::BlueIce => [116, 167, 253],
            BlockId::Sandstone | BlockId::SandstoneSlab | BlockId::SandstoneStairs | BlockId::SandstoneWall => [216, 203, 155],
            BlockId::CutSandstone => [218, 206, 160],
            BlockId::ChiseledSandstone => [216, 202, 154],
            BlockId::SmoothSandstone | BlockId::SmoothSandstoneSlab | BlockId::SmoothSandstoneStairs => [223, 214, 170],
            BlockId::RedSandstone | BlockId::RedSandstoneSlab | BlockId::RedSandstoneStairs | BlockId::RedSandstoneWall => [186, 99, 29],
            BlockId::CutRedSandstone | BlockId::ChiseledRedSandstone | BlockId::SmoothRedSandstone => [192, 106, 34],
            BlockId::Furnace | BlockId::Dispenser | BlockId::Piston | BlockId::StickyPiston => [110, 110, 110],
            BlockId::BlastFurnace | BlockId::Smoker => [84, 84, 86],
            BlockId::Campfire => [186, 102, 36],
            BlockId::Chest | BlockId::Barrel => [164, 114, 42],
            BlockId::Bell => [236, 198, 72],
            BlockId::BrewingStand => [110, 96, 86],
            BlockId::CartographyTable => [102, 74, 48],
            BlockId::Cauldron | BlockId::IronBars | BlockId::Chain => [74, 74, 78],
            BlockId::Composter => [124, 92, 54],
            BlockId::FletchingTable => [196, 174, 128],
            BlockId::Grindstone => [140, 140, 140],
            BlockId::Lectern => [162, 126, 76],
            BlockId::Loom => [146, 118, 86],
            BlockId::SmithingTable => [56, 56, 68],
            BlockId::Stonecutter => [130, 130, 130],
            BlockId::MobSpawner => [38, 60, 74],
            BlockId::Obsidian => [20, 18, 29],
            BlockId::CryingObsidian => [72, 24, 132],
            BlockId::Netherrack => [102, 42, 42],
            BlockId::MagmaBlock => [142, 63, 31],
            BlockId::GildedBlackstone => [96, 66, 38],
            BlockId::Blackstone | BlockId::BlackstoneWall => [42, 36, 44],
            BlockId::PolishedBlackstone | BlockId::PolishedBlackstoneBricks | BlockId::CrackedPolishedBlackstoneBricks | BlockId::ChiseledPolishedBlackstone => [52, 46, 56],
            BlockId::NetherBricks | BlockId::NetherBrickSlab | BlockId::NetherBrickStairs | BlockId::NetherBrickFence | BlockId::NetherBrickWall | BlockId::CrackedNetherBricks | BlockId::ChiseledNetherBricks => [44, 21, 26],
            BlockId::QuartzBlock | BlockId::QuartzSlab | BlockId::QuartzStairs | BlockId::ChiseledQuartzBlock | BlockId::QuartzPillar => [235, 229, 222],
            BlockId::Glowstone => [171, 131, 84],
            BlockId::SoulSand => [81, 62, 50],
            BlockId::SoulSoil => [75, 57, 46],
            BlockId::Basalt | BlockId::PolishedBasalt => [74, 72, 78],
            BlockId::NetherGoldOre => [124, 62, 52],
            BlockId::NetherQuartzOre => [118, 66, 62],
            BlockId::Prismarine => [99, 156, 151],
            BlockId::PrismarineBricks => [99, 171, 158],
            BlockId::DarkPrismarine => [51, 91, 75],
            BlockId::SeaLantern => [172, 199, 190],
            BlockId::Clay => [160, 166, 179],
            BlockId::Terracotta => [152, 94, 67],
            BlockId::Cactus => [85, 125, 44],
            BlockId::SugarCane | BlockId::Bamboo => [148, 192, 101],
            BlockId::Grass | BlockId::TallGrass | BlockId::Fern | BlockId::LargeFern => [92, 146, 52],
            BlockId::Glass | BlockId::GlassPane => [204, 232, 242],
            BlockId::WhiteStainedGlass | BlockId::WhiteStainedGlassPane => [240, 240, 240],
            BlockId::OrangeStainedGlass | BlockId::OrangeStainedGlassPane => [216, 127, 51],
            BlockId::YellowStainedGlass | BlockId::YellowStainedGlassPane => [229, 229, 51],
            BlockId::CraftingTable => [124, 78, 44],
            BlockId::Torch | BlockId::Lantern => [238, 198, 92],
            BlockId::SoulTorch | BlockId::SoulLantern => [116, 206, 212],
            BlockId::RedstoneTorch => [204, 48, 32],
            BlockId::Ladder => [124, 96, 56],
            BlockId::Cobweb => [228, 232, 234],
            BlockId::IronDoor | BlockId::IronTrapdoor | BlockId::IronBlock => [220, 220, 220],
            BlockId::GoldBlock => [246, 208, 61],
            BlockId::EmeraldBlock => [42, 203, 87],
            BlockId::DiamondBlock => [98, 237, 228],
            BlockId::CoalBlock => [20, 20, 20],
            BlockId::LapisBlock => [30, 67, 140],
            BlockId::RedstoneBlock => [175, 24, 5],
            BlockId::CoalOre => [105, 105, 105],
            BlockId::IronOre => [136, 130, 127],
            BlockId::GoldOre => [143, 140, 125],
            BlockId::DiamondOre => [120, 146, 148],
            BlockId::RedstoneOre => [136, 104, 104],
            BlockId::LapisOre => [106, 116, 140],
            BlockId::EmeraldOre => [108, 136, 116],
            BlockId::Brick | BlockId::BrickSlab | BlockId::BrickStairs | BlockId::BrickWall => [150, 97, 83],
            BlockId::StoneBricks | BlockId::StoneBrickSlab | BlockId::StoneBrickStairs | BlockId::StoneBrickWall | BlockId::CrackedStoneBricks | BlockId::ChiseledStoneBricks => [122, 121, 122],
            BlockId::MossyStoneBricks => [115, 121, 105],
            BlockId::Bookshelf => [118, 92, 58],
            BlockId::HayBlock => [166, 139, 32],
            BlockId::MossyCobblestone | BlockId::MossyCobblestoneSlab | BlockId::MossyCobblestoneStairs | BlockId::MossyCobblestoneWall => [109, 118, 100],
            BlockId::Sponge => [195, 192, 74],
            BlockId::WetSponge => [171, 181, 70],
            BlockId::DeadBush | BlockId::PottedDeadBush => [124, 88, 48],
            BlockId::Pumpkin | BlockId::JackOLantern => [198, 118, 24],
            BlockId::CarvedPumpkin => [162, 92, 20],
            BlockId::Melon => [112, 146, 38],
            BlockId::Mycelium => [111, 98, 101],
            BlockId::SmoothStone | BlockId::SmoothStoneSlab => [158, 158, 158],
            BlockId::BoneBlock => [229, 225, 207],
            BlockId::Tnt => [198, 62, 46],
            BlockId::Lever | BlockId::TripwireHook | BlockId::Tripwire => [120, 110, 96],
            BlockId::Repeater | BlockId::Comparator => [162, 156, 152],

            // Beds, carpets, wool
            BlockId::WhiteBed | BlockId::WhiteCarpet | BlockId::WhiteWool | BlockId::WhiteWallBanner => [233, 236, 236],
            BlockId::OrangeBed | BlockId::OrangeCarpet | BlockId::OrangeWool => [240, 118, 19],
            BlockId::MagentaWool => [189, 68, 179],
            BlockId::LightBlueWool => [58, 175, 217],
            BlockId::YellowBed | BlockId::YellowCarpet | BlockId::YellowWool => [248, 198, 39],
            BlockId::LimeBed | BlockId::LimeCarpet | BlockId::LimeWool => [112, 185, 25],
            BlockId::PinkWool => [237, 141, 172],
            BlockId::GrayWool => [62, 68, 71],
            BlockId::LightGrayCarpet | BlockId::LightGrayWool => [142, 142, 134],
            BlockId::CyanBed | BlockId::CyanWool => [21, 137, 145],
            BlockId::PurpleBed | BlockId::PurpleCarpet | BlockId::PurpleWool => [121, 42, 172],
            BlockId::BlueBed | BlockId::BlueCarpet | BlockId::BlueWool => [53, 57, 157],
            BlockId::BrownWool | BlockId::BrownWallBanner => [114, 71, 40],
            BlockId::GreenBed | BlockId::GreenCarpet | BlockId::GreenWool => [84, 109, 27],
            BlockId::RedBed | BlockId::RedCarpet | BlockId::RedWool => [161, 39, 34],
            BlockId::BlackWool => [20, 21, 25],

            // Terracotta & glazed terracotta
            BlockId::WhiteTerracotta | BlockId::WhiteGlazedTerracotta => [209, 177, 161],
            BlockId::OrangeTerracotta | BlockId::OrangeGlazedTerracotta => [161, 83, 37],
            BlockId::MagentaTerracotta => [149, 87, 108],
            BlockId::LightBlueTerracotta | BlockId::LightBlueGlazedTerracotta => [112, 108, 138],
            BlockId::YellowTerracotta | BlockId::YellowGlazedTerracotta => [186, 133, 36],
            BlockId::LimeTerracotta | BlockId::LimeGlazedTerracotta => [103, 117, 53],
            BlockId::PinkTerracotta => [160, 77, 78],
            BlockId::GrayTerracotta => [57, 41, 35],
            BlockId::LightGrayTerracotta => [135, 107, 98],
            BlockId::CyanTerracotta => [87, 92, 92],
            BlockId::PurpleTerracotta | BlockId::PurpleGlazedTerracotta => [122, 73, 88],
            BlockId::BlueTerracotta => [76, 62, 92],
            BlockId::BrownTerracotta => [76, 50, 35],
            BlockId::GreenTerracotta => [76, 82, 42],
            BlockId::RedTerracotta => [142, 60, 46],
            BlockId::BlackTerracotta => [37, 22, 16],

            // Crops & flora
            BlockId::Wheat => [198, 176, 64],
            BlockId::Carrots => [86, 146, 42],
            BlockId::Potatoes => [92, 148, 48],
            BlockId::Beetroots => [94, 136, 46],
            BlockId::MelonStem | BlockId::PumpkinStem => [120, 162, 62],
            BlockId::SweetBerryBush => [64, 108, 44],
            BlockId::Vine => [56, 110, 34],
            BlockId::LilyPad => [32, 128, 48],
            BlockId::SeaPickle => [96, 118, 66],
            BlockId::Seagrass | BlockId::TallSeagrass | BlockId::Kelp => [54, 112, 56],
            BlockId::Dandelion | BlockId::PottedDandelion | BlockId::Sunflower => [246, 214, 48],
            BlockId::Poppy | BlockId::PottedPoppy | BlockId::RedTulip | BlockId::RoseBush => [212, 48, 44],
            BlockId::BlueOrchid => [54, 176, 226],
            BlockId::Allium => [186, 114, 216],
            BlockId::AzureBluet | BlockId::OxeyeDaisy | BlockId::WhiteTulip | BlockId::LilyOfTheValley => [232, 234, 226],
            BlockId::OrangeTulip => [232, 126, 44],
            BlockId::PinkTulip | BlockId::Peony => [232, 152, 198],
            BlockId::Cornflower => [78, 116, 214],
            BlockId::Lilac => [194, 134, 204],
            BlockId::BrownMushroom | BlockId::BrownMushroomBlock => [149, 112, 81],
            BlockId::RedMushroom | BlockId::RedMushroomBlock => [200, 46, 44],
            BlockId::MushroomStem => [204, 196, 184],
            BlockId::OakSapling | BlockId::BirchSapling | BlockId::JungleSapling | BlockId::AcaciaSapling | BlockId::DarkOakSapling => [76, 128, 44],
            BlockId::SpruceSapling | BlockId::PottedSpruceSapling => [48, 78, 48],
            BlockId::FlowerPot | BlockId::PottedCactus => [142, 86, 62],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_tints_match_vanilla_1161() {
        assert_eq!(BlockId::GrassBlock.tint(Face::Top), TintKind::Grass);
        assert_eq!(BlockId::GrassBlock.tint(Face::North), TintKind::None);
        assert_eq!(BlockId::Vine.tint(Face::North), TintKind::Foliage);
        assert_eq!(BlockId::LilyPad.tint(Face::Top), TintKind::None);
        assert_eq!(BlockId::MelonStem.tint(Face::North), TintKind::None);
        assert_eq!(BlockId::PumpkinStem.tint(Face::North), TintKind::None);
        assert_eq!(BlockId::Water.tint(Face::Top), TintKind::Water);
        assert_eq!(BlockId::GrassPath.tint(Face::Top), TintKind::None);
    }

    #[test]
    fn light_emission_and_opacity_match_vanilla_1161() {
        assert_eq!(BlockId::Lava.light_emission(), 15);
        assert_eq!(BlockId::Glowstone.light_emission(), 15);
        assert_eq!(BlockId::SeaLantern.light_emission(), 15);
        assert_eq!(BlockId::Campfire.light_emission(), 15);
        assert_eq!(BlockId::Lantern.light_emission(), 15);
        assert_eq!(BlockId::JackOLantern.light_emission(), 15);
        assert_eq!(BlockId::Torch.light_emission(), 14);
        assert_eq!(BlockId::Furnace.light_emission(), 13);
        assert_eq!(BlockId::CryingObsidian.light_emission(), 10);
        assert_eq!(BlockId::SoulLantern.light_emission(), 10);
        assert_eq!(BlockId::SoulTorch.light_emission(), 10);
        assert_eq!(BlockId::RedstoneTorch.light_emission(), 7);
        assert_eq!(BlockId::MagmaBlock.light_emission(), 3);
        assert_eq!(BlockId::BrewingStand.light_emission(), 1);
        assert_eq!(BlockId::BrownMushroom.light_emission(), 1);
        assert_eq!(BlockId::Stone.light_emission(), 0);

        // Non-full and transparent/cutout blocks must never cull opaque neighbors.
        for b in [
            BlockId::Air,
            BlockId::Water,
            BlockId::Lava,
            BlockId::Ice,
            BlockId::Glass,
            BlockId::GlassPane,
            BlockId::OakLeaves,
            BlockId::CobblestoneSlab,
            BlockId::OakStairs,
            BlockId::OakFence,
            BlockId::CobblestoneWall,
            BlockId::GrassPath,
            BlockId::Farmland,
            BlockId::Snow,
            BlockId::WhiteCarpet,
            BlockId::RedBed,
            BlockId::Chest,
            BlockId::Bell,
            BlockId::Cactus,
            BlockId::Cauldron,
            BlockId::Lectern,
            BlockId::IronBars,
            BlockId::Chain,
            BlockId::Lantern,
        ] {
            assert!(!b.is_opaque(), "{b:?} should not be opaque");
        }
        assert!(BlockId::Stone.is_opaque());
        assert!(BlockId::GrassBlock.is_opaque());
        assert!(BlockId::Obsidian.is_opaque());
        assert!(BlockId::GoldBlock.is_opaque());
    }
}
