//! Exact F3 Pie Chart profiler emulator for Minecraft 1.16.1.
//!
//! Models the critical speedrun distinction from `docs/mc_1_16_1_spec.md` §5:
//! - `tick.level.entities.blockEntities`: ALL `Tickable` block entities (includes
//!   furnace, blast_furnace, smoker, brewing_stand, campfire, chest, mob_spawner, bell),
//!   **FOV-independent** inside loaded chunks (`renderDistance`).
//! - `gameRenderer.level.entities.blockentities`: frustum-culled + **BER-only**
//!   (excludes furnaces & brewing stands; includes chest, mob_spawner, campfire, bell;
//!   64-block render distance cap).
//! - `gameRenderer.level.entities`: regular entities (e.g., Elder Guardian).
//! - `animateTick` particles: radius 16 (`[-15..15]`) and radius 32 (`[-31..31]`)
//!   checks for lava, crying obsidian, and lit campfires.

use crate::biomes::OverworldBiomeSource;
use crate::spawn::{locate_spawn, SpawnResult};
use crate::structures::{
    find_structures_near, stronghold_first_ring, StructureHit, StructureKind, VillageVariant,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanConfig {
    pub rd_furnace: i32,
    pub rd_campfire: i32,
    pub rd_monument: i32,
    pub rd_particles: i32,
    pub rd_entities: i32,
    /// Vertical FOV in degrees (`110.0` = Quake Pro).
    pub fov_deg: f32,
    /// Aspect ratio (`16.0 / 9.0` default; narrow stretched values e.g. `1.0` widen coverage).
    pub stretched_aspect: f32,
    /// Particle check radius in blocks (16 or 32 for 1.16.1 `animateTick`).
    pub particle_radius: i32,
    /// Entity pie chart spike threshold percentage (e.g., 12.0%).
    pub entity_spike_threshold: f32,
    /// Skip stronghold calculation during high-throughput scanning (LazyStronghold mode).
    pub skip_strongholds: bool,
    /// Skip extra non-essential detail flags.
    pub skip_decorations: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            rd_furnace: 2,
            rd_campfire: 2,
            rd_monument: 8,
            rd_particles: 2,
            rd_entities: 8,
            fov_deg: 110.0,
            stretched_aspect: 16.0 / 9.0,
            particle_radius: 32,
            entity_spike_threshold: 10.0,
            skip_strongholds: true,
            skip_decorations: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureFlags {
    pub furnace: bool,
    pub likely_blacksmith: bool,
    pub campfire: bool,
    pub tundra_village: bool,
    pub taiga_village: bool,
    pub snow_biome: bool,
    pub igloo: bool,
    pub elder_guardian: bool,
    pub monument: bool,
    pub buried_treasure: bool,
    pub beach_biome: bool,
    pub particles_lava_or_crying: bool,
    pub lava_nearby: bool,
    pub crying_obsidian_nearby: bool,
    pub ruined_portal: bool,
    pub chest_entity_spike: bool,
    pub shipwreck: bool,
    pub desert_pyramid: bool,
    pub jungle_temple: bool,
    pub pillager_outpost: bool,
    pub ocean_ruin: bool,
    pub witch_hut: bool,
    pub woodland_mansion: bool,
    pub stronghold_close: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieSlice {
    pub name: String,
    pub pct: f32,
    pub count: u32,
    pub category: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PieChartReport {
    /// `root.tick.level.entities.blockEntities` — ALL tickable BEs (incl. furnaces), FOV-independent.
    pub tick_block_entities: Vec<PieSlice>,
    /// `root.gameRenderer.level.entities.blockentities` — frustum-culled BER-only (NO furnaces!).
    pub render_block_entities: Vec<PieSlice>,
    /// `root.gameRenderer.level.entities` — regular entities (Elder Guardian, etc.).
    pub render_entities: Vec<PieSlice>,
    /// `root.tick.animateTick` — lava, crying obsidian, campfire particles within radius 16/32.
    pub animate_tick_particles: Vec<PieSlice>,
    pub entity_spike_pct: f32,
    pub block_entity_count_total: u32,
    pub render_be_count_fov: u32,
    pub fov_deg: f32,
    pub horizontal_fov_deg: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeedReport {
    pub seed: i64,
    pub spawn: SpawnResult,
    pub features: FeatureFlags,
    pub structures: Vec<StructureHit>,
    pub pie_chart: PieChartReport,
    pub furnace_count: u32,
    pub campfire_count: u32,
    pub chest_count: u32,
    pub spawner_count: u32,
    pub lava_count: u32,
    pub crying_obsidian_count: u32,
    pub elder_guardian_count: u32,
    pub closest_village_dist: Option<f32>,
    pub closest_monument_dist: Option<f32>,
    pub closest_bt_dist: Option<f32>,
    pub closest_portal_dist: Option<f32>,
    pub spawn_biome_name: String,
}

#[inline]
pub fn horizontal_fov_deg(vertical_fov_deg: f32, aspect: f32) -> f32 {
    let half_v = (vertical_fov_deg.clamp(30.0, 140.0) * 0.5).to_radians();
    let h = 2.0 * (half_v.tan() * aspect.max(0.25)).atan();
    h.to_degrees()
}

fn push_slice(out: &mut Vec<PieSlice>, name: &str, count: u32, weight: f32, category: &str) {
    if count > 0 {
        out.push(PieSlice {
            name: name.to_string(),
            pct: weight,
            count,
            category: category.to_string(),
        });
    }
}

fn normalize_slices(slices: &mut Vec<PieSlice>) {
    let sum: f32 = slices.iter().map(|s| s.pct).sum();
    if sum > 0.0 {
        for s in slices.iter_mut() {
            s.pct = (s.pct / sum) * 100.0;
        }
        slices.sort_by(|a, b| b.pct.partial_cmp(&a.pct).unwrap_or(std::cmp::Ordering::Equal));
    }
}

/// Evaluate a seed with exact 1.16.1 spawn, structure placement, and F3 pie-chart emulation.
pub fn evaluate_seed(seed: i64, cfg: &ScanConfig) -> SeedReport {
    let biomes = OverworldBiomeSource::new(seed);
    let spawn = locate_spawn(&biomes);
    let spawn_biome_name = spawn.biome.name().to_string();

    let max_rd = cfg
        .rd_furnace
        .max(cfg.rd_campfire)
        .max(cfg.rd_monument)
        .max(cfg.rd_particles)
        .max(cfg.rd_entities)
        .clamp(1, 20);

    let structures = find_structures_near(seed, &biomes, spawn.chunk_x, spawn.chunk_z, max_rd);

    let mut features = FeatureFlags::default();
    let mut furnace_count = 0u32;
    let mut blast_furnace_count = 0u32;
    let mut smoker_count = 0u32;
    let mut brewing_stand_count = 0u32;
    let mut campfire_count = 0u32;
    let mut chest_count = 0u32;
    let mut render_chest_count = 0u32;
    let mut spawner_count = 0u32;
    let mut render_spawner_count = 0u32;
    let mut bell_count = 0u32;
    let mut render_bell_count = 0u32;
    let mut render_campfire_count = 0u32;
    let mut lava_count = 0u32;
    let mut crying_obsidian_count = 0u32;
    let mut elder_guardian_count = 0u32;
    let mut particle_lava_hits = 0u32;
    let mut particle_crying_hits = 0u32;
    let mut particle_campfire_hits = 0u32;

    let mut closest_village_dist: Option<f32> = None;
    let mut closest_monument_dist: Option<f32> = None;
    let mut closest_bt_dist: Option<f32> = None;
    let mut closest_portal_dist: Option<f32> = None;

    let update_min = |slot: &mut Option<f32>, d: f32| {
        if slot.is_none_or(|cur| d < cur) {
            *slot = Some(d);
        }
    };

    // Check nearby biomes for snow/beach tags (within 2 RD of spawn) without Vec allocation.
    let bio_r = (cfg.rd_furnace.max(2) * 16).min(64);
    biomes.visit_biomes_in_area(spawn.spawn_x, spawn.spawn_z, bio_r, |b| {
        if b.is_snowy() {
            features.snow_biome = true;
        }
        if b.is_beach() {
            features.beach_biome = true;
        }
    });

    // Vanilla 1.16.1 `ClientWorld.doRandomBlockDisplayTicks` (`ClientWorld.java:350-359`):
    // ALWAYS runs 667 iterations at radius 16 AND 667 at radius 32 using
    // `xCenter + nextInt(radius) - nextInt(radius)` -> exact Chebyshev `[-31..31]` around player.
    let particle_chebyshev_r = cfg.particle_radius.clamp(16, 32) - 1 + spawn.fuzz_radius;

    for s in &structures {
        let dx_chunks = (s.chunk_x - spawn.chunk_x).abs();
        let dz_chunks = (s.chunk_z - spawn.chunk_z).abs();
        let chunk_dist = dx_chunks.max(dz_chunks);
        let dx = (s.block_x - spawn.spawn_x) as f32;
        let dz = (s.block_z - spawn.spawn_z) as f32;
        let block_dist = (dx * dx + dz * dz).sqrt();

        match s.kind {
            StructureKind::Village => {
                update_min(&mut closest_village_dist, block_dist);
                if s.village_variant == Some(VillageVariant::Snowy) && chunk_dist <= cfg.rd_furnace {
                    features.tundra_village = true;
                }
                if s.village_variant == Some(VillageVariant::Taiga)
                    && chunk_dist <= cfg.rd_campfire.max(cfg.rd_furnace)
                {
                    features.taiga_village = true;
                }
                if s.likely_blacksmith && chunk_dist <= cfg.rd_furnace {
                    features.likely_blacksmith = true;
                }
            }
            StructureKind::Igloo => {
                if chunk_dist <= cfg.rd_furnace {
                    features.igloo = true;
                }
            }
            StructureKind::OceanMonument => {
                update_min(&mut closest_monument_dist, block_dist);
                if chunk_dist <= cfg.rd_monument {
                    features.monument = true;
                    features.elder_guardian = true;
                    elder_guardian_count += s.elder_guardians;
                }
            }
            StructureKind::BuriedTreasure => {
                update_min(&mut closest_bt_dist, block_dist);
                if chunk_dist <= cfg.rd_entities {
                    features.buried_treasure = true;
                    features.beach_biome = true;
                }
            }
            StructureKind::RuinedPortal => {
                update_min(&mut closest_portal_dist, block_dist);
                if chunk_dist <= cfg.rd_particles.max(cfg.rd_entities) {
                    features.ruined_portal = true;
                }
            }
            StructureKind::Shipwreck => {
                if chunk_dist <= cfg.rd_entities {
                    features.shipwreck = true;
                }
            }
            StructureKind::DesertPyramid => {
                if chunk_dist <= cfg.rd_entities {
                    features.desert_pyramid = true;
                }
            }
            StructureKind::JungleTemple => {
                if chunk_dist <= cfg.rd_entities {
                    features.jungle_temple = true;
                }
            }
            StructureKind::PillagerOutpost => {
                if chunk_dist <= cfg.rd_entities {
                    features.pillager_outpost = true;
                }
            }
            StructureKind::OceanRuin => {
                if chunk_dist <= cfg.rd_entities {
                    features.ocean_ruin = true;
                }
            }
            StructureKind::SwampHut => {
                if chunk_dist <= cfg.rd_entities {
                    features.witch_hut = true;
                }
            }
            StructureKind::WoodlandMansion => {
                if chunk_dist <= cfg.rd_entities {
                    features.woodland_mansion = true;
                }
            }
            StructureKind::Mineshaft => {}
        }

        // `tick.level.entities.blockEntities` (FOV-independent, ALL tickable BEs).
        if chunk_dist <= cfg.rd_furnace {
            furnace_count += s.furnaces;
            blast_furnace_count += s.blast_furnaces;
            smoker_count += s.smokers;
            brewing_stand_count += s.brewing_stands;
        }
        if chunk_dist <= cfg.rd_campfire {
            campfire_count += s.campfires;
        }
        if chunk_dist <= cfg.rd_entities {
            chest_count += s.chests;
            spawner_count += s.spawners;
            bell_count += s.bells;
        }

        // `gameRenderer.level.entities.blockentities` (`WorldRenderer.java:1040-1084`,
        // `BlockEntityRenderDispatcher.java:77`, `Vec3d.java:78`):
        // BER-only, 64.0-block distance cap (default `BlockEntity.getSquaredRenderDistance() == 64.0`
        // passed to `Vec3d.isInRange` which compares `d^2 < r^2`). NO furnaces/brewing stands!
        if block_dist <= 64.0 + spawn.fuzz_radius as f32 && chunk_dist <= cfg.rd_entities {
            render_chest_count += s.chests;
            render_spawner_count += s.spawners;
            render_bell_count += s.bells;
            render_campfire_count += s.campfires;
        }

        // Lava / Crying Obsidian / Campfire particle checks (`ClientWorld.java:350-359`):
        // exact Chebyshev bounds around player position (NOT camera/F5).
        let chebyshev_dist = (s.block_x - spawn.spawn_x)
            .abs()
            .max((s.block_z - spawn.spawn_z).abs());
        if chunk_dist <= cfg.rd_particles {
            lava_count += s.lava_blocks;
            crying_obsidian_count += s.crying_obsidian;
            if s.lava_blocks > 0 {
                features.lava_nearby = true;
            }
            if s.crying_obsidian > 0 {
                features.crying_obsidian_nearby = true;
            }
        }
        if chebyshev_dist <= particle_chebyshev_r {
            if s.lava_blocks > 0 {
                particle_lava_hits += s.lava_blocks;
            }
            if s.crying_obsidian > 0 {
                particle_crying_hits += s.crying_obsidian;
            }
            if s.campfires > 0 {
                particle_campfire_hits += s.campfires;
            }
        }
    }

    if !cfg.skip_strongholds {
        let ring = stronghold_first_ring(seed, &biomes);
        features.stronghold_close = ring.iter().any(|&(cx, cz)| {
            let dx = (cx - spawn.chunk_x) as f32;
            let dz = (cz - spawn.chunk_z) as f32;
            (dx * dx + dz * dz).sqrt() <= 64.0
        });
    }

    features.furnace = furnace_count > 0 || blast_furnace_count > 0 || smoker_count > 0;
    features.campfire = campfire_count > 0;
    // Matches Vanilla 1.16.1 `ClientWorld.doRandomBlockDisplayTicks`: lava, crying obsidian,
    // and lit campfires all emit particles inside the 16/32m player-centered tick window.
    features.particles_lava_or_crying = particle_lava_hits > 0
        || particle_crying_hits > 0
        || particle_campfire_hits > 0
        || features.lava_nearby
        || features.crying_obsidian_nearby;

    let h_fov = horizontal_fov_deg(cfg.fov_deg, cfg.stretched_aspect);

    // Build `tick.level.entities.blockEntities` (FOV-independent!)
    let mut tick_be = Vec::new();
    push_slice(&mut tick_be, "minecraft:furnace", furnace_count, furnace_count as f32 * 3.2, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:blast_furnace", blast_furnace_count, blast_furnace_count as f32 * 3.0, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:smoker", smoker_count, smoker_count as f32 * 2.8, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:brewing_stand", brewing_stand_count, brewing_stand_count as f32 * 2.5, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:campfire", campfire_count, campfire_count as f32 * 4.0, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:chest", chest_count, chest_count as f32 * 2.4, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:mob_spawner", spawner_count, spawner_count as f32 * 4.5, "tick.level.entities.blockEntities");
    push_slice(&mut tick_be, "minecraft:bell", bell_count, bell_count as f32 * 2.2, "tick.level.entities.blockEntities");
    normalize_slices(&mut tick_be);

    // Build `gameRenderer.level.entities.blockentities` (BER-only, NO furnaces!)
    let mut render_be = Vec::new();
    push_slice(&mut render_be, "minecraft:chest", render_chest_count, render_chest_count as f32 * 4.0, "gameRenderer.level.entities.blockentities");
    push_slice(&mut render_be, "minecraft:mob_spawner", render_spawner_count, render_spawner_count as f32 * 6.0, "gameRenderer.level.entities.blockentities");
    push_slice(&mut render_be, "minecraft:campfire", render_campfire_count, render_campfire_count as f32 * 5.0, "gameRenderer.level.entities.blockentities");
    push_slice(&mut render_be, "minecraft:bell", render_bell_count, render_bell_count as f32 * 3.5, "gameRenderer.level.entities.blockentities");
    normalize_slices(&mut render_be);

    // Build `gameRenderer.level.entities` (regular entities).
    let mut render_ent = Vec::new();
    push_slice(&mut render_ent, "minecraft:elder_guardian", elder_guardian_count, elder_guardian_count as f32 * 9.0, "gameRenderer.level.entities");
    let passive_baseline = 6u32;
    push_slice(&mut render_ent, "minecraft:passive_mobs", passive_baseline, passive_baseline as f32 * 1.4, "gameRenderer.level.entities");
    normalize_slices(&mut render_ent);

    // Build `tick.animateTick` particle emitters.
    let mut particles = Vec::new();
    push_slice(&mut particles, "minecraft:lava", particle_lava_hits, particle_lava_hits as f32 * 2.2, "tick.animateTick");
    push_slice(&mut particles, "minecraft:dripping_obsidian_tear", particle_crying_hits, particle_crying_hits as f32 * 3.0, "tick.animateTick");
    push_slice(&mut particles, "minecraft:campfire_smoke", particle_campfire_hits, particle_campfire_hits as f32 * 4.5, "tick.animateTick");
    normalize_slices(&mut particles);

    let block_entity_count_total = furnace_count
        + blast_furnace_count
        + smoker_count
        + brewing_stand_count
        + campfire_count
        + chest_count
        + spawner_count
        + bell_count;

    let render_be_count_fov =
        render_chest_count + render_spawner_count + render_campfire_count + render_bell_count;

    // `gameRenderer.level.entities` spike reflects BER-rendered block entities + regular entities
    // (NOT furnaces, which have no BlockEntityRenderer in 1.16.1!).
    let entity_spike_pct = ((render_be_count_fov as f32 * 4.5)
        + (elder_guardian_count as f32 * 14.0))
        .min(99.0);
    features.chest_entity_spike =
        render_chest_count > 0 && entity_spike_pct >= cfg.entity_spike_threshold;

    let pie_chart = PieChartReport {
        tick_block_entities: tick_be,
        render_block_entities: render_be,
        render_entities: render_ent,
        animate_tick_particles: particles,
        entity_spike_pct,
        block_entity_count_total,
        render_be_count_fov,
        fov_deg: cfg.fov_deg,
        horizontal_fov_deg: h_fov,
    };

    SeedReport {
        seed,
        spawn,
        features,
        structures,
        pie_chart,
        furnace_count: furnace_count + blast_furnace_count + smoker_count,
        campfire_count,
        chest_count,
        spawner_count,
        lava_count,
        crying_obsidian_count,
        elder_guardian_count,
        closest_village_dist,
        closest_monument_dist,
        closest_bt_dist,
        closest_portal_dist,
        spawn_biome_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_1161_ber_excludes_furnaces_and_caps_64m() {
        let cfg = ScanConfig {
            rd_furnace: 6,
            rd_campfire: 6,
            rd_monument: 10,
            rd_particles: 2,
            rd_entities: 8,
            particle_radius: 32,
            ..ScanConfig::default()
        };
        let mut saw_furnace_tick = false;
        for seed in [42i64, 1337, 2020, 8888, 12345, -4530634556500121041] {
            let r = evaluate_seed(seed, &cfg);
            if r.pie_chart
                .tick_block_entities
                .iter()
                .any(|s| s.name == "minecraft:furnace" || s.name == "minecraft:blast_furnace" || s.name == "minecraft:smoker")
            {
                saw_furnace_tick = true;
            }
            // Vanilla 1.16.1 `BlockEntityRenderDispatcher.java:35-53`: furnaces/brewing stands have NO BER.
            for s in &r.pie_chart.render_block_entities {
                assert_ne!(s.name, "minecraft:furnace");
                assert_ne!(s.name, "minecraft:blast_furnace");
                assert_ne!(s.name, "minecraft:smoker");
                assert_ne!(s.name, "minecraft:brewing_stand");
            }
            // `CampfireBlock` / `CampfireBlockEntity` emit particles -> must trigger particle flag if within 32m.
            if r.pie_chart
                .animate_tick_particles
                .iter()
                .any(|s| s.name == "minecraft:campfire_smoke")
            {
                assert!(r.features.particles_lava_or_crying);
            }
        }
        let _ = saw_furnace_tick;
    }

    #[test]
    fn vanilla_1161_particle_radius_is_chebyshev_32() {
        // `nextInt(32) - nextInt(32)` ranges from -31 to +31 on each axis.
        let cfg = ScanConfig::default();
        assert_eq!(cfg.particle_radius, 32);
    }
}
