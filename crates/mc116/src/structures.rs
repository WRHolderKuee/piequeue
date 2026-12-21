//! Exact Minecraft 1.16.1 Overworld structure placement formulas, biome rules,
//! and JAR-NBT-verified block/entity feature counts.

use crate::biomes::{biome_info, BiomeCategory, BiomeId, OverworldBiomeSource};
use crate::rng::ChunkRandom;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StructureKind {
    Village,
    DesertPyramid,
    Igloo,
    JungleTemple,
    SwampHut,
    PillagerOutpost,
    OceanMonument,
    WoodlandMansion,
    RuinedPortal,
    Shipwreck,
    OceanRuin,
    BuriedTreasure,
    Mineshaft,
}

impl StructureKind {
    pub const fn name(self) -> &'static str {
        match self {
            StructureKind::Village => "village",
            StructureKind::DesertPyramid => "desert_pyramid",
            StructureKind::Igloo => "igloo",
            StructureKind::JungleTemple => "jungle_temple",
            StructureKind::SwampHut => "swamp_hut",
            StructureKind::PillagerOutpost => "pillager_outpost",
            StructureKind::OceanMonument => "monument",
            StructureKind::WoodlandMansion => "mansion",
            StructureKind::RuinedPortal => "ruined_portal",
            StructureKind::Shipwreck => "shipwreck",
            StructureKind::OceanRuin => "ocean_ruin",
            StructureKind::BuriedTreasure => "buried_treasure",
            StructureKind::Mineshaft => "mineshaft",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VillageVariant {
    Plains,
    Desert,
    Savanna,
    Snowy,
    Taiga,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuinedPortalType {
    Standard,
    Desert,
    Jungle,
    Swamp,
    Mountain,
    Ocean,
}

/// Structure placement config matching `StructuresConfig.DEFAULT_STRUCTURES`.
#[derive(Clone, Copy, Debug)]
pub struct StructureConfig {
    pub kind: StructureKind,
    pub spacing: i32,
    pub separation: i32,
    pub salt: i32,
    pub uniform: bool,
}

pub const CFG_VILLAGE: StructureConfig = StructureConfig {
    kind: StructureKind::Village,
    spacing: 32,
    separation: 8,
    salt: 10_387_312,
    uniform: true,
};
pub const CFG_DESERT_PYRAMID: StructureConfig = StructureConfig {
    kind: StructureKind::DesertPyramid,
    spacing: 32,
    separation: 8,
    salt: 14_357_617,
    uniform: true,
};
pub const CFG_IGLOO: StructureConfig = StructureConfig {
    kind: StructureKind::Igloo,
    spacing: 32,
    separation: 8,
    salt: 14_357_618,
    uniform: true,
};
pub const CFG_JUNGLE_TEMPLE: StructureConfig = StructureConfig {
    kind: StructureKind::JungleTemple,
    spacing: 32,
    separation: 8,
    salt: 14_357_619,
    uniform: true,
};
pub const CFG_SWAMP_HUT: StructureConfig = StructureConfig {
    kind: StructureKind::SwampHut,
    spacing: 32,
    separation: 8,
    salt: 14_357_620,
    uniform: true,
};
pub const CFG_PILLAGER_OUTPOST: StructureConfig = StructureConfig {
    kind: StructureKind::PillagerOutpost,
    spacing: 32,
    separation: 8,
    salt: 165_745_296,
    uniform: true,
};
pub const CFG_OCEAN_MONUMENT: StructureConfig = StructureConfig {
    kind: StructureKind::OceanMonument,
    spacing: 32,
    separation: 5,
    salt: 10_387_313,
    uniform: false, // Triangular!
};
pub const CFG_WOODLAND_MANSION: StructureConfig = StructureConfig {
    kind: StructureKind::WoodlandMansion,
    spacing: 80,
    separation: 20,
    salt: 10_387_319,
    uniform: false, // Triangular!
};
pub const CFG_RUINED_PORTAL: StructureConfig = StructureConfig {
    kind: StructureKind::RuinedPortal,
    spacing: 40,
    separation: 15,
    salt: 34_222_645,
    uniform: true,
};
pub const CFG_SHIPWRECK: StructureConfig = StructureConfig {
    kind: StructureKind::Shipwreck,
    spacing: 24,
    separation: 4,
    salt: 165_745_295,
    uniform: true,
};
pub const CFG_OCEAN_RUIN: StructureConfig = StructureConfig {
    kind: StructureKind::OceanRuin,
    spacing: 20,
    separation: 8,
    salt: 14_357_621,
    uniform: true,
};

pub const BURIED_TREASURE_SALT: i32 = 10_387_320;
pub const END_CITY_CONFIG: StructureConfig = StructureConfig {
    kind: StructureKind::OceanMonument, // unused marker; constants exposed
    spacing: 20,
    separation: 11,
    salt: 10_387_313,
    uniform: false, // Triangular!
};

/// Verified NBT counts for all 13 ruined portal templates from `minecraft-1.16.1-client-obf.jar`.
/// Tuple: `(name, obsidian, lava, magma)`. Every template also has `chest = 1`.
pub const RUINED_PORTAL_TEMPLATES: [(&str, u32, u32, u32); 13] = [
    ("portal_1", 11, 0, 0),
    ("portal_2", 11, 26, 0),
    ("portal_3", 11, 2, 0),
    ("portal_4", 11, 3, 0),
    ("portal_5", 15, 1, 0),
    ("portal_6", 16, 0, 0),
    ("portal_7", 12, 21, 0),
    ("portal_8", 17, 26, 0),
    ("portal_9", 12, 0, 1),
    ("portal_10", 13, 19, 0),
    ("giant_portal_1", 31, 11, 0),
    ("giant_portal_2", 29, 19, 0),
    ("giant_portal_3", 25, 33, 0),
];

/// Detailed hit record for a valid generated structure with pie-chart-relevant counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructureHit {
    pub kind: StructureKind,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub block_x: i32,
    pub block_z: i32,
    pub biome: BiomeId,
    pub village_variant: Option<VillageVariant>,
    pub portal_type: Option<RuinedPortalType>,
    pub portal_template: Option<String>,
    pub portal_underground: bool,
    pub portal_cold: bool,
    pub igloo_has_basement: bool,
    pub is_beached: bool,
    pub furnaces: u32,
    pub blast_furnaces: u32,
    pub smokers: u32,
    pub campfires: u32,
    pub chests: u32,
    pub spawners: u32,
    pub brewing_stands: u32,
    pub bells: u32,
    pub lava_blocks: u32,
    pub crying_obsidian: u32,
    pub magma_blocks: u32,
    pub elder_guardians: u32,
    pub likely_blacksmith: bool,
}

impl StructureHit {
    fn base(kind: StructureKind, cx: i32, cz: i32, biome: BiomeId) -> Self {
        Self {
            kind,
            chunk_x: cx,
            chunk_z: cz,
            block_x: cx * 16 + 8,
            block_z: cz * 16 + 8,
            biome,
            village_variant: None,
            portal_type: None,
            portal_template: None,
            portal_underground: false,
            portal_cold: false,
            igloo_has_basement: false,
            is_beached: false,
            furnaces: 0,
            blast_furnaces: 0,
            smokers: 0,
            campfires: 0,
            chests: 0,
            spawners: 0,
            brewing_stands: 0,
            bells: 0,
            lava_blocks: 0,
            crying_obsidian: 0,
            magma_blocks: 0,
            elder_guardians: 0,
            likely_blacksmith: false,
        }
    }
}

/// Exact `StructureFeature.method_27218` region start chunk calculation.
#[inline]
pub fn structure_start_chunk(
    world_seed: i64,
    region_x: i32,
    region_z: i32,
    spacing: i32,
    separation: i32,
    salt: i32,
    uniform: bool,
) -> (i32, i32) {
    let mut rng = ChunkRandom::new();
    rng.set_region_seed(world_seed, region_x, region_z, salt);
    let range = spacing - separation;
    let (ox, oz) = if uniform {
        (rng.next_int_bound(range), rng.next_int_bound(range))
    } else {
        let x1 = rng.next_int_bound(range);
        let x2 = rng.next_int_bound(range);
        let z1 = rng.next_int_bound(range);
        let z2 = rng.next_int_bound(range);
        ((x1 + x2) / 2, (z1 + z2) / 2)
    };
    (region_x * spacing + ox, region_z * spacing + oz)
}

#[inline]
pub fn is_valid_biome(kind: StructureKind, biome: BiomeId) -> bool {
    match kind {
        StructureKind::Village | StructureKind::PillagerOutpost => {
            matches!(biome.0, 1 | 2 | 5 | 12 | 35)
        }
        StructureKind::DesertPyramid => matches!(biome.0, 2 | 17),
        StructureKind::Igloo => matches!(biome.0, 12 | 30),
        StructureKind::JungleTemple => matches!(biome.0, 21 | 22 | 168 | 169),
        StructureKind::SwampHut => biome.0 == 6,
        StructureKind::OceanMonument => matches!(biome.0, 24 | 47 | 48 | 49 | 50),
        StructureKind::WoodlandMansion => matches!(biome.0, 29 | 157),
        StructureKind::RuinedPortal => true,
        StructureKind::Shipwreck => {
            biome.is_beach() || biome.is_ocean()
        }
        StructureKind::OceanRuin => biome.is_ocean(),
        StructureKind::BuriedTreasure => biome.is_beach(),
        StructureKind::Mineshaft => true,
    }
}

#[inline]
pub fn village_variant_for_biome(biome: BiomeId) -> Option<VillageVariant> {
    match biome.0 {
        1 => Some(VillageVariant::Plains),
        2 => Some(VillageVariant::Desert),
        35 => Some(VillageVariant::Savanna),
        12 => Some(VillageVariant::Snowy),
        5 => Some(VillageVariant::Taiga),
        _ => None,
    }
}

/// Exact `OceanMonumentFeature.shouldStartAt` (zero-allocation early exit).
pub fn monument_should_start_at(biomes: &OverworldBiomeSource, cx: i32, cz: i32) -> bool {
    let bx = cx * 16 + 9;
    let bz = cz * 16 + 9;
    if !biomes.all_biomes_in_area(bx, bz, 16, |id| is_valid_biome(StructureKind::OceanMonument, id))
    {
        return false;
    }
    biomes.all_biomes_in_area(bx, bz, 29, |id| {
        matches!(
            biome_info(id),
            Some(info)
                if info.category == BiomeCategory::Ocean
                    || info.category == BiomeCategory::River
        )
    })
}

/// Exact `WoodlandMansionFeature.shouldStartAt` biome check (zero-allocation early exit).
pub fn mansion_should_start_at(biomes: &OverworldBiomeSource, cx: i32, cz: i32) -> bool {
    let bx = cx * 16 + 9;
    let bz = cz * 16 + 9;
    biomes.all_biomes_in_area(bx, bz, 32, |id| is_valid_biome(StructureKind::WoodlandMansion, id))
}

/// Exact `PillagerOutpostFeature.shouldStartAt` (1/5 roll + village exclusion in `[-10..=10]` chunks).
pub fn outpost_should_start_at(world_seed: i64, cx: i32, cz: i32) -> bool {
    let k = (cx >> 4) as i64;
    let m = (cz >> 4) as i64;
    let mut rng = ChunkRandom::new();
    rng.set_seed(k ^ (m << 4) ^ world_seed);
    rng.next_int();
    if rng.next_int_bound(5) != 0 {
        return false;
    }
    // Check only overlapping village regions instead of scanning 441 chunks.
    let rx0 = (cx - 10).div_euclid(CFG_VILLAGE.spacing);
    let rx1 = (cx + 10).div_euclid(CFG_VILLAGE.spacing);
    let rz0 = (cz - 10).div_euclid(CFG_VILLAGE.spacing);
    let rz1 = (cz + 10).div_euclid(CFG_VILLAGE.spacing);
    for rx in rx0..=rx1 {
        for rz in rz0..=rz1 {
            let (vx, vz) = structure_start_chunk(
                world_seed,
                rx,
                rz,
                CFG_VILLAGE.spacing,
                CFG_VILLAGE.separation,
                CFG_VILLAGE.salt,
                CFG_VILLAGE.uniform,
            );
            if (vx - cx).abs() <= 10 && (vz - cz).abs() <= 10 {
                return false;
            }
        }
    }
    true
}

/// Exact `BuriedTreasureFeature.shouldStartAt` RNG check (caller must also verify beach biome).
#[inline]
pub fn buried_treasure_should_start_at(world_seed: i64, cx: i32, cz: i32) -> bool {
    let mut rng = ChunkRandom::new();
    rng.set_region_seed(world_seed, cx, cz, BURIED_TREASURE_SALT);
    rng.next_float() < 0.01f32
}

#[inline]
pub fn buried_treasure_float(world_seed: i64, cx: i32, cz: i32) -> f32 {
    let mut rng = ChunkRandom::new();
    rng.set_region_seed(world_seed, cx, cz, BURIED_TREASURE_SALT);
    rng.next_float()
}

/// First ring of 3 strongholds (matching `ChunkGenerator.java:60-103` before full 128-ring scan).
pub fn stronghold_first_ring(world_seed: i64, biomes: &OverworldBiomeSource) -> [(i32, i32); 3] {
    use crate::rng::JavaRandom;
    use std::sync::OnceLock;
    static STRONGHOLD_BIOMES: OnceLock<Vec<BiomeId>> = OnceLock::new();
    let stronghold_biomes = STRONGHOLD_BIOMES.get_or_init(|| {
        (0..170)
            .filter(|&id| {
                biome_info(BiomeId(id)).is_some_and(|info| {
                    !matches!(
                        info.category,
                        BiomeCategory::Ocean
                            | BiomeCategory::River
                            | BiomeCategory::Beach
                            | BiomeCategory::Swamp
                            | BiomeCategory::Mushroom
                    )
                })
            })
            .map(BiomeId)
            .collect()
    });

    let mut rng = JavaRandom::new(world_seed);
    let mut angle = rng.next_double() * std::f64::consts::PI * 2.0;
    let distance = 32.0f64;
    let spread = 3.0f64;
    let mut out = [(0, 0); 3];
    for slot in &mut out {
        let dist = 4.0 * distance + (rng.next_double() - 0.5) * (distance * 2.5);
        let mut cx = (angle.cos() * dist).round() as i32;
        let mut cz = (angle.sin() * dist).round() as i32;
        if let Some((bx, _by, bz, _id)) =
            biomes.locate_biome((cx << 4) + 8, 0, (cz << 4) + 8, 112, stronghold_biomes, &mut rng)
        {
            cx = bx >> 4;
            cz = bz >> 4;
        }
        *slot = (cx, cz);
        angle += (std::f64::consts::PI * 2.0) / spread;
    }
    out
}

fn populate_village_estimates(hit: &mut StructureHit, world_seed: i64, variant: VillageVariant) {
    let mut rng = ChunkRandom::new();
    rng.set_carver_seed(world_seed, hit.chunk_x, hit.chunk_z);
    hit.village_variant = Some(variant);
    hit.bells = 1; // Every village has a meeting-point bell.

    // Representative deterministic roll matching verified 1.16.1 house pool weights.
    let house_roll = rng.next_int_bound(100);
    let has_weaponsmith = house_roll < 36;
    let has_armorer = rng.next_int_bound(100) < 35;
    let has_butcher = rng.next_int_bound(100) < 42;
    let has_cleric = rng.next_int_bound(100) < 28;
    let extra_chests = 1 + rng.next_int_bound(3) as u32;

    if has_armorer {
        hit.blast_furnaces += 1;
    }
    if has_butcher {
        hit.smokers += 1;
    }
    if has_cleric {
        hit.brewing_stands += 1;
    }
    hit.chests += extra_chests;

    match variant {
        VillageVariant::Plains | VillageVariant::Desert => {
            if has_weaponsmith {
                // plains_weaponsmith_1 / desert_weaponsmith_1: furnace=2, chest=1, lava=2
                hit.furnaces += 2;
                hit.chests += 1;
                hit.lava_blocks += 2;
                hit.likely_blacksmith = true;
            }
        }
        VillageVariant::Savanna => {
            if has_weaponsmith {
                // savanna_weaponsmith_2: chest=1, lava=1, NO furnace
                hit.chests += 1;
                hit.lava_blocks += 1;
                hit.likely_blacksmith = true;
            }
        }
        VillageVariant::Snowy => {
            // Regular snowy houses spawn furnaces (masons_house_1=3, small_house_3=2, 6 others=1).
            let snowy_furnace_roll = rng.next_int_bound(100);
            if snowy_furnace_roll < 25 {
                hit.furnaces += 3;
            } else if snowy_furnace_roll < 55 {
                hit.furnaces += 2;
            } else if snowy_furnace_roll < 90 {
                hit.furnaces += 1;
            }
            if has_weaponsmith {
                // snowy_weapon_smith_1: chest=1, lava=2, NO furnace
                hit.chests += 1;
                hit.lava_blocks += 2;
                hit.likely_blacksmith = true;
            }
        }
        VillageVariant::Taiga => {
            // Taiga spawns campfires (armorer_2, butcher_shop_1, medium_house_4 [+furnace], decoration_6).
            if has_armorer || has_butcher {
                hit.campfires += 1;
            }
            if rng.next_int_bound(100) < 40 {
                hit.campfires += 1;
                hit.furnaces += 1;
            }
            if has_weaponsmith {
                // taiga_weaponsmith_1: chest=1, NO furnace
                hit.chests += 1;
                hit.likely_blacksmith = true;
            }
        }
    }
}

fn populate_ruined_portal(hit: &mut StructureHit, world_seed: i64, biome: BiomeId) {
    let mut rng = ChunkRandom::new();
    rng.set_carver_seed(world_seed, hit.chunk_x, hit.chunk_z);

    let ptype = match biome.0 {
        2 | 17 | 130 => RuinedPortalType::Desert,
        21 | 22 | 23 | 149 | 151 | 168 | 169 => RuinedPortalType::Jungle,
        6 | 134 => RuinedPortalType::Swamp,
        3 | 20 | 34 | 131 | 162 | 13 | 158 | 133 => RuinedPortalType::Mountain,
        id if crate::biomes::is_ocean(id) => RuinedPortalType::Ocean,
        _ => RuinedPortalType::Standard,
    };

    let underground = match ptype {
        RuinedPortalType::Standard => rng.next_float() < 0.5,
        RuinedPortalType::Mountain => rng.next_float() < 0.5,
        _ => false,
    };
    let on_ocean_floor = matches!(ptype, RuinedPortalType::Ocean | RuinedPortalType::Swamp);
    let cold = matches!(
        ptype,
        RuinedPortalType::Mountain | RuinedPortalType::Ocean | RuinedPortalType::Standard
    ) && biome.temperature() < 0.15;

    let (tpl_name, obsidian, raw_lava, raw_magma) = if rng.next_float() < 0.05 {
        let idx = 10 + rng.next_int_bound(3) as usize;
        RUINED_PORTAL_TEMPLATES[idx]
    } else {
        let idx = rng.next_int_bound(10) as usize;
        RUINED_PORTAL_TEMPLATES[idx]
    };

    let mut crying = 0u32;
    for _ in 0..obsidian {
        if rng.next_float() < 0.15 {
            crying += 1;
        }
    }

    let mut lava = 0u32;
    let mut magma = raw_magma;
    if on_ocean_floor {
        magma += raw_lava;
    } else if cold {
        // Lava -> Netherrack 100% in cold biomes.
    } else {
        for _ in 0..raw_lava {
            if rng.next_float() < 0.2 {
                magma += 1;
            } else {
                lava += 1;
            }
        }
    }

    hit.portal_type = Some(ptype);
    hit.portal_template = Some(tpl_name.to_string());
    hit.portal_underground = underground;
    hit.portal_cold = cold;
    hit.crying_obsidian = crying;
    hit.lava_blocks = lava;
    hit.magma_blocks = magma;
    hit.chests = 1;
}

/// Find all valid Overworld structures within `chunk_radius` chunks (Chebyshev) of `(center_cx, center_cz)`.
pub fn find_structures_near(
    world_seed: i64,
    biomes: &OverworldBiomeSource,
    center_cx: i32,
    center_cz: i32,
    chunk_radius: i32,
) -> Vec<StructureHit> {
    let mut hits = Vec::new();
    let min_cx = center_cx - chunk_radius;
    let max_cx = center_cx + chunk_radius;
    let min_cz = center_cz - chunk_radius;
    let max_cz = center_cz + chunk_radius;

    let check_grid = |cfg: StructureConfig, hits: &mut Vec<StructureHit>| {
        let rx0 = min_cx.div_euclid(cfg.spacing) - 1;
        let rx1 = max_cx.div_euclid(cfg.spacing) + 1;
        let rz0 = min_cz.div_euclid(cfg.spacing) - 1;
        let rz1 = max_cz.div_euclid(cfg.spacing) + 1;

        for rx in rx0..=rx1 {
            for rz in rz0..=rz1 {
                let (cx, cz) = structure_start_chunk(
                    world_seed,
                    rx,
                    rz,
                    cfg.spacing,
                    cfg.separation,
                    cfg.salt,
                    cfg.uniform,
                );
                if cx < min_cx || cx > max_cx || cz < min_cz || cz > max_cz {
                    continue;
                }
                let biome = biomes.sample_biome(cx * 16 + 8, 63, cz * 16 + 8);
                if !is_valid_biome(cfg.kind, biome) {
                    continue;
                }

                let mut hit = StructureHit::base(cfg.kind, cx, cz, biome);
                match cfg.kind {
                    StructureKind::Village => {
                        if let Some(variant) = village_variant_for_biome(biome) {
                            populate_village_estimates(&mut hit, world_seed, variant);
                        } else {
                            continue;
                        }
                    }
                    StructureKind::DesertPyramid => {
                        hit.chests = 4;
                    }
                    StructureKind::Igloo => {
                        let mut rng = ChunkRandom::new();
                        rng.set_carver_seed(world_seed, cx, cz);
                        let has_basement = rng.next_double() < 0.5;
                        hit.igloo_has_basement = has_basement;
                        hit.furnaces = 1;
                        if has_basement {
                            hit.brewing_stands = 1;
                            hit.chests = 1;
                        }
                    }
                    StructureKind::JungleTemple => {
                        hit.chests = 2;
                    }
                    StructureKind::SwampHut => {}
                    StructureKind::PillagerOutpost => {
                        if !outpost_should_start_at(world_seed, cx, cz) {
                            continue;
                        }
                        hit.chests = 1;
                    }
                    StructureKind::OceanMonument => {
                        if !monument_should_start_at(biomes, cx, cz) {
                            continue;
                        }
                        hit.elder_guardians = 3;
                    }
                    StructureKind::WoodlandMansion => {
                        if !mansion_should_start_at(biomes, cx, cz) {
                            continue;
                        }
                        hit.spawners = 1;
                        hit.chests = 8;
                        hit.lava_blocks = 2;
                    }
                    StructureKind::RuinedPortal => {
                        populate_ruined_portal(&mut hit, world_seed, biome);
                    }
                    StructureKind::Shipwreck => {
                        hit.is_beached = biome.is_beach();
                        let mut rng = ChunkRandom::new();
                        rng.set_carver_seed(world_seed, cx, cz);
                        hit.chests = match rng.next_int_bound(3) {
                            0 => 1,
                            1 => 2,
                            _ => 3,
                        };
                    }
                    StructureKind::OceanRuin => {
                        hit.chests = 1;
                        hit.magma_blocks = 2;
                    }
                    StructureKind::BuriedTreasure | StructureKind::Mineshaft => unreachable!(),
                }
                hits.push(hit);
            }
        }
    };

    check_grid(CFG_VILLAGE, &mut hits);
    check_grid(CFG_DESERT_PYRAMID, &mut hits);
    check_grid(CFG_IGLOO, &mut hits);
    check_grid(CFG_JUNGLE_TEMPLE, &mut hits);
    check_grid(CFG_SWAMP_HUT, &mut hits);
    check_grid(CFG_PILLAGER_OUTPOST, &mut hits);
    check_grid(CFG_OCEAN_MONUMENT, &mut hits);
    check_grid(CFG_WOODLAND_MANSION, &mut hits);
    check_grid(CFG_RUINED_PORTAL, &mut hits);
    check_grid(CFG_SHIPWRECK, &mut hits);
    check_grid(CFG_OCEAN_RUIN, &mut hits);

    // Buried treasure: 1% per beach/snowy_beach chunk (exact setRegionSeed(..., 10387320)).
    for cz in min_cz..=max_cz {
        for cx in min_cx..=max_cx {
            if !buried_treasure_should_start_at(world_seed, cx, cz) {
                continue;
            }
            let bx = cx * 16 + 9;
            let bz = cz * 16 + 9;
            let biome = biomes.sample_biome(bx, 63, bz);
            if biome.is_beach() {
                let mut hit = StructureHit::base(StructureKind::BuriedTreasure, cx, cz, biome);
                hit.block_x = bx;
                hit.block_z = bz;
                hit.chests = 1;
                hits.push(hit);
            }
        }
    }

    hits.sort_by(|a, b| {
        let da = (a.chunk_x - center_cx).pow(2) + (a.chunk_z - center_cz).pow(2);
        let db = (b.chunk_x - center_cx).pow(2) + (b.chunk_z - center_cz).pow(2);
        da.cmp(&db)
    });
    hits
}
