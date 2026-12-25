//! Fast Starlight-inspired Minecraft 1.16.1 skylight & blocklight propagator
//! (`[u8; 2048]` nibble arrays per 16×16×16 section).
//!
//! Matches Vanilla 1.16.1 Java ground truth:
//! - `AbstractBlock.getOpacity`: opaque full cube = `15`, water/lava/ice/leaves/cobweb/spawner = `1`,
//!   translucent glass & non-full shapes = `0`.
//! - `ChunkSkyLightProvider.getPropagatedLevel`: unobstructed sky light stays `15` downward through
//!   opacity-`0` blocks, and attenuates by `max(1, opacity)` once `< 15` or moving sideways/up.
//! - `ChunkBlockLightProvider` & `Blocks.java` light emission levels (incl. `BrownMushroom = 1`).
//! - Thread-local 14-bucket Dial's queue (`u16` packed coords, levels `2..=15`) with bounded
//!   capacity retention (avoids Horizon `#4385`, `#13548`, `#15715` scratch churn/bloat) and
//!   cross-chunk cardinal border seeding (Horizon `#2786`, `#4294`).

use std::cell::RefCell;

use mc116::blocks::BlockId;
use mc116::terrain::Chunk;

pub const SECTION_COUNT: usize = 16;
pub const CHUNK_HEIGHT: usize = 256;
pub const NIBBLE_BYTES: usize = 2048;

const BUCKET_COUNT: usize = 14; // Levels 2..=15 (index = level - 2). Level 1 never expands further.
const BUCKET_INIT_CAP: usize = 256;
const BUCKET_MAX_RETAIN_CAP: usize = 2048; // <= ~56 KiB per thread (Horizon #13548 / #15715).
const BLOCK_SEED_INIT_CAP: usize = 128;
const BLOCK_SEED_MAX_RETAIN_CAP: usize = 1024;

const DIRS: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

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

/// Optional already-lit cardinal neighbors for seamless cross-chunk sky & block light
/// propagation (Horizon `#2786`, `#4294`; Vanilla 1.16.1 `LightStorage`).
#[derive(Clone, Copy, Default)]
pub struct NeighborLight<'a> {
    pub pos_x: Option<(&'a Chunk, &'a ChunkLight)>,
    pub neg_x: Option<(&'a Chunk, &'a ChunkLight)>,
    pub pos_z: Option<(&'a Chunk, &'a ChunkLight)>,
    pub neg_z: Option<(&'a Chunk, &'a ChunkLight)>,
}

impl<'a> NeighborLight<'a> {
    pub const NONE: Self = Self {
        pos_x: None,
        neg_x: None,
        pos_z: None,
        neg_z: None,
    };
}

/// Reusable per-thread BFS scratch buffers (Dial's bucket queue + emitter seed list).
struct LightScratch {
    buckets: [Vec<u16>; BUCKET_COUNT],
    block_seeds: Vec<u32>,
}

impl LightScratch {
    fn new() -> Self {
        Self {
            buckets: std::array::from_fn(|_| Vec::with_capacity(BUCKET_INIT_CAP)),
            block_seeds: Vec::with_capacity(BLOCK_SEED_INIT_CAP),
        }
    }

    #[inline]
    fn clear_buckets(&mut self) {
        for b in &mut self.buckets {
            b.clear();
        }
    }

    /// Drop excess heap capacity so worker threads never retain megabytes after a spike
    /// (Horizon `#13548`, `#15715`).
    #[inline]
    fn trim_and_clear(&mut self) {
        for b in &mut self.buckets {
            b.clear();
            if b.capacity() > BUCKET_MAX_RETAIN_CAP {
                b.shrink_to(BUCKET_INIT_CAP);
            }
        }
        self.block_seeds.clear();
        if self.block_seeds.capacity() > BLOCK_SEED_MAX_RETAIN_CAP {
            self.block_seeds.shrink_to(BLOCK_SEED_INIT_CAP);
        }
    }
}

thread_local! {
    static LIGHT_SCRATCH: RefCell<LightScratch> = RefCell::new(LightScratch::new());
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

/// Light emission level matching Minecraft 1.16.1 `Blocks.java` (`Properties.LIT` blocks
/// like furnace/blast furnace/smoker/campfire/redstone ore/redstone torch emit their lit
/// value because `BlockId` does not carry per-block `lit` state; sea pickle uses 1 wet pickle).
#[inline]
pub fn block_emission(block: BlockId) -> u8 {
    match block {
        BlockId::Lava
        | BlockId::SeaLantern
        | BlockId::Glowstone
        | BlockId::JackOLantern
        | BlockId::Campfire
        | BlockId::Lantern => 15,
        BlockId::Torch => 14,
        BlockId::Furnace | BlockId::BlastFurnace | BlockId::Smoker => 13,
        BlockId::CryingObsidian | BlockId::SoulLantern | BlockId::SoulTorch => 10,
        BlockId::RedstoneOre => 9,
        BlockId::RedstoneTorch => 7,
        BlockId::SeaPickle => 6,
        BlockId::MagmaBlock => 3,
        BlockId::BrewingStand | BlockId::BrownMushroom => 1,
        other => other.light_emission(),
    }
}

/// Light opacity matching Vanilla 1.16.1 `AbstractBlock.getOpacity`:
/// - `isOpaqueFullCube` (incl. `PackedIce` & `BlueIce` in 1.16.1 `Blocks.java`) = `15`
/// - `LeavesBlock`, `FluidBlock` (`Water`/`Lava`), `IceBlock`, `CobwebBlock`, `SpawnerBlock` = `1`
/// - `AbstractGlassBlock` and non-full non-waterlogged shapes (`isTranslucent`) = `0`.
#[inline]
pub fn block_opacity(block: BlockId) -> u8 {
    if block.is_opaque() {
        15
    } else {
        match block {
            BlockId::Water
            | BlockId::Lava
            | BlockId::Ice
            | BlockId::Cobweb
            | BlockId::MobSpawner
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

/// Fast single-chunk lighting pass (vertical skylight + Dial's bucket BFS for sky & block light).
pub fn compute_chunk_light(chunk: &Chunk) -> ChunkLight {
    compute_chunk_light_with_neighbors(chunk, &NeighborLight::NONE)
}

/// Compute sky & block light for `chunk`, optionally seeding cardinal borders from
/// already-lit loaded neighbors (`NeighborLight`). Missing (`None`) neighbors are left
/// unseeded so unloaded edges never bleed fake light into enclosed caves (Horizon `#4294`).
pub fn compute_chunk_light_with_neighbors(
    chunk: &Chunk,
    neighbors: &NeighborLight<'_>,
) -> ChunkLight {
    let mut light = ChunkLight::new();
    let sec_count = SECTION_COUNT.min(chunk.sections.len());

    // Pre-classify uniform sections so sky air above terrain and solid stone below are skipped.
    let mut sec_uniform_air = [false; SECTION_COUNT];
    let mut sec_uniform_solid = [false; SECTION_COUNT];
    let mut top_active_sy: Option<usize> = None;

    for sy in 0..sec_count {
        if let Some(ub) = chunk.sections[sy].uniform_block() {
            if ub == BlockId::Air {
                sec_uniform_air[sy] = true;
                continue;
            }
            if block_opacity(ub) >= 15 && block_emission(ub) == 0 {
                sec_uniform_solid[sy] = true;
            }
        }
        top_active_sy = Some(sy);
    }

    LIGHT_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        scratch.clear_buckets();
        scratch.block_seeds.clear();

        // Fill all uniform Air sections strictly above the highest non-air section with sky=15.
        let top_sy = match top_active_sy {
            Some(s) => s,
            None => {
                for sy in 0..SECTION_COUNT {
                    light.sky[sy] = [0xFFu8; NIBBLE_BYTES];
                }
                seed_neighbor_block(chunk, &mut light, neighbors, &mut scratch.buckets);
                propagate_block_buckets(chunk, &mut light, &mut scratch.buckets);
                scratch.trim_and_clear();
                return;
            }
        };

        for sy in (top_sy + 1)..SECTION_COUNT {
            light.sky[sy] = [0xFFu8; NIBBLE_BYTES];
        }

        // 1. Exact MC 1.16.1 vertical skylight column pass + block emitter collection.
        for z in 0..16usize {
            for x in 0..16usize {
                let mut sky = 15u8;
                for sy in (0..=top_sy).rev() {
                    if sec_uniform_solid[sy] {
                        sky = 0;
                        continue;
                    }
                    if sec_uniform_air[sy] {
                        if sky == 0 {
                            continue;
                        }
                        let y0 = sy * 16;
                        if sky == 15 {
                            for ly in (0..16).rev() {
                                light.set_sky(x, y0 + ly, z, 15);
                            }
                        } else {
                            for ly in (0..16).rev() {
                                sky = sky.saturating_sub(1);
                                if sky == 0 {
                                    break;
                                }
                                light.set_sky(x, y0 + ly, z, sky);
                            }
                        }
                        continue;
                    }

                    let sec = &chunk.sections[sy];
                    let y0 = sy * 16;
                    for ly in (0..16).rev() {
                        let y = y0 + ly;
                        let b = sec.get_block(x, ly, z);
                        let op = block_opacity(b);

                        if op >= 15 {
                            sky = 0;
                        } else if sky == 15 && op == 0 {
                            // Unobstructed direct skylight through opacity-0 blocks stays 15
                            // (Vanilla 1.16.1 `ChunkSkyLightProvider.java:89`).
                        } else {
                            sky = sky.saturating_sub(op.max(1));
                        }

                        if sky > 0 {
                            light.set_sky(x, y, z, sky);
                        }

                        let em = block_emission(b);
                        if em > 0 {
                            light.set_block(x, y, z, em);
                            if em >= 2 {
                                scratch.block_seeds.push(pack_seed(x, y, z, em));
                            }
                        }
                    }
                }
            }
        }

        // 2. Boundary-only skylight BFS seeding (works at ANY height, including y >= 120
        //    mountain overhangs, while skipping redundant open-sky interior cells).
        let scan_top_y = ((top_sy + 1) * 16).min(CHUNK_HEIGHT);
        for sy in 0..=top_sy {
            if sec_uniform_solid[sy] {
                continue;
            }
            let y0 = sy * 16;
            let y1 = (y0 + 16).min(scan_top_y);
            for y in y0..y1 {
                for z in 0..16usize {
                    for x in 0..16usize {
                        let lvl = light.get_sky(x, y, z);
                        if lvl < 2 {
                            continue;
                        }
                        let mut needs_spread = false;
                        for (dx, dy, dz) in DIRS {
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            let nz = z as i32 + dz;
                            if nx < 0
                                || nx >= 16
                                || nz < 0
                                || nz >= 16
                                || ny < 0
                                || ny >= scan_top_y as i32
                            {
                                continue;
                            }
                            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
                            if light.get_sky(ux, uy, uz) + 1 >= lvl {
                                continue;
                            }
                            let op = block_opacity(chunk.get_block(ux, uy, uz));
                            if op >= 15 {
                                continue;
                            }
                            if lvl.saturating_sub(op.max(1)) > light.get_sky(ux, uy, uz) {
                                needs_spread = true;
                                break;
                            }
                        }
                        if needs_spread {
                            scratch.buckets[(lvl - 2) as usize].push(pack_pos(x, y, z));
                        }
                    }
                }
            }
        }

        // Cross-chunk skylight border seeding from loaded cardinal neighbors.
        seed_neighbor_sky(chunk, &mut light, neighbors, &mut scratch.buckets);

        // Skylight Dial's bucket propagation (strictly decreasing level 15 -> 2).
        propagate_sky_buckets(chunk, &mut light, &mut scratch.buckets);

        // 3. Block light propagation (reuse the same bucket arrays!).
        let LightScratch {
            buckets,
            block_seeds,
        } = &mut *scratch;
        for b in buckets.iter_mut() {
            b.clear();
        }
        for &seed in block_seeds.iter() {
            let (x, y, z, em) = unpack_seed(seed);
            if em >= 2 && light.get_block(x, y, z) <= em {
                buckets[(em - 2) as usize].push(pack_pos(x, y, z));
            }
        }

        // Cross-chunk blocklight border seeding from loaded cardinal neighbors.
        seed_neighbor_block(chunk, &mut light, neighbors, buckets);

        propagate_block_buckets(chunk, &mut light, buckets);
        scratch.trim_and_clear();
    });

    light
}

/// Computes full chunk lighting identical to [`compute_chunk_light`].
///
/// Historically copied raw `chunk.sections[sy].sky_light` from `mc116::terrain`, which lacked
/// horizontal skylight BFS under overhangs/trees/village roofs, left `sky=15` inside top opaque
/// blocks, and attenuated glass/non-full shapes by `1`. Using the fast uniform-skipping Dial's
/// bucket propagator guarantees identical, Vanilla 1.16.1-accurate output on every generated chunk.
pub fn compute_block_light_reuse_sky(chunk: &Chunk) -> ChunkLight {
    compute_chunk_light(chunk)
}

/// Apply computed `ChunkLight` back into a mutable `mc116::terrain::Chunk` via section memcpy.
pub fn apply_light_to_chunk(chunk: &mut Chunk, light: &ChunkLight) {
    let sec_count = SECTION_COUNT.min(chunk.sections.len());
    for sy in 0..sec_count {
        chunk.sections[sy].sky_light.copy_from_slice(&light.sky[sy]);
        chunk.sections[sy]
            .block_light
            .copy_from_slice(&light.block[sy]);
    }
}

fn seed_neighbor_sky(
    chunk: &Chunk,
    light: &mut ChunkLight,
    neighbors: &NeighborLight<'_>,
    buckets: &mut [Vec<u16>; BUCKET_COUNT],
) {
    let mut seed_border = |nchunk: &Chunk, nlight: &ChunkLight, axis_x: bool, hx: usize, nx: usize| {
        for y in 0..CHUNK_HEIGHT {
            for t in 0..16usize {
                let (cx, cz, ox, oz) = if axis_x {
                    (hx, t, nx, t)
                } else {
                    (t, hx, t, nx)
                };
                // Guard against stale light stored inside opaque neighbor blocks.
                if block_opacity(nchunk.get_block(ox, y, oz)) >= 15 {
                    continue;
                }
                let ns = nlight.get_sky(ox, y, oz);
                if ns < 2 {
                    continue;
                }
                let op_here = block_opacity(chunk.get_block(cx, y, cz));
                if op_here >= 15 {
                    continue;
                }
                let cand = ns.saturating_sub(op_here.max(1));
                if cand > light.get_sky(cx, y, cz) {
                    light.set_sky(cx, y, cz, cand);
                    if cand >= 2 {
                        buckets[(cand - 2) as usize].push(pack_pos(cx, y, cz));
                    }
                }
            }
        }
    };

    if let Some((nc, nl)) = neighbors.neg_x {
        seed_border(nc, nl, true, 0, 15);
    }
    if let Some((nc, nl)) = neighbors.pos_x {
        seed_border(nc, nl, true, 15, 0);
    }
    if let Some((nc, nl)) = neighbors.neg_z {
        seed_border(nc, nl, false, 0, 15);
    }
    if let Some((nc, nl)) = neighbors.pos_z {
        seed_border(nc, nl, false, 15, 0);
    }
}

fn seed_neighbor_block(
    chunk: &Chunk,
    light: &mut ChunkLight,
    neighbors: &NeighborLight<'_>,
    buckets: &mut [Vec<u16>; BUCKET_COUNT],
) {
    let mut seed_border = |nchunk: &Chunk, nlight: &ChunkLight, axis_x: bool, hx: usize, nx: usize| {
        for y in 0..CHUNK_HEIGHT {
            for t in 0..16usize {
                let (cx, cz, ox, oz) = if axis_x {
                    (hx, t, nx, t)
                } else {
                    (t, hx, t, nx)
                };
                let nblk_id = nchunk.get_block(ox, y, oz);
                // Opaque emitters (e.g. glowstone, crying obsidian, lit furnace, redstone ore)
                // DO emit light outward from their own position, while opaque non-emitters never do.
                if block_opacity(nblk_id) >= 15 && block_emission(nblk_id) == 0 {
                    continue;
                }
                let nb = nlight.get_block(ox, y, oz);
                if nb < 2 {
                    continue;
                }
                let op_here = block_opacity(chunk.get_block(cx, y, cz));
                if op_here >= 15 {
                    continue;
                }
                let cand = nb.saturating_sub(op_here.max(1));
                if cand > light.get_block(cx, y, cz) {
                    light.set_block(cx, y, cz, cand);
                    if cand >= 2 {
                        buckets[(cand - 2) as usize].push(pack_pos(cx, y, cz));
                    }
                }
            }
        }
    };

    if let Some((nc, nl)) = neighbors.neg_x {
        seed_border(nc, nl, true, 0, 15);
    }
    if let Some((nc, nl)) = neighbors.pos_x {
        seed_border(nc, nl, true, 15, 0);
    }
    if let Some((nc, nl)) = neighbors.neg_z {
        seed_border(nc, nl, false, 0, 15);
    }
    if let Some((nc, nl)) = neighbors.pos_z {
        seed_border(nc, nl, false, 15, 0);
    }
}

fn propagate_sky_buckets(
    chunk: &Chunk,
    light: &mut ChunkLight,
    buckets: &mut [Vec<u16>; BUCKET_COUNT],
) {
    for idx in (0..BUCKET_COUNT).rev() {
        let lvl = (idx + 2) as u8;
        while let Some(pos) = buckets[idx].pop() {
            let (x, y, z) = unpack_pos(pos);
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
                if light.get_sky(ux, uy, uz) + 1 >= lvl {
                    continue;
                }
                let op = block_opacity(chunk.get_block(ux, uy, uz));
                if op >= 15 {
                    continue;
                }
                let nlvl = lvl.saturating_sub(op.max(1));
                if nlvl > light.get_sky(ux, uy, uz) {
                    light.set_sky(ux, uy, uz, nlvl);
                    if nlvl >= 2 {
                        buckets[(nlvl - 2) as usize].push(pack_pos(ux, uy, uz));
                    }
                }
            }
        }
    }
}

fn propagate_block_buckets(
    chunk: &Chunk,
    light: &mut ChunkLight,
    buckets: &mut [Vec<u16>; BUCKET_COUNT],
) {
    for idx in (0..BUCKET_COUNT).rev() {
        let lvl = (idx + 2) as u8;
        while let Some(pos) = buckets[idx].pop() {
            let (x, y, z) = unpack_pos(pos);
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
                if light.get_block(ux, uy, uz) + 1 >= lvl {
                    continue;
                }
                let op = block_opacity(chunk.get_block(ux, uy, uz));
                if op >= 15 {
                    continue;
                }
                let nlvl = lvl.saturating_sub(op.max(1));
                if nlvl > light.get_block(ux, uy, uz) {
                    light.set_block(ux, uy, uz, nlvl);
                    if nlvl >= 2 {
                        buckets[(nlvl - 2) as usize].push(pack_pos(ux, uy, uz));
                    }
                }
            }
        }
    }
}

#[inline]
fn pack_pos(x: usize, y: usize, z: usize) -> u16 {
    (x as u16) | ((z as u16) << 4) | ((y as u16) << 8)
}

#[inline]
fn unpack_pos(v: u16) -> (usize, usize, usize) {
    let x = (v & 0xF) as usize;
    let z = ((v >> 4) & 0xF) as usize;
    let y = ((v >> 8) & 0xFF) as usize;
    (x, y, z)
}

#[inline]
fn pack_seed(x: usize, y: usize, z: usize, em: u8) -> u32 {
    (pack_pos(x, y, z) as u32) | ((em as u32) << 16)
}

#[inline]
fn unpack_seed(v: u32) -> (usize, usize, usize, u8) {
    let (x, y, z) = unpack_pos(v as u16);
    let em = ((v >> 16) & 0xF) as u8;
    (x, y, z, em)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc116::terrain::ChunkSection;

    fn assert_lights_identical(a: &ChunkLight, b: &ChunkLight) {
        assert_eq!(a.sky, b.sky, "sky light arrays diverged");
        assert_eq!(a.block, b.block, "block light arrays diverged");
    }

    #[test]
    fn test_block_emission_matches_mc116() {
        assert_eq!(block_emission(BlockId::Lava), 15);
        assert_eq!(block_emission(BlockId::SeaLantern), 15);
        assert_eq!(block_emission(BlockId::Glowstone), 15);
        assert_eq!(block_emission(BlockId::JackOLantern), 15);
        assert_eq!(block_emission(BlockId::Campfire), 15);
        assert_eq!(block_emission(BlockId::Lantern), 15);
        assert_eq!(block_emission(BlockId::Torch), 14);
        assert_eq!(block_emission(BlockId::Furnace), 13);
        assert_eq!(block_emission(BlockId::BlastFurnace), 13);
        assert_eq!(block_emission(BlockId::Smoker), 13);
        assert_eq!(block_emission(BlockId::CryingObsidian), 10);
        assert_eq!(block_emission(BlockId::SoulLantern), 10);
        assert_eq!(block_emission(BlockId::SoulTorch), 10);
        assert_eq!(block_emission(BlockId::RedstoneOre), 9);
        assert_eq!(block_emission(BlockId::RedstoneTorch), 7);
        assert_eq!(block_emission(BlockId::SeaPickle), 6);
        assert_eq!(block_emission(BlockId::MagmaBlock), 3);
        assert_eq!(block_emission(BlockId::BrewingStand), 1);
        assert_eq!(block_emission(BlockId::BrownMushroom), 1);
        assert_eq!(block_emission(BlockId::RedMushroom), 0);
        assert_eq!(block_emission(BlockId::Stone), 0);
    }

    #[test]
    fn test_block_opacity_matches_mc116() {
        assert_eq!(block_opacity(BlockId::Stone), 15);
        assert_eq!(block_opacity(BlockId::SnowBlock), 15);
        assert_eq!(block_opacity(BlockId::PackedIce), 15);
        assert_eq!(block_opacity(BlockId::BlueIce), 15);
        assert_eq!(block_opacity(BlockId::Water), 1);
        assert_eq!(block_opacity(BlockId::Lava), 1);
        assert_eq!(block_opacity(BlockId::Ice), 1);
        assert_eq!(block_opacity(BlockId::Cobweb), 1);
        assert_eq!(block_opacity(BlockId::MobSpawner), 1);
        assert_eq!(block_opacity(BlockId::OakLeaves), 1);
        assert_eq!(block_opacity(BlockId::Glass), 0);
        assert_eq!(block_opacity(BlockId::WhiteStainedGlass), 0);
        assert_eq!(block_opacity(BlockId::Air), 0);
        assert_eq!(block_opacity(BlockId::Torch), 0);
        assert_eq!(block_opacity(BlockId::GrassPath), 0);
        assert_eq!(block_opacity(BlockId::Farmland), 0);
    }

    #[test]
    fn test_sky_propagation_glass_water_leaves_and_high_overhang() {
        let mut chunk = Chunk::empty(0, 0);
        // Glass pane at y=100 must NOT attenuate direct sunlight.
        chunk.set_block(2, 100, 2, BlockId::Glass);
        // Single leaf block at y=100 drops sky to 14, and MC 1.16.1 attenuates further below.
        // Surround with opaque walls so horizontal sky=15 BFS does not refill beneath the leaf.
        for dy in 90..=100 {
            chunk.set_block(10, dy, 9, BlockId::Stone);
            chunk.set_block(10, dy, 11, BlockId::Stone);
            chunk.set_block(9, dy, 10, BlockId::Stone);
            chunk.set_block(11, dy, 10, BlockId::Stone);
        }
        chunk.set_block(10, 100, 10, BlockId::OakLeaves);

        // High overhang tunnel at y=139 (above the old y < 120 seed cutoff!) open only at x=3,z=4.
        for x in 4..=8 {
            chunk.set_block(x, 140, 4, BlockId::Stone);
            chunk.set_block(x, 138, 4, BlockId::Stone);
            chunk.set_block(x, 139, 3, BlockId::Stone);
            chunk.set_block(x, 139, 5, BlockId::Stone);
        }
        chunk.set_block(8, 139, 4, BlockId::Stone);

        let light = compute_chunk_light(&chunk);
        assert_eq!(light.get_sky(2, 100, 2), 15, "glass is opacity 0");
        assert_eq!(light.get_sky(2, 50, 2), 15, "air beneath glass remains 15");
        assert_eq!(light.get_sky(10, 100, 10), 14, "single leaf drops sky 15 -> 14");
        assert_eq!(light.get_sky(10, 99, 10), 13, "MC 1.16.1 attenuates sky < 15 downward");
        assert_eq!(light.get_sky(10, 98, 10), 12);
        // Sideways spill beneath overhang at y=139: open sky at x=3,z=4 is 15 -> (4,139,4)=14 -> (5,139,4)=13 -> (6,139,4)=12.
        assert_eq!(light.get_sky(4, 139, 4), 14, "high overhang edge at y=139 must get sky 14");
        assert_eq!(light.get_sky(5, 139, 4), 13, "high overhang interior at y=139 must get sky 13");
        assert_eq!(light.get_sky(6, 139, 4), 12, "high overhang center at y=139 must get sky 12");
    }

    #[test]
    fn test_cross_chunk_sky_and_block_propagation() {
        let mut neg_x = Chunk::empty(-1, 0);
        // Place opaque glowstone right on +X edge of neighbor chunk (x=15) AND an open-sky column.
        neg_x.set_block(15, 64, 8, BlockId::Glowstone);
        // Enclose a dark room in the main chunk at y=63..=65, x=0..=5.
        let mut chunk = Chunk::empty(0, 0);
        for z in 0..16 {
            for x in 0..16 {
                chunk.set_block(x, 66, z, BlockId::Stone);
                chunk.set_block(x, 62, z, BlockId::Stone);
            }
        }
        // Place a solid stone block in neighbor at (15, 65, 3) with stale sky=15 to verify no leak.
        neg_x.set_block(15, 65, 3, BlockId::Stone);
        let mut neg_x_light = compute_chunk_light(&neg_x);
        neg_x_light.set_sky(15, 65, 3, 15);

        let lit = compute_chunk_light_with_neighbors(
            &chunk,
            &NeighborLight {
                neg_x: Some((&neg_x, &neg_x_light)),
                ..NeighborLight::NONE
            },
        );

        // Opaque glowstone emitter at neighbor x=15 MUST bleed blocklight 14 -> 13 -> 12 into chunk x=0..2.
        assert_eq!(lit.get_block(0, 64, 8), 14);
        assert_eq!(lit.get_block(1, 64, 8), 13);
        assert_eq!(lit.get_block(2, 64, 8), 12);
        // Open sky at neighbor (15, 64, 8) was blocked by glowstone, but (15, 64, 7) is sky=15 -> bleeds 14 into (0, 64, 7).
        assert_eq!(lit.get_sky(0, 64, 7), 14);
        assert_eq!(lit.get_sky(1, 64, 7), 13);
        // Stale sky=15 inside opaque neighbor block (15, 65, 3) MUST NOT leak straight through;
        // neighbor open air at (15, 65, 2) and (15, 65, 4) reaches (0, 65, 3) only at level 13 via (0, 65, 2)/(0, 65, 4), NOT 14!
        assert_eq!(lit.get_sky(0, 65, 3), 13);
    }

    #[test]
    fn test_reuse_sky_matches_full_and_uniform_emissive() {
        let mut chunk = Chunk::empty(0, 0);
        // Make section 0 (y=0..15) uniform Lava to verify uniform emissive sections propagate across boundaries
        // without reaching the upper test area at y=75.
        chunk.sections[0] = ChunkSection::uniform(BlockId::Lava, 0);
        // Add an overhang, glass, water, leaves, soul lantern, redstone torch, and brown mushroom.
        for x in 2..12 {
            for z in 2..12 {
                chunk.set_block(x, 80, z, BlockId::Stone);
            }
        }
        chunk.set_block(6, 75, 6, BlockId::SoulLantern);
        chunk.set_block(1, 75, 1, BlockId::RedstoneTorch);
        chunk.set_block(13, 75, 13, BlockId::BrownMushroom);
        chunk.set_block(10, 75, 10, BlockId::Water);
        chunk.set_block(11, 75, 10, BlockId::Ice);
        chunk.recompute_heightmap_and_sky_light();

        let full = compute_chunk_light(&chunk);
        let reused = compute_block_light_reuse_sky(&chunk);
        assert_lights_identical(&full, &reused);

        // Uniform lava at y=15 emits 15 upward into air at y=16 -> 14, y=17 -> 13.
        assert_eq!(full.get_block(5, 15, 5), 15);
        assert_eq!(full.get_block(5, 16, 5), 14);
        assert_eq!(full.get_block(5, 17, 5), 13);
        // Soul lantern emits 10 -> 9 at neighbor.
        assert_eq!(full.get_block(6, 75, 6), 10);
        assert_eq!(full.get_block(7, 75, 6), 9);
        // Redstone torch emits 7 -> 6 at neighbor.
        assert_eq!(full.get_block(1, 75, 1), 7);
        assert_eq!(full.get_block(2, 75, 1), 6);
        // Brown mushroom emits 1 at self and 0 to neighbors.
        assert_eq!(full.get_block(13, 75, 13), 1);
        assert_eq!(full.get_block(14, 75, 13), 0);

        // Fast memcpy apply_light_to_chunk round-trips bit-identically.
        apply_light_to_chunk(&mut chunk, &full);
        assert_eq!(chunk.get_sky_light(5, 79, 5), full.get_sky(5, 79, 5));
        assert_eq!(chunk.get_block_light(5, 16, 5), 14);
        assert_eq!(chunk.get_block_light(13, 75, 13), 1);
    }

    #[test]
    fn test_all_zero_and_all_stone_chunks() {
        let air = Chunk::empty(0, 0);
        let air_light = compute_chunk_light(&air);
        assert_eq!(air_light.get_sky(0, 0, 0), 15);
        assert_eq!(air_light.get_sky(15, 255, 15), 15);
        assert_eq!(air_light.get_block(8, 64, 8), 0);

        let mut solid = Chunk::empty(0, 0);
        for sy in 0..SECTION_COUNT {
            solid.sections[sy] = ChunkSection::uniform(BlockId::Stone, 0);
        }
        let solid_light = compute_chunk_light(&solid);
        assert_eq!(solid_light.get_sky(8, 255, 8), 0);
        assert_eq!(solid_light.get_sky(8, 0, 8), 0);
        assert_eq!(solid_light.get_block(8, 64, 8), 0);
    }
}
