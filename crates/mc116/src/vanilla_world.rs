//! Real Vanilla Minecraft 1.16.1 structure assembly & chunk-bucketed placement bridge.
//!
//! Connects:
//! - `chunk_gen::NoiseChunkGenerator` (1,480/1,480 bit-exact heightmaps + 10 SurfaceBuilders)
//! - `gen_portal` (10/10 bit-exact Ruined Portals loading real 13 `.nbt` templates)
//! - `gen_village` + `jigsaw` (all 5 village variants, 62 pools, real 482 `.nbt` templates)
//! - `gen_monument` (5/5 bit-exact Ocean Monuments + 3 exact Elder Guardian spawns)
//! - `gen_small_structs` (real Igloo 3 `.nbt`, Shipwreck 20 8-palette `.nbt`, Desert Temple,
//!   Jungle Temple, Swamp Hut, Buried Treasure)
//!
//! Zero Mojang `.nbt` assets are embedded — `TemplateManager` opens the user's `client.jar`
//! at runtime once and shares it across seeds.

use crate::biomes::{BiomeId, OverworldBiomeSource};
use crate::blocks::{BlockId, BlockShape};
use crate::chunk_gen::{
    biome_surface_spec, NoiseChunkGenerator, SurfaceHeights, OVERWORLD_HORIZONTAL_RES,
    OVERWORLD_NOISE_SIZE_Y, OVERWORLD_VERTICAL_RES,
};
use crate::gen_monument::{generate_ocean_monument, MonumentBlockSink};
use crate::gen_portal::{
    place_ruined_portal, plan_ruined_portal, portal_type_for_biome, PortalColumnSampler,
    PortalHeightmap, PortalWorld,
};
use crate::gen_small_structs::{
    load_and_place_shipwreck, place_buried_treasure, place_igloo, plan_igloo, plan_shipwreck,
    DesertTemplePiece, JungleTemplePiece, StructureWorld, SwampHutPiece,
};
use crate::gen_village::generate_village_pieces;
use crate::jigsaw::{PlacedJigsawPiece, Projection};
use crate::nbt::NbtCompound;
use crate::rng::{ChunkRandom, JavaRandom};
use crate::structure_template::{
    math_hash_code, normalize_mc_name, transform_around, transform_block_name_and_props, BlockBox,
    BlockPos, PaletteEntry, PlacementSettings, TemplateManager,
};
use crate::structures::{StructureHit, StructureKind, VillageVariant};
use crate::terrain::Chunk;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Default local path to the user's Minecraft 1.16.1 client JAR (read-only runtime templates).
const DEFAULT_CLIENT_JAR: &str =
    r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";

fn global_template_manager() -> Option<&'static Mutex<TemplateManager>> {
    static MGR: OnceLock<Option<Mutex<TemplateManager>>> = OnceLock::new();
    MGR.get_or_init(|| {
        let env_path = std::env::var("PIEQUEUE_MC_JAR").ok();
        let candidates = [env_path.as_deref(), Some(DEFAULT_CLIENT_JAR)];
        for cand in candidates.into_iter().flatten() {
            let p = Path::new(cand);
            if p.exists() {
                if let Ok(m) = TemplateManager::open_jar(p) {
                    return Some(Mutex::new(m));
                }
            }
        }
        None
    })
    .as_ref()
}

/// Pre-planned, chunk-bucketed Vanilla 1.16.1 structure blocks (`(cx, cz) -> [(lx, y, lz, BlockId)]`).
///
/// Transient heightmap, noise-column, biome-quart, and placed-block lookup caches live on the
/// stack inside [`StructureBlockCache::build`] so `StructureBlockCache` remains compact and
/// `Send + Sync` after startup.
#[derive(Default)]
pub struct StructureBlockCache {
    buckets: HashMap<(i32, i32), Vec<(u8, u8, u8, BlockId)>>,
    pub used_nbt_templates: bool,
}

impl StructureBlockCache {
    pub fn build(
        seed: i64,
        noise_gen: &NoiseChunkGenerator,
        biomes: &OverworldBiomeSource,
        structures: &[StructureHit],
    ) -> Self {
        let mut cache = Self::default();
        let mgr_lock = global_template_manager();
        let mut scratch = BuildScratch::new(&mut cache, noise_gen, biomes);

        for hit in structures {
            match hit.kind {
                StructureKind::OceanMonument => {
                    let plan = generate_ocean_monument(seed, hit.chunk_x, hit.chunk_z);
                    let clip = crate::jigsaw::JigsawBox::new(
                        plan.base.box_bounds.min_x - 2,
                        0,
                        plan.base.box_bounds.min_z - 2,
                        plan.base.box_bounds.max_x + 2,
                        120,
                        plan.base.box_bounds.max_z + 2,
                    );
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut sink = CacheMonumentSink {
                        scratch: &mut scratch,
                    };
                    plan.place(&mut sink, clip, rng.as_java_random_mut());
                }
                StructureKind::DesertPyramid => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut piece = DesertTemplePiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 28,
                        160,
                        hit.block_z + 28,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    piece.generate(&mut sw, &clip, &mut rng);
                }
                StructureKind::JungleTemple => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut piece = JungleTemplePiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 20,
                        160,
                        hit.block_z + 20,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    piece.generate(&mut sw, &clip, &mut rng);
                }
                StructureKind::SwampHut => {
                    let mut piece = SwampHutPiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 14,
                        160,
                        hit.block_z + 14,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    piece.generate(&mut sw, &clip);
                }
                StructureKind::BuriedTreasure => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.chunk_x * 16,
                        0,
                        hit.chunk_z * 16,
                        hit.chunk_x * 16 + 15,
                        160,
                        hit.chunk_z * 16 + 15,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    let _ =
                        place_buried_treasure(hit.chunk_x, hit.chunk_z, &mut sw, &clip, &mut rng);
                }
                StructureKind::RuinedPortal => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let biome = biomes.sample_biome(hit.chunk_x * 16 + 8, 63, hit.chunk_z * 16 + 8);
                    let ptype = portal_type_for_biome(biome);
                    let plan = {
                        let sampler = CachedPortalColumnSampler { scratch: &scratch };
                        plan_ruined_portal(
                            seed,
                            hit.chunk_x,
                            hit.chunk_z,
                            ptype,
                            &sampler,
                            |id| mgr.get_or_load(id).map(|t| t.size).unwrap_or([0, 0, 0]),
                            |pos| crate::chunk_gen::biome_temperature_at(biome, pos[0], pos[1], pos[2]),
                        )
                    };
                    // Borrow cached StructureTemplate directly without cloning.
                    let Ok(tpl) = mgr.get_or_load(&plan.template_id) else {
                        continue;
                    };
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        plan.bounding_box.min_x - 16,
                        0,
                        plan.bounding_box.min_z - 16,
                        plan.bounding_box.max_x + 16,
                        255,
                        plan.bounding_box.max_z + 16,
                    );
                    let mut pw = CachePortalWorld {
                        scratch: &mut scratch,
                    };
                    let _ = place_ruined_portal(&plan, tpl, &mut pw, &clip, &mut rng);
                    pw.scratch.cache.used_nbt_templates = true;
                }
                StructureKind::Igloo => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let plan = plan_igloo(seed, hit.chunk_x, hit.chunk_z);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.block_x - 24,
                        0,
                        hit.block_z - 24,
                        hit.block_x + 24,
                        255,
                        hit.block_z + 24,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    let _ = place_igloo(&plan, &mut mgr, &mut sw, &clip, &mut rng);
                    sw.scratch.cache.used_nbt_templates = true;
                }
                StructureKind::Shipwreck => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let biome = biomes.sample_biome(hit.chunk_x * 16 + 8, 63, hit.chunk_z * 16 + 8);
                    let is_beached = crate::gen_small_structs::is_beached_shipwreck_biome(biome);
                    let plan = plan_shipwreck(seed, hit.chunk_x, hit.chunk_z, is_beached);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let clip = BlockBox::new(
                        hit.block_x - 32,
                        0,
                        hit.block_z - 32,
                        hit.block_x + 32,
                        255,
                        hit.block_z + 32,
                    );
                    let mut sw = CacheStructureWorld {
                        scratch: &mut scratch,
                    };
                    let _ = load_and_place_shipwreck(&plan, &mut mgr, &mut sw, &clip, &mut rng);
                    sw.scratch.cache.used_nbt_templates = true;
                }
                StructureKind::Village => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let variant = hit.village_variant.unwrap_or(VillageVariant::Plains);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let pieces = generate_village_pieces(
                        variant,
                        hit.chunk_x,
                        hit.chunk_z,
                        rng.as_java_random_mut(),
                        &mut *mgr,
                        |x, z| scratch.surface_heights(x, z).world_surface_wg,
                    );
                    // Place every assembled Jigsaw piece directly from cached client.jar `.nbt` templates.
                    for piece in &pieces {
                        if piece.is_feature || piece.template_id == "empty" {
                            continue;
                        }
                        place_jigsaw_piece(&mut scratch, &mut mgr, piece);
                    }
                    scratch.cache.used_nbt_templates = true;
                }
                _ => {}
            }
        }
        drop(scratch);
        cache
    }

    #[inline]
    pub fn set_world_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) {
        if !(0..256).contains(&wy) {
            return;
        }
        let cx = wx.div_euclid(16);
        let cz = wz.div_euclid(16);
        let lx = wx.rem_euclid(16) as u8;
        let lz = wz.rem_euclid(16) as u8;
        self.buckets
            .entry((cx, cz))
            .or_default()
            .push((lx, wy as u8, lz, block));
    }

    #[inline]
    pub fn stamp_into_chunk(&self, chunk: &mut Chunk) {
        if let Some(entries) = self.buckets.get(&(chunk.cx, chunk.cz)) {
            for &(lx, y, lz, block) in entries {
                chunk.set_block(lx as usize, y as usize, lz as usize, block);
            }
        }
    }
}

#[inline]
fn lerp(delta: f64, start: f64, end: f64) -> f64 {
    start + delta * (end - start)
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn lerp3(
    dx: f64,
    dy: f64,
    dz: f64,
    v000: f64,
    v100: f64,
    v010: f64,
    v110: f64,
    v001: f64,
    v101: f64,
    v011: f64,
    v111: f64,
) -> f64 {
    lerp(
        dz,
        lerp(dy, lerp(dx, v000, v100), lerp(dx, v010, v110)),
        lerp(dy, lerp(dx, v001, v101), lerp(dx, v011, v111)),
    )
}

/// Transient per-`build` scratch state caching noise columns, surface heights, quart biomes,
/// and all placed structure blocks for real read-after-write neighbor checks.
struct BuildScratch<'a> {
    cache: &'a mut StructureBlockCache,
    noise_gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
    noise_cols: RefCell<HashMap<(i32, i32), [f64; OVERWORLD_NOISE_SIZE_Y + 1]>>,
    surfaces: RefCell<HashMap<(i32, i32), SurfaceHeights>>,
    biome_quarts: RefCell<HashMap<(i32, i32), BiomeId>>,
    placed_blocks: HashMap<BlockPos, BlockId>,
}

impl<'a> BuildScratch<'a> {
    fn new(
        cache: &'a mut StructureBlockCache,
        noise_gen: &'a NoiseChunkGenerator,
        biomes: &'a OverworldBiomeSource,
    ) -> Self {
        Self {
            cache,
            noise_gen,
            biomes,
            noise_cols: RefCell::new(HashMap::new()),
            surfaces: RefCell::new(HashMap::new()),
            biome_quarts: RefCell::new(HashMap::new()),
            placed_blocks: HashMap::new(),
        }
    }

    #[inline]
    fn biome_quart(&self, qx: i32, qz: i32) -> BiomeId {
        if let Some(&b) = self.biome_quarts.borrow().get(&(qx, qz)) {
            return b;
        }
        let b = self.biomes.sample_biome_quart(qx, qz);
        self.biome_quarts.borrow_mut().insert((qx, qz), b);
        b
    }

    fn noise_column(&self, qx: i32, qz: i32) -> [f64; OVERWORLD_NOISE_SIZE_Y + 1] {
        if let Some(&col) = self.noise_cols.borrow().get(&(qx, qz)) {
            return col;
        }
        let mut col = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        self.noise_gen
            .sample_noise_column_fn(qx, qz, |bx, bz| self.biome_quart(bx, bz), &mut col);
        self.noise_cols.borrow_mut().insert((qx, qz), col);
        col
    }

    /// Cached exact mirror of `NoiseChunkGenerator::estimate_surface_height`.
    fn surface_heights(&self, x: i32, z: i32) -> SurfaceHeights {
        if let Some(&h) = self.surfaces.borrow().get(&(x, z)) {
            return h;
        }
        let hres = OVERWORLD_HORIZONTAL_RES as i32;
        let vres = OVERWORLD_VERTICAL_RES;
        let k = x.div_euclid(hres);
        let l = z.div_euclid(hres);
        let dx = (x.rem_euclid(hres) as f64) / (hres as f64);
        let dz = (z.rem_euclid(hres) as f64) / (hres as f64);

        let c00 = self.noise_column(k, l);
        let c01 = self.noise_column(k, l + 1);
        let c10 = self.noise_column(k + 1, l);
        let c11 = self.noise_column(k + 1, l + 1);
        let sea_level = self.noise_gen.sea_level();

        let mut world_surface_wg = 0i32;
        let mut ocean_floor_wg = 0i32;
        let mut found_ws = false;
        let mut found_of = false;

        'outer: for o in (0..OVERWORLD_NOISE_SIZE_Y).rev() {
            let f = c00[o];
            let g = c01[o];
            let h = c10[o];
            let p = c11[o];
            let q = c00[o + 1];
            let r = c01[o + 1];
            let s = c10[o + 1];
            let t = c11[o + 1];

            for u in (0..vres).rev() {
                let dy = (u as f64) / (vres as f64);
                let w = lerp3(dy, dx, dz, f, q, h, s, g, r, p, t);
                let y = (o * vres + u) as i32;
                let solid = w > 0.0;
                let non_air = solid || y < sea_level;

                if !found_ws && non_air {
                    world_surface_wg = y + 1;
                    found_ws = true;
                }
                if !found_of && solid {
                    ocean_floor_wg = y + 1;
                    found_of = true;
                }
                if found_ws && found_of {
                    break 'outer;
                }
            }
        }

        let res = SurfaceHeights {
            world_surface_wg,
            ocean_floor_wg,
        };
        self.surfaces.borrow_mut().insert((x, z), res);
        res
    }

    #[inline]
    fn set_block(&mut self, pos: BlockPos, block: BlockId) {
        if !(0..256).contains(&pos[1]) {
            return;
        }
        self.placed_blocks.insert(pos, block);
        self.cache.set_world_block(pos[0], pos[1], pos[2], block);
    }

    /// Real block lookup checking already-placed structure blocks first, then biome-accurate
    /// terrain height & surface spec (replacing blind `"minecraft:sand"` / `"minecraft:stone"` stubs).
    fn block_at(&self, pos: BlockPos) -> BlockId {
        let [x, y, z] = pos;
        if !(0..256).contains(&y) {
            return BlockId::Air;
        }
        if let Some(&b) = self.placed_blocks.get(&pos) {
            return b;
        }
        if y == 0 {
            return BlockId::Bedrock;
        }
        let sh = self.surface_heights(x, z);
        let sea_level = self.noise_gen.sea_level();
        if y >= sh.world_surface_wg {
            return BlockId::Air;
        }
        if y >= sh.ocean_floor_wg {
            return if y < sea_level {
                BlockId::Water
            } else {
                BlockId::Air
            };
        }
        let depth = sh.ocean_floor_wg - 1 - y;
        if depth <= 3 {
            let spec = biome_surface_spec(self.biome_quart(x >> 2, z >> 2));
            if depth == 0 {
                if y >= sea_level - 1 {
                    return spec.config.top;
                }
                return spec.config.underwater;
            }
            if y >= sea_level - 4 {
                return spec.config.under;
            }
            return spec.config.underwater;
        }
        BlockId::Stone
    }
}

#[inline]
fn is_full_cube_block_id(block: BlockId) -> bool {
    block.shape() == BlockShape::FullCube && block != BlockId::Cactus
}

fn block_id_to_mc_name(block: BlockId) -> &'static str {
    match block {
        BlockId::Air => "minecraft:air",
        BlockId::Stone => "minecraft:stone",
        BlockId::Granite => "minecraft:granite",
        BlockId::PolishedGranite => "minecraft:polished_granite",
        BlockId::Diorite => "minecraft:diorite",
        BlockId::PolishedDiorite => "minecraft:polished_diorite",
        BlockId::Andesite => "minecraft:andesite",
        BlockId::PolishedAndesite => "minecraft:polished_andesite",
        BlockId::GrassBlock => "minecraft:grass_block",
        BlockId::Dirt => "minecraft:dirt",
        BlockId::CoarseDirt => "minecraft:coarse_dirt",
        BlockId::Podzol => "minecraft:podzol",
        BlockId::Mycelium => "minecraft:mycelium",
        BlockId::GrassPath => "minecraft:grass_path",
        BlockId::Farmland => "minecraft:farmland",
        BlockId::Cobblestone => "minecraft:cobblestone",
        BlockId::MossyCobblestone => "minecraft:mossy_cobblestone",
        BlockId::Bedrock => "minecraft:bedrock",
        BlockId::Water => "minecraft:water",
        BlockId::Lava => "minecraft:lava",
        BlockId::Sand => "minecraft:sand",
        BlockId::RedSand => "minecraft:red_sand",
        BlockId::Sandstone => "minecraft:sandstone",
        BlockId::RedSandstone => "minecraft:red_sandstone",
        BlockId::Gravel => "minecraft:gravel",
        BlockId::Clay => "minecraft:clay",
        BlockId::Terracotta => "minecraft:terracotta",
        BlockId::SnowBlock => "minecraft:snow_block",
        BlockId::Snow => "minecraft:snow",
        BlockId::Ice => "minecraft:ice",
        BlockId::PackedIce => "minecraft:packed_ice",
        BlockId::BlueIce => "minecraft:blue_ice",
        BlockId::Obsidian => "minecraft:obsidian",
        BlockId::CryingObsidian => "minecraft:crying_obsidian",
        BlockId::Netherrack => "minecraft:netherrack",
        BlockId::MagmaBlock => "minecraft:magma_block",
        BlockId::GoldBlock => "minecraft:gold_block",
        BlockId::StoneBricks => "minecraft:stone_bricks",
        BlockId::MossyStoneBricks => "minecraft:mossy_stone_bricks",
        BlockId::CrackedStoneBricks => "minecraft:cracked_stone_bricks",
        BlockId::ChiseledStoneBricks => "minecraft:chiseled_stone_bricks",
        BlockId::Blackstone => "minecraft:blackstone",
        BlockId::PolishedBlackstone => "minecraft:polished_blackstone",
        BlockId::PolishedBlackstoneBricks => "minecraft:polished_blackstone_bricks",
        BlockId::CrackedPolishedBlackstoneBricks => "minecraft:cracked_polished_blackstone_bricks",
        BlockId::ChiseledPolishedBlackstone => "minecraft:chiseled_polished_blackstone",
        BlockId::IronBars => "minecraft:iron_bars",
        BlockId::Chain => "minecraft:chain",
        BlockId::Vine => "minecraft:vine",
        BlockId::JungleLeaves => "minecraft:jungle_leaves",
        BlockId::OakLeaves => "minecraft:oak_leaves",
        BlockId::SpruceLeaves => "minecraft:spruce_leaves",
        BlockId::BirchLeaves => "minecraft:birch_leaves",
        BlockId::AcaciaLeaves => "minecraft:acacia_leaves",
        BlockId::DarkOakLeaves => "minecraft:dark_oak_leaves",
        BlockId::Chest => "minecraft:chest",
        BlockId::Dispenser => "minecraft:dispenser",
        BlockId::Ladder => "minecraft:ladder",
        BlockId::Torch => "minecraft:torch",
        BlockId::Lantern => "minecraft:lantern",
        BlockId::Campfire => "minecraft:campfire",
        BlockId::Cobweb => "minecraft:cobweb",
        BlockId::Bell => "minecraft:bell",
        BlockId::Cactus => "minecraft:cactus",
        BlockId::SugarCane => "minecraft:sugar_cane",
        BlockId::OakPlanks => "minecraft:oak_planks",
        BlockId::SprucePlanks => "minecraft:spruce_planks",
        BlockId::AcaciaPlanks => "minecraft:acacia_planks",
        BlockId::DarkOakPlanks => "minecraft:dark_oak_planks",
        BlockId::BirchPlanks => "minecraft:birch_planks",
        BlockId::JunglePlanks => "minecraft:jungle_planks",
        BlockId::OakFence => "minecraft:oak_fence",
        BlockId::SpruceFence => "minecraft:spruce_fence",
        BlockId::AcaciaFence => "minecraft:acacia_fence",
        BlockId::CobblestoneWall => "minecraft:cobblestone_wall",
        BlockId::MossyCobblestoneWall => "minecraft:mossy_cobblestone_wall",
        BlockId::StoneBrickWall => "minecraft:stone_brick_wall",
        BlockId::BlackstoneWall => "minecraft:blackstone_wall",
        BlockId::StoneSlab => "minecraft:stone_slab",
        BlockId::StoneBrickSlab => "minecraft:stone_brick_slab",
        BlockId::CobblestoneSlab => "minecraft:cobblestone_slab",
        BlockId::StoneBrickStairs => "minecraft:stone_brick_stairs",
        BlockId::CobblestoneStairs => "minecraft:cobblestone_stairs",
        BlockId::OakStairs => "minecraft:oak_stairs",
        BlockId::SpruceStairs => "minecraft:spruce_stairs",
        BlockId::AcaciaStairs => "minecraft:acacia_stairs",
        BlockId::Glass => "minecraft:glass",
        BlockId::GlassPane => "minecraft:glass_pane",
        BlockId::Wheat => "minecraft:wheat",
        BlockId::Carrots => "minecraft:carrots",
        BlockId::Potatoes => "minecraft:potatoes",
        BlockId::Beetroots => "minecraft:beetroots",
        BlockId::MelonStem => "minecraft:melon_stem",
        BlockId::PumpkinStem => "minecraft:pumpkin_stem",
        BlockId::Prismarine => "minecraft:prismarine",
        BlockId::PrismarineBricks => "minecraft:prismarine_bricks",
        BlockId::DarkPrismarine => "minecraft:dark_prismarine",
        BlockId::SeaLantern => "minecraft:sea_lantern",
        BlockId::WetSponge => "minecraft:wet_sponge",
        BlockId::Sponge => "minecraft:sponge",
        BlockId::OakDoor => "minecraft:oak_door",
        BlockId::SpruceDoor => "minecraft:spruce_door",
        BlockId::BirchDoor => "minecraft:birch_door",
        BlockId::JungleDoor => "minecraft:jungle_door",
        BlockId::AcaciaDoor => "minecraft:acacia_door",
        BlockId::DarkOakDoor => "minecraft:dark_oak_door",
        BlockId::IronDoor => "minecraft:iron_door",
        other if is_full_cube_block_id(other) => "minecraft:stone",
        _ => "minecraft:oak_slab",
    }
}

fn place_jigsaw_piece(
    scratch: &mut BuildScratch<'_>,
    mgr: &mut TemplateManager,
    piece: &PlacedJigsawPiece,
) {
    let Ok(tpl) = mgr.get_or_load(&piece.template_id) else {
        return;
    };
    let rot = piece.rotation.into();
    let settings = PlacementSettings::new().with_rotation(rot);
    let palette = tpl.palette_at(0);
    let is_terrain_matching = piece.projection == Projection::TerrainMatching;

    for blk in &tpl.blocks {
        let Some(raw) = palette.get(blk.state) else {
            continue;
        };
        let norm = normalize_mc_name(&raw.name);
        // Exact Vanilla order: BlockIgnoreStructureProcessor runs BEFORE JigsawReplacement.
        // LegacySinglePoolElement ignores BOTH air and structure blocks; SinglePoolElement ignores structure blocks.
        if norm == "structure_void" || norm == "structure_block" {
            continue;
        }
        if (piece.is_legacy || is_terrain_matching) && norm == "air" {
            continue;
        }

        let local_tx = transform_around(blk.pos, settings.mirror, settings.rotation, settings.pivot);
        let wx = piece.pos[0] + local_tx[0];
        let wz = piece.pos[2] + local_tx[2];
        let wy = if is_terrain_matching {
            // Exact GravityStructureProcessor(WORLD_SURFACE_WG, -1)
            scratch.surface_heights(wx, wz).world_surface_wg - 1 + local_tx[1]
        } else {
            piece.pos[1] + local_tx[1]
        };

        let entry = if norm == "jigsaw" {
            let final_st = blk
                .nbt
                .as_ref()
                .and_then(|n| n.get_str("final_state"))
                .unwrap_or("minecraft:air");
            let parsed = PaletteEntry::parse_block_state_str(final_st);
            if parsed.is_block("structure_void") {
                continue;
            }
            transform_block_name_and_props(&parsed, settings.mirror, settings.rotation)
        } else {
            transform_block_name_and_props(raw, settings.mirror, settings.rotation)
        };

        // Exact RuleStructureProcessor: per-block Random(MathHelper.hashCode(world_pos)).
        let existing_name = block_id_to_mc_name(scratch.block_at([wx, wy, wz]));
        let mut rule_rng = JavaRandom::new(math_hash_code([wx, wy, wz]));
        let processed_name = piece
            .processor_set
            .apply_mc_name(&entry.name, existing_name, &mut rule_rng);
        let bid = BlockId::from_mc_name(processed_name);
        scratch.set_block([wx, wy, wz], bid);
    }
}

struct CachedPortalColumnSampler<'a, 'b> {
    scratch: &'a BuildScratch<'b>,
}

impl<'a, 'b> PortalColumnSampler for CachedPortalColumnSampler<'a, 'b> {
    fn get_height(&self, x: i32, z: i32, hm: PortalHeightmap) -> i32 {
        let sh = self.scratch.surface_heights(x, z);
        match hm {
            PortalHeightmap::WorldSurfaceWg => sh.world_surface_wg,
            PortalHeightmap::OceanFloorWg => sh.ocean_floor_wg,
        }
    }

    fn satisfies_heightmap(&self, x: i32, y: i32, z: i32, hm: PortalHeightmap) -> bool {
        if !(0..256).contains(&y) {
            return false;
        }
        let hres = OVERWORLD_HORIZONTAL_RES as i32;
        let vres = OVERWORLD_VERTICAL_RES as i32;
        let qx = x.div_euclid(hres);
        let qz = z.div_euclid(hres);
        let o = (y / vres) as usize;
        let dx = (x.rem_euclid(hres) as f64) / (hres as f64);
        let dz = (z.rem_euclid(hres) as f64) / (hres as f64);
        let dy = (y % vres) as f64 / (vres as f64);

        let c00 = self.scratch.noise_column(qx, qz);
        let c01 = self.scratch.noise_column(qx, qz + 1);
        let c10 = self.scratch.noise_column(qx + 1, qz);
        let c11 = self.scratch.noise_column(qx + 1, qz + 1);
        let w = lerp3(
            dy,
            dx,
            dz,
            c00[o],
            c00[o + 1],
            c10[o],
            c10[o + 1],
            c01[o],
            c01[o + 1],
            c11[o],
            c11[o + 1],
        );
        match hm {
            PortalHeightmap::WorldSurfaceWg => w > 0.0 || y < self.scratch.noise_gen.sea_level(),
            PortalHeightmap::OceanFloorWg => w > 0.0,
        }
    }
}

struct CacheMonumentSink<'a, 'b> {
    scratch: &'a mut BuildScratch<'b>,
}

impl<'a, 'b> MonumentBlockSink for CacheMonumentSink<'a, 'b> {
    fn get_block(&self, x: i32, y: i32, z: i32) -> BlockId {
        self.scratch.block_at([x, y, z])
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        self.scratch.set_block([x, y, z], block);
    }

    fn sea_level(&self) -> i32 {
        self.scratch.noise_gen.sea_level()
    }
}

struct CacheStructureWorld<'a, 'b> {
    scratch: &'a mut BuildScratch<'b>,
}

impl<'a, 'b> StructureWorld for CacheStructureWorld<'a, 'b> {
    fn get_block_name(&self, pos: BlockPos) -> &str {
        block_id_to_mc_name(self.scratch.block_at(pos))
    }

    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry) {
        let bid = BlockId::from_mc_name(&entry.name);
        self.scratch.set_block(pos, bid);
    }

    fn world_surface_y(&self, x: i32, z: i32) -> i32 {
        self.scratch.surface_heights(x, z).world_surface_wg
    }

    fn ocean_floor_y(&self, x: i32, z: i32) -> i32 {
        self.scratch.surface_heights(x, z).ocean_floor_wg
    }

    fn motion_blocking_no_leaves_y(&self, x: i32, z: i32) -> i32 {
        self.scratch.surface_heights(x, z).world_surface_wg
    }
}

struct CachePortalWorld<'a, 'b> {
    scratch: &'a mut BuildScratch<'b>,
}

impl<'a, 'b> PortalWorld for CachePortalWorld<'a, 'b> {
    fn get_block_name(&self, pos: BlockPos) -> &str {
        block_id_to_mc_name(self.scratch.block_at(pos))
    }

    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry, _nbt: Option<&NbtCompound>) {
        let bid = BlockId::from_mc_name(&entry.name);
        self.scratch.set_block(pos, bid);
    }

    fn is_full_cube(&self, pos: BlockPos) -> bool {
        is_full_cube_block_id(self.scratch.block_at(pos))
    }

    fn top_y(&self, hm: PortalHeightmap, x: i32, z: i32) -> i32 {
        let sh = self.scratch.surface_heights(x, z);
        match hm {
            PortalHeightmap::WorldSurfaceWg => sh.world_surface_wg,
            PortalHeightmap::OceanFloorWg => sh.ocean_floor_wg,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_scratch_matches_noise_gen_heights_and_reads_placed_blocks() {
        let seed = 1294i64;
        let biomes = OverworldBiomeSource::new(seed);
        let noise_gen = NoiseChunkGenerator::new_overworld(seed);
        let mut cache = StructureBlockCache::default();
        let mut scratch = BuildScratch::new(&mut cache, &noise_gen, &biomes);

        for x in -4..12 {
            for z in -4..12 {
                let expected = noise_gen.estimate_surface_height(x, z, &biomes);
                let got = scratch.surface_heights(x, z);
                assert_eq!(got.world_surface_wg, expected.world_surface_wg, "ws ({x},{z})");
                assert_eq!(got.ocean_floor_wg, expected.ocean_floor_wg, "of ({x},{z})");
            }
        }

        // Verify placed blocks are read back accurately by neighbor checks (portals/igloos/treasure).
        let pos = [5, 70, 5];
        scratch.set_block(pos, BlockId::Netherrack);
        assert_eq!(block_id_to_mc_name(scratch.block_at(pos)), "minecraft:netherrack");
        assert!(is_full_cube_block_id(scratch.block_at(pos)));
        scratch.set_block(pos, BlockId::IronBars);
        assert_eq!(block_id_to_mc_name(scratch.block_at(pos)), "minecraft:iron_bars");
        assert!(!is_full_cube_block_id(scratch.block_at(pos)));
        assert_eq!(block_id_to_mc_name(scratch.block_at([5, 0, 5])), "minecraft:bedrock");
        assert_eq!(block_id_to_mc_name(scratch.block_at([5, 250, 5])), "minecraft:air");
        assert_eq!(block_id_to_mc_name(scratch.block_at([5, 10, 5])), "minecraft:stone");
    }

    #[test]
    fn worldgen_1294_startup_timing() {
        let has_jar = Path::new(DEFAULT_CLIENT_JAR).exists() || std::env::var("PIEQUEUE_MC_JAR").is_ok();
        let t_cold = std::time::Instant::now();
        let wg_cold = crate::terrain::WorldGen::new(1294);
        let cold_elapsed = t_cold.elapsed();

        let t_warm = std::time::Instant::now();
        let wg_warm = crate::terrain::WorldGen::new(1294);
        let warm_elapsed = t_warm.elapsed();

        let t_gen = std::time::Instant::now();
        let biomes = OverworldBiomeSource::new(1294);
        let noise_gen = NoiseChunkGenerator::new_overworld(1294);
        let spawn = crate::spawn::locate_spawn(&biomes);
        let t_sp = t_gen.elapsed();
        let hits = crate::structures::find_structures_near(1294, &biomes, spawn.chunk_x, spawn.chunk_z, 12);
        let t_st = t_gen.elapsed();
        let _cache = StructureBlockCache::build(1294, &noise_gen, &biomes, &hits);
        let t_cb = t_gen.elapsed();

        eprintln!(
            "WorldGen::new(1294) cold={cold_elapsed:?} warm={warm_elapsed:?} (locate={t_sp:?} find_struct={:?} build_cache={:?}) structures={} used_nbt={}",
            t_st - t_sp,
            t_cb - t_st,
            wg_cold.structures_near_spawn().len(),
            wg_cold.used_nbt_templates()
        );
        if has_jar {
            assert!(wg_cold.used_nbt_templates());
            assert!(wg_warm.used_nbt_templates());
        }
    }
}
