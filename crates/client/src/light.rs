//! Starlight-inspired fast skylight & blocklight propagator (`[u8; 2048]` nibble arrays per section).
//!
//! Computes:
//! 1. Vertical skylight column pass from `y = 255` downward (instant O(256 * H)).
//! 2. Bounded BFS flood-fill for skylight spilling horizontally under overhangs/caves.
//! 3. Bounded BFS flood-fill for block light emitters (lava=15, sea lantern=15, torch=14,
//!    crying obsidian=10, furnace=13, campfire=15, magma=3).

use std::collections::VecDeque;

use mc116::blocks::BlockId;
use mc116::terrain::Chunk;

pub const SECTION_COUNT: usize = 16;
pub const CHUNK_HEIGHT: usize = 256;
pub const NIBBLE_BYTES: usize = 2048;

/// Light nibble grid for a full `16 x 256 x 16` chunk column (`[u8; 2048]` per 16x16x16 section).
#[derive(Clone)]
pub struct ChunkLight {
    pub sky: [[u8; NIBBLE_BYTES]; SECTION_COUNT],
    pub block: [[u8; NIBBLE_BYTES]; SECTION_COUNT],
}

impl Default for ChunkLight {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkLight {
    pub fn new() -> Self {
        Self {
            sky: [[0u8; NIBBLE_BYTES]; SECTION_COUNT],
            block: [[0u8; NIBBLE_BYTES]; SECTION_COUNT],
        }
    }

    #[inline]
    pub fn get_sky(&self, x: usize, y: usize, z: usize) -> u8 {
        if x >= 16 || z >= 16 || y >= CHUNK_HEIGHT {
            return 15;
        }
        get_nibble(&self.sky[y >> 4], x, y & 15, z)
    }

    #[inline]
    pub fn set_sky(&mut self, x: usize, y: usize, z: usize, val: u8) {
        if x < 16 && z < 16 && y < CHUNK_HEIGHT {
            set_nibble(&mut self.sky[y >> 4], x, y & 15, z, val);
        }
    }

    #[inline]
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> u8 {
        if x >= 16 || z >= 16 || y >= CHUNK_HEIGHT {
            return 0;
        }
        get_nibble(&self.block[y >> 4], x, y & 15, z)
    }

    #[inline]
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, val: u8) {
        if x < 16 && z < 16 && y < CHUNK_HEIGHT {
            set_nibble(&mut self.block[y >> 4], x, y & 15, z, val);
        }
    }

    pub fn memory_bytes(&self) -> usize {
        SECTION_COUNT * NIBBLE_BYTES * 2
    }
}

#[inline]
pub fn get_nibble(section: &[u8; NIBBLE_BYTES], x: usize, y: usize, z: usize) -> u8 {
    let idx = (y << 8) | (z << 4) | x;
    let byte = section[idx >> 1];
    if (idx & 1) == 0 {
        byte & 0x0F
    } else {
        (byte >> 4) & 0x0F
    }
}

#[inline]
pub fn set_nibble(section: &mut [u8; NIBBLE_BYTES], x: usize, y: usize, z: usize, val: u8) {
    let idx = (y << 8) | (z << 4) | x;
    let v = val.min(15);
    let slot = &mut section[idx >> 1];
    if (idx & 1) == 0 {
        *slot = (*slot & 0xF0) | v;
    } else {
        *slot = (*slot & 0x0F) | (v << 4);
    }
}

/// Light emission level matching Minecraft 1.16.1 emitters.
#[inline]
pub fn block_emission(block: BlockId) -> u8 {
    match block {
        BlockId::Lava | BlockId::SeaLantern | BlockId::Campfire => 15,
        BlockId::Torch => 14,
        BlockId::Furnace | BlockId::BlastFurnace => 13,
        BlockId::CryingObsidian => 10,
        BlockId::MagmaBlock => 3,
        other => other.light_emission(),
    }
}

/// Light opacity (how much a light ray loses passing through this block).
/// Matches Vanilla 1.16.1 `AbstractBlock.getOpacity`: opaque full cube = 15,
/// translucent = 0, water/ice/leaves = 1.
#[inline]
pub fn block_opacity(block: BlockId) -> u8 {
    if block.is_opaque() {
        15
    } else {
        match block {
            BlockId::Water
            | BlockId::Ice
            | BlockId::OakLeaves
            | BlockId::SpruceLeaves
            | BlockId::BirchLeaves
            | BlockId::JungleLeaves
            | BlockId::AcaciaLeaves
            | BlockId::DarkOakLeaves => 1,
            _ => 0,
        }
    }
}

/// Fast chunk lighting pass: vertical skylight column pass + bounded BFS for sky & block light.
/// Writes results back into `chunk` nibble arrays if desired, or returns standalone `ChunkLight`.
pub fn compute_chunk_light(chunk: &Chunk) -> ChunkLight {
    let mut light = ChunkLight::new();
    let mut sky_queue: VecDeque<u32> = VecDeque::with_capacity(1024);
    let mut block_queue: VecDeque<u32> = VecDeque::with_capacity(256);

    // 1. Vertical skylight column pass & block emitter scan.
    for z in 0..16usize {
        for x in 0..16usize {
            let mut sky = 15i32;
            let mut top_solid_hit = false;
            for y in (0..CHUNK_HEIGHT).rev() {
                let b = chunk.get_block(x, y, z);
                let op = block_opacity(b) as i32;

                if op >= 15 {
                    sky = 0;
                    top_solid_hit = true;
                } else if op > 0 {
                    sky = (sky - op).max(0);
                    top_solid_hit = true;
                }

                if sky > 0 {
                    light.set_sky(x, y, z, sky as u8);
                    // Only seed BFS where light may actually spill sideways (near/below surface).
                    if top_solid_hit || y < 120 {
                        sky_queue.push_back(pack_node(x, y, z, sky as u8));
                    }
                }

                let em = block_emission(b);
                if em > 0 {
                    light.set_block(x, y, z, em);
                    block_queue.push_back(pack_node(x, y, z, em));
                }
            }
        }
    }

    // 2. Bounded BFS flood-fill for skylight under overhangs & cave mouths.
    const DIRS: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    let mut sky_steps = 0usize;
    const MAX_SKY_STEPS: usize = 65_536;
    while let Some(node) = sky_queue.pop_front() {
        sky_steps += 1;
        if sky_steps > MAX_SKY_STEPS {
            break;
        }
        let (x, y, z, lvl) = unpack_node(node);
        if lvl <= 1 {
            continue;
        }
        // Only propagate if we haven't already been superseded by a brighter write.
        if light.get_sky(x, y, z) > lvl {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0 || nx >= 16 || nz < 0 || nz >= 16 || ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            let nb = chunk.get_block(ux, uy, uz);
            let op = block_opacity(nb);
            if op >= 15 {
                continue;
            }
            let atten = op.max(1);
            let nlvl = lvl.saturating_sub(atten);
            if nlvl > light.get_sky(ux, uy, uz) {
                light.set_sky(ux, uy, uz, nlvl);
                if nlvl > 1 {
                    sky_queue.push_back(pack_node(ux, uy, uz, nlvl));
                }
            }
        }
    }

    // 3. Bounded BFS flood-fill for block emitters (lava, torches, furnaces, crying obsidian, etc.).
    let mut blk_steps = 0usize;
    const MAX_BLK_STEPS: usize = 32_768;
    while let Some(node) = block_queue.pop_front() {
        blk_steps += 1;
        if blk_steps > MAX_BLK_STEPS {
            break;
        }
        let (x, y, z, lvl) = unpack_node(node);
        if lvl <= 1 {
            continue;
        }
        if light.get_block(x, y, z) > lvl {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0 || nx >= 16 || nz < 0 || nz >= 16 || ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            let nb = chunk.get_block(ux, uy, uz);
            let op = block_opacity(nb);
            if op >= 15 {
                continue;
            }
            let atten = op.max(1);
            let nlvl = lvl.saturating_sub(atten);
            if nlvl > light.get_block(ux, uy, uz) {
                light.set_block(ux, uy, uz, nlvl);
                if nlvl > 1 {
                    block_queue.push_back(pack_node(ux, uy, uz, nlvl));
                }
            }
        }
    }

    light
}

/// Fast path when `mc116::WorldGen::generate_chunk` has already computed vertical skylight:
/// copies `chunk.sections[sy].sky_light` directly (zero redundant vertical pass!) and
/// runs bounded BFS flood-fill only for block emitters (lava, torch, furnace, crying obsidian, etc.).
pub fn compute_block_light_reuse_sky(chunk: &Chunk) -> ChunkLight {
    let mut light = ChunkLight::new();
    let mut block_queue: VecDeque<u32> = VecDeque::with_capacity(128);

    for sy in 0..SECTION_COUNT.min(chunk.sections.len()) {
        let sec = &chunk.sections[sy];
        light.sky[sy].copy_from_slice(&sec.sky_light);
        if sec.is_uniform() {
            let ub = sec.uniform_block().unwrap_or(BlockId::Air);
            let em = block_emission(ub);
            if em > 0 {
                let packed = em | (em << 4);
                light.block[sy] = [packed; NIBBLE_BYTES];
            }
            continue;
        }
        let y0 = sy * 16;
        for ly in 0..16usize {
            let y = y0 + ly;
            for z in 0..16usize {
                for x in 0..16usize {
                    let em = block_emission(sec.get_block(x, ly, z));
                    if em > 0 {
                        light.set_block(x, y, z, em);
                        block_queue.push_back(pack_node(x, y, z, em));
                    }
                }
            }
        }
    }

    const DIRS: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    let mut blk_steps = 0usize;
    const MAX_BLK_STEPS: usize = 32_768;
    while let Some(node) = block_queue.pop_front() {
        blk_steps += 1;
        if blk_steps > MAX_BLK_STEPS {
            break;
        }
        let (x, y, z, lvl) = unpack_node(node);
        if lvl <= 1 || light.get_block(x, y, z) > lvl {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0 || nx >= 16 || nz < 0 || nz >= 16 || ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            let op = block_opacity(chunk.get_block(ux, uy, uz));
            if op >= 15 {
                continue;
            }
            let nlvl = lvl.saturating_sub(op.max(1));
            if nlvl > light.get_block(ux, uy, uz) {
                light.set_block(ux, uy, uz, nlvl);
                if nlvl > 1 {
                    block_queue.push_back(pack_node(ux, uy, uz, nlvl));
                }
            }
        }
    }

    light
}

/// Apply computed `ChunkLight` back into a mutable `mc116::terrain::Chunk`.
pub fn apply_light_to_chunk(chunk: &mut Chunk, light: &ChunkLight) {
    for y in 0..CHUNK_HEIGHT {
        for z in 0..16 {
            for x in 0..16 {
                let s = light.get_sky(x, y, z);
                let b = light.get_block(x, y, z);
                chunk.set_sky_light(x, y, z, s);
                chunk.set_block_light(x, y, z, b);
            }
        }
    }
}

#[inline]
fn pack_node(x: usize, y: usize, z: usize, lvl: u8) -> u32 {
    (x as u32) | ((z as u32) << 4) | ((y as u32) << 8) | ((lvl as u32) << 16)
}

#[inline]
fn unpack_node(v: u32) -> (usize, usize, usize, u8) {
    let x = (v & 0xF) as usize;
    let z = ((v >> 4) & 0xF) as usize;
    let y = ((v >> 8) & 0xFF) as usize;
    let lvl = ((v >> 16) & 0xF) as u8;
    (x, y, z, lvl)
}
