//! Exact Minecraft 1.16.1 world spawn locator (`MinecraftServer.setupSpawn` +
//! `SpawnLocating` + `ServerPlayerEntity.moveToSpawn` fuzz radius).

use crate::biomes::{BiomeId, OverworldBiomeSource};
use crate::rng::JavaRandom;
use serde::{Deserialize, Serialize};

/// Exact `BiomeSource.SPAWN_BIOMES` in 1.16.1.
pub const SPAWN_BIOMES: [BiomeId; 7] = [
    BiomeId::FOREST,
    BiomeId::PLAINS,
    BiomeId::TAIGA,
    BiomeId::TAIGA_HILLS,
    BiomeId::WOODED_HILLS,
    BiomeId::JUNGLE,
    BiomeId::JUNGLE_HILLS,
];

/// Default `GameRules.SPAWN_RADIUS` in 1.16.1 (`2 * 10 + 1 = 21x21` block area).
pub const DEFAULT_SPAWN_RADIUS: i32 = 10;

/// Exact result of world spawn computation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnResult {
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub spawn_z: i32,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub biome: BiomeId,
    pub fuzz_radius: i32,
    pub found: bool,
    pub valid_biome_count: i32,
    /// Exact block X/Z returned by `locateBiome` before terrain spiral search.
    pub locate_x: i32,
    pub locate_z: i32,
}

impl SpawnResult {
    /// Center of the spawn chunk (`chunk_x * 16 + 8, chunk_z * 16 + 8`).
    #[inline]
    pub const fn chunk_center(&self) -> (i32, i32) {
        (self.chunk_x * 16 + 8, self.chunk_z * 16 + 8)
    }

    /// Min/max block coordinates of the player spawn fuzz square (inclusive).
    #[inline]
    pub const fn fuzz_bounds(&self) -> (i32, i32, i32, i32) {
        (
            self.spawn_x - self.fuzz_radius,
            self.spawn_z - self.fuzz_radius,
            self.spawn_x + self.fuzz_radius,
            self.spawn_z + self.fuzz_radius,
        )
    }
}

/// Exact `MinecraftServer.setupSpawn` biome-locate phase (fast, no terrain generation).
pub fn locate_spawn(biomes: &OverworldBiomeSource) -> SpawnResult {
    let mut rng = JavaRandom::new(biomes.seed());
    let (located, valid_count) =
        biomes.locate_biome_with_count(0, 63, 0, 256, &SPAWN_BIOMES, &mut rng);

    let (found, locate_x, locate_z, biome) = match located {
        Some((bx, _by, bz, id)) => (true, bx, bz, id),
        None => (false, 0, 0, biomes.sample_biome_quart(0, 0)),
    };

    let chunk_x = locate_x >> 4;
    let chunk_z = locate_z >> 4;
    let spawn_x = chunk_x * 16 + 8;
    let spawn_z = chunk_z * 16 + 8;

    SpawnResult {
        spawn_x,
        spawn_y: 64,
        spawn_z,
        chunk_x,
        chunk_z,
        biome,
        fuzz_radius: DEFAULT_SPAWN_RADIUS,
        found,
        valid_biome_count: valid_count,
        locate_x,
        locate_z,
    }
}

/// Exact `MinecraftServer.setupSpawn` including the 1024-step spiral search using
/// `SpawnLocating.findServerSpawnPoint`.
///
/// `surface_fn(world_x, world_z)` should return `Some((y, is_valid_spawn_surface))`
/// when `(world_x, world_z)` is dry land with a surface block, or `None` if underwater.
pub fn locate_spawn_with_surface(
    biomes: &OverworldBiomeSource,
    surface_fn: impl Fn(i32, i32) -> Option<(i32, bool)>,
) -> SpawnResult {
    let mut res = locate_spawn(biomes);
    let base_cx = res.chunk_x;
    let base_cz = res.chunk_z;

    let mut i = 0i32;
    let mut j = 0i32;
    let mut k = 0i32;
    let mut l = -1i32;

    for _ in 0..1024 {
        if i > -16 && i <= 16 && j > -16 && j <= 16 {
            let cx = base_cx + i;
            let cz = base_cz + j;
            let start_x = cx * 16;
            let start_z = cz * 16;
            for x in start_x..(start_x + 16) {
                for z in start_z..(start_z + 16) {
                    if let Some((y, valid_top)) = surface_fn(x, z) {
                        if valid_top {
                            res.spawn_x = x;
                            res.spawn_y = y;
                            res.spawn_z = z;
                            res.chunk_x = cx;
                            res.chunk_z = cz;
                            res.biome = biomes.sample_biome(x, y, z);
                            return res;
                        }
                    }
                }
            }
        }
        if i == j || (i < 0 && i == -j) || (i > 0 && i == 1 - j) {
            let m = k;
            k = -l;
            l = m;
        }
        i += k;
        j += l;
    }

    // Fallback: surface height at spawn chunk center.
    if let Some((y, _)) = surface_fn(res.spawn_x, res.spawn_z) {
        res.spawn_y = y;
    }
    res
}
