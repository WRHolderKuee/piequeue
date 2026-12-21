//! Compact Horizon-inspired chunk storage (`ChunkSection` with uniform single-block
//! fast path + nibble light arrays) and fast 1.16.1-styled Overworld terrain generator
//! that places recognizable structures (blacksmith house, ruined portal, ocean monument,
//! igloo, buried treasure chest, desert pyramid, shipwreck, taiga campfire) at their real
//! structure coordinates.

use crate::biomes::{biome_info, BiomeId, OverworldBiomeSource};
use crate::blocks::BlockId;
use crate::rng::JavaRandom;
use crate::spawn::{locate_spawn, SpawnResult};
use crate::structures::{find_structures_near, StructureHit, StructureKind, VillageVariant};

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
                            sky = sky.saturating_sub(if b == BlockId::Water { 2 } else { 1 });
                        }
                    }
                }
                self.heightmap[(lz << 4) | lx] = top;
            }
        }
    }
}

#[inline]
fn hash2(x: i32, z: i32, seed: u64) -> u64 {
    let mut h = seed ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= (z as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

#[inline]
fn hash3(x: i32, y: i32, z: i32, seed: u64) -> u64 {
    let h = hash2(x, z, seed ^ (y as i64 as u64).wrapping_mul(0x517C_C1B7_2722_0A95));
    h ^ (h >> 29)
}

#[inline]
fn val_noise(x: f64, z: f64, seed: u64) -> f64 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f64;
    let fz = z - iz as f64;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fz * fz * (3.0 - 2.0 * fz);
    let r = |gx: i32, gz: i32| ((hash2(gx, gz, seed) & 0xFFFF) as f64) / 65535.0;
    let a = r(ix, iz);
    let b = r(ix + 1, iz);
    let c = r(ix, iz + 1);
    let d = r(ix + 1, iz + 1);
    (a + (b - a) * u) + ((c - a) + (a - b - c + d) * u) * v
}

/// Fast 1.16.1-styled Overworld generator backed by exact `OverworldBiomeSource`
/// and exact `structures::find_structures_near` placements.
pub struct WorldGen {
    seed: i64,
    biomes: OverworldBiomeSource,
    spawn: SpawnResult,
    nearby_structures: Vec<StructureHit>,
}

impl WorldGen {
    pub fn new(seed: i64) -> Self {
        let biomes = OverworldBiomeSource::new(seed);
        let mut spawn = locate_spawn(&biomes);
        let nearby_structures = find_structures_near(seed, &biomes, spawn.chunk_x, spawn.chunk_z, 12);
        let mut wg = Self {
            seed,
            biomes,
            spawn,
            nearby_structures,
        };
        let sy = wg.surface_height_at(spawn.spawn_x, spawn.spawn_z);
        spawn.spawn_y = (sy + 1).max(SEA_LEVEL + 1);
        wg.spawn = spawn;
        wg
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

    /// Compute smooth terrain surface height at world block `(wx, wz)`.
    pub fn surface_height_at(&self, wx: i32, wz: i32) -> i32 {
        let s = self.seed as u64;
        // Blend biome base/variation across a 3x3 neighborhood at 1:4 scale for smooth transitions.
        let mut avg_base = 0.0f32;
        let mut avg_var = 0.0f32;
        let mut w_sum = 0.0f32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let w = if dx == 0 && dz == 0 { 2.0 } else { 1.0 };
                let b = self.biomes.sample_biome(wx + dx * 6, 63, wz + dz * 6);
                let (bh, bv) = biome_info(b)
                    .map(|i| (i.base_height, i.height_variation))
                    .unwrap_or((0.1, 0.1));
                avg_base += bh * w;
                avg_var += bv * w;
                w_sum += w;
            }
        }
        avg_base /= w_sum;
        avg_var /= w_sum;

        let n1 = val_noise(wx as f64 / 96.0, wz as f64 / 96.0, s.wrapping_add(11)) * 2.0 - 1.0;
        let n2 = val_noise(wx as f64 / 36.0, wz as f64 / 36.0, s.wrapping_add(37)) * 2.0 - 1.0;
        let n3 = val_noise(wx as f64 / 14.0, wz as f64 / 14.0, s.wrapping_add(73)) * 2.0 - 1.0;
        let detail = n1 * 0.55 + n2 * 0.30 + n3 * 0.15;

        let h = SEA_LEVEL as f64 + 4.0 + avg_base as f64 * 14.0 + detail * (4.0 + avg_var as f64 * 22.0);
        h.round().clamp(18.0, 180.0) as i32
    }

    /// Generate a full 16×256×16 chunk with terrain, biomes, trees, ores, and nearby structures.
    pub fn generate_chunk(&self, cx: i32, cz: i32) -> Chunk {
        let mut chunk = Chunk::empty(cx, cz);
        let s = self.seed as u64;
        let wx0 = cx * 16;
        let wz0 = cz * 16;

        // Pre-sample the 1:4 biome quart halo once (~64 lookups instead of 2,304!).
        let qx0 = (wx0 - 6) >> 2;
        let qz0 = (wz0 - 6) >> 2;
        let qx1 = (wx0 + 21) >> 2;
        let qz1 = (wz0 + 21) >> 2;
        let qw = (qx1 - qx0 + 1) as usize;
        let qh = (qz1 - qz0 + 1) as usize;
        let quart_biomes = self.biomes.sample_grid_quart(qx0, qz0, qw, qh);
        let sample_cached = |wx: i32, wz: i32| -> BiomeId {
            let iq_x = ((wx >> 2) - qx0) as usize;
            let iq_z = ((wz >> 2) - qz0) as usize;
            quart_biomes[iq_z * qw + iq_x]
        };

        // Sample biomes & heights for the 16x16 column using the cached quart halo.
        let mut heights = [SEA_LEVEL; 256];
        for lz in 0..16 {
            for lx in 0..16 {
                let wx = wx0 + lx as i32;
                let wz = wz0 + lz as i32;
                let biome = sample_cached(wx, wz);
                chunk.biomes[(lz << 4) | lx] = biome;

                let mut avg_base = 0.0f32;
                let mut avg_var = 0.0f32;
                let mut w_sum = 0.0f32;
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let w = if dx == 0 && dz == 0 { 2.0 } else { 1.0 };
                        let b = sample_cached(wx + dx * 6, wz + dz * 6);
                        let (bh, bv) = biome_info(b)
                            .map(|i| (i.base_height, i.height_variation))
                            .unwrap_or((0.1, 0.1));
                        avg_base += bh * w;
                        avg_var += bv * w;
                        w_sum += w;
                    }
                }
                avg_base /= w_sum;
                avg_var /= w_sum;

                let n1 = val_noise(wx as f64 / 96.0, wz as f64 / 96.0, s.wrapping_add(11)) * 2.0 - 1.0;
                let n2 = val_noise(wx as f64 / 36.0, wz as f64 / 36.0, s.wrapping_add(37)) * 2.0 - 1.0;
                let n3 = val_noise(wx as f64 / 14.0, wz as f64 / 14.0, s.wrapping_add(73)) * 2.0 - 1.0;
                let detail = n1 * 0.55 + n2 * 0.30 + n3 * 0.15;
                let h = SEA_LEVEL as f64
                    + 4.0
                    + avg_base as f64 * 14.0
                    + detail * (4.0 + avg_var as f64 * 22.0);
                heights[(lz << 4) | lx] = h.round().clamp(18.0, 180.0) as i32;
            }
        }

        // Fill base layers.
        for lz in 0..16 {
            for lx in 0..16 {
                let wx = wx0 + lx as i32;
                let wz = wz0 + lz as i32;
                let idx = (lz << 4) | lx;
                let h = heights[idx];
                let biome = chunk.biomes[idx];
                let (top_block, filler_block) = surface_blocks_for(biome, h);

                chunk.set_block(lx, 0, lz, BlockId::Bedrock);
                for y in 1..=(h - 4).max(1) as usize {
                    let b = pick_underground_block(wx, y as i32, wz, s);
                    chunk.set_block(lx, y, lz, b);
                }
                for y in ((h - 3).max(1) as usize)..(h as usize) {
                    chunk.set_block(lx, y, lz, filler_block);
                }
                if h >= 1 {
                    chunk.set_block(lx, h as usize, lz, top_block);
                }

                // Water / ice fill up to SEA_LEVEL.
                if h < SEA_LEVEL {
                    for y in ((h + 1) as usize)..=(SEA_LEVEL as usize) {
                        let fluid = if y as i32 == SEA_LEVEL && biome.is_snowy() {
                            BlockId::Ice
                        } else {
                            BlockId::Water
                        };
                        chunk.set_block(lx, y, lz, fluid);
                    }
                } else if biome.is_snowy() && top_block == BlockId::GrassBlock {
                    chunk.set_block(lx, (h + 1) as usize, lz, BlockId::Snow);
                }

                // Rare surface lava pool on flat land away from spawn fuzz center.
                if h >= SEA_LEVEL + 2 && !biome.is_ocean() {
                    let r = hash2(cx, cz, s.wrapping_add(9001));
                    if (r % 48) == 0 && (lx as i32 - 8).abs() <= 2 && (lz as i32 - 8).abs() <= 2 {
                        chunk.set_block(lx, h as usize, lz, BlockId::Lava);
                        chunk.set_block(lx, (h + 1) as usize, lz, BlockId::Air);
                    }
                }
            }
        }

        // Flora (trees, cacti, grass, sugar cane) strictly deterministic per chunk.
        self.decorate_flora(&mut chunk, &heights);

        // Stamp recognizable builds for real structures overlapping this chunk.
        for hit in &self.nearby_structures {
            if (hit.chunk_x - cx).abs() <= 1 && (hit.chunk_z - cz).abs() <= 1 {
                self.stamp_structure(&mut chunk, hit);
            }
        }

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

    fn set_world_in_chunk(&self, chunk: &mut Chunk, wx: i32, wy: i32, wz: i32, b: BlockId) {
        let lx = wx - chunk.cx * 16;
        let lz = wz - chunk.cz * 16;
        if (0..16).contains(&lx) && (0..16).contains(&lz) && (0..CHUNK_HEIGHT as i32).contains(&wy) {
            chunk.set_block(lx as usize, wy as usize, lz as usize, b);
        }
    }

    fn stamp_structure(&self, chunk: &mut Chunk, hit: &StructureHit) {
        let ox = hit.block_x;
        let oz = hit.block_z;
        let base_y = self.surface_height_at(ox, oz).max(SEA_LEVEL);

        match hit.kind {
            StructureKind::Village => {
                // Iconic village blacksmith / house build with real furnaces, lava, chest, and campfire.
                let (wall, roof) = match hit.village_variant.unwrap_or(VillageVariant::Plains) {
                    VillageVariant::Desert => (BlockId::CutSandstone, BlockId::Sandstone),
                    VillageVariant::Savanna => (BlockId::AcaciaPlanks, BlockId::AcaciaLog),
                    VillageVariant::Snowy => (BlockId::SprucePlanks, BlockId::SnowBlock),
                    VillageVariant::Taiga => (BlockId::SprucePlanks, BlockId::Cobblestone),
                    VillageVariant::Plains => (BlockId::OakPlanks, BlockId::Cobblestone),
                };
                for dx in -3..=3 {
                    for dz in -2..=2 {
                        self.set_world_in_chunk(chunk, ox + dx, base_y, oz + dz, BlockId::Cobblestone);
                        for dy in 1..=3 {
                            let edge = dx.abs() == 3 || dz.abs() == 2;
                            let blk = if edge {
                                if dy == 2 && (dx == 0 || dz == 0) {
                                    BlockId::Glass
                                } else {
                                    wall
                                }
                            } else {
                                BlockId::Air
                            };
                            self.set_world_in_chunk(chunk, ox + dx, base_y + dy, oz + dz, blk);
                        }
                        self.set_world_in_chunk(chunk, ox + dx, base_y + 4, oz + dz, roof);
                    }
                }
                if hit.furnaces > 0 {
                    self.set_world_in_chunk(chunk, ox - 2, base_y + 1, oz - 1, BlockId::Furnace);
                    if hit.furnaces >= 2 {
                        self.set_world_in_chunk(chunk, ox - 2, base_y + 2, oz - 1, BlockId::Furnace);
                    }
                }
                if hit.lava_blocks > 0 {
                    self.set_world_in_chunk(chunk, ox + 2, base_y + 1, oz - 1, BlockId::Lava);
                    self.set_world_in_chunk(chunk, ox + 2, base_y + 1, oz, BlockId::Lava);
                }
                if hit.chests > 0 {
                    self.set_world_in_chunk(chunk, ox, base_y + 1, oz - 1, BlockId::Chest);
                }
                if hit.campfires > 0 {
                    self.set_world_in_chunk(chunk, ox + 4, base_y + 1, oz + 2, BlockId::Campfire);
                }
                self.set_world_in_chunk(chunk, ox + 4, base_y + 1, oz - 2, BlockId::HayBlock);
            }
            StructureKind::RuinedPortal => {
                // Iconic ruined portal arch with obsidian, crying obsidian, netherrack, lava/magma, chest.
                let base_ground = if hit.portal_underground { base_y - 10 } else { base_y };
                for dx in -3i32..=3 {
                    for dz in -3i32..=3 {
                        let mat = if (dx + dz).abs() % 3 == 0 && hit.magma_blocks > 0 {
                            BlockId::MagmaBlock
                        } else if dx == 2 && dz == 1 && hit.lava_blocks > 0 {
                            BlockId::Lava
                        } else {
                            BlockId::Netherrack
                        };
                        self.set_world_in_chunk(chunk, ox + dx, base_ground, oz + dz, mat);
                    }
                }
                let frame = [
                    (-1, 1), (0, 1), (1, 1),
                    (-1, 2), (1, 2),
                    (-1, 3), (1, 3),
                    (-1, 4), (1, 4),
                    (0, 5), (-1, 5),
                ];
                for (i, &(dx, dy)) in frame.iter().enumerate() {
                    let blk = if i < hit.crying_obsidian as usize {
                        BlockId::CryingObsidian
                    } else {
                        BlockId::Obsidian
                    };
                    self.set_world_in_chunk(chunk, ox + dx, base_ground + dy, oz, blk);
                }
                self.set_world_in_chunk(chunk, ox + 2, base_ground + 1, oz - 1, BlockId::Chest);
            }
            StructureKind::OceanMonument => {
                // Prismarine monument with sea lanterns rising under/at sea level.
                let my = 46;
                for dx in -8i32..=8 {
                    for dz in -8i32..=8 {
                        let b = if dx.abs() == 8 || dz.abs() == 8 {
                            BlockId::DarkPrismarine
                        } else {
                            BlockId::PrismarineBricks
                        };
                        self.set_world_in_chunk(chunk, ox + dx, my, oz + dz, b);
                        if dx.abs() == 8 || dz.abs() == 8 {
                            for dy in 1..=6 {
                                let wall = if (dx.abs() == 8 && dz == 0 || dz.abs() == 8 && dx == 0) && dy == 4 {
                                    BlockId::SeaLantern
                                } else {
                                    BlockId::Prismarine
                                };
                                self.set_world_in_chunk(chunk, ox + dx, my + dy, oz + dz, wall);
                            }
                        }
                    }
                }
                for dx in -4..=4 {
                    for dz in -4..=4 {
                        self.set_world_in_chunk(chunk, ox + dx, my + 7, oz + dz, BlockId::DarkPrismarine);
                    }
                }
                self.set_world_in_chunk(chunk, ox, my + 8, oz, BlockId::SeaLantern);
            }
            StructureKind::Igloo => {
                for dx in -2i32..=2 {
                    for dz in -2i32..=2 {
                        let edge = dx.abs() == 2 || dz.abs() == 2;
                        self.set_world_in_chunk(chunk, ox + dx, base_y, oz + dz, BlockId::SnowBlock);
                        for dy in 1..=2 {
                            self.set_world_in_chunk(
                                chunk,
                                ox + dx,
                                base_y + dy,
                                oz + dz,
                                if edge { BlockId::SnowBlock } else { BlockId::Air },
                            );
                        }
                        self.set_world_in_chunk(chunk, ox + dx, base_y + 3, oz + dz, BlockId::SnowBlock);
                    }
                }
                self.set_world_in_chunk(chunk, ox - 1, base_y + 1, oz, BlockId::Furnace);
                self.set_world_in_chunk(chunk, ox + 1, base_y + 1, oz, BlockId::CraftingTable);
            }
            StructureKind::BuriedTreasure => {
                // Chest at exact (cx*16+9, cz*16+9) just beneath beach sand.
                let ty = self.surface_height_at(ox, oz);
                self.set_world_in_chunk(chunk, ox, (ty - 2).max(2), oz, BlockId::Chest);
            }
            StructureKind::DesertPyramid => {
                for dx in -5..=5 {
                    for dz in -5..=5 {
                        self.set_world_in_chunk(chunk, ox + dx, base_y, oz + dz, BlockId::SmoothSandstone);
                        let edge = dx.abs() == 5 || dz.abs() == 5;
                        if edge {
                            for dy in 1..=4 {
                                let b = if dy == 3 && (dx == 0 || dz == 0) {
                                    BlockId::Terracotta
                                } else {
                                    BlockId::CutSandstone
                                };
                                self.set_world_in_chunk(chunk, ox + dx, base_y + dy, oz + dz, b);
                            }
                        }
                    }
                }
                self.set_world_in_chunk(chunk, ox, base_y + 1, oz, BlockId::Chest);
            }
            StructureKind::Shipwreck => {
                for dx in -4..=4 {
                    for dz in -1..=1 {
                        self.set_world_in_chunk(chunk, ox + dx, base_y + 1, oz + dz, BlockId::SprucePlanks);
                        if dz.abs() == 1 {
                            self.set_world_in_chunk(chunk, ox + dx, base_y + 2, oz + dz, BlockId::OakPlanks);
                        }
                    }
                }
                for dy in 2..=6 {
                    self.set_world_in_chunk(chunk, ox, base_y + dy, oz, BlockId::OakLog);
                }
                self.set_world_in_chunk(chunk, ox - 2, base_y + 2, oz, BlockId::Chest);
            }
            _ => {}
        }
    }
}

#[inline]
fn surface_blocks_for(biome: BiomeId, height: i32) -> (BlockId, BlockId) {
    if height < SEA_LEVEL - 1 && biome.is_ocean() {
        return (BlockId::Sand, BlockId::Gravel);
    }
    match biome.0 {
        2 | 17 | 130 | 16 | 26 => (BlockId::Sand, BlockId::Sandstone),
        37 | 38 | 39 | 165 | 166 | 167 => (BlockId::RedSand, BlockId::Terracotta),
        14 | 15 => (BlockId::Mycelium, BlockId::Dirt),
        32 | 33 | 160 | 161 => (BlockId::Podzol, BlockId::Dirt),
        25 => (BlockId::Stone, BlockId::Stone),
        12 | 13 | 140 => (BlockId::SnowBlock, BlockId::Dirt),
        _ if height >= SEA_LEVEL => (BlockId::GrassBlock, BlockId::Dirt),
        _ => (BlockId::Sand, BlockId::Dirt),
    }
}

#[inline]
fn pick_underground_block(wx: i32, y: i32, wz: i32, seed: u64) -> BlockId {
    let h = hash3(wx, y, wz, seed.wrapping_add(4242));
    match h % 128 {
        0..=1 if y <= 16 => BlockId::DiamondOre,
        2..=4 if y <= 32 => BlockId::GoldOre,
        5..=8 if y <= 16 => BlockId::RedstoneOre,
        9..=10 if y <= 32 => BlockId::LapisOre,
        11..=16 if y <= 64 => BlockId::IronOre,
        17..=24 => BlockId::CoalOre,
        25..=29 => BlockId::Granite,
        30..=34 => BlockId::Diorite,
        35..=39 => BlockId::Andesite,
        _ => BlockId::Stone,
    }
}
