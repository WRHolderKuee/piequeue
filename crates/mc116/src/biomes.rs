//! Exact Minecraft 1.16.1 Overworld `BiomeLayers` stack (`biomeSize = 4`, `riverSize = 4`,
//! `old = false`) and `VanillaLayeredBiomeSource`.
//!
//! Uses a fast thread-local direct-mapped layer cache keyed by `(world_seed)` so
//! `OverworldBiomeSource` stays `Send + Sync`, allocates almost nothing per seed,
//! and matches vanilla 1.16.1 bit-for-bit.

use crate::rng::{JavaRandom, PerlinNoiseSampler, SeedMixer};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BiomeId(pub i32);

impl BiomeId {
    pub const OCEAN: Self = Self(0);
    pub const PLAINS: Self = Self(1);
    pub const DESERT: Self = Self(2);
    pub const MOUNTAINS: Self = Self(3);
    pub const FOREST: Self = Self(4);
    pub const TAIGA: Self = Self(5);
    pub const SWAMP: Self = Self(6);
    pub const RIVER: Self = Self(7);
    pub const FROZEN_OCEAN: Self = Self(10);
    pub const FROZEN_RIVER: Self = Self(11);
    pub const SNOWY_TUNDRA: Self = Self(12);
    pub const SNOWY_MOUNTAINS: Self = Self(13);
    pub const MUSHROOM_FIELDS: Self = Self(14);
    pub const MUSHROOM_FIELD_SHORE: Self = Self(15);
    pub const BEACH: Self = Self(16);
    pub const DESERT_HILLS: Self = Self(17);
    pub const WOODED_HILLS: Self = Self(18);
    pub const TAIGA_HILLS: Self = Self(19);
    pub const MOUNTAIN_EDGE: Self = Self(20);
    pub const JUNGLE: Self = Self(21);
    pub const JUNGLE_HILLS: Self = Self(22);
    pub const JUNGLE_EDGE: Self = Self(23);
    pub const DEEP_OCEAN: Self = Self(24);
    pub const STONE_SHORE: Self = Self(25);
    pub const SNOWY_BEACH: Self = Self(26);
    pub const BIRCH_FOREST: Self = Self(27);
    pub const BIRCH_FOREST_HILLS: Self = Self(28);
    pub const DARK_FOREST: Self = Self(29);
    pub const SNOWY_TAIGA: Self = Self(30);
    pub const SNOWY_TAIGA_HILLS: Self = Self(31);
    pub const GIANT_TREE_TAIGA: Self = Self(32);
    pub const GIANT_TREE_TAIGA_HILLS: Self = Self(33);
    pub const WOODED_MOUNTAINS: Self = Self(34);
    pub const SAVANNA: Self = Self(35);
    pub const SAVANNA_PLATEAU: Self = Self(36);
    pub const BADLANDS: Self = Self(37);
    pub const WOODED_BADLANDS_PLATEAU: Self = Self(38);
    pub const BADLANDS_PLATEAU: Self = Self(39);
    pub const WARM_OCEAN: Self = Self(44);
    pub const LUKEWARM_OCEAN: Self = Self(45);
    pub const COLD_OCEAN: Self = Self(46);
    pub const DEEP_WARM_OCEAN: Self = Self(47);
    pub const DEEP_LUKEWARM_OCEAN: Self = Self(48);
    pub const DEEP_COLD_OCEAN: Self = Self(49);
    pub const DEEP_FROZEN_OCEAN: Self = Self(50);
    pub const SUNFLOWER_PLAINS: Self = Self(129);
    pub const DESERT_LAKES: Self = Self(130);
    pub const GRAVELLY_MOUNTAINS: Self = Self(131);
    pub const FLOWER_FOREST: Self = Self(132);
    pub const TAIGA_MOUNTAINS: Self = Self(133);
    pub const SWAMP_HILLS: Self = Self(134);
    pub const ICE_SPIKES: Self = Self(140);
    pub const MODIFIED_JUNGLE: Self = Self(149);
    pub const MODIFIED_JUNGLE_EDGE: Self = Self(151);
    pub const TALL_BIRCH_FOREST: Self = Self(155);
    pub const TALL_BIRCH_HILLS: Self = Self(156);
    pub const DARK_FOREST_HILLS: Self = Self(157);
    pub const SNOWY_TAIGA_MOUNTAINS: Self = Self(158);
    pub const GIANT_SPRUCE_TAIGA: Self = Self(160);
    pub const GIANT_SPRUCE_TAIGA_HILLS: Self = Self(161);
    pub const MODIFIED_GRAVELLY_MOUNTAINS: Self = Self(162);
    pub const SHATTERED_SAVANNA: Self = Self(163);
    pub const SHATTERED_SAVANNA_PLATEAU: Self = Self(164);
    pub const ERODED_BADLANDS: Self = Self(165);
    pub const MODIFIED_WOODED_BADLANDS_PLATEAU: Self = Self(166);
    pub const MODIFIED_BADLANDS_PLATEAU: Self = Self(167);
    pub const BAMBOO_JUNGLE: Self = Self(168);
    pub const BAMBOO_JUNGLE_HILLS: Self = Self(169);

    #[inline]
    pub fn info(self) -> Option<&'static BiomeInfo> {
        biome_info(self)
    }

    #[inline]
    pub fn name(self) -> &'static str {
        self.info().map_or("unknown", |b| b.name)
    }

    #[inline]
    pub fn is_ocean(self) -> bool {
        is_ocean(self.0)
    }

    #[inline]
    pub fn is_snowy(self) -> bool {
        matches!(
            self.0,
            10 | 11 | 12 | 13 | 26 | 30 | 31 | 50 | 140 | 158
        )
    }

    #[inline]
    pub fn is_beach(self) -> bool {
        matches!(self.0, 16 | 26)
    }

    #[inline]
    pub fn temperature(self) -> f32 {
        self.info().map_or(0.5, |b| b.temperature)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiomeCategory {
    None,
    Taiga,
    ExtremeHills,
    Jungle,
    Mesa,
    Plains,
    Savanna,
    Icy,
    TheEnd,
    Beach,
    Forest,
    Ocean,
    Desert,
    River,
    Swamp,
    Mushroom,
    Nether,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precipitation {
    None,
    Rain,
    Snow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemperatureGroup {
    Ocean,
    Cold,
    Medium,
    Warm,
}

#[derive(Clone, Copy, Debug)]
pub struct BiomeInfo {
    pub id: BiomeId,
    pub name: &'static str,
    pub category: BiomeCategory,
    pub precipitation: Precipitation,
    pub temperature: f32,
    pub parent_id: i32,
    pub base_height: f32,
    pub height_variation: f32,
}

impl BiomeInfo {
    #[inline]
    pub const fn has_parent(&self) -> bool {
        self.parent_id >= 0
    }

    #[inline]
    pub fn temperature_group(&self) -> TemperatureGroup {
        if self.category == BiomeCategory::Ocean {
            TemperatureGroup::Ocean
        } else if self.temperature < 0.2 {
            TemperatureGroup::Cold
        } else if self.temperature < 1.0 {
            TemperatureGroup::Medium
        } else {
            TemperatureGroup::Warm
        }
    }
}

const fn b(
    id: i32,
    name: &'static str,
    category: BiomeCategory,
    precipitation: Precipitation,
    temperature: f32,
    parent_id: i32,
    base_height: f32,
    height_variation: f32,
) -> BiomeInfo {
    BiomeInfo {
        id: BiomeId(id),
        name,
        category,
        precipitation,
        temperature,
        parent_id,
        base_height,
        height_variation,
    }
}

const BIOME_LIST: &[BiomeInfo] = &[
    b(0, "ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.0, 0.1),
    b(1, "plains", BiomeCategory::Plains, Precipitation::Rain, 0.8, -1, 0.125, 0.05),
    b(2, "desert", BiomeCategory::Desert, Precipitation::None, 2.0, -1, 0.125, 0.05),
    b(3, "mountains", BiomeCategory::ExtremeHills, Precipitation::Rain, 0.2, -1, 1.0, 0.5),
    b(4, "forest", BiomeCategory::Forest, Precipitation::Rain, 0.7, -1, 0.1, 0.2),
    b(5, "taiga", BiomeCategory::Taiga, Precipitation::Rain, 0.25, -1, 0.2, 0.2),
    b(6, "swamp", BiomeCategory::Swamp, Precipitation::Rain, 0.8, -1, -0.2, 0.1),
    b(7, "river", BiomeCategory::River, Precipitation::Rain, 0.5, -1, -0.5, 0.0),
    b(10, "frozen_ocean", BiomeCategory::Ocean, Precipitation::Snow, 0.0, -1, -1.0, 0.1),
    b(11, "frozen_river", BiomeCategory::River, Precipitation::Snow, 0.0, -1, -0.5, 0.0),
    b(12, "snowy_tundra", BiomeCategory::Icy, Precipitation::Snow, 0.0, -1, 0.125, 0.05),
    b(13, "snowy_mountains", BiomeCategory::Icy, Precipitation::Snow, 0.0, -1, 0.45, 0.3),
    b(14, "mushroom_fields", BiomeCategory::Mushroom, Precipitation::Rain, 0.9, -1, 0.2, 0.3),
    b(15, "mushroom_field_shore", BiomeCategory::Mushroom, Precipitation::Rain, 0.9, -1, 0.0, 0.025),
    b(16, "beach", BiomeCategory::Beach, Precipitation::Rain, 0.8, -1, 0.0, 0.025),
    b(17, "desert_hills", BiomeCategory::Desert, Precipitation::None, 2.0, -1, 0.45, 0.3),
    b(18, "wooded_hills", BiomeCategory::Forest, Precipitation::Rain, 0.7, -1, 0.45, 0.3),
    b(19, "taiga_hills", BiomeCategory::Taiga, Precipitation::Rain, 0.25, -1, 0.45, 0.3),
    b(20, "mountain_edge", BiomeCategory::ExtremeHills, Precipitation::Rain, 0.2, -1, 0.8, 0.3),
    b(21, "jungle", BiomeCategory::Jungle, Precipitation::Rain, 0.95, -1, 0.1, 0.2),
    b(22, "jungle_hills", BiomeCategory::Jungle, Precipitation::Rain, 0.95, -1, 0.45, 0.3),
    b(23, "jungle_edge", BiomeCategory::Jungle, Precipitation::Rain, 0.95, -1, 0.1, 0.2),
    b(24, "deep_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.8, 0.1),
    b(25, "stone_shore", BiomeCategory::None, Precipitation::Rain, 0.2, -1, 0.1, 0.8),
    b(26, "snowy_beach", BiomeCategory::Beach, Precipitation::Snow, 0.05, -1, 0.0, 0.025),
    b(27, "birch_forest", BiomeCategory::Forest, Precipitation::Rain, 0.6, -1, 0.1, 0.2),
    b(28, "birch_forest_hills", BiomeCategory::Forest, Precipitation::Rain, 0.6, -1, 0.45, 0.3),
    b(29, "dark_forest", BiomeCategory::Forest, Precipitation::Rain, 0.7, -1, 0.1, 0.2),
    b(30, "snowy_taiga", BiomeCategory::Taiga, Precipitation::Snow, -0.5, -1, 0.2, 0.2),
    b(31, "snowy_taiga_hills", BiomeCategory::Taiga, Precipitation::Snow, -0.5, -1, 0.45, 0.3),
    b(32, "giant_tree_taiga", BiomeCategory::Taiga, Precipitation::Rain, 0.3, -1, 0.2, 0.2),
    b(33, "giant_tree_taiga_hills", BiomeCategory::Taiga, Precipitation::Rain, 0.3, -1, 0.45, 0.3),
    b(34, "wooded_mountains", BiomeCategory::ExtremeHills, Precipitation::Rain, 0.2, -1, 1.0, 0.5),
    b(35, "savanna", BiomeCategory::Savanna, Precipitation::None, 1.2, -1, 0.125, 0.05),
    b(36, "savanna_plateau", BiomeCategory::Savanna, Precipitation::None, 1.0, -1, 1.5, 0.025),
    b(37, "badlands", BiomeCategory::Mesa, Precipitation::None, 2.0, -1, 0.1, 0.2),
    b(38, "wooded_badlands_plateau", BiomeCategory::Mesa, Precipitation::None, 2.0, -1, 1.5, 0.025),
    b(39, "badlands_plateau", BiomeCategory::Mesa, Precipitation::None, 2.0, -1, 1.5, 0.025),
    b(44, "warm_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.0, 0.1),
    b(45, "lukewarm_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.0, 0.1),
    b(46, "cold_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.0, 0.1),
    b(47, "deep_warm_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.8, 0.1),
    b(48, "deep_lukewarm_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.8, 0.1),
    b(49, "deep_cold_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.8, 0.1),
    b(50, "deep_frozen_ocean", BiomeCategory::Ocean, Precipitation::Rain, 0.5, -1, -1.8, 0.1),
    b(129, "sunflower_plains", BiomeCategory::Plains, Precipitation::Rain, 0.8, 1, 0.125, 0.05),
    b(130, "desert_lakes", BiomeCategory::Desert, Precipitation::None, 2.0, 2, 0.225, 0.25),
    b(131, "gravelly_mountains", BiomeCategory::ExtremeHills, Precipitation::Rain, 0.2, 3, 1.0, 0.5),
    b(132, "flower_forest", BiomeCategory::Forest, Precipitation::Rain, 0.7, 4, 0.1, 0.4),
    b(133, "taiga_mountains", BiomeCategory::Taiga, Precipitation::Rain, 0.25, 5, 0.3, 0.4),
    b(134, "swamp_hills", BiomeCategory::Swamp, Precipitation::Rain, 0.8, 6, -0.1, 0.3),
    b(140, "ice_spikes", BiomeCategory::Icy, Precipitation::Snow, 0.0, 12, 0.425, 0.45),
    b(149, "modified_jungle", BiomeCategory::Jungle, Precipitation::Rain, 0.95, 21, 0.2, 0.4),
    b(151, "modified_jungle_edge", BiomeCategory::Jungle, Precipitation::Rain, 0.95, 23, 0.2, 0.4),
    b(155, "tall_birch_forest", BiomeCategory::Forest, Precipitation::Rain, 0.6, 27, 0.2, 0.4),
    b(156, "tall_birch_hills", BiomeCategory::Forest, Precipitation::Rain, 0.6, 28, 0.55, 0.5),
    b(157, "dark_forest_hills", BiomeCategory::Forest, Precipitation::Rain, 0.7, 29, 0.2, 0.4),
    b(158, "snowy_taiga_mountains", BiomeCategory::Taiga, Precipitation::Snow, -0.5, 30, 0.3, 0.4),
    b(160, "giant_spruce_taiga", BiomeCategory::Taiga, Precipitation::Rain, 0.25, 32, 0.2, 0.2),
    b(161, "giant_spruce_taiga_hills", BiomeCategory::Taiga, Precipitation::Rain, 0.25, 33, 0.2, 0.2),
    b(162, "modified_gravelly_mountains", BiomeCategory::ExtremeHills, Precipitation::Rain, 0.2, 34, 1.0, 0.5),
    b(163, "shattered_savanna", BiomeCategory::Savanna, Precipitation::None, 1.1, 35, 0.3625, 1.225),
    b(164, "shattered_savanna_plateau", BiomeCategory::Savanna, Precipitation::None, 1.0, 36, 1.05, 1.2125),
    b(165, "eroded_badlands", BiomeCategory::Mesa, Precipitation::None, 2.0, 37, 0.1, 0.2),
    b(166, "modified_wooded_badlands_plateau", BiomeCategory::Mesa, Precipitation::None, 2.0, 38, 0.45, 0.3),
    b(167, "modified_badlands_plateau", BiomeCategory::Mesa, Precipitation::None, 2.0, 39, 0.45, 0.3),
    b(168, "bamboo_jungle", BiomeCategory::Jungle, Precipitation::Rain, 0.95, -1, 0.1, 0.2),
    b(169, "bamboo_jungle_hills", BiomeCategory::Jungle, Precipitation::Rain, 0.95, -1, 0.45, 0.3),
];

const BIOME_TABLE: [Option<&'static BiomeInfo>; 256] = {
    let mut table = [None; 256];
    let mut i = 0;
    while i < BIOME_LIST.len() {
        let info = &BIOME_LIST[i];
        table[info.id.0 as usize] = Some(info);
        i += 1;
    }
    table
};

const MODIFIED_BIOME_TABLE: [i32; 256] = {
    let mut table = [-1i32; 256];
    let mut i = 0;
    while i < BIOME_LIST.len() {
        let info = &BIOME_LIST[i];
        if info.parent_id >= 0 {
            table[info.parent_id as usize] = info.id.0;
        }
        i += 1;
    }
    table
};

#[inline]
pub fn biome_info(id: BiomeId) -> Option<&'static BiomeInfo> {
    if (0..256).contains(&id.0) {
        BIOME_TABLE[id.0 as usize]
    } else {
        None
    }
}

#[inline]
pub const fn is_ocean(id: i32) -> bool {
    matches!(id, 0 | 10 | 24 | 44 | 45 | 46 | 47 | 48 | 49 | 50)
}

#[inline]
pub const fn is_shallow_ocean(id: i32) -> bool {
    matches!(id, 0 | 10 | 44 | 45 | 46)
}

#[inline]
fn are_similar(id1: i32, id2: i32) -> bool {
    if id1 == id2 {
        return true;
    }
    let (Some(b1), Some(b2)) = (biome_info(BiomeId(id1)), biome_info(BiomeId(id2))) else {
        return false;
    };
    if id1 != 38 && id1 != 39 {
        b1.category != BiomeCategory::None
            && b2.category != BiomeCategory::None
            && b1.category == b2.category
    } else {
        id2 == 38 || id2 == 39
    }
}

#[inline]
fn is_wooded(id: i32) -> bool {
    if let Some(b) = biome_info(BiomeId(id)) {
        if b.category == BiomeCategory::Jungle {
            return true;
        }
    }
    matches!(id, 23 | 21 | 22 | 4 | 5) || is_ocean(id)
}

#[inline]
const fn is_badlands(id: i32) -> bool {
    matches!(id, 37 | 38 | 39 | 165 | 166 | 167)
}

#[inline]
fn ease_temp_compat(i: i32, j: i32) -> bool {
    if are_similar(i, j) {
        return true;
    }
    if let (Some(b1), Some(b2)) = (biome_info(BiomeId(i)), biome_info(BiomeId(j))) {
        let t1 = b1.temperature_group();
        let t2 = b2.temperature_group();
        t1 == t2 || t1 == TemperatureGroup::Medium || t2 == TemperatureGroup::Medium
    } else {
        false
    }
}

#[inline]
fn ease_m15841(n: i32, e: i32, s: i32, w: i32, c: i32, target: i32, edge: i32) -> Option<i32> {
    if !are_similar(c, target) {
        return None;
    }
    if ease_temp_compat(n, target)
        && ease_temp_compat(e, target)
        && ease_temp_compat(w, target)
        && ease_temp_compat(s, target)
    {
        Some(c)
    } else {
        Some(edge)
    }
}

#[inline]
fn ease_m15840(n: i32, e: i32, s: i32, w: i32, c: i32, target: i32, edge: i32) -> Option<i32> {
    if c != target {
        return None;
    }
    if are_similar(n, target)
        && are_similar(e, target)
        && are_similar(w, target)
        && are_similar(s, target)
    {
        Some(c)
    } else {
        Some(edge)
    }
}

#[inline]
fn mode_or_random(ctx: &mut LayerRng, i: i32, j: i32, k: i32, l: i32) -> i32 {
    if j == k && k == l {
        j
    } else if i == j && i == k {
        i
    } else if i == j && i == l {
        i
    } else if i == k && i == l {
        i
    } else if i == j && k != l {
        i
    } else if i == k && j != l {
        i
    } else if i == l && j != k {
        i
    } else if j == k && i != l {
        j
    } else if j == l && i != k {
        j
    } else if k == l && i != j {
        k
    } else {
        ctx.choose4(i, j, k, l)
    }
}

#[inline]
const fn is_valid_for_river(v: i32) -> i32 {
    if v >= 2 {
        2 + (v & 1)
    } else {
        v
    }
}

struct LayerRng {
    world_seed: i64,
    local_seed: i64,
}

impl LayerRng {
    #[inline]
    fn new(world_seed: i64, x: i32, z: i32) -> Self {
        let mut n = world_seed;
        n = SeedMixer::mix_seed(n, x as i64);
        n = SeedMixer::mix_seed(n, z as i64);
        n = SeedMixer::mix_seed(n, x as i64);
        n = SeedMixer::mix_seed(n, z as i64);
        Self {
            world_seed,
            local_seed: n,
        }
    }

    #[inline]
    fn next_int(&mut self, bound: i32) -> i32 {
        let j = (self.local_seed >> 24).rem_euclid(bound as i64) as i32;
        self.local_seed = SeedMixer::mix_seed(self.local_seed, self.world_seed);
        j
    }

    #[inline]
    fn choose2(&mut self, a: i32, b: i32) -> i32 {
        if self.next_int(2) == 0 { a } else { b }
    }

    #[inline]
    fn choose4(&mut self, a: i32, b: i32, c: i32, d: i32) -> i32 {
        match self.next_int(4) {
            0 => a,
            1 => b,
            2 => c,
            _ => d,
        }
    }
}

const DRY_BIOMES: [i32; 6] = [2, 2, 2, 35, 35, 1];
const TEMPERATE_BIOMES: [i32; 6] = [4, 29, 3, 1, 27, 6];
const COOL_BIOMES: [i32; 4] = [4, 3, 5, 1];
const SNOWY_BIOMES: [i32; 4] = [12, 12, 12, 30];

// Direct-mapped cache size (power of 2) per layer node.
// 512 slots fits the full 3x129 row working set of `locate_spawn` without thrashing,
// while halving memory footprint vs 1024 slots.
const CACHE_BITS: usize = 9;
const CACHE_SIZE: usize = 1 << CACHE_BITS;
const CACHE_MASK: usize = CACHE_SIZE - 1;

// Layer node indices (exact DAG of BiomeLayers.build(seed, false, 4, 4)).
const L_COUNT: usize = 47;

// Branch 1: main continent -> deep ocean
const L_CONTINENT: usize = 0;
const L_SCALE_FUZZY_2000: usize = 1;
const L_CURV_1: usize = 2;
const L_SCALE_2001: usize = 3;
const L_CURV_2: usize = 4;
const L_CURV_50: usize = 5;
const L_CURV_70: usize = 6;
const L_ADD_ISLAND: usize = 7;
const L_COLD_CLIMATES: usize = 8;
const L_CURV_3A: usize = 9;
const L_TEMPERATE: usize = 10;
const L_COOL: usize = 11;
const L_SPECIAL: usize = 12;
const L_SCALE_2002: usize = 13;
const L_SCALE_2003: usize = 14;
const L_CURV_4: usize = 15;
const L_MUSHROOM: usize = 16;
const L_DEEP_OCEAN: usize = 17;

// Branch 2: ocean temperature
const L_OCEAN_TEMP: usize = 18;
const L_OCEAN_SCALE_0: usize = 19; // ..= 24 (6 scales, salts 2001..=2006)

// Branch 3: river & hills noise
const L_SIMPLE_LAND: usize = 25;
const L_RIVER_SCALE_A0: usize = 26; // 2 scales (1000, 1001) — also feeds ADD_HILLS as lv5
const L_RIVER_SCALE_A1: usize = 27;
const L_RIVER_SCALE_B0: usize = 28; // 4 scales (1000..=1003)
const L_RIVER_SCALE_B1: usize = 29;
const L_RIVER_SCALE_B2: usize = 30;
const L_RIVER_SCALE_B3: usize = 31;
const L_NOISE_TO_RIVER: usize = 32;
const L_RIVER_SMOOTH: usize = 33;

// Branch 4: biomes -> final
const L_SET_BASE: usize = 34;
const L_BAMBOO: usize = 35;
const L_BIO_SCALE_PRE0: usize = 36;
const L_BIO_SCALE_PRE1: usize = 37;
const L_EASE_EDGE: usize = 38;
const L_ADD_HILLS: usize = 39;
const L_SUNFLOWER: usize = 40;
const L_BIO_SCALE_0: usize = 41;
const L_CURV_3B: usize = 42;
const L_BIO_SCALE_1: usize = 43;
const L_ADD_EDGE: usize = 44;
const L_BIO_SCALE_2: usize = 45;
const L_BIO_SCALE_3: usize = 46;

// Final 3 layers are kept inline in cache slots 47..50.
const TOTAL_CACHES: usize = 50;
const L_BIO_SMOOTH: usize = 47;
const L_ADD_RIVERS: usize = 48;
const L_APPLY_OCEAN_TEMP: usize = 49;

#[derive(Clone, Copy)]
struct CacheEntry {
    key: u64,
    val: i32,
    epoch: u32,
}

impl Default for CacheEntry {
    fn default() -> Self {
        Self {
            key: 0,
            val: 0,
            epoch: 0,
        }
    }
}

struct ThreadLayerCache {
    seed: i64,
    epoch: u32,
    entries: Box<[[CacheEntry; CACHE_SIZE]; TOTAL_CACHES]>,
}

impl ThreadLayerCache {
    fn new(seed: i64) -> Self {
        Self {
            seed,
            epoch: 1,
            entries: vec![[CacheEntry::default(); CACHE_SIZE]; TOTAL_CACHES]
                .into_boxed_slice()
                .try_into()
                .ok()
                .expect("cache box size"),
        }
    }

    #[inline]
    fn reset(&mut self, seed: i64) {
        if self.seed != seed {
            self.seed = seed;
            let (next, overflow) = self.epoch.overflowing_add(1);
            if overflow || next == 0 {
                self.epoch = 1;
                for layer in self.entries.iter_mut() {
                    layer.fill(CacheEntry::default());
                }
            } else {
                self.epoch = next;
            }
        }
    }
}

thread_local! {
    static TLS_CACHE: RefCell<Option<ThreadLayerCache>> = const { RefCell::new(None) };
}

#[inline]
fn cache_key(x: i32, z: i32) -> (u64, usize) {
    let key = ((x as u32) as u64) | (((z as u32) as u64) << 32);
    // Cheap avalanche hash for direct-mapped indexing.
    let h = (x.wrapping_mul(374_761_393).wrapping_add(z.wrapping_mul(668_265_263))) as usize;
    let idx = (h ^ (h >> 13)) & CACHE_MASK;
    (key, idx)
}

/// Exact 1.16.1 Overworld layered biome generator (`VanillaLayeredBiomeSource`).
///
/// Cheap to construct, `Send + Sync`, and uses a thread-local direct-mapped cache
/// for fast repeated/spatial sampling without mutex contention.
#[derive(Clone, Debug)]
pub struct OverworldBiomeSource {
    seed: i64,
    salts: [i64; TOTAL_CACHES],
    ocean_perlin: PerlinNoiseSampler,
}

impl OverworldBiomeSource {
    pub fn new(seed: i64) -> Self {
        let s = |salt: i64| SeedMixer::add_salt(seed, salt);
        let mut salts = [0i64; TOTAL_CACHES];

        salts[L_CONTINENT] = s(1);
        salts[L_SCALE_FUZZY_2000] = s(2000);
        salts[L_CURV_1] = s(1);
        salts[L_SCALE_2001] = s(2001);
        salts[L_CURV_2] = s(2);
        salts[L_CURV_50] = s(50);
        salts[L_CURV_70] = s(70);
        salts[L_ADD_ISLAND] = s(2);
        salts[L_COLD_CLIMATES] = s(2);
        salts[L_CURV_3A] = s(3);
        salts[L_TEMPERATE] = s(2);
        salts[L_COOL] = s(2);
        salts[L_SPECIAL] = s(3);
        salts[L_SCALE_2002] = s(2002);
        salts[L_SCALE_2003] = s(2003);
        salts[L_CURV_4] = s(4);
        salts[L_MUSHROOM] = s(5);
        salts[L_DEEP_OCEAN] = s(4);

        salts[L_OCEAN_TEMP] = s(2);
        for i in 0..6 {
            salts[L_OCEAN_SCALE_0 + i] = s(2001 + i as i64);
        }

        salts[L_SIMPLE_LAND] = s(100);
        salts[L_RIVER_SCALE_A0] = s(1000);
        salts[L_RIVER_SCALE_A1] = s(1001);
        salts[L_RIVER_SCALE_B0] = s(1000);
        salts[L_RIVER_SCALE_B1] = s(1001);
        salts[L_RIVER_SCALE_B2] = s(1002);
        salts[L_RIVER_SCALE_B3] = s(1003);
        salts[L_NOISE_TO_RIVER] = s(1);
        salts[L_RIVER_SMOOTH] = s(1000);

        salts[L_SET_BASE] = s(200);
        salts[L_BAMBOO] = s(1001);
        salts[L_BIO_SCALE_PRE0] = s(1000);
        salts[L_BIO_SCALE_PRE1] = s(1001);
        salts[L_EASE_EDGE] = s(1000);
        salts[L_ADD_HILLS] = s(1000);
        salts[L_SUNFLOWER] = s(1001);
        salts[L_BIO_SCALE_0] = s(1000);
        salts[L_CURV_3B] = s(3);
        salts[L_BIO_SCALE_1] = s(1001);
        salts[L_ADD_EDGE] = s(1000);
        salts[L_BIO_SCALE_2] = s(1002);
        salts[L_BIO_SCALE_3] = s(1003);
        salts[L_BIO_SMOOTH] = s(1000);
        salts[L_ADD_RIVERS] = s(100);
        salts[L_APPLY_OCEAN_TEMP] = s(100);

        // OceanTemperatureLayer uses PerlinNoiseSampler(new Random(seed)) unsalted.
        let ocean_perlin = PerlinNoiseSampler::new(&mut JavaRandom::new(seed));

        debug_assert_eq!(L_COUNT, 47);

        Self {
            seed,
            salts,
            ocean_perlin,
        }
    }

    #[inline]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    #[inline]
    pub fn ocean_temp_perlin(&self) -> &PerlinNoiseSampler {
        &self.ocean_perlin
    }

    /// Sample biome at block coordinates `(x, y, z)` (`y` ignored in 1.16.1 Overworld).
    #[inline]
    pub fn sample_biome(&self, x: i32, _y: i32, z: i32) -> BiomeId {
        self.sample_biome_quart(x >> 2, z >> 2)
    }

    /// Sample biome at 1:4 biome (quart) coordinates `(qx, qz)`.
    pub fn sample_biome_quart(&self, qx: i32, qz: i32) -> BiomeId {
        TLS_CACHE.with(|cell| {
            let mut opt = cell.borrow_mut();
            let cache = opt.get_or_insert_with(|| ThreadLayerCache::new(self.seed));
            cache.reset(self.seed);
            BiomeId(self.eval(L_APPLY_OCEAN_TEMP, qx, qz, cache))
        })
    }

    /// Sample a row-major (`qz` outer, `qx` inner) grid of biomes at 1:4 quart coordinates.
    pub fn sample_grid_quart(&self, qx0: i32, qz0: i32, w: usize, h: usize) -> Vec<BiomeId> {
        let mut out = Vec::with_capacity(w * h);
        TLS_CACHE.with(|cell| {
            let mut opt = cell.borrow_mut();
            let cache = opt.get_or_insert_with(|| ThreadLayerCache::new(self.seed));
            cache.reset(self.seed);
            for dz in 0..h {
                let qz = qz0 + dz as i32;
                for dx in 0..w {
                    let qx = qx0 + dx as i32;
                    out.push(BiomeId(self.eval(L_APPLY_OCEAN_TEMP, qx, qz, cache)));
                }
            }
        });
        out
    }

    /// Exact `BiomeSource.locateBiome(x, y, z, radius, targets, rng)` (`step=1, bl=false`).
    /// Returns `Some((block_x, block_y, block_z, biome_id, valid_count))` or `None`.
    pub fn locate_biome_with_count(
        &self,
        x: i32,
        y: i32,
        z: i32,
        radius: i32,
        targets: &[BiomeId],
        rng: &mut JavaRandom,
    ) -> (Option<(i32, i32, i32, BiomeId)>, i32) {
        let cx = x >> 2;
        let cz = z >> 2;
        let r_q = radius >> 2;
        let mut found: Option<(i32, i32, i32, BiomeId)> = None;
        let mut count = 0i32;

        // Fast O(1) target LUT instead of linear slice scan.
        let mut target_lut = [false; 256];
        let mut has_ocean = false;
        for &b in targets {
            if b.is_ocean() {
                has_ocean = true;
            }
            if (0..256).contains(&b.0) {
                target_lut[b.0 as usize] = true;
            }
        }
        // Fast path: APPLY_OCEAN_TEMP never changes non-ocean biomes and preserves ocean-ness.
        let top_layer = if has_ocean {
            L_APPLY_OCEAN_TEMP
        } else {
            L_ADD_RIVERS
        };

        TLS_CACHE.with(|cell| {
            let mut opt = cell.borrow_mut();
            let cache = opt.get_or_insert_with(|| ThreadLayerCache::new(self.seed));
            cache.reset(self.seed);

            for dz in -r_q..=r_q {
                let bz = cz + dz;
                for dx in -r_q..=r_q {
                    let bx = cx + dx;
                    let raw = self.eval(top_layer, bx, bz, cache);
                    if (0..256).contains(&raw) && target_lut[raw as usize] {
                        if found.is_none() || rng.next_int_bound(count + 1) == 0 {
                            found = Some((bx << 2, y, bz << 2, BiomeId(raw)));
                        }
                        count += 1;
                    }
                }
            }
        });

        (found, count)
    }

    /// Exact `BiomeSource.locateBiome(x, y, z, radius, targets, rng)` (`step=1, bl=false`).
    pub fn locate_biome(
        &self,
        x: i32,
        y: i32,
        z: i32,
        radius: i32,
        targets: &[BiomeId],
        rng: &mut JavaRandom,
    ) -> Option<(i32, i32, i32, BiomeId)> {
        self.locate_biome_with_count(x, y, z, radius, targets, rng).0
    }

    /// Exact 2D `BiomeSource.getBiomesInArea(x, 63, z, radius)`.
    pub fn get_biomes_in_area(&self, x: i32, z: i32, radius: i32) -> Vec<BiomeId> {
        let x0 = (x - radius) >> 2;
        let z0 = (z - radius) >> 2;
        let x1 = (x + radius) >> 2;
        let z1 = (z + radius) >> 2;
        let w = (x1 - x0 + 1).max(0) as usize;
        let h = (z1 - z0 + 1).max(0) as usize;
        self.sample_grid_quart(x0, z0, w, h)
    }

    /// Zero-allocation early-exit predicate check over `getBiomesInArea(x, 63, z, radius)`.
    pub fn all_biomes_in_area(
        &self,
        x: i32,
        z: i32,
        radius: i32,
        mut pred: impl FnMut(BiomeId) -> bool,
    ) -> bool {
        let x0 = (x - radius) >> 2;
        let z0 = (z - radius) >> 2;
        let x1 = (x + radius) >> 2;
        let z1 = (z + radius) >> 2;
        TLS_CACHE.with(|cell| {
            let mut opt = cell.borrow_mut();
            let cache = opt.get_or_insert_with(|| ThreadLayerCache::new(self.seed));
            cache.reset(self.seed);
            for bz in z0..=z1 {
                for bx in x0..=x1 {
                    if !pred(BiomeId(self.eval(L_APPLY_OCEAN_TEMP, bx, bz, cache))) {
                        return false;
                    }
                }
            }
            true
        })
    }

    /// Zero-allocation early-exit existence check over `getBiomesInArea(x, 63, z, radius)`.
    pub fn any_biome_in_area(
        &self,
        x: i32,
        z: i32,
        radius: i32,
        mut pred: impl FnMut(BiomeId) -> bool,
    ) -> bool {
        !self.all_biomes_in_area(x, z, radius, |b| !pred(b))
    }

    /// Zero-allocation visitor over `getBiomesInArea(x, 63, z, radius)`.
    pub fn visit_biomes_in_area(
        &self,
        x: i32,
        z: i32,
        radius: i32,
        mut f: impl FnMut(BiomeId),
    ) {
        let x0 = (x - radius) >> 2;
        let z0 = (z - radius) >> 2;
        let x1 = (x + radius) >> 2;
        let z1 = (z + radius) >> 2;
        TLS_CACHE.with(|cell| {
            let mut opt = cell.borrow_mut();
            let cache = opt.get_or_insert_with(|| ThreadLayerCache::new(self.seed));
            cache.reset(self.seed);
            for bz in z0..=z1 {
                for bx in x0..=x1 {
                    f(BiomeId(self.eval(L_APPLY_OCEAN_TEMP, bx, bz, cache)));
                }
            }
        });
    }

    #[inline]
    fn eval(&self, layer: usize, x: i32, z: i32, cache: &mut ThreadLayerCache) -> i32 {
        let (key, slot) = cache_key(x, z);
        let epoch = cache.epoch;
        let entry = cache.entries[layer][slot];
        if entry.epoch == epoch && entry.key == key {
            return entry.val;
        }
        let val = self.compute(layer, x, z, cache);
        cache.entries[layer][slot] = CacheEntry { key, val, epoch };
        val
    }

    fn eval_scale(
        &self,
        salt: i64,
        parent: usize,
        x: i32,
        z: i32,
        fuzzy: bool,
        cache: &mut ThreadLayerCache,
    ) -> i32 {
        let px = x >> 1;
        let pz = z >> 1;
        let k = self.eval(parent, px, pz, cache);
        let mut ctx = LayerRng::new(salt, px << 1, pz << 1);
        let l = x & 1;
        let m = z & 1;
        if l == 0 && m == 0 {
            return k;
        }
        let n = self.eval(parent, px, (z + 1) >> 1, cache);
        let o = ctx.choose2(k, n);
        if l == 0 && m == 1 {
            return o;
        }
        let p = self.eval(parent, (x + 1) >> 1, pz, cache);
        let q = ctx.choose2(k, p);
        if l == 1 && m == 0 {
            return q;
        }
        let r = self.eval(parent, (x + 1) >> 1, (z + 1) >> 1, cache);
        if fuzzy {
            ctx.choose4(k, p, n, r)
        } else {
            mode_or_random(&mut ctx, k, p, n, r)
        }
    }

    #[inline]
    fn eval_curv(&self, salt: i64, parent: usize, x: i32, z: i32, cache: &mut ThreadLayerCache) -> i32 {
        let mut ctx = LayerRng::new(salt, x, z);
        // DiagonalCrossSamplingLayer with NW transform (tx = x-1, tz = z-1):
        let sw = self.eval(parent, x - 1, z + 1, cache);
        let se = self.eval(parent, x + 1, z + 1, cache);
        let ne = self.eval(parent, x + 1, z - 1, cache);
        let nw = self.eval(parent, x - 1, z - 1, cache);
        let center = self.eval(parent, x, z, cache);
        if !is_shallow_ocean(center)
            || (is_shallow_ocean(nw)
                && is_shallow_ocean(ne)
                && is_shallow_ocean(sw)
                && is_shallow_ocean(se))
        {
            if !is_shallow_ocean(center)
                && (is_shallow_ocean(nw)
                    || is_shallow_ocean(sw)
                    || is_shallow_ocean(ne)
                    || is_shallow_ocean(se))
                && ctx.next_int(5) == 0
            {
                if is_shallow_ocean(nw) {
                    return if center == 4 { 4 } else { nw };
                }
                if is_shallow_ocean(sw) {
                    return if center == 4 { 4 } else { sw };
                }
                if is_shallow_ocean(ne) {
                    return if center == 4 { 4 } else { ne };
                }
                if is_shallow_ocean(se) {
                    return if center == 4 { 4 } else { se };
                }
            }
            center
        } else {
            let mut n = 1;
            let mut o = 1;
            if !is_shallow_ocean(nw) {
                let bound = n;
                n += 1;
                if ctx.next_int(bound) == 0 {
                    o = nw;
                }
            }
            if !is_shallow_ocean(ne) {
                let bound = n;
                n += 1;
                if ctx.next_int(bound) == 0 {
                    o = ne;
                }
            }
            if !is_shallow_ocean(sw) {
                let bound = n;
                n += 1;
                if ctx.next_int(bound) == 0 {
                    o = sw;
                }
            }
            if !is_shallow_ocean(se) {
                let bound = n;
                if ctx.next_int(bound) == 0 {
                    o = se;
                }
            }
            if ctx.next_int(3) == 0 {
                o
            } else if o == 4 {
                4
            } else {
                center
            }
        }
    }

    #[inline]
    fn eval_smooth(&self, salt: i64, parent: usize, x: i32, z: i32, cache: &mut ThreadLayerCache) -> i32 {
        let mut ctx = LayerRng::new(salt, x, z);
        let n = self.eval(parent, x, z - 1, cache);
        let e = self.eval(parent, x + 1, z, cache);
        let s = self.eval(parent, x, z + 1, cache);
        let w = self.eval(parent, x - 1, z, cache);
        let center = self.eval(parent, x, z, cache);
        let ew = e == w;
        let ns = n == s;
        if ew == ns {
            if ew {
                if ctx.next_int(2) == 0 { w } else { n }
            } else {
                center
            }
        } else if ew {
            w
        } else {
            n
        }
    }

    fn compute(&self, layer: usize, x: i32, z: i32, cache: &mut ThreadLayerCache) -> i32 {
        let salt = self.salts[layer];
        match layer {
            L_CONTINENT => {
                let mut ctx = LayerRng::new(salt, x, z);
                if x == 0 && z == 0 {
                    1
                } else if ctx.next_int(10) == 0 {
                    1
                } else {
                    0
                }
            }
            L_SCALE_FUZZY_2000 => self.eval_scale(salt, L_CONTINENT, x, z, true, cache),
            L_CURV_1 => self.eval_curv(salt, L_SCALE_FUZZY_2000, x, z, cache),
            L_SCALE_2001 => self.eval_scale(salt, L_CURV_1, x, z, false, cache),
            L_CURV_2 => self.eval_curv(salt, L_SCALE_2001, x, z, cache),
            L_CURV_50 => self.eval_curv(salt, L_CURV_2, x, z, cache),
            L_CURV_70 => self.eval_curv(salt, L_CURV_50, x, z, cache),
            L_ADD_ISLAND => {
                let mut ctx = LayerRng::new(salt, x, z);
                let n = self.eval(L_CURV_70, x, z - 1, cache);
                let e = self.eval(L_CURV_70, x + 1, z, cache);
                let s = self.eval(L_CURV_70, x, z + 1, cache);
                let w = self.eval(L_CURV_70, x - 1, z, cache);
                let c = self.eval(L_CURV_70, x, z, cache);
                if is_shallow_ocean(c)
                    && is_shallow_ocean(n)
                    && is_shallow_ocean(e)
                    && is_shallow_ocean(w)
                    && is_shallow_ocean(s)
                    && ctx.next_int(2) == 0
                {
                    1
                } else {
                    c
                }
            }
            L_COLD_CLIMATES => {
                let mut ctx = LayerRng::new(salt, x, z);
                let se = self.eval(L_ADD_ISLAND, x, z, cache);
                if is_shallow_ocean(se) {
                    se
                } else {
                    match ctx.next_int(6) {
                        0 => 4,
                        1 => 3,
                        _ => 1,
                    }
                }
            }
            L_CURV_3A => self.eval_curv(salt, L_COLD_CLIMATES, x, z, cache),
            L_TEMPERATE => {
                let n = self.eval(L_CURV_3A, x, z - 1, cache);
                let e = self.eval(L_CURV_3A, x + 1, z, cache);
                let s = self.eval(L_CURV_3A, x, z + 1, cache);
                let w = self.eval(L_CURV_3A, x - 1, z, cache);
                let c = self.eval(L_CURV_3A, x, z, cache);
                if c != 1
                    || (n != 3 && e != 3 && w != 3 && s != 3 && n != 4 && e != 4 && w != 4 && s != 4)
                {
                    c
                } else {
                    2
                }
            }
            L_COOL => {
                let n = self.eval(L_TEMPERATE, x, z - 1, cache);
                let e = self.eval(L_TEMPERATE, x + 1, z, cache);
                let s = self.eval(L_TEMPERATE, x, z + 1, cache);
                let w = self.eval(L_TEMPERATE, x - 1, z, cache);
                let c = self.eval(L_TEMPERATE, x, z, cache);
                if c != 4
                    || (n != 1 && e != 1 && w != 1 && s != 1 && n != 2 && e != 2 && w != 2 && s != 2)
                {
                    c
                } else {
                    3
                }
            }
            L_SPECIAL => {
                let mut ctx = LayerRng::new(salt, x, z);
                let mut v = self.eval(L_COOL, x, z, cache);
                if !is_shallow_ocean(v) && ctx.next_int(13) == 0 {
                    v |= ((1 + ctx.next_int(15)) << 8) & 0xF00;
                }
                v
            }
            L_SCALE_2002 => self.eval_scale(salt, L_SPECIAL, x, z, false, cache),
            L_SCALE_2003 => self.eval_scale(salt, L_SCALE_2002, x, z, false, cache),
            L_CURV_4 => self.eval_curv(salt, L_SCALE_2003, x, z, cache),
            L_MUSHROOM => {
                let mut ctx = LayerRng::new(salt, x, z);
                let sw = self.eval(L_CURV_4, x - 1, z + 1, cache);
                let se = self.eval(L_CURV_4, x + 1, z + 1, cache);
                let ne = self.eval(L_CURV_4, x + 1, z - 1, cache);
                let nw = self.eval(L_CURV_4, x - 1, z - 1, cache);
                let c = self.eval(L_CURV_4, x, z, cache);
                if is_shallow_ocean(c)
                    && is_shallow_ocean(nw)
                    && is_shallow_ocean(sw)
                    && is_shallow_ocean(ne)
                    && is_shallow_ocean(se)
                    && ctx.next_int(100) == 0
                {
                    14
                } else {
                    c
                }
            }
            L_DEEP_OCEAN => {
                let n = self.eval(L_MUSHROOM, x, z - 1, cache);
                let e = self.eval(L_MUSHROOM, x + 1, z, cache);
                let s = self.eval(L_MUSHROOM, x, z + 1, cache);
                let w = self.eval(L_MUSHROOM, x - 1, z, cache);
                let c = self.eval(L_MUSHROOM, x, z, cache);
                if is_shallow_ocean(c) {
                    let mut cnt = 0;
                    if is_shallow_ocean(n) { cnt += 1; }
                    if is_shallow_ocean(e) { cnt += 1; }
                    if is_shallow_ocean(w) { cnt += 1; }
                    if is_shallow_ocean(s) { cnt += 1; }
                    if cnt > 3 {
                        return match c {
                            44 => 47,
                            45 => 48,
                            0 => 24,
                            46 => 49,
                            10 => 50,
                            _ => 24,
                        };
                    }
                }
                c
            }

            // Ocean temperature branch
            L_OCEAN_TEMP => {
                let d = self
                    .ocean_perlin
                    .sample((x as f64) / 8.0, (z as f64) / 8.0, 0.0, 0.0, 0.0);
                if d > 0.4 {
                    44
                } else if d > 0.2 {
                    45
                } else if d < -0.4 {
                    10
                } else if d < -0.2 {
                    46
                } else {
                    0
                }
            }
            i @ L_OCEAN_SCALE_0..=24 => self.eval_scale(salt, i - 1, x, z, false, cache),

            // River & hills noise branch
            L_SIMPLE_LAND => {
                let mut ctx = LayerRng::new(salt, x, z);
                let v = self.eval(L_DEEP_OCEAN, x, z, cache);
                if is_shallow_ocean(v) {
                    v
                } else {
                    ctx.next_int(299_999) + 2
                }
            }
            L_RIVER_SCALE_A0 => self.eval_scale(salt, L_SIMPLE_LAND, x, z, false, cache),
            L_RIVER_SCALE_A1 => self.eval_scale(salt, L_RIVER_SCALE_A0, x, z, false, cache),
            L_RIVER_SCALE_B0 => self.eval_scale(salt, L_RIVER_SCALE_A1, x, z, false, cache),
            L_RIVER_SCALE_B1 => self.eval_scale(salt, L_RIVER_SCALE_B0, x, z, false, cache),
            L_RIVER_SCALE_B2 => self.eval_scale(salt, L_RIVER_SCALE_B1, x, z, false, cache),
            L_RIVER_SCALE_B3 => self.eval_scale(salt, L_RIVER_SCALE_B2, x, z, false, cache),
            L_NOISE_TO_RIVER => {
                let n = self.eval(L_RIVER_SCALE_B3, x, z - 1, cache);
                let e = self.eval(L_RIVER_SCALE_B3, x + 1, z, cache);
                let s = self.eval(L_RIVER_SCALE_B3, x, z + 1, cache);
                let w = self.eval(L_RIVER_SCALE_B3, x - 1, z, cache);
                let c = self.eval(L_RIVER_SCALE_B3, x, z, cache);
                let nx = is_valid_for_river(c);
                if nx == is_valid_for_river(w)
                    && nx == is_valid_for_river(n)
                    && nx == is_valid_for_river(e)
                    && nx == is_valid_for_river(s)
                {
                    -1
                } else {
                    7
                }
            }
            L_RIVER_SMOOTH => self.eval_smooth(salt, L_NOISE_TO_RIVER, x, z, cache),

            // Biome branch
            L_SET_BASE => {
                let mut ctx = LayerRng::new(salt, x, z);
                let mut v = self.eval(L_DEEP_OCEAN, x, z, cache);
                let special = (v & 0xF00) >> 8;
                v &= !0xF00;
                if !is_ocean(v) && v != 14 {
                    match v {
                        1 => {
                            if special > 0 {
                                if ctx.next_int(3) == 0 { 39 } else { 38 }
                            } else {
                                DRY_BIOMES[ctx.next_int(DRY_BIOMES.len() as i32) as usize]
                            }
                        }
                        2 => {
                            if special > 0 {
                                21
                            } else {
                                TEMPERATE_BIOMES
                                    [ctx.next_int(TEMPERATE_BIOMES.len() as i32) as usize]
                            }
                        }
                        3 => {
                            if special > 0 {
                                32
                            } else {
                                COOL_BIOMES[ctx.next_int(COOL_BIOMES.len() as i32) as usize]
                            }
                        }
                        4 => SNOWY_BIOMES[ctx.next_int(SNOWY_BIOMES.len() as i32) as usize],
                        _ => 14,
                    }
                } else {
                    v
                }
            }
            L_BAMBOO => {
                let mut ctx = LayerRng::new(salt, x, z);
                let se = self.eval(L_SET_BASE, x, z, cache);
                if ctx.next_int(10) == 0 && se == 21 {
                    168
                } else {
                    se
                }
            }
            L_BIO_SCALE_PRE0 => self.eval_scale(salt, L_BAMBOO, x, z, false, cache),
            L_BIO_SCALE_PRE1 => self.eval_scale(salt, L_BIO_SCALE_PRE0, x, z, false, cache),
            L_EASE_EDGE => {
                let n = self.eval(L_BIO_SCALE_PRE1, x, z - 1, cache);
                let e = self.eval(L_BIO_SCALE_PRE1, x + 1, z, cache);
                let s = self.eval(L_BIO_SCALE_PRE1, x, z + 1, cache);
                let w = self.eval(L_BIO_SCALE_PRE1, x - 1, z, cache);
                let c = self.eval(L_BIO_SCALE_PRE1, x, z, cache);
                if let Some(r) = ease_m15841(n, e, s, w, c, 3, 20)
                    .or_else(|| ease_m15840(n, e, s, w, c, 38, 37))
                    .or_else(|| ease_m15840(n, e, s, w, c, 39, 37))
                    .or_else(|| ease_m15840(n, e, s, w, c, 32, 5))
                {
                    return r;
                }
                if c == 2 && (n == 12 || e == 12 || w == 12 || s == 12) {
                    return 34;
                }
                if c == 6 {
                    if n == 2
                        || e == 2
                        || w == 2
                        || s == 2
                        || n == 30
                        || e == 30
                        || w == 30
                        || s == 30
                        || n == 12
                        || e == 12
                        || w == 12
                        || s == 12
                    {
                        return 1;
                    }
                    if n == 21
                        || s == 21
                        || e == 21
                        || w == 21
                        || n == 168
                        || s == 168
                        || e == 168
                        || w == 168
                    {
                        return 23;
                    }
                }
                c
            }
            L_ADD_HILLS => {
                let mut ctx = LayerRng::new(salt, x, z);
                let k = self.eval(L_EASE_EDGE, x, z, cache);
                let l = self.eval(L_RIVER_SCALE_A1, x, z, cache);
                let m = (l - 2) % 29; // Java signed remainder
                if !is_shallow_ocean(k) && l >= 2 && m == 1 {
                    let has_parent = biome_info(BiomeId(k)).is_some_and(|b| b.has_parent());
                    if !has_parent {
                        let mod_id = if (0..256).contains(&k) {
                            MODIFIED_BIOME_TABLE[k as usize]
                        } else {
                            -1
                        };
                        return if mod_id < 0 { k } else { mod_id };
                    }
                }
                if ctx.next_int(3) == 0 || m == 0 {
                    let mut n = match k {
                        2 => 17,
                        4 => 18,
                        27 => 28,
                        29 => 1,
                        5 => 19,
                        32 => 33,
                        30 => 31,
                        1 => {
                            if ctx.next_int(3) == 0 {
                                18
                            } else {
                                4
                            }
                        }
                        12 => 13,
                        21 => 22,
                        168 => 169,
                        0 => 24,
                        45 => 48,
                        46 => 49,
                        10 => 50,
                        3 => 34,
                        35 => 36,
                        _ if are_similar(k, 38) => 37,
                        24 | 48 | 49 | 50 if ctx.next_int(3) == 0 => {
                            if ctx.next_int(2) == 0 { 1 } else { 4 }
                        }
                        _ => k,
                    };
                    if m == 0 && n != k {
                        let mod_id = if (0..256).contains(&n) {
                            MODIFIED_BIOME_TABLE[n as usize]
                        } else {
                            -1
                        };
                        n = if mod_id < 0 { k } else { mod_id };
                    }
                    if n != k {
                        let mut o = 0;
                        if are_similar(self.eval(L_EASE_EDGE, x, z - 1, cache), k) { o += 1; }
                        if are_similar(self.eval(L_EASE_EDGE, x + 1, z, cache), k) { o += 1; }
                        if are_similar(self.eval(L_EASE_EDGE, x - 1, z, cache), k) { o += 1; }
                        if are_similar(self.eval(L_EASE_EDGE, x, z + 1, cache), k) { o += 1; }
                        if o >= 3 {
                            return n;
                        }
                    }
                }
                k
            }
            L_SUNFLOWER => {
                let mut ctx = LayerRng::new(salt, x, z);
                let se = self.eval(L_ADD_HILLS, x, z, cache);
                if ctx.next_int(57) == 0 && se == 1 {
                    129
                } else {
                    se
                }
            }
            L_BIO_SCALE_0 => self.eval_scale(salt, L_SUNFLOWER, x, z, false, cache),
            L_CURV_3B => self.eval_curv(salt, L_BIO_SCALE_0, x, z, cache),
            L_BIO_SCALE_1 => self.eval_scale(salt, L_CURV_3B, x, z, false, cache),
            L_ADD_EDGE => {
                let n = self.eval(L_BIO_SCALE_1, x, z - 1, cache);
                let e = self.eval(L_BIO_SCALE_1, x + 1, z, cache);
                let s = self.eval(L_BIO_SCALE_1, x, z + 1, cache);
                let w = self.eval(L_BIO_SCALE_1, x - 1, z, cache);
                let c = self.eval(L_BIO_SCALE_1, x, z, cache);
                let info = biome_info(BiomeId(c));
                if c == 14 {
                    if is_shallow_ocean(n)
                        || is_shallow_ocean(e)
                        || is_shallow_ocean(s)
                        || is_shallow_ocean(w)
                    {
                        return 15;
                    }
                } else if info.is_some_and(|b| b.category == BiomeCategory::Jungle) {
                    if !is_wooded(n) || !is_wooded(e) || !is_wooded(s) || !is_wooded(w) {
                        return 23;
                    }
                    if is_ocean(n) || is_ocean(e) || is_ocean(s) || is_ocean(w) {
                        return 16;
                    }
                } else if c != 3 && c != 34 && c != 20 {
                    if info.is_some_and(|b| b.precipitation == Precipitation::Snow) {
                        if !is_ocean(c) && (is_ocean(n) || is_ocean(e) || is_ocean(s) || is_ocean(w))
                        {
                            return 26;
                        }
                    } else if c != 37 && c != 38 {
                        if !is_ocean(c)
                            && c != 7
                            && c != 6
                            && (is_ocean(n) || is_ocean(e) || is_ocean(s) || is_ocean(w))
                        {
                            return 16;
                        }
                    } else if !is_ocean(n)
                        && !is_ocean(e)
                        && !is_ocean(s)
                        && !is_ocean(w)
                        && (!is_badlands(n)
                            || !is_badlands(e)
                            || !is_badlands(s)
                            || !is_badlands(w))
                    {
                        return 2;
                    }
                } else if !is_ocean(c) && (is_ocean(n) || is_ocean(e) || is_ocean(s) || is_ocean(w)) {
                    return 25;
                }
                c
            }
            L_BIO_SCALE_2 => self.eval_scale(salt, L_ADD_EDGE, x, z, false, cache),
            L_BIO_SCALE_3 => self.eval_scale(salt, L_BIO_SCALE_2, x, z, false, cache),
            L_BIO_SMOOTH => self.eval_smooth(salt, L_BIO_SCALE_3, x, z, cache),
            L_ADD_RIVERS => {
                let k = self.eval(L_BIO_SMOOTH, x, z, cache);
                let l = self.eval(L_RIVER_SMOOTH, x, z, cache);
                if is_ocean(k) {
                    k
                } else if l == 7 {
                    if k == 12 {
                        11
                    } else if k != 14 && k != 15 {
                        l & 0xFF
                    } else {
                        15
                    }
                } else {
                    k
                }
            }
            L_APPLY_OCEAN_TEMP => {
                let k = self.eval(L_ADD_RIVERS, x, z, cache);
                let l = self.eval(L_OCEAN_SCALE_0 + 5, x, z, cache);
                if !is_ocean(k) {
                    return k;
                }
                let mut o = -8;
                while o <= 8 {
                    let mut p = -8;
                    while p <= 8 {
                        let q = self.eval(L_ADD_RIVERS, x + o, z + p, cache);
                        if !is_ocean(q) {
                            if l == 44 {
                                return 45;
                            }
                            if l == 10 {
                                return 46;
                            }
                        }
                        p += 4;
                    }
                    o += 4;
                }
                if k == 24 {
                    match l {
                        45 => return 48,
                        0 => return 24,
                        46 => return 49,
                        10 => return 50,
                        _ => {}
                    }
                }
                l
            }
            _ => unreachable!("invalid layer index"),
        }
    }
}
