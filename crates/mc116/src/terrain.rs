//! Compact Horizon-inspired chunk storage (`ChunkSection` with uniform single-block
//! fast path + nibble light arrays) and fast 1.16.1-styled Overworld terrain generator
//! that places recognizable structures (blacksmith house, ruined portal, ocean monument,
//! igloo, buried treasure chest, desert pyramid, shipwreck, taiga campfire) at their real
//! structure coordinates.

use crate::biomes::{BiomeId, OverworldBiomeSource};
use crate::blocks::BlockId;
use crate::chunk_gen::NoiseChunkGenerator;
use crate::rng::JavaRandom;
use crate::spawn::{locate_spawn, SpawnResult};
use crate::structures::{find_structures_near, StructureHit};
use crate::vanilla_world::StructureBlockCache;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 256;
pub const SECTION_HEIGHT: usize = 16;
pub const SECTION_COUNT: usize = 16;
pub const SECTION_VOLUME: usize = 16 * 16 * 16;
pub const SEA_LEVEL: i32 = 62;

#[inline]
const fn section_idx(lx: usize, ly: usize, lz: usize) -> usize {
    (ly << 8) | (lz << 4) | lx
}

#[derive(Clone, Debug)]
enum SectionBlocks {
    /// Horizon-style zero-allocation uniform section fast path (Air, Stone, etc.).
    Uniform(BlockId),
    /// Flat 4096-entry block ID array (`8 KiB`).
    Dense(Box<[u16; SECTION_VOLUME]>),
}

/// A 16×16×16 chunk section with compact block storage and 4-bit nibble light arrays.
#[derive(Clone, Debug)]
pub struct ChunkSection {
    blocks: SectionBlocks,
    /// 4-bit skylight values packed 2 per byte (`2048` bytes).
    pub sky_light: [u8; SECTION_VOLUME / 2],
    /// 4-bit blocklight values packed 2 per byte (`2048` bytes).
    pub block_light: [u8; SECTION_VOLUME / 2],
}

impl ChunkSection {
    #[inline]
    pub fn uniform(block: BlockId, sky_default: u8) -> Self {
        let packed = (sky_default & 0x0F) | ((sky_default & 0x0F) << 4);
        Self {
            blocks: SectionBlocks::Uniform(block),
            sky_light: [packed; SECTION_VOLUME / 2],
            block_light: [0; SECTION_VOLUME / 2],
        }
    }

    #[inline]
    pub fn is_uniform(&self) -> bool {
        matches!(self.blocks, SectionBlocks::Uniform(_))
    }

    #[inline]
    pub fn uniform_block(&self) -> Option<BlockId> {
        match self.blocks {
            SectionBlocks::Uniform(b) => Some(b),
            SectionBlocks::Dense(_) => None,
        }
    }

    #[inline]
    pub fn get_block(&self, lx: usize, ly: usize, lz: usize) -> BlockId {
        match &self.blocks {
            SectionBlocks::Uniform(b) => *b,
            SectionBlocks::Dense(arr) => BlockId::from_u16(arr[section_idx(lx, ly, lz)]),
        }
    }

    #[inline]
    pub fn set_block(&mut self, lx: usize, ly: usize, lz: usize, block: BlockId) {
        let idx = section_idx(lx, ly, lz);
        match &mut self.blocks {
            SectionBlocks::Uniform(cur) => {
                if *cur == block {
                    return;
                }
                let mut arr = Box::new([cur.as_u16(); SECTION_VOLUME]);
                arr[idx] = block.as_u16();
                self.blocks = SectionBlocks::Dense(arr);
            }
            SectionBlocks::Dense(arr) => {
                arr[idx] = block.as_u16();
            }
        }
    }

    #[inline]
    pub fn get_sky_light(&self, lx: usize, ly: usize, lz: usize) -> u8 {
        let i = section_idx(lx, ly, lz);
        let b = self.sky_light[i >> 1];
        if (i & 1) == 0 { b & 0x0F } else { (b >> 4) & 0x0F }
    }

    #[inline]
    pub fn set_sky_light(&mut self, lx: usize, ly: usize, lz: usize, val: u8) {
        let i = section_idx(lx, ly, lz);
        let v = val & 0x0F;
        let slot = &mut self.sky_light[i >> 1];
        if (i & 1) == 0 {
            *slot = (*slot & 0xF0) | v;
        } else {
            *slot = (*slot & 0x0F) | (v << 4);
        }
    }

    #[inline]
    pub fn get_block_light(&self, lx: usize, ly: usize, lz: usize) -> u8 {
        let i = section_idx(lx, ly, lz);
        let b = self.block_light[i >> 1];
        if (i & 1) == 0 { b & 0x0F } else { (b >> 4) & 0x0F }
    }

    #[inline]
    pub fn set_block_light(&mut self, lx: usize, ly: usize, lz: usize, val: u8) {
        let i = section_idx(lx, ly, lz);
        let v = val & 0x0F;
        let slot = &mut self.block_light[i >> 1];
        if (i & 1) == 0 {
            *slot = (*slot & 0xF0) | v;
        } else {
            *slot = (*slot & 0x0F) | (v << 4);
        }
    }

    #[inline]
    pub fn memory_bytes(&self) -> usize {
        let block_bytes = match &self.blocks {
            SectionBlocks::Uniform(_) => 0,
            SectionBlocks::Dense(_) => SECTION_VOLUME * 2,
        };
        std::mem::size_of::<Self>() + block_bytes
    }
}

/// Complete 16×256×16 Overworld chunk column.
#[derive(Clone, Debug)]
pub struct Chunk {
    pub cx: i32,
    pub cz: i32,
    pub sections: Vec<ChunkSection>,
    pub biomes: [BiomeId; 256],
    pub heightmap: [u8; 256],
}

impl Chunk {
    pub fn empty(cx: i32, cz: i32) -> Self {
        let sections = (0..SECTION_COUNT)
            .map(|_| ChunkSection::uniform(BlockId::Air, 15))
            .collect();
        Self {
            cx,
            cz,
            sections,
            biomes: [BiomeId::PLAINS; 256],
            heightmap: [0; 256],
        }
    }

    #[inline]
    pub fn get_block(&self, lx: usize, y: usize, lz: usize) -> BlockId {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return BlockId::Air;
        }
        self.sections[y >> 4].get_block(lx, y & 15, lz)
    }

    #[inline]
    pub fn set_block(&mut self, lx: usize, y: usize, lz: usize, block: BlockId) {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return;
        }
        self.sections[y >> 4].set_block(lx, y & 15, lz, block);
        let h_idx = (lz << 4) | lx;
        if block != BlockId::Air && (y as u8) >= self.heightmap[h_idx] {
            self.heightmap[h_idx] = y as u8;
        }
    }

    #[inline]
    pub fn get_sky_light(&self, lx: usize, y: usize, lz: usize) -> u8 {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return 15;
        }
        self.sections[y >> 4].get_sky_light(lx, y & 15, lz)
    }

    #[inline]
    pub fn set_sky_light(&mut self, lx: usize, y: usize, lz: usize, val: u8) {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return;
        }
        self.sections[y >> 4].set_sky_light(lx, y & 15, lz, val);
    }

    #[inline]
    pub fn get_block_light(&self, lx: usize, y: usize, lz: usize) -> u8 {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return 0;
        }
        self.sections[y >> 4].get_block_light(lx, y & 15, lz)
    }

    #[inline]
    pub fn set_block_light(&mut self, lx: usize, y: usize, lz: usize, val: u8) {
        if lx >= 16 || lz >= 16 || y >= CHUNK_HEIGHT {
            return;
        }
        self.sections[y >> 4].set_block_light(lx, y & 15, lz, val);
    }

    #[inline]
    pub fn biome_at(&self, lx: usize, lz: usize) -> BiomeId {
        self.biomes[((lz & 15) << 4) | (lx & 15)]
    }

    #[inline]
    pub fn surface_y(&self, lx: usize, lz: usize) -> u8 {
        self.heightmap[((lz & 15) << 4) | (lx & 15)]
    }

    #[inline]
    pub fn is_section_uniform(&self, sy: usize) -> bool {
        self.sections.get(sy).is_some_and(ChunkSection::is_uniform)
    }

    pub fn memory_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.sections.iter().map(ChunkSection::memory_bytes).sum::<usize>()
    }

    /// Recompute heightmap and vertical skylight column pass (skips uniform Air sky sections).
    pub fn recompute_heightmap_and_sky_light(&mut self) {
        let mut uniform_air_sky15 = [false; SECTION_COUNT];
        for sy in 0..SECTION_COUNT {
            uniform_air_sky15[sy] = self.sections[sy].uniform_block() == Some(BlockId::Air);
        }

        for lz in 0..16 {
            for lx in 0..16 {
                let mut sky = 15u8;
                let mut top = 0u8;
                let mut found_top = false;
                for sy in (0..SECTION_COUNT).rev() {
                    if uniform_air_sky15[sy] && sky == 15 {
                        continue;
                    }
                    let y_base = sy * 16;
                    for ly in (0..16).rev() {
                        let b = self.sections[sy].get_block(lx, ly, lz);
                        if !found_top && b != BlockId::Air {
                            top = (y_base + ly) as u8;
                            found_top = true;
                        }
                        self.sections[sy].set_sky_light(lx, ly, lz, sky);
                        if b.is_opaque() {
                            sky = 0;
                        } else if b == BlockId::Water || (b.is_transparent() && b != BlockId::Air) {
                            sky = sky.saturating_sub(1);
                        }
                    }
                }
                self.heightmap[(lz << 4) | lx] = top;
            }
        }
    }
}

/// Real Vanilla Minecraft 1.16.1 Overworld generator backed by:
/// - `OverworldBiomeSource` (exact `BiomeLayers`)
/// - `chunk_gen::NoiseChunkGenerator` (`1,480/1,480` bit-exact heightmaps + 10 `SurfaceBuilder`s)
/// - `vanilla_world::StructureBlockCache` (real runtime `.nbt` Ruined Portals, Jigsaw Villages,
///   Igloos, Shipwrecks, plus exact Ocean Monuments, Temples, Swamp Huts, Buried Treasure).
pub struct WorldGen {
    seed: i64,
    biomes: OverworldBiomeSource,
    noise_gen: NoiseChunkGenerator,
    spawn: SpawnResult,
    nearby_structures: Vec<StructureHit>,
    structure_cache: StructureBlockCache,
}

impl WorldGen {
    pub fn new(seed: i64) -> Self {
        let biomes = OverworldBiomeSource::new(seed);
        let noise_gen = NoiseChunkGenerator::new_overworld(seed);
        let mut spawn = locate_spawn(&biomes);
        let nearby_structures = find_structures_near(seed, &biomes, spawn.chunk_x, spawn.chunk_z, 12);
        let sy = (noise_gen.world_surface_wg(spawn.spawn_x, spawn.spawn_z, &biomes) - 1).max(SEA_LEVEL);
        spawn.spawn_y = (sy + 1).max(SEA_LEVEL + 1);
        let structure_cache = StructureBlockCache::build(seed, &noise_gen, &biomes, &nearby_structures);
        Self {
            seed,
            biomes,
            noise_gen,
            spawn,
            nearby_structures,
            structure_cache,
        }
    }

    #[inline]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    #[inline]
    pub fn biome_source(&self) -> &OverworldBiomeSource {
        &self.biomes
    }

    #[inline]
    pub fn spawn(&self) -> &SpawnResult {
        &self.spawn
    }

    #[inline]
    pub fn structures_near_spawn(&self) -> &[StructureHit] {
        &self.nearby_structures
    }

    #[inline]
    pub fn used_nbt_templates(&self) -> bool {
        self.structure_cache.used_nbt_templates
    }

    /// Exact Vanilla 1.16.1 Overworld terrain surface block Y at `(wx, wz)`.
    pub fn surface_height_at(&self, wx: i32, wz: i32) -> i32 {
        (self.noise_gen.world_surface_wg(wx, wz, &self.biomes) - 1).clamp(1, 254)
    }

    /// Generate a full 16×256×16 chunk using real Vanilla 1.16.1 noise, surface builders,
    /// deterministic flora, and pre-planned `.nbt` / procedural structure pieces.
    pub fn generate_chunk(&self, cx: i32, cz: i32) -> Chunk {
        let mut chunk = self.noise_gen.build_chunk_terrain_and_surface(cx, cz, &self.biomes);

        // Extract top solid height per column for deterministic flora decoration.
        let mut heights = [SEA_LEVEL; 256];
        for lz in 0..16 {
            for lx in 0..16 {
                let mut h = 0i32;
                for y in (0..CHUNK_HEIGHT).rev() {
                    let b = chunk.get_block(lx, y, lz);
                    if b != BlockId::Air && b != BlockId::Water && b != BlockId::Ice {
                        h = y as i32;
                        break;
                    }
                }
                heights[(lz << 4) | lx] = h;
            }
        }

        // Flora (trees, cacti, grass) strictly deterministic per chunk.
        self.decorate_flora(&mut chunk, &heights);

        // Stamp real Vanilla 1.16.1 structures overlapping this chunk!
        self.structure_cache.stamp_into_chunk(&mut chunk);

        chunk.recompute_heightmap_and_sky_light();
        // Seed direct blocklight emitters so preview renders glow immediately.
        for sy in 0..SECTION_COUNT {
            if chunk.sections[sy].is_uniform() {
                continue;
            }
            for ly in 0..16 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let em = chunk.sections[sy].get_block(lx, ly, lz).light_emission();
                        if em > 0 {
                            chunk.sections[sy].set_block_light(lx, ly, lz, em);
                        }
                    }
                }
            }
        }
        chunk
    }

    fn decorate_flora(&self, chunk: &mut Chunk, heights: &[i32; 256]) {
        let mut rng = JavaRandom::new(
            self.seed ^ ((chunk.cx as i64).wrapping_mul(341_873_128_712))
                ^ ((chunk.cz as i64).wrapping_mul(132_897_987_541)),
        );
        let attempts = 5;
        for _ in 0..attempts {
            let lx = 2 + rng.next_int_bound(12) as usize;
            let lz = 2 + rng.next_int_bound(12) as usize;
            let h = heights[(lz << 4) | lx];
            if h < SEA_LEVEL + 1 || h > 150 {
                continue;
            }
            let biome = chunk.biome_at(lx, lz);
            let y0 = (h + 1) as usize;

            match biome.0 {
                2 | 17 | 130 => {
                    // Desert: cactus or dead bush.
                    if rng.next_int_bound(3) == 0 {
                        let ch = 2 + rng.next_int_bound(2) as usize;
                        for dy in 0..ch {
                            chunk.set_block(lx, y0 + dy, lz, BlockId::Cactus);
                        }
                    } else if rng.next_int_bound(3) == 0 {
                        chunk.set_block(lx, y0, lz, BlockId::DeadBush);
                    }
                }
                4 | 18 | 132 | 27 | 28 | 155 | 156 | 29 | 157 | 5 | 19 | 30 | 31 | 32 | 33 | 21 | 22 | 168 | 169 | 35 | 36 => {
                    let chance = match biome.0 {
                        29 | 157 | 21 | 22 | 168 | 169 => 1,
                        35 | 36 => 3,
                        _ => 2,
                    };
                    if rng.next_int_bound(chance) == 0 {
                        let (log, leaves, trunk_h) = match biome.0 {
                            5 | 19 | 30 | 31 | 32 | 33 => (BlockId::SpruceLog, BlockId::SpruceLeaves, 6),
                            27 | 28 | 155 | 156 => (BlockId::BirchLog, BlockId::BirchLeaves, 5),
                            21 | 22 | 168 | 169 => (BlockId::JungleLog, BlockId::JungleLeaves, 7),
                            35 | 36 => (BlockId::AcaciaLog, BlockId::AcaciaLeaves, 5),
                            29 | 157 => (BlockId::DarkOakLog, BlockId::DarkOakLeaves, 5),
                            _ => (BlockId::OakLog, BlockId::OakLeaves, 4 + rng.next_int_bound(2) as usize),
                        };
                        for dy in 0..trunk_h {
                            chunk.set_block(lx, y0 + dy, lz, log);
                        }
                        let cy = y0 + trunk_h;
                        for dy in 0..=2usize {
                            let r: i32 = if dy == 2 { 1 } else { 2 };
                            for dz in -r..=r {
                                for dx in -r..=r {
                                    if dx.abs() == r && dz.abs() == r && dy == 2 {
                                        continue;
                                    }
                                    let tx = lx as i32 + dx;
                                    let tz = lz as i32 + dz;
                                    if (0..16).contains(&tx) && (0..16).contains(&tz) {
                                        let cur = chunk.get_block(tx as usize, cy + dy - 1, tz as usize);
                                        if cur == BlockId::Air {
                                            chunk.set_block(tx as usize, cy + dy - 1, tz as usize, leaves);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                1 | 129 | 6 => {
                    if rng.next_int_bound(4) == 0 {
                        chunk.set_block(lx, y0, lz, BlockId::Grass);
                    }
                }
                _ => {}
            }
        }
    }
}
