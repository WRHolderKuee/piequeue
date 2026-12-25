//! Direct 1:1 port of Vanilla Minecraft 1.16.1 Ruined Portal generation:
//! - `net.minecraft.world.gen.feature.RuinedPortalFeature`
//! - `net.minecraft.structure.RuinedPortalStructurePiece`
//! - `net.minecraft.structure.processor.RuleStructureProcessor`
//! - `net.minecraft.structure.processor.BlockAgeStructureProcessor`
//! - `net.minecraft.structure.processor.LavaSubmergedBlockStructureProcessor`
//! - `net.minecraft.structure.processor.BlackstoneReplacementStructureProcessor`
//!
//! Uses real runtime `.nbt` structure templates via `crate::structure_template`
//! (zero Mojang assets embedded in the repository).

use crate::biomes::BiomeId;
use crate::nbt::NbtCompound;
use crate::rng::{ChunkRandom, JavaRandom};
use crate::structure_template::{
    blackstone_replacement_name, math_hash_code, mc_names_eq, normalize_mc_name,
    transform_around, transform_block_name_and_props, BlockBox, BlockMirror, BlockPos,
    BlockRotation, Direction, PaletteEntry, StructureTemplate, TemplateManager,
};
use crate::structures::RuinedPortalType;

/// Exact `RuinedPortalFeature.COMMON_PORTAL_STRUCTURE_IDS` (10 templates).
pub const COMMON_PORTAL_STRUCTURE_IDS: [&str; 10] = [
    "ruined_portal/portal_1",
    "ruined_portal/portal_2",
    "ruined_portal/portal_3",
    "ruined_portal/portal_4",
    "ruined_portal/portal_5",
    "ruined_portal/portal_6",
    "ruined_portal/portal_7",
    "ruined_portal/portal_8",
    "ruined_portal/portal_9",
    "ruined_portal/portal_10",
];

/// Exact `RuinedPortalFeature.RARE_PORTAL_STRUCTURE_IDS` (3 giant templates, 5% chance).
pub const RARE_PORTAL_STRUCTURE_IDS: [&str; 3] = [
    "ruined_portal/giant_portal_1",
    "ruined_portal/giant_portal_2",
    "ruined_portal/giant_portal_3",
];

/// Exact falloff kernel from `RuinedPortalStructurePiece.placeNetherrackBase`.
pub const NETHERRACK_FALLOFF: [f32; 14] = [
    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 0.4, 0.2,
];

/// Exact `RuinedPortalFeature.Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalType {
    Standard,
    Desert,
    Jungle,
    Swamp,
    Mountain,
    Ocean,
    Nether,
}

impl PortalType {
    pub const fn as_str(self) -> &'static str {
        match self {
            PortalType::Standard => "standard",
            PortalType::Desert => "desert",
            PortalType::Jungle => "jungle",
            PortalType::Swamp => "swamp",
            PortalType::Mountain => "mountain",
            PortalType::Ocean => "ocean",
            PortalType::Nether => "nether",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "standard" => Some(PortalType::Standard),
            "desert" => Some(PortalType::Desert),
            "jungle" => Some(PortalType::Jungle),
            "swamp" => Some(PortalType::Swamp),
            "mountain" => Some(PortalType::Mountain),
            "ocean" => Some(PortalType::Ocean),
            "nether" => Some(PortalType::Nether),
            _ => None,
        }
    }

    pub const fn to_structures_type(self) -> Option<RuinedPortalType> {
        match self {
            PortalType::Standard => Some(RuinedPortalType::Standard),
            PortalType::Desert => Some(RuinedPortalType::Desert),
            PortalType::Jungle => Some(RuinedPortalType::Jungle),
            PortalType::Swamp => Some(RuinedPortalType::Swamp),
            PortalType::Mountain => Some(RuinedPortalType::Mountain),
            PortalType::Ocean => Some(RuinedPortalType::Ocean),
            PortalType::Nether => None,
        }
    }
}

impl From<RuinedPortalType> for PortalType {
    fn from(value: RuinedPortalType) -> Self {
        match value {
            RuinedPortalType::Standard => PortalType::Standard,
            RuinedPortalType::Desert => PortalType::Desert,
            RuinedPortalType::Jungle => PortalType::Jungle,
            RuinedPortalType::Swamp => PortalType::Swamp,
            RuinedPortalType::Mountain => PortalType::Mountain,
            RuinedPortalType::Ocean => PortalType::Ocean,
        }
    }
}

/// Exact Overworld biome → `RuinedPortalFeature.Type` mapping verified across
/// all 72 `*Biome.java` files in Minecraft 1.16.1.
#[inline]
pub fn portal_type_for_biome(biome: BiomeId) -> PortalType {
    match biome.0 {
        // DesertBiome, DesertHillsBiome, DesertLakesBiome
        2 | 17 | 130 => PortalType::Desert,
        // Jungle, JungleHills, JungleEdge, ModifiedJungle, ModifiedJungleEdge,
        // BambooJungle, BambooJungleHills
        21 | 22 | 23 | 149 | 151 | 168 | 169 => PortalType::Jungle,
        // SwampBiome, SwampHillsBiome
        6 | 134 => PortalType::Swamp,
        // Mountains, SnowyMountains, MountainEdge, StoneShore, WoodedMountains,
        // SavannaPlateau, WoodedBadlandsPlateau, BadlandsPlateau, GravellyMountains,
        // TaigaMountains, SnowyTaigaMountains, ModifiedGravellyMountains,
        // ShatteredSavanna, ShatteredSavannaPlateau, ErodedBadlands,
        // ModifiedWoodedBadlandsPlateau, ModifiedBadlandsPlateau
        3 | 13 | 20 | 25 | 34 | 36 | 38 | 39 | 131 | 133 | 158 | 162 | 163 | 164 | 165 | 166
        | 167 => PortalType::Mountain,
        // All ocean biomes (Ocean, FrozenOcean, DeepOcean, WarmOcean, LukewarmOcean,
        // ColdOcean, DeepWarmOcean, DeepLukewarmOcean, DeepColdOcean, DeepFrozenOcean)
        id if crate::biomes::is_ocean(id) => PortalType::Ocean,
        // Everything else (including Badlands, Plains, Forest, Taiga, SnowyTundra, etc.)
        _ => PortalType::Standard,
    }
}

/// Exact `Heightmap.Type` subset used by ruined portals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalHeightmap {
    WorldSurfaceWg,
    OceanFloorWg,
}

/// Exact `RuinedPortalStructurePiece.VerticalPlacement`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalPlacement {
    OnLandSurface,
    PartlyBuried,
    OnOceanFloor,
    InMountain,
    Underground,
    InNether,
}

impl VerticalPlacement {
    pub const fn id(self) -> &'static str {
        match self {
            VerticalPlacement::OnLandSurface => "on_land_surface",
            VerticalPlacement::PartlyBuried => "partly_buried",
            VerticalPlacement::OnOceanFloor => "on_ocean_floor",
            VerticalPlacement::InMountain => "in_mountain",
            VerticalPlacement::Underground => "underground",
            VerticalPlacement::InNether => "in_nether",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "on_land_surface" => Some(VerticalPlacement::OnLandSurface),
            "partly_buried" => Some(VerticalPlacement::PartlyBuried),
            "on_ocean_floor" => Some(VerticalPlacement::OnOceanFloor),
            "in_mountain" => Some(VerticalPlacement::InMountain),
            "underground" => Some(VerticalPlacement::Underground),
            "in_nether" => Some(VerticalPlacement::InNether),
            _ => None,
        }
    }

    /// Exact `RuinedPortalStructurePiece.getHeightmapType`.
    pub const fn heightmap_type(self) -> PortalHeightmap {
        match self {
            VerticalPlacement::OnOceanFloor => PortalHeightmap::OceanFloorWg,
            _ => PortalHeightmap::WorldSurfaceWg,
        }
    }
}

/// Exact `RuinedPortalStructurePiece.Properties`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalProperties {
    pub cold: bool,
    pub mossiness: f32,
    pub air_pocket: bool,
    pub overgrown: bool,
    pub vines: bool,
    pub replace_with_blackstone: bool,
}

impl Default for PortalProperties {
    fn default() -> Self {
        Self {
            cold: false,
            mossiness: 0.2,
            air_pocket: false,
            overgrown: false,
            vines: false,
            replace_with_blackstone: false,
        }
    }
}

/// Declarative representation of one `StructureProcessorRule` in
/// `RuinedPortalStructurePiece.processProperties`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalBlockRule {
    pub input_block: &'static str,
    /// Probability in `[0.0, 1.0]`. `1.0` matches `BlockMatchRuleTest` (always);
    /// `< 1.0` matches `RandomBlockMatchRuleTest` (`random.nextFloat() < chance`).
    pub probability: f32,
    pub output_block: &'static str,
}

/// Complete declarative processor configuration for a ruined portal piece.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalProcessorRules {
    pub ignore_air: bool,
    pub ignore_structure_blocks: bool,
    pub replacement_rules: Vec<PortalBlockRule>,
    pub mossiness: f32,
    pub obsidian_to_crying_chance: f32,
    pub lava_submerged: bool,
    pub replace_with_blackstone: bool,
}

/// Builds the exact `RuleStructureProcessor` + `BlockAgeStructureProcessor` +
/// `BlockIgnoreStructureProcessor` + `LavaSubmergedBlockStructureProcessor` +
/// `BlackstoneReplacementStructureProcessor` config for a ruined portal piece.
pub fn build_portal_rules(
    vertical_placement: VerticalPlacement,
    props: &PortalProperties,
) -> PortalProcessorRules {
    let mut replacement_rules = Vec::with_capacity(3);
    // Rule 1: 30% gold_block -> air
    replacement_rules.push(PortalBlockRule {
        input_block: "minecraft:gold_block",
        probability: 0.3,
        output_block: "minecraft:air",
    });
    // Rule 2: createLavaReplacementRule()
    let lava_rule = if vertical_placement == VerticalPlacement::OnOceanFloor {
        PortalBlockRule {
            input_block: "minecraft:lava",
            probability: 1.0,
            output_block: "minecraft:magma_block",
        }
    } else if props.cold {
        PortalBlockRule {
            input_block: "minecraft:lava",
            probability: 1.0,
            output_block: "minecraft:netherrack",
        }
    } else {
        PortalBlockRule {
            input_block: "minecraft:lava",
            probability: 0.2,
            output_block: "minecraft:magma_block",
        }
    };
    replacement_rules.push(lava_rule);
    // Rule 3: if (!cold) 7% netherrack -> magma_block
    if !props.cold {
        replacement_rules.push(PortalBlockRule {
            input_block: "minecraft:netherrack",
            probability: 0.07,
            output_block: "minecraft:magma_block",
        });
    }

    PortalProcessorRules {
        ignore_air: !props.air_pocket,
        ignore_structure_blocks: true,
        replacement_rules,
        mossiness: props.mossiness,
        obsidian_to_crying_chance: 0.15,
        lava_submerged: true,
        replace_with_blackstone: props.replace_with_blackstone,
    }
}

/// Pure-data output of `RuinedPortalFeature.Start::init`.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalPlan {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub portal_type: PortalType,
    pub template_id: &'static str,
    pub is_giant: bool,
    pub rotation: BlockRotation,
    pub mirror: BlockMirror,
    pub pivot: BlockPos,
    pub origin: BlockPos,
    pub bounding_box: BlockBox,
    pub vertical_placement: VerticalPlacement,
    pub props: PortalProperties,
    pub rules: PortalProcessorRules,
}

/// Trait providing column queries during `RuinedPortalFeature.method_27211`.
pub trait PortalColumnSampler {
    /// Return `heightmap_top_y` (`Heightmap.Type` exclusive top Y, matching `ChunkGenerator.getHeight`).
    fn get_height(&self, x: i32, z: i32, hm: PortalHeightmap) -> i32;

    /// Returns whether the block at `(x, y, z)` satisfies the heightmap predicate:
    /// - `WorldSurfaceWg`: non-air
    /// - `OceanFloorWg`: non-air and non-fluid (matches `MOTION_BLOCKING` / `OCEAN_FLOOR_WG`)
    fn satisfies_heightmap(&self, x: i32, y: i32, z: i32, hm: PortalHeightmap) -> bool;
}

/// Minimal heightmap-only sampler for planning without a full voxel column.
#[derive(Clone, Copy, Debug)]
pub struct FlatHeightSampler {
    pub world_surface_y: i32,
    pub ocean_floor_y: i32,
}

impl PortalColumnSampler for FlatHeightSampler {
    fn get_height(&self, _x: i32, _z: i32, hm: PortalHeightmap) -> i32 {
        match hm {
            PortalHeightmap::WorldSurfaceWg => self.world_surface_y,
            PortalHeightmap::OceanFloorWg => self.ocean_floor_y,
        }
    }

    fn satisfies_heightmap(&self, _x: i32, y: i32, _z: i32, hm: PortalHeightmap) -> bool {
        y < self.get_height(0, 0, hm)
    }
}

#[inline]
fn choose(rng: &mut ChunkRandom, min: i32, max: i32) -> i32 {
    rng.next_int_bound(max - min + 1) + min
}

#[inline]
fn choose_placement_height(rng: &mut ChunkRandom, min: i32, max: i32) -> i32 {
    if min < max {
        choose(rng, min, max)
    } else {
        max
    }
}

/// Exact `RuinedPortalFeature.method_27211` vertical origin calculation.
pub fn compute_portal_y(
    rng: &mut ChunkRandom,
    sampler: &impl PortalColumnSampler,
    vertical_placement: VerticalPlacement,
    air_pocket: bool,
    surface_minus_one: i32,
    box_height: i32,
    bbox: &BlockBox,
) -> i32 {
    let k = match vertical_placement {
        VerticalPlacement::InNether => {
            if air_pocket {
                choose(rng, 32, 100)
            } else if rng.next_float() < 0.5 {
                choose(rng, 27, 29)
            } else {
                choose(rng, 29, 100)
            }
        }
        VerticalPlacement::InMountain => choose_placement_height(rng, 70, surface_minus_one - box_height),
        VerticalPlacement::Underground => choose_placement_height(rng, 15, surface_minus_one - box_height),
        VerticalPlacement::PartlyBuried => surface_minus_one - box_height + choose(rng, 2, 8),
        VerticalPlacement::OnLandSurface | VerticalPlacement::OnOceanFloor => surface_minus_one,
    };

    let hm = vertical_placement.heightmap_type();
    let corners = [
        (bbox.min_x, bbox.min_z),
        (bbox.max_x, bbox.min_z),
        (bbox.min_x, bbox.max_z),
        (bbox.max_x, bbox.max_z),
    ];

    let mut t = k;
    while t > 15 {
        let mut solid_count = 0;
        for &(cx, cz) in &corners {
            if sampler.satisfies_heightmap(cx, t, cz, hm) {
                solid_count += 1;
                if solid_count == 3 {
                    return t;
                }
            }
        }
        t -= 1;
    }
    t
}

/// Exact `RuinedPortalFeature.Start::init` RNG roll & planning logic.
///
/// `template_size_fn` returns the raw template `[sx, sy, sz]` for the selected
/// template ID (from `TemplateManager::get_or_load(id).size`, or a test stub).
/// `biome_temp_fn` computes `biome.getTemperature(origin)` (base temp if `y <= 64`,
/// or lapse-rate adjusted when `y > 64`).
pub fn plan_ruined_portal<FSize, FTemp>(
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    portal_type: PortalType,
    sampler: &impl PortalColumnSampler,
    mut template_size_fn: FSize,
    mut biome_temp_fn: FTemp,
) -> PortalPlan
where
    FSize: FnMut(&str) -> BlockPos,
    FTemp: FnMut(BlockPos) -> f32,
{
    let mut rng = ChunkRandom::new();
    rng.set_carver_seed(world_seed, chunk_x, chunk_z);

    let mut props = PortalProperties::default();
    let vertical_placement = match portal_type {
        PortalType::Desert => {
            props.air_pocket = false;
            props.mossiness = 0.0;
            VerticalPlacement::PartlyBuried
        }
        PortalType::Jungle => {
            props.air_pocket = rng.next_float() < 0.5;
            props.mossiness = 0.8;
            props.overgrown = true;
            props.vines = true;
            VerticalPlacement::OnLandSurface
        }
        PortalType::Swamp => {
            props.air_pocket = false;
            props.mossiness = 0.5;
            props.vines = true;
            VerticalPlacement::OnOceanFloor
        }
        PortalType::Mountain => {
            let bl = rng.next_float() < 0.5;
            props.air_pocket = bl || rng.next_float() < 0.5;
            if bl {
                VerticalPlacement::InMountain
            } else {
                VerticalPlacement::OnLandSurface
            }
        }
        PortalType::Ocean => {
            props.air_pocket = false;
            props.mossiness = 0.8;
            VerticalPlacement::OnOceanFloor
        }
        PortalType::Nether => {
            props.air_pocket = rng.next_float() < 0.5;
            props.mossiness = 0.0;
            props.replace_with_blackstone = true;
            VerticalPlacement::InNether
        }
        PortalType::Standard => {
            let bl2 = rng.next_float() < 0.5;
            props.air_pocket = bl2 || rng.next_float() < 0.5;
            if bl2 {
                VerticalPlacement::Underground
            } else {
                VerticalPlacement::OnLandSurface
            }
        }
    };

    let (template_id, is_giant) = if rng.next_float() < 0.05 {
        let idx = rng.next_int_bound(RARE_PORTAL_STRUCTURE_IDS.len() as i32) as usize;
        (RARE_PORTAL_STRUCTURE_IDS[idx], true)
    } else {
        let idx = rng.next_int_bound(COMMON_PORTAL_STRUCTURE_IDS.len() as i32) as usize;
        (COMMON_PORTAL_STRUCTURE_IDS[idx], false)
    };

    let size = template_size_fn(template_id);
    let rotation = BlockRotation::ALL[rng.next_int_bound(BlockRotation::ALL.len() as i32) as usize];
    let mirror = if rng.next_float() < 0.5 {
        BlockMirror::None
    } else {
        BlockMirror::FrontBack
    };

    let pivot = [size[0] / 2, 0, size[2] / 2];
    // ChunkPos.getCenterBlockPos() in Yarn 1.16.1 returns (startX, 0, startZ)!
    let chunk_origin = [chunk_x << 4, 0, chunk_z << 4];
    let unshifted_box = calculate_portal_bounding_box(size, chunk_origin, rotation, pivot, mirror);
    let center = unshifted_box.center();
    let surface_minus_one = sampler.get_height(center[0], center[2], vertical_placement.heightmap_type()) - 1;
    let y = compute_portal_y(
        &mut rng,
        sampler,
        vertical_placement,
        props.air_pocket,
        surface_minus_one,
        unshifted_box.block_count_y(),
        &unshifted_box,
    );
    let origin = [chunk_origin[0], y, chunk_origin[2]];
    let bounding_box = unshifted_box.translated(0, y, 0);

    if matches!(
        portal_type,
        PortalType::Mountain | PortalType::Ocean | PortalType::Standard
    ) {
        props.cold = biome_temp_fn(origin) < 0.15;
    }

    let rules = build_portal_rules(vertical_placement, &props);

    PortalPlan {
        chunk_x,
        chunk_z,
        portal_type,
        template_id,
        is_giant,
        rotation,
        mirror,
        pivot,
        origin,
        bounding_box,
        vertical_placement,
        props,
        rules,
    }
}

/// Convenience wrapper deriving `PortalType` and base temperature from `BiomeId`.
/// Loads the real template size from `TemplateManager`.
pub fn plan_ruined_portal_from_manager(
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    biome: BiomeId,
    sampler: &impl PortalColumnSampler,
    templates: &mut TemplateManager,
) -> Result<PortalPlan, String> {
    let portal_type = portal_type_for_biome(biome);
    let mut err: Option<String> = None;
    let plan = plan_ruined_portal(
        world_seed,
        chunk_x,
        chunk_z,
        portal_type,
        sampler,
        |id| match templates.get_or_load(id) {
            Ok(tpl) => tpl.size,
            Err(e) => {
                err = Some(e);
                [0, 0, 0]
            }
        },
        |_pos| biome.temperature(),
    );
    if let Some(e) = err {
        return Err(e);
    }
    Ok(plan)
}

/// Exact `Structure.method_27267` bounding-box computation from raw `size`.
pub fn calculate_portal_bounding_box(
    size: BlockPos,
    origin: BlockPos,
    rotation: BlockRotation,
    pivot: BlockPos,
    mirror: BlockMirror,
) -> BlockBox {
    let dummy = StructureTemplate {
        id: String::new(),
        size,
        palette: Vec::new(),
        extra_palettes: Vec::new(),
        blocks: Vec::new(),
        entities: Vec::new(),
    };
    dummy.calculate_bounding_box(origin, rotation, pivot, mirror)
}

/// World read/write interface for placing a `RuinedPortalStructurePiece`.
pub trait PortalWorld {
    fn get_block_name(&self, pos: BlockPos) -> &str;
    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry, nbt: Option<&NbtCompound>);
    /// Returns true if the block at `pos` has a full square collision face (used for vines & lava-submerged check).
    fn is_full_cube(&self, pos: BlockPos) -> bool;
    /// Exact `world.getTopY(heightmap, x, z)` (exclusive top Y).
    fn top_y(&self, hm: PortalHeightmap, x: i32, z: i32) -> i32;
}

#[inline]
fn is_air_name(name: &str) -> bool {
    let n = normalize_mc_name(name);
    n == "air" || n == "cave_air" || n == "void_air"
}

#[inline]
fn is_stairs_name(name: &str) -> bool {
    normalize_mc_name(name).ends_with("_stairs")
}

#[inline]
fn is_slab_name(name: &str) -> bool {
    normalize_mc_name(name).ends_with("_slab")
}

#[inline]
fn is_wall_name(name: &str) -> bool {
    normalize_mc_name(name).ends_with("_wall")
}

#[inline]
fn simple_entry(name: &str) -> PaletteEntry {
    PaletteEntry {
        name: name.to_string(),
        properties: Vec::new(),
    }
}

fn random_stair_properties(rng: &mut JavaRandom, stairs_name: &str) -> PaletteEntry {
    let facing = Direction::HORIZONTAL[rng.next_int_bound(Direction::HORIZONTAL.len() as i32) as usize];
    let half = if rng.next_int_bound(2) == 0 { "top" } else { "bottom" };
    PaletteEntry {
        name: stairs_name.to_string(),
        properties: vec![
            ("facing".to_string(), facing.as_str().to_string()),
            ("half".to_string(), half.to_string()),
        ],
    }
}

/// Exact `BlockAgeStructureProcessor.process` for one block.
/// Uses `JavaRandom::new(math_hash_code(world_pos))` matching `SimpleStructurePiece.generate`
/// where `placementData.random == null`.
pub fn process_block_age(
    world_pos: BlockPos,
    entry: &PaletteEntry,
    mossiness: f32,
) -> PaletteEntry {
    let mut rng = JavaRandom::new(math_hash_code(world_pos));
    let n = normalize_mc_name(&entry.name);

    if n == "stone_bricks" || n == "stone" || n == "chiseled_stone_bricks" {
        if rng.next_float() >= 0.5 {
            return entry.clone();
        }
        let is_mossy = rng.next_float() < mossiness;
        let pick = rng.next_int_bound(2);
        return match (is_mossy, pick) {
            (true, 0) => simple_entry("minecraft:mossy_stone_bricks"),
            (true, _) => random_stair_properties(&mut rng, "minecraft:mossy_stone_brick_stairs"),
            (false, 0) => simple_entry("minecraft:cracked_stone_bricks"),
            (false, _) => random_stair_properties(&mut rng, "minecraft:stone_brick_stairs"),
        };
    }

    if is_stairs_name(n) {
        let facing = entry.get_property("facing").unwrap_or("north").to_string();
        let half = entry.get_property("half").unwrap_or("bottom").to_string();
        if rng.next_float() >= 0.5 {
            return entry.clone();
        }
        let is_mossy = rng.next_float() < mossiness;
        let pick = rng.next_int_bound(2);
        return match (is_mossy, pick) {
            (true, 0) => PaletteEntry {
                name: "minecraft:mossy_stone_brick_stairs".to_string(),
                properties: vec![("facing".to_string(), facing), ("half".to_string(), half)],
            },
            (true, _) => simple_entry("minecraft:mossy_stone_brick_slab"),
            (false, 0) => simple_entry("minecraft:stone_slab"),
            (false, _) => simple_entry("minecraft:stone_brick_slab"),
        };
    }

    if is_slab_name(n) {
        return if rng.next_float() < mossiness {
            simple_entry("minecraft:mossy_stone_brick_slab")
        } else {
            entry.clone()
        };
    }

    if is_wall_name(n) {
        return if rng.next_float() < mossiness {
            simple_entry("minecraft:mossy_stone_brick_wall")
        } else {
            entry.clone()
        };
    }

    if n == "obsidian" {
        return if rng.next_float() < 0.15 {
            simple_entry("minecraft:crying_obsidian")
        } else {
            entry.clone()
        };
    }

    entry.clone()
}

/// Exact `BlackstoneReplacementStructureProcessor.process` preserving `facing`, `half`, `type`.
pub fn process_blackstone_replace(entry: &PaletteEntry) -> PaletteEntry {
    let Some(new_name) = blackstone_replacement_name(&entry.name) else {
        return entry.clone();
    };
    let mut properties = Vec::new();
    for key in ["facing", "half", "type"] {
        if let Some(val) = entry.get_property(key) {
            properties.push((key.to_string(), val.to_string()));
        }
    }
    PaletteEntry {
        name: new_name.to_string(),
        properties,
    }
}

/// Apply the full `RuinedPortalStructurePiece` processor chain to a single block.
pub fn process_portal_block(
    world_pos: BlockPos,
    existing_world_block: &str,
    existing_is_full_cube: bool,
    transformed_entry: &PaletteEntry,
    rules: &PortalProcessorRules,
) -> Option<PaletteEntry> {
    // 1. BlockIgnoreStructureProcessor
    if rules.ignore_structure_blocks && mc_names_eq(&transformed_entry.name, "structure_block") {
        return None;
    }
    if rules.ignore_air && is_air_name(&transformed_entry.name) {
        return None;
    }

    // 2. RuleStructureProcessor (uses fresh Random(MathHelper.hashCode(world_pos)))
    let mut entry = {
        let mut rule_rng = JavaRandom::new(math_hash_code(world_pos));
        let mut out = transformed_entry.clone();
        for rule in &rules.replacement_rules {
            if mc_names_eq(&out.name, rule.input_block) {
                let matched = rule.probability >= 1.0 || rule_rng.next_float() < rule.probability;
                if matched {
                    out = simple_entry(rule.output_block);
                    break;
                }
            }
        }
        out
    };

    // 3. BlockAgeStructureProcessor
    entry = process_block_age(world_pos, &entry, rules.mossiness);

    // 4. LavaSubmergedBlockStructureProcessor
    if rules.lava_submerged
        && mc_names_eq(existing_world_block, "lava")
        && !existing_is_full_cube
        && !is_full_cube_block_name(&entry.name)
    {
        entry = simple_entry("minecraft:lava");
    }

    // 5. BlackstoneReplacementStructureProcessor
    if rules.replace_with_blackstone {
        entry = process_blackstone_replace(&entry);
    }

    Some(entry)
}

#[inline]
fn is_full_cube_block_name(name: &str) -> bool {
    let n = normalize_mc_name(name);
    !(n == "air"
        || n == "cave_air"
        || n == "void_air"
        || n == "water"
        || n == "lava"
        || n == "fire"
        || n == "soul_fire"
        || n == "iron_bars"
        || n == "chain"
        || n == "vine"
        || n == "chest"
        || n == "trapped_chest"
        || n == "ender_chest"
        || n == "torch"
        || n == "wall_torch"
        || n == "redstone_torch"
        || n == "redstone_wall_torch"
        || n == "soul_torch"
        || n == "soul_wall_torch"
        || n == "lantern"
        || n == "soul_lantern"
        || n == "campfire"
        || n == "soul_campfire"
        || n == "bell"
        || n == "lever"
        || n == "ladder"
        || n == "snow"
        || n == "farmland"
        || n == "grass_path"
        || n == "cobweb"
        || n == "flower_pot"
        || n == "sugar_cane"
        || n == "cactus"
        || n == "rail"
        || n == "powered_rail"
        || n == "detector_rail"
        || n == "activator_rail"
        || n == "tripwire"
        || n == "tripwire_hook"
        || n == "redstone_wire"
        || n == "repeater"
        || n == "comparator"
        || n == "brewing_stand"
        || n == "cauldron"
        || n == "lectern"
        || n == "stonecutter"
        || n == "grindstone"
        || n == "anvil"
        || n == "chipped_anvil"
        || n == "damaged_anvil"
        || n == "enchanting_table"
        || n == "end_portal_frame"
        || n.ends_with("_stairs")
        || n.ends_with("_slab")
        || n.ends_with("_wall")
        || n.ends_with("_fence")
        || n.ends_with("_fence_gate")
        || n.ends_with("_pane")
        || n.ends_with("_door")
        || n.ends_with("_trapdoor")
        || n.ends_with("_sign")
        || n.ends_with("_wall_sign")
        || n.ends_with("_banner")
        || n.ends_with("_wall_banner")
        || n.ends_with("_carpet")
        || n.ends_with("_bed")
        || n.ends_with("_pressure_plate")
        || n.ends_with("_button"))
}

/// Exact `RuinedPortalStructurePiece.generate` including template block processing,
/// `placeNetherrackBase`, `updateNetherracksInBound`, `generateVines`, and `generateOvergrownLeaves`.
///
/// Returns number of template blocks placed (excluding terrain blending/vines/leaves).
pub fn place_ruined_portal(
    plan: &PortalPlan,
    template: &StructureTemplate,
    world: &mut impl PortalWorld,
    clip_box: &BlockBox,
    rng: &mut ChunkRandom,
) -> usize {
    if !clip_box.contains(plan.origin) {
        return 0;
    }

    let mut placed = 0usize;
    let palette = template.palette_at(0);
    let fallback_air = simple_entry("minecraft:air");

    for block in &template.blocks {
        let local_tx = transform_around(block.pos, plan.mirror, plan.rotation, plan.pivot);
        let world_pos = [
            plan.origin[0] + local_tx[0],
            plan.origin[1] + local_tx[1],
            plan.origin[2] + local_tx[2],
        ];
        if !clip_box.contains(world_pos) {
            continue;
        }
        let raw_entry = palette.get(block.state).unwrap_or(&fallback_air);
        let transformed = transform_block_name_and_props(raw_entry, plan.mirror, plan.rotation);
        let existing_name = world.get_block_name(world_pos);
        let existing_full = world.is_full_cube(world_pos);
        if let Some(processed) = process_portal_block(
            world_pos,
            existing_name,
            existing_full,
            &transformed,
            &plan.rules,
        ) {
            world.set_block(world_pos, &processed, block.nbt.as_ref());
            placed += 1;
        }
    }

    // placeNetherrackBase
    place_netherrack_base(plan, world, rng);
    // updateNetherracksInBound
    update_netherracks_in_bound(plan, world, rng);

    // vines & overgrown leaves across boundingBox
    if plan.props.vines || plan.props.overgrown {
        let bb = &plan.bounding_box;
        for x in bb.min_x..=bb.max_x {
            for y in bb.min_y..=bb.max_y {
                for z in bb.min_z..=bb.max_z {
                    let pos = [x, y, z];
                    if plan.props.vines {
                        generate_vines(world, rng, pos);
                    }
                    if plan.props.overgrown {
                        generate_overgrown_leaves(world, rng, pos);
                    }
                }
            }
        }
    }

    placed
}

fn can_fill_netherrack(plan: &PortalPlan, world: &impl PortalWorld, pos: BlockPos) -> bool {
    let n = normalize_mc_name(world.get_block_name(pos));
    !(n == "air"
        || n == "cave_air"
        || n == "void_air"
        || n == "obsidian"
        || (plan.vertical_placement != VerticalPlacement::InNether && n == "lava"))
}

fn place_netherrack_bottom(
    props: &PortalProperties,
    world: &mut impl PortalWorld,
    rng: &mut ChunkRandom,
    pos: BlockPos,
) {
    let name = if !props.cold && rng.next_float() < 0.07 {
        "minecraft:magma_block"
    } else {
        "minecraft:netherrack"
    };
    world.set_block(pos, &simple_entry(name), None);
}

fn update_netherracks(
    props: &PortalProperties,
    world: &mut impl PortalWorld,
    rng: &mut ChunkRandom,
    pos: BlockPos,
) {
    let mut cur = pos;
    place_netherrack_bottom(props, world, rng, cur);
    let mut remaining = 8;
    while remaining > 0 && rng.next_float() < 0.5 {
        cur[1] -= 1;
        remaining -= 1;
        if cur[1] < 0 {
            break;
        }
        place_netherrack_bottom(props, world, rng, cur);
    }
}

fn update_netherracks_in_bound(
    plan: &PortalPlan,
    world: &mut impl PortalWorld,
    rng: &mut ChunkRandom,
) {
    let bb = &plan.bounding_box;
    for x in (bb.min_x + 1)..bb.max_x {
        for z in (bb.min_z + 1)..bb.max_z {
            let pos = [x, bb.min_y, z];
            if mc_names_eq(world.get_block_name(pos), "netherrack") {
                update_netherracks(&plan.props, world, rng, [x, bb.min_y - 1, z]);
            }
        }
    }
}

fn place_netherrack_base(
    plan: &PortalPlan,
    world: &mut impl PortalWorld,
    rng: &mut ChunkRandom,
) {
    let on_surface = matches!(
        plan.vertical_placement,
        VerticalPlacement::OnLandSurface | VerticalPlacement::OnOceanFloor
    );
    let center = plan.bounding_box.center();
    let cx = center[0];
    let cz = center[2];
    let k = NETHERRACK_FALLOFF.len() as i32;
    let avg_span = (plan.bounding_box.block_count_x() + plan.bounding_box.block_count_z()) / 2;
    let m = rng.next_int_bound((8 - avg_span / 2).max(1));
    let hm = plan.vertical_placement.heightmap_type();

    for x in (cx - k)..=(cx + k) {
        for z in (cz - k)..=(cz + k) {
            let manhattan = (x - cx).abs() + (z - cz).abs();
            let r = (manhattan + m).max(0);
            if r < k {
                let f = NETHERRACK_FALLOFF[r as usize] as f64;
                if rng.next_double() < f {
                    let s = world.top_y(hm, x, z) - 1;
                    let t = if on_surface {
                        s
                    } else {
                        plan.bounding_box.min_y.min(s)
                    };
                    let pos = [x, t, z];
                    if (t - plan.bounding_box.min_y).abs() <= 3
                        && can_fill_netherrack(plan, world, pos)
                    {
                        place_netherrack_bottom(&plan.props, world, rng, pos);
                        if plan.props.overgrown {
                            generate_overgrown_leaves(world, rng, pos);
                        }
                        update_netherracks(&plan.props, world, rng, [x, t - 1, z]);
                    }
                }
            }
        }
    }
}

fn generate_vines(world: &mut impl PortalWorld, rng: &mut ChunkRandom, pos: BlockPos) {
    let cur = world.get_block_name(pos);
    if is_air_name(cur) || mc_names_eq(cur, "vine") {
        return;
    }
    let dir = Direction::HORIZONTAL[rng.next_int_bound(Direction::HORIZONTAL.len() as i32) as usize];
    let [dx, dy, dz] = dir.offset();
    let nb = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
    if is_air_name(world.get_block_name(nb)) && world.is_full_cube(pos) {
        let vine_prop = dir.opposite().as_str();
        let entry = PaletteEntry {
            name: "minecraft:vine".to_string(),
            properties: vec![(vine_prop.to_string(), "true".to_string())],
        };
        world.set_block(nb, &entry, None);
    }
}

fn generate_overgrown_leaves(world: &mut impl PortalWorld, rng: &mut ChunkRandom, pos: BlockPos) {
    let above = [pos[0], pos[1] + 1, pos[2]];
    if rng.next_float() < 0.5
        && mc_names_eq(world.get_block_name(pos), "netherrack")
        && is_air_name(world.get_block_name(above))
    {
        let entry = PaletteEntry {
            name: "minecraft:jungle_leaves".to_string(),
            properties: vec![("persistent".to_string(), "true".to_string())],
        };
        world.set_block(above, &entry, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MemPortalWorld {
        blocks: HashMap<BlockPos, PaletteEntry>,
        surface_y: i32,
    }

    impl MemPortalWorld {
        fn new(surface_y: i32) -> Self {
            Self {
                blocks: HashMap::new(),
                surface_y,
            }
        }
    }

    impl PortalWorld for MemPortalWorld {
        fn get_block_name(&self, pos: BlockPos) -> &str {
            if let Some(e) = self.blocks.get(&pos) {
                &e.name
            } else if pos[1] < self.surface_y {
                "minecraft:grass_block"
            } else {
                "minecraft:air"
            }
        }

        fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry, _nbt: Option<&NbtCompound>) {
            self.blocks.insert(pos, entry.clone());
        }

        fn is_full_cube(&self, pos: BlockPos) -> bool {
            is_full_cube_block_name(self.get_block_name(pos))
        }

        fn top_y(&self, _hm: PortalHeightmap, _x: i32, _z: i32) -> i32 {
            self.surface_y
        }
    }

    #[test]
    fn template_id_lists_match_vanilla_1_16_1() {
        assert_eq!(COMMON_PORTAL_STRUCTURE_IDS.len(), 10);
        assert_eq!(RARE_PORTAL_STRUCTURE_IDS.len(), 3);
        assert_eq!(COMMON_PORTAL_STRUCTURE_IDS[0], "ruined_portal/portal_1");
        assert_eq!(COMMON_PORTAL_STRUCTURE_IDS[9], "ruined_portal/portal_10");
        assert_eq!(RARE_PORTAL_STRUCTURE_IDS[0], "ruined_portal/giant_portal_1");
        assert_eq!(RARE_PORTAL_STRUCTURE_IDS[2], "ruined_portal/giant_portal_3");
    }

    #[test]
    fn biome_portal_type_mapping_matches_vanilla() {
        assert_eq!(portal_type_for_biome(BiomeId::PLAINS), PortalType::Standard);
        assert_eq!(portal_type_for_biome(BiomeId::DESERT), PortalType::Desert);
        assert_eq!(portal_type_for_biome(BiomeId::DESERT_LAKES), PortalType::Desert);
        assert_eq!(portal_type_for_biome(BiomeId::JUNGLE), PortalType::Jungle);
        assert_eq!(portal_type_for_biome(BiomeId::BAMBOO_JUNGLE_HILLS), PortalType::Jungle);
        assert_eq!(portal_type_for_biome(BiomeId::SWAMP), PortalType::Swamp);
        assert_eq!(portal_type_for_biome(BiomeId::SWAMP_HILLS), PortalType::Swamp);
        assert_eq!(portal_type_for_biome(BiomeId::MOUNTAINS), PortalType::Mountain);
        assert_eq!(portal_type_for_biome(BiomeId::STONE_SHORE), PortalType::Mountain);
        assert_eq!(portal_type_for_biome(BiomeId::SAVANNA_PLATEAU), PortalType::Mountain);
        assert_eq!(portal_type_for_biome(BiomeId::ERODED_BADLANDS), PortalType::Mountain);
        assert_eq!(portal_type_for_biome(BiomeId::BADLANDS), PortalType::Standard);
        assert_eq!(portal_type_for_biome(BiomeId::OCEAN), PortalType::Ocean);
        assert_eq!(portal_type_for_biome(BiomeId::DEEP_FROZEN_OCEAN), PortalType::Ocean);
    }

    #[test]
    fn portal_rng_order_and_giant_rate() {
        let sampler = FlatHeightSampler {
            world_surface_y: 68,
            ocean_floor_y: 68,
        };
        let mut giants = 0usize;
        let samples = 400;
        for s in 0..samples {
            let plan = plan_ruined_portal(
                s,
                2,
                -3,
                PortalType::Standard,
                &sampler,
                |_| [6, 10, 6],
                |_| 0.8,
            );
            if plan.is_giant {
                giants += 1;
                assert!(RARE_PORTAL_STRUCTURE_IDS.contains(&plan.template_id));
            } else {
                assert!(COMMON_PORTAL_STRUCTURE_IDS.contains(&plan.template_id));
            }
            // Verify exact ChunkPos.getCenterBlockPos() = (chunk_x * 16, 0, chunk_z * 16)
            assert_eq!(plan.origin[0], 32);
            assert_eq!(plan.origin[2], -48);
        }
        // Expect ~20 giants out of 400 (5%)
        assert!(giants >= 5 && giants <= 45, "unexpected giant count: {giants}");

        // Exact RNG consumption parity check for Standard portal
        let seed = 123456789i64;
        let cx = 4;
        let cz = -7;
        let mut ref_rng = ChunkRandom::new();
        ref_rng.set_carver_seed(seed, cx, cz);
        let bl2 = ref_rng.next_float() < 0.5;
        let exp_vp = if bl2 {
            VerticalPlacement::Underground
        } else {
            VerticalPlacement::OnLandSurface
        };
        let exp_air = bl2 || ref_rng.next_float() < 0.5;
        let exp_id = if ref_rng.next_float() < 0.05 {
            RARE_PORTAL_STRUCTURE_IDS[ref_rng.next_int_bound(3) as usize]
        } else {
            COMMON_PORTAL_STRUCTURE_IDS[ref_rng.next_int_bound(10) as usize]
        };
        let exp_rot = BlockRotation::ALL[ref_rng.next_int_bound(4) as usize];
        let exp_mirror = if ref_rng.next_float() < 0.5 {
            BlockMirror::None
        } else {
            BlockMirror::FrontBack
        };

        let plan = plan_ruined_portal(
            seed,
            cx,
            cz,
            PortalType::Standard,
            &sampler,
            |_| [6, 10, 6],
            |_| 0.1,
        );
        assert_eq!(plan.vertical_placement, exp_vp);
        assert_eq!(plan.props.air_pocket, exp_air);
        assert_eq!(plan.template_id, exp_id);
        assert_eq!(plan.rotation, exp_rot);
        assert_eq!(plan.mirror, exp_mirror);
        assert!(plan.props.cold);
    }

    #[test]
    fn processor_rules_match_vanilla() {
        let warm_props = PortalProperties {
            cold: false,
            mossiness: 0.2,
            air_pocket: false,
            overgrown: false,
            vines: false,
            replace_with_blackstone: false,
        };
        let ocean_rules = build_portal_rules(VerticalPlacement::OnOceanFloor, &warm_props);
        assert!(ocean_rules.ignore_air);
        assert_eq!(ocean_rules.replacement_rules[1].output_block, "minecraft:magma_block");
        assert_eq!(ocean_rules.replacement_rules[1].probability, 1.0);

        let cold_props = PortalProperties {
            cold: true,
            ..warm_props
        };
        let cold_rules = build_portal_rules(VerticalPlacement::OnLandSurface, &cold_props);
        assert_eq!(cold_rules.replacement_rules[1].output_block, "minecraft:netherrack");
        assert_eq!(cold_rules.replacement_rules.len(), 2); // no netherrack->magma rule when cold

        // Obsidian -> crying obsidian rate is ~15%
        let obs = simple_entry("minecraft:obsidian");
        let mut crying = 0usize;
        for x in 0..500 {
            let out = process_block_age([x, 64, x * 3], &obs, 0.2);
            if mc_names_eq(&out.name, "crying_obsidian") {
                crying += 1;
            }
        }
        assert!(crying > 40 && crying < 120, "unexpected crying count: {crying}");

        // Blackstone replacement preserves facing/half
        let stair = PaletteEntry {
            name: "minecraft:stone_brick_stairs".to_string(),
            properties: vec![
                ("facing".to_string(), "east".to_string()),
                ("half".to_string(), "top".to_string()),
                ("shape".to_string(), "outer_left".to_string()),
            ],
        };
        let replaced = process_blackstone_replace(&stair);
        assert_eq!(replaced.name, "minecraft:polished_blackstone_brick_stairs");
        assert_eq!(replaced.get_property("facing"), Some("east"));
        assert_eq!(replaced.get_property("half"), Some("top"));
        assert_eq!(replaced.get_property("shape"), None);
    }

    #[test]
    fn real_client_jar_portal_placement_if_present() {
        let jar = r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";
        let Some(mut mgr) = TemplateManager::open_jar_optional(jar) else {
            return;
        };
        for id in COMMON_PORTAL_STRUCTURE_IDS
            .iter()
            .chain(RARE_PORTAL_STRUCTURE_IDS.iter())
        {
            let tpl = mgr.get_or_load(id).unwrap_or_else(|e| panic!("failed {id}: {e}"));
            assert!(tpl.size[0] > 0 && tpl.size[1] > 0 && tpl.size[2] > 0);
            assert!(!tpl.blocks.is_empty());
        }

        let sampler = FlatHeightSampler {
            world_surface_y: 66,
            ocean_floor_y: 66,
        };
        let plan = plan_ruined_portal_from_manager(42, 0, 0, BiomeId::PLAINS, &sampler, &mut mgr)
            .expect("plan failed");
        let tpl = mgr.get_or_load(plan.template_id).expect("load failed");
        let mut world = MemPortalWorld::new(66);
        let clip = BlockBox::create(
            plan.bounding_box.min_x - 32,
            0,
            plan.bounding_box.min_z - 32,
            plan.bounding_box.max_x + 32,
            255,
            plan.bounding_box.max_z + 32,
        );
        let mut rng = ChunkRandom::with_seed(42);
        let placed = place_ruined_portal(&plan, tpl, &mut world, &clip, &mut rng);
        assert!(placed > 0);
        assert!(!world.blocks.is_empty());
    }

    #[test]
    fn full_cube_classification_matches_vanilla_1_16_1() {
        for non_full in [
            "minecraft:air",
            "minecraft:lava",
            "minecraft:water",
            "minecraft:iron_bars",
            "minecraft:chain",
            "minecraft:bell",
            "minecraft:lantern",
            "minecraft:torch",
            "minecraft:campfire",
            "minecraft:snow",
            "minecraft:farmland",
            "minecraft:grass_path",
            "minecraft:cobweb",
            "minecraft:oak_door",
            "minecraft:oak_trapdoor",
            "minecraft:stone_brick_stairs",
            "minecraft:stone_brick_slab",
            "minecraft:stone_brick_wall",
            "minecraft:oak_fence_gate",
        ] {
            assert!(!is_full_cube_block_name(non_full), "{non_full} should not be full cube");
        }
        for full in [
            "minecraft:stone",
            "minecraft:obsidian",
            "minecraft:crying_obsidian",
            "minecraft:netherrack",
            "minecraft:gold_block",
            "minecraft:stone_bricks",
        ] {
            assert!(is_full_cube_block_name(full), "{full} should be full cube");
        }
    }
}
