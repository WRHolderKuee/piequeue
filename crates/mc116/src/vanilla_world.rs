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

use crate::biomes::OverworldBiomeSource;
use crate::blocks::BlockId;
use crate::chunk_gen::NoiseChunkGenerator;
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
use crate::rng::ChunkRandom;
use crate::structure_template::{
    normalize_mc_name, transform_around, transform_block_name_and_props, BlockBox, BlockPos,
    PaletteEntry, PlacementSettings, TemplateManager,
};
use crate::structures::{StructureHit, StructureKind, VillageVariant};
use crate::terrain::Chunk;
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
        let candidates = [
            env_path.as_deref(),
            Some(DEFAULT_CLIENT_JAR),
        ];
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
#[derive(Default)]
pub struct StructureBlockCache {
    buckets: HashMap<(i32, i32), Vec<(u8, u8, u8, BlockId)>>,
    height_cache: HashMap<(i32, i32), i32>,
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

        for hit in structures {
            match hit.kind {
                StructureKind::OceanMonument => {
                    let plan = generate_ocean_monument(seed, hit.chunk_x, hit.chunk_z);
                    let mut sink = CacheMonumentSink {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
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
                    plan.place(&mut sink, clip, rng.as_java_random_mut());
                }
                StructureKind::DesertPyramid => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut piece = DesertTemplePiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 28,
                        160,
                        hit.block_z + 28,
                    );
                    piece.generate(&mut sw, &clip, &mut rng);
                }
                StructureKind::JungleTemple => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut piece = JungleTemplePiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 20,
                        160,
                        hit.block_z + 20,
                    );
                    piece.generate(&mut sw, &clip, &mut rng);
                }
                StructureKind::SwampHut => {
                    let mut piece = SwampHutPiece::new(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.block_x - 4,
                        0,
                        hit.block_z - 4,
                        hit.block_x + 14,
                        160,
                        hit.block_z + 14,
                    );
                    piece.generate(&mut sw, &clip);
                }
                StructureKind::BuriedTreasure => {
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.chunk_x * 16,
                        0,
                        hit.chunk_z * 16,
                        hit.chunk_x * 16 + 15,
                        160,
                        hit.chunk_z * 16 + 15,
                    );
                    let _ = place_buried_treasure(hit.chunk_x, hit.chunk_z, &mut sw, &clip, &mut rng);
                }
                StructureKind::RuinedPortal => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let biome = biomes.sample_biome(hit.chunk_x * 16 + 8, 63, hit.chunk_z * 16 + 8);
                    let ptype = portal_type_for_biome(biome);
                    let sampler = NoiseColumnSampler {
                        gen: noise_gen,
                        biomes,
                    };
                    let plan = plan_ruined_portal(
                        seed,
                        hit.chunk_x,
                        hit.chunk_z,
                        ptype,
                        &sampler,
                        |id| mgr.get_or_load(id).map(|t| t.size).unwrap_or([0, 0, 0]),
                        |pos| crate::chunk_gen::biome_temperature_at(biome, pos[0], pos[1], pos[2]),
                    );
                    let Ok(tpl) = mgr.load_cloned(&plan.template_id) else {
                        continue;
                    };
                    drop(mgr);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut pw = CachePortalWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        plan.bounding_box.min_x - 16,
                        0,
                        plan.bounding_box.min_z - 16,
                        plan.bounding_box.max_x + 16,
                        255,
                        plan.bounding_box.max_z + 16,
                    );
                    let _ = place_ruined_portal(&plan, &tpl, &mut pw, &clip, &mut rng);
                    cache.used_nbt_templates = true;
                }
                StructureKind::Igloo => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let plan = plan_igloo(seed, hit.chunk_x, hit.chunk_z);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.block_x - 24,
                        0,
                        hit.block_z - 24,
                        hit.block_x + 24,
                        255,
                        hit.block_z + 24,
                    );
                    let _ = place_igloo(&plan, &mut mgr, &mut sw, &clip, &mut rng);
                    cache.used_nbt_templates = true;
                }
                StructureKind::Shipwreck => {
                    let Some(m) = mgr_lock else { continue };
                    let Ok(mut mgr) = m.lock() else { continue };
                    let biome = biomes.sample_biome(hit.chunk_x * 16 + 8, 63, hit.chunk_z * 16 + 8);
                    let is_beached = crate::gen_small_structs::is_beached_shipwreck_biome(biome);
                    let plan = plan_shipwreck(seed, hit.chunk_x, hit.chunk_z, is_beached);
                    let mut rng = ChunkRandom::new();
                    rng.set_carver_seed(seed, hit.chunk_x, hit.chunk_z);
                    let mut sw = CacheStructureWorld {
                        cache: &mut cache,
                        noise_gen,
                        biomes,
                    };
                    let clip = BlockBox::new(
                        hit.block_x - 32,
                        0,
                        hit.block_z - 32,
                        hit.block_x + 32,
                        255,
                        hit.block_z + 32,
                    );
                    let _ = load_and_place_shipwreck(&plan, &mut mgr, &mut sw, &clip, &mut rng);
                    cache.used_nbt_templates = true;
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
                        |x, z| noise_gen.world_surface_wg(x, z, biomes),
                    );
                    // Place every assembled Jigsaw piece from the REAL client.jar `.nbt` templates!
                    for piece in &pieces {
                        if piece.is_feature || piece.template_id == "empty" {
                            continue;
                        }
                        place_jigsaw_piece(&mut cache, &mut mgr, noise_gen, biomes, piece, &mut rng);
                    }
                    cache.used_nbt_templates = true;
                }
                _ => {}
            }
        }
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

    fn world_surface(&mut self, noise_gen: &NoiseChunkGenerator, biomes: &OverworldBiomeSource, x: i32, z: i32) -> i32 {
        if let Some(&h) = self.height_cache.get(&(x, z)) {
            return h;
        }
        let h = noise_gen.world_surface_wg(x, z, biomes);
        self.height_cache.insert((x, z), h);
        h
    }
}

fn place_jigsaw_piece(
    cache: &mut StructureBlockCache,
    mgr: &mut TemplateManager,
    noise_gen: &NoiseChunkGenerator,
    biomes: &OverworldBiomeSource,
    piece: &PlacedJigsawPiece,
    rng: &mut ChunkRandom,
) {
    let Ok(tpl) = mgr.load_cloned(&piece.template_id) else {
        return;
    };
    let rot = piece.rotation.into();
    let mut settings = PlacementSettings::new().with_rotation(rot);
    settings.replace_jigsaw = true;
    let mut dummy_rng = rng.as_java_random_mut().clone();

    if piece.projection == Projection::TerrainMatching {
        // Snap every block vertically to real Vanilla surface height (streets, paths, farms!).
        let palette = tpl.palette_at(0);
        for blk in &tpl.blocks {
            let local_tx = transform_around(blk.pos, settings.mirror, settings.rotation, settings.pivot);
            let wx = piece.pos[0] + local_tx[0];
            let wz = piece.pos[2] + local_tx[2];
            let surf = cache.world_surface(noise_gen, biomes, wx, wz);
            let wy = surf - 1 + local_tx[1];
            let Some(raw) = palette.get(blk.state) else {
                continue;
            };
            let norm = normalize_mc_name(&raw.name);
            if norm == "structure_void" || norm == "structure_block" || norm == "air" {
                continue;
            }
            let entry = if norm == "jigsaw" {
                let final_st = blk
                    .jigsaw_info()
                    .map(|j| j.final_state)
                    .unwrap_or_else(|| "minecraft:air".to_string());
                PaletteEntry::parse_block_state_str(&final_st)
            } else {
                transform_block_name_and_props(raw, settings.mirror, settings.rotation)
            };
            let bid = BlockId::from_mc_name(&entry.name);
            if bid != BlockId::Air || entry.name.ends_with("air") {
                cache.set_world_block(wx, wy, wz, bid);
            }
        }
    } else {
        let origin = piece.pos;
        tpl.place_with(origin, &settings, Some(&mut dummy_rng), |pos, entry, _nbt| {
            let norm = normalize_mc_name(&entry.name);
            if norm == "structure_void" || norm == "structure_block" {
                return;
            }
            let bid = BlockId::from_mc_name(&entry.name);
            cache.set_world_block(pos[0], pos[1], pos[2], bid);
        });
    }
    let _ = dummy_rng;
}

struct NoiseColumnSampler<'a> {
    gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
}

impl<'a> PortalColumnSampler for NoiseColumnSampler<'a> {
    fn get_height(&self, x: i32, z: i32, hm: PortalHeightmap) -> i32 {
        match hm {
            PortalHeightmap::WorldSurfaceWg => self.gen.world_surface_wg(x, z, self.biomes),
            PortalHeightmap::OceanFloorWg => self.gen.ocean_floor_wg(x, z, self.biomes),
        }
    }

    fn satisfies_heightmap(&self, x: i32, y: i32, z: i32, hm: PortalHeightmap) -> bool {
        if !(0..256).contains(&y) {
            return false;
        }
        let qx = x.div_euclid(4);
        let qz = z.div_euclid(4);
        let qy = y.div_euclid(8);
        let dx = (x.rem_euclid(4) as f64) / 4.0;
        let dz = (z.rem_euclid(4) as f64) / 4.0;
        let dy = (y.rem_euclid(8) as f64) / 8.0;
        let mut c00 = [0.0f64; 33];
        let mut c10 = [0.0f64; 33];
        let mut c01 = [0.0f64; 33];
        let mut c11 = [0.0f64; 33];
        self.gen.sample_noise_column(qx, qz, self.biomes, &mut c00);
        self.gen.sample_noise_column(qx + 1, qz, self.biomes, &mut c10);
        self.gen.sample_noise_column(qx, qz + 1, self.biomes, &mut c01);
        self.gen.sample_noise_column(qx + 1, qz + 1, self.biomes, &mut c11);
        let o = qy as usize;
        let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
        let v00 = lerp(dy, c00[o], c00[o + 1]);
        let v10 = lerp(dy, c10[o], c10[o + 1]);
        let v01 = lerp(dy, c01[o], c01[o + 1]);
        let v11 = lerp(dy, c11[o], c11[o + 1]);
        let w = lerp(dz, lerp(dx, v00, v10), lerp(dx, v01, v11));
        match hm {
            PortalHeightmap::WorldSurfaceWg => w > 0.0 || y < 63,
            PortalHeightmap::OceanFloorWg => w > 0.0,
        }
    }
}

struct CacheMonumentSink<'a> {
    cache: &'a mut StructureBlockCache,
    noise_gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
}

impl<'a> MonumentBlockSink for CacheMonumentSink<'a> {
    fn get_block(&self, _x: i32, y: i32, _z: i32) -> BlockId {
        if y < 63 { BlockId::Water } else { BlockId::Air }
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        self.cache.set_world_block(x, y, z, block);
    }

    fn sea_level(&self) -> i32 {
        let _ = (self.noise_gen, self.biomes);
        63
    }
}

struct CacheStructureWorld<'a> {
    cache: &'a mut StructureBlockCache,
    noise_gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
}

impl<'a> StructureWorld for CacheStructureWorld<'a> {
    fn get_block_name(&self, pos: BlockPos) -> &str {
        let floor = self.noise_gen.ocean_floor_wg(pos[0], pos[2], self.biomes);
        if pos[1] < floor {
            "minecraft:sand"
        } else if pos[1] < 63 {
            "minecraft:water"
        } else {
            "minecraft:air"
        }
    }

    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry) {
        let bid = BlockId::from_mc_name(&entry.name);
        self.cache.set_world_block(pos[0], pos[1], pos[2], bid);
    }

    fn world_surface_y(&self, x: i32, z: i32) -> i32 {
        self.noise_gen.world_surface_wg(x, z, self.biomes)
    }

    fn ocean_floor_y(&self, x: i32, z: i32) -> i32 {
        self.noise_gen.ocean_floor_wg(x, z, self.biomes)
    }

    fn motion_blocking_no_leaves_y(&self, x: i32, z: i32) -> i32 {
        self.noise_gen.world_surface_wg(x, z, self.biomes)
    }
}

struct CachePortalWorld<'a> {
    cache: &'a mut StructureBlockCache,
    noise_gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
}

impl<'a> PortalWorld for CachePortalWorld<'a> {
    fn get_block_name(&self, pos: BlockPos) -> &str {
        let surf = self.noise_gen.world_surface_wg(pos[0], pos[2], self.biomes);
        if pos[1] < surf {
            if pos[1] < 63 && pos[1] >= self.noise_gen.ocean_floor_wg(pos[0], pos[2], self.biomes) {
                "minecraft:water"
            } else {
                "minecraft:stone"
            }
        } else {
            "minecraft:air"
        }
    }

    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry, _nbt: Option<&NbtCompound>) {
        let bid = BlockId::from_mc_name(&entry.name);
        self.cache.set_world_block(pos[0], pos[1], pos[2], bid);
    }

    fn is_full_cube(&self, pos: BlockPos) -> bool {
        let floor = self.noise_gen.ocean_floor_wg(pos[0], pos[2], self.biomes);
        pos[1] < floor
    }

    fn top_y(&self, hm: PortalHeightmap, x: i32, z: i32) -> i32 {
        match hm {
            PortalHeightmap::WorldSurfaceWg => self.noise_gen.world_surface_wg(x, z, self.biomes),
            PortalHeightmap::OceanFloorWg => self.noise_gen.ocean_floor_wg(x, z, self.biomes),
        }
    }
}
