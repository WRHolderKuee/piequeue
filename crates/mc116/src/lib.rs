//! Exact Minecraft 1.16.1 core library for PieQueue:
//! - `rng`: `JavaRandom`, `SeedMixer`, `ChunkRandom`, `PerlinNoiseSampler`
//! - `blocks`: `BlockId`, `Face`, `TintKind`, verified 1.16.1 block texture stems
//! - `biomes`: Exact `BiomeLayers` stack (`biomeSize=4`, `riverSize=4`) & `OverworldBiomeSource`
//! - `spawn`: Exact `MinecraftServer.setupSpawn` & `SpawnLocating`
//! - `structures`: Exact placement formulas & NBT-accurate pie-chart feature counts
//! - `piechart`: F3 pie chart emulator (`tick` vs `gameRenderer` vs `animateTick`)
//! - `terrain`: Compact Horizon-inspired `ChunkSection`, `Chunk`, and `WorldGen`

pub mod biomes;
pub mod blocks;
pub mod chunk_gen;
pub mod gen_monument;
pub mod gen_portal;
pub mod gen_small_structs;
pub mod gen_village;
pub mod jigsaw;
pub mod nbt;
pub mod noise;
pub mod piechart;
pub mod rng;
pub mod spawn;
pub mod structure_template;
pub mod structures;
pub mod terrain;
pub mod vanilla_world;

pub use biomes::{biome_info, BiomeCategory, BiomeId, BiomeInfo, OverworldBiomeSource, Precipitation, TemperatureGroup};
pub use blocks::{BlockId, Face, TintKind, ALL_BLOCKS, BLOCK_COUNT};
pub use piechart::{
    evaluate_seed, horizontal_fov_deg, FeatureFlags, PieChartReport, PieSlice, ScanConfig,
    SeedReport,
};
pub use rng::{ChunkRandom, JavaRandom, PerlinNoiseSampler, SeedMixer};
pub use spawn::{locate_spawn, locate_spawn_with_surface, SpawnResult, DEFAULT_SPAWN_RADIUS, SPAWN_BIOMES};
pub use structures::{
    buried_treasure_float, buried_treasure_should_start_at, find_structures_near,
    mansion_should_start_at, monument_should_start_at, outpost_should_start_at,
    stronghold_first_ring, structure_start_chunk, RuinedPortalType, StructureConfig, StructureHit,
    StructureKind, VillageVariant, BURIED_TREASURE_SALT, CFG_DESERT_PYRAMID, CFG_IGLOO,
    CFG_JUNGLE_TEMPLE, CFG_OCEAN_MONUMENT, CFG_OCEAN_RUIN, CFG_PILLAGER_OUTPOST, CFG_RUINED_PORTAL,
    CFG_SHIPWRECK, CFG_SWAMP_HUT, CFG_VILLAGE, CFG_WOODLAND_MANSION, RUINED_PORTAL_TEMPLATES,
};
pub use terrain::{Chunk, ChunkSection, WorldGen, CHUNK_HEIGHT, CHUNK_WIDTH, SEA_LEVEL, SECTION_COUNT, SECTION_HEIGHT};
