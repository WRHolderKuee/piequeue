//! Direct 1:1 port of Vanilla Minecraft 1.16.1 small structure generators:
//! - `net.minecraft.structure.IglooGenerator` (3 real `.nbt` templates)
//! - `net.minecraft.structure.ShipwreckGenerator` (20 real `.nbt` templates, 8-palette plural NBT)
//! - `net.minecraft.structure.DesertTempleGenerator` (exact sandstone/terracotta/TNT/4-chest piece)
//! - `net.minecraft.structure.JungleTempleGenerator` (exact cobble/mossy/tripwire/dispenser/puzzle piece)
//! - `net.minecraft.structure.SwampHutGenerator` (exact spruce/oak/cauldron/stilts/witch+cat piece)
//! - `net.minecraft.structure.BuriedTreasureGenerator` (exact `(cx*16+9, y, cz*16+9)` chest piece)

use crate::biomes::BiomeId;
use crate::nbt::NbtCompound;
use crate::rng::{ChunkRandom, JavaRandom};
use crate::structure_template::{
    mc_names_eq, normalize_mc_name, transform_around, transform_block_name_and_props, BlockBox,
    BlockMirror, BlockPos, BlockRotation, Direction, PaletteEntry, PlacementSettings,
    StructureTemplate, TemplateManager,
};
use std::collections::HashMap;

// ============================================================================
// Common world / loot / entity sinks
// ============================================================================

/// Read/write block & metadata world interface for small structure pieces.
pub trait StructureWorld {
    fn get_block_name(&self, pos: BlockPos) -> &str;
    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry);
    /// `world.getTopY(WORLD_SURFACE_WG, x, z)` (exclusive top Y).
    fn world_surface_y(&self, x: i32, z: i32) -> i32;
    /// `world.getTopY(OCEAN_FLOOR_WG, x, z)` (exclusive top Y).
    fn ocean_floor_y(&self, x: i32, z: i32) -> i32;
    /// `world.getTopPosition(MOTION_BLOCKING_NO_LEAVES, pos).getY()`.
    fn motion_blocking_no_leaves_y(&self, x: i32, z: i32) -> i32;

    fn set_loot_table(&mut self, _pos: BlockPos, _loot_table: &str, _seed: i64) {}
    fn spawn_entity(&mut self, _entity_id: &str, _pos: [f64; 3]) {}
}

/// Simple in-memory `StructureWorld` useful for tests, previews, and diffing.
#[derive(Clone, Debug, Default)]
pub struct MemoryStructureWorld {
    pub blocks: HashMap<BlockPos, PaletteEntry>,
    pub loot_tables: Vec<(BlockPos, String, i64)>,
    pub entities: Vec<(String, [f64; 3])>,
    pub ground_y: i32,
    pub sea_surface_y: i32,
}

impl MemoryStructureWorld {
    pub fn flat(ground_y: i32) -> Self {
        Self {
            blocks: HashMap::new(),
            loot_tables: Vec::new(),
            entities: Vec::new(),
            ground_y,
            sea_surface_y: ground_y,
        }
    }

    pub fn ocean(floor_y: i32, sea_y: i32) -> Self {
        Self {
            blocks: HashMap::new(),
            loot_tables: Vec::new(),
            entities: Vec::new(),
            ground_y: floor_y,
            sea_surface_y: sea_y,
        }
    }
}

impl StructureWorld for MemoryStructureWorld {
    fn get_block_name(&self, pos: BlockPos) -> &str {
        if let Some(e) = self.blocks.get(&pos) {
            &e.name
        } else if pos[1] < self.ground_y - 2 {
            "minecraft:stone"
        } else if pos[1] < self.ground_y {
            "minecraft:sand"
        } else if pos[1] < self.sea_surface_y {
            "minecraft:water"
        } else {
            "minecraft:air"
        }
    }

    fn set_block(&mut self, pos: BlockPos, entry: &PaletteEntry) {
        self.blocks.insert(pos, entry.clone());
    }

    fn world_surface_y(&self, _x: i32, _z: i32) -> i32 {
        self.sea_surface_y
    }

    fn ocean_floor_y(&self, _x: i32, _z: i32) -> i32 {
        self.ground_y
    }

    fn motion_blocking_no_leaves_y(&self, _x: i32, _z: i32) -> i32 {
        self.ground_y
    }

    fn set_loot_table(&mut self, pos: BlockPos, loot_table: &str, seed: i64) {
        self.loot_tables.push((pos, loot_table.to_string(), seed));
    }

    fn spawn_entity(&mut self, entity_id: &str, pos: [f64; 3]) {
        self.entities.push((entity_id.to_string(), pos));
    }
}

#[inline]
fn blk(name: &str) -> PaletteEntry {
    PaletteEntry {
        name: name.to_string(),
        properties: Vec::new(),
    }
}

#[inline]
fn blk_props(name: &str, props: &[(&str, &str)]) -> PaletteEntry {
    PaletteEntry {
        name: name.to_string(),
        properties: props
            .iter()
            .map(|&(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

#[inline]
fn is_air(name: &str) -> bool {
    let n = normalize_mc_name(name);
    n == "air" || n == "cave_air" || n == "void_air"
}

#[inline]
fn is_liquid(name: &str) -> bool {
    let n = normalize_mc_name(name);
    n == "water" || n == "lava"
}

#[inline]
fn is_opaque_full_cube_simple(name: &str) -> bool {
    let n = normalize_mc_name(name);
    !(n == "air"
        || n == "cave_air"
        || n == "void_air"
        || n == "water"
        || n == "lava"
        || n == "chest"
        || n == "torch"
        || n == "vine"
        || n == "ladder"
        || n == "tripwire"
        || n == "tripwire_hook"
        || n == "redstone_wire"
        || n == "lever"
        || n == "repeater"
        || n == "stone_pressure_plate"
        || n == "potted_red_mushroom"
        || n.ends_with("_stairs")
        || n.ends_with("_slab")
        || n.ends_with("_fence"))
}

#[inline]
fn dir_horizontal_index(dir: Direction) -> usize {
    match dir {
        Direction::South => 0,
        Direction::West => 1,
        Direction::North => 2,
        Direction::East => 3,
        _ => 0,
    }
}

/// Exact `StructurePiece.method_14916` chest facing auto-orientation.
fn orient_chest(world: &impl StructureWorld, pos: BlockPos) -> PaletteEntry {
    let mut wall_dir: Option<Direction> = None;
    for dir in Direction::HORIZONTAL {
        let [dx, dy, dz] = dir.offset();
        let nb = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
        let name = world.get_block_name(nb);
        if mc_names_eq(name, "chest") {
            return blk_props("minecraft:chest", &[("facing", "north")]);
        }
        if is_opaque_full_cube_simple(name) {
            if wall_dir.is_some() {
                wall_dir = None;
                break;
            }
            wall_dir = Some(dir);
        }
    }

    if let Some(d) = wall_dir {
        return blk_props("minecraft:chest", &[("facing", d.opposite().as_str())]);
    }

    let mut facing = Direction::North;
    for _ in 0..3 {
        let [dx, dy, dz] = facing.offset();
        if !is_opaque_full_cube_simple(world.get_block_name([pos[0] + dx, pos[1] + dy, pos[2] + dz])) {
            break;
        }
        facing = facing.rotate_y_clockwise();
    }
    blk_props("minecraft:chest", &[("facing", facing.as_str())])
}

// ============================================================================
// StructurePieceWithDimensions helper
// ============================================================================

/// Direct port of `net.minecraft.structure.StructurePieceWithDimensions` and
/// coordinate transform helpers from `StructurePiece`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrientedPiece {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub facing: Direction,
    pub rotation: BlockRotation,
    pub mirror: BlockMirror,
    pub bounding_box: BlockBox,
    pub h_pos: i32,
}

impl OrientedPiece {
    pub fn new(
        rng: &mut ChunkRandom,
        x: i32,
        y: i32,
        z: i32,
        width: i32,
        height: i32,
        depth: i32,
    ) -> Self {
        let facing = Direction::HORIZONTAL[rng.next_int_bound(Direction::HORIZONTAL.len() as i32) as usize];
        Self::with_facing(facing, x, y, z, width, height, depth)
    }

    pub fn with_facing(
        facing: Direction,
        x: i32,
        y: i32,
        z: i32,
        width: i32,
        height: i32,
        depth: i32,
    ) -> Self {
        let (mirror, rotation) = match facing {
            Direction::South => (BlockMirror::LeftRight, BlockRotation::None),
            Direction::West => (BlockMirror::LeftRight, BlockRotation::Clockwise90),
            Direction::East => (BlockMirror::None, BlockRotation::Clockwise90),
            _ => (BlockMirror::None, BlockRotation::None),
        };
        let bounding_box = if facing.is_z_axis() {
            BlockBox::create(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
        } else {
            BlockBox::create(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
        };
        Self {
            width,
            height,
            depth,
            facing,
            rotation,
            mirror,
            bounding_box,
            h_pos: -1,
        }
    }

    #[inline]
    pub fn apply_x(&self, x: i32, z: i32) -> i32 {
        match self.facing {
            Direction::North | Direction::South => self.bounding_box.min_x + x,
            Direction::West => self.bounding_box.max_x - z,
            Direction::East => self.bounding_box.min_x + z,
            _ => x,
        }
    }

    #[inline]
    pub fn apply_y(&self, y: i32) -> i32 {
        y + self.bounding_box.min_y
    }

    #[inline]
    pub fn apply_z(&self, x: i32, z: i32) -> i32 {
        match self.facing {
            Direction::North => self.bounding_box.max_z - z,
            Direction::South => self.bounding_box.min_z + z,
            Direction::West | Direction::East => self.bounding_box.min_z + x,
            _ => z,
        }
    }

    #[inline]
    pub fn world_pos(&self, x: i32, y: i32, z: i32) -> BlockPos {
        [self.apply_x(x, z), self.apply_y(y), self.apply_z(x, z)]
    }

    /// Exact `StructurePieceWithDimensions.method_14839`.
    pub fn adjust_to_average_height(
        &mut self,
        world: &impl StructureWorld,
        clip: &BlockBox,
        y_offset: i32,
    ) -> bool {
        if self.h_pos >= 0 {
            return true;
        }
        let mut sum = 0i64;
        let mut count = 0i64;
        for z in self.bounding_box.min_z..=self.bounding_box.max_z {
            for x in self.bounding_box.min_x..=self.bounding_box.max_x {
                if clip.contains([x, 64, z]) {
                    sum += world.motion_blocking_no_leaves_y(x, z) as i64;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return false;
        }
        self.h_pos = (sum / count) as i32;
        self.bounding_box.offset(0, self.h_pos - self.bounding_box.min_y + y_offset, 0);
        true
    }

    fn add_block(
        &self,
        world: &mut impl StructureWorld,
        entry: &PaletteEntry,
        x: i32,
        y: i32,
        z: i32,
        clip: &BlockBox,
    ) {
        let wp = self.world_pos(x, y, z);
        if clip.contains(wp) {
            let transformed = transform_block_name_and_props(entry, self.mirror, self.rotation);
            world.set_block(wp, &transformed);
        }
    }

    fn get_block_at<'a>(
        &self,
        world: &'a impl StructureWorld,
        x: i32,
        y: i32,
        z: i32,
        clip: &BlockBox,
    ) -> &'a str {
        let wp = self.world_pos(x, y, z);
        if clip.contains(wp) {
            world.get_block_name(wp)
        } else {
            "minecraft:air"
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_air(
        &self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) {
        let air = blk("minecraft:air");
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                for z in min_z..=max_z {
                    self.add_block(world, &air, x, y, z, clip);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_with_outline(
        &self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
        outline: &PaletteEntry,
        inside: &PaletteEntry,
        replace_only_non_air: bool,
    ) {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                for z in min_z..=max_z {
                    if !replace_only_non_air || !is_air(self.get_block_at(world, x, y, z, clip)) {
                        let is_border = y == min_y
                            || y == max_y
                            || x == min_x
                            || x == max_x
                            || z == min_z
                            || z == max_z;
                        self.add_block(world, if is_border { outline } else { inside }, x, y, z, clip);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_with_outline_cobble(
        &self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
        replace_only_non_air: bool,
        rng: &mut ChunkRandom,
    ) {
        let cobble = blk("minecraft:cobblestone");
        let mossy = blk("minecraft:mossy_cobblestone");
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                for z in min_z..=max_z {
                    if !replace_only_non_air || !is_air(self.get_block_at(world, x, y, z, clip)) {
                        // Exact JungleTempleGenerator.CobblestoneRandomizer
                        let chosen = if rng.next_float() < 0.4 {
                            &cobble
                        } else {
                            &mossy
                        };
                        self.add_block(world, chosen, x, y, z, clip);
                    }
                }
            }
        }
    }

    /// Exact `StructurePiece.method_14936` (extend pillar down through air/liquid).
    fn fill_downwards(
        &self,
        world: &mut impl StructureWorld,
        entry: &PaletteEntry,
        x: i32,
        y: i32,
        z: i32,
        clip: &BlockBox,
    ) {
        let wx = self.apply_x(x, z);
        let mut wy = self.apply_y(y);
        let wz = self.apply_z(x, z);
        if clip.contains([wx, wy, wz]) {
            while wy > 1 {
                let cur = world.get_block_name([wx, wy, wz]);
                if !is_air(cur) && !is_liquid(cur) {
                    break;
                }
                world.set_block([wx, wy, wz], entry);
                wy -= 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_chest(
        &self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        rng: &mut ChunkRandom,
        x: i32,
        y: i32,
        z: i32,
        loot_table: &str,
    ) -> bool {
        let wp = self.world_pos(x, y, z);
        if clip.contains(wp) && !mc_names_eq(world.get_block_name(wp), "chest") {
            let chest = orient_chest(world, wp);
            world.set_block(wp, &chest);
            world.set_loot_table(wp, loot_table, rng.next_long());
            true
        } else {
            false
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_dispenser(
        &self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        rng: &mut ChunkRandom,
        x: i32,
        y: i32,
        z: i32,
        facing: Direction,
        loot_table: &str,
    ) -> bool {
        let wp = self.world_pos(x, y, z);
        if clip.contains(wp) && !mc_names_eq(world.get_block_name(wp), "dispenser") {
            let disp = blk_props("minecraft:dispenser", &[("facing", facing.as_str())]);
            self.add_block(world, &disp, x, y, z, clip);
            world.set_loot_table(wp, loot_table, rng.next_long());
            true
        } else {
            false
        }
    }
}

// ============================================================================
// 1. IglooGenerator
// ============================================================================

pub const IGLOO_TOP_TEMPLATE: &str = "igloo/top";
pub const IGLOO_MIDDLE_TEMPLATE: &str = "igloo/middle";
pub const IGLOO_BOTTOM_TEMPLATE: &str = "igloo/bottom";

/// Exact `IglooGenerator.field_14408` pivots.
pub fn igloo_pivot(template_id: &str) -> BlockPos {
    match template_id {
        IGLOO_MIDDLE_TEMPLATE => [1, 3, 1],
        IGLOO_BOTTOM_TEMPLATE => [3, 6, 7],
        _ => [3, 5, 5],
    }
}

/// Exact `IglooGenerator.field_14406` offsets.
pub fn igloo_offset(template_id: &str) -> BlockPos {
    match template_id {
        IGLOO_MIDDLE_TEMPLATE => [2, -3, 4],
        IGLOO_BOTTOM_TEMPLATE => [0, -3, -2],
        _ => [0, 0, 0],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IglooPiecePlan {
    pub template_id: &'static str,
    pub pos: BlockPos,
    pub pivot: BlockPos,
    pub offset: BlockPos,
    pub rotation: BlockRotation,
    pub y_offset: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IglooPlan {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub rotation: BlockRotation,
    pub has_basement: bool,
    pub shaft_segments: i32,
    pub pieces: Vec<IglooPiecePlan>,
}

/// Exact `IglooFeature.Start::init` + `IglooGenerator.addPieces`.
pub fn plan_igloo(world_seed: i64, chunk_x: i32, chunk_z: i32) -> IglooPlan {
    let mut rng = ChunkRandom::new();
    rng.set_carver_seed(world_seed, chunk_x, chunk_z);
    let base_pos = [chunk_x * 16, 90, chunk_z * 16];
    let rotation = BlockRotation::ALL[rng.next_int_bound(BlockRotation::ALL.len() as i32) as usize];
    let mut pieces = Vec::new();
    let has_basement = rng.next_double() < 0.5;
    let mut shaft_segments = 0;

    if has_basement {
        let i = rng.next_int_bound(8) + 4;
        shaft_segments = i;
        let off = igloo_offset(IGLOO_BOTTOM_TEMPLATE);
        pieces.push(IglooPiecePlan {
            template_id: IGLOO_BOTTOM_TEMPLATE,
            pos: [
                base_pos[0] + off[0],
                base_pos[1] + off[1] - i * 3,
                base_pos[2] + off[2],
            ],
            pivot: igloo_pivot(IGLOO_BOTTOM_TEMPLATE),
            offset: off,
            rotation,
            y_offset: i * 3,
        });
        let mid_off = igloo_offset(IGLOO_MIDDLE_TEMPLATE);
        for j in 0..(i - 1) {
            pieces.push(IglooPiecePlan {
                template_id: IGLOO_MIDDLE_TEMPLATE,
                pos: [
                    base_pos[0] + mid_off[0],
                    base_pos[1] + mid_off[1] - j * 3,
                    base_pos[2] + mid_off[2],
                ],
                pivot: igloo_pivot(IGLOO_MIDDLE_TEMPLATE),
                offset: mid_off,
                rotation,
                y_offset: j * 3,
            });
        }
    }

    let top_off = igloo_offset(IGLOO_TOP_TEMPLATE);
    pieces.push(IglooPiecePlan {
        template_id: IGLOO_TOP_TEMPLATE,
        pos: [
            base_pos[0] + top_off[0],
            base_pos[1] + top_off[1],
            base_pos[2] + top_off[2],
        ],
        pivot: igloo_pivot(IGLOO_TOP_TEMPLATE),
        offset: top_off,
        rotation,
        y_offset: 0,
    });

    IglooPlan {
        chunk_x,
        chunk_z,
        rotation,
        has_basement,
        shaft_segments,
        pieces,
    }
}

/// Place an `IglooPlan` using real `igloo/top`, `igloo/middle`, `igloo/bottom` templates.
pub fn place_igloo(
    plan: &IglooPlan,
    templates: &mut TemplateManager,
    world: &mut impl StructureWorld,
    clip: &BlockBox,
    rng: &mut ChunkRandom,
) -> Result<usize, String> {
    let mut total_placed = 0usize;
    for piece in &plan.pieces {
        let tpl = templates.load_cloned(piece.template_id)?;
        let sample_local = transform_around(
            [3 - piece.offset[0], 0, -piece.offset[2]],
            BlockMirror::None,
            piece.rotation,
            piece.pivot,
        );
        let sample_pos = [
            piece.pos[0] + sample_local[0],
            piece.pos[1] + sample_local[1],
            piece.pos[2] + sample_local[2],
        ];
        let surface_y = world.world_surface_y(sample_pos[0], sample_pos[2]);
        let shifted_origin = [
            piece.pos[0],
            piece.pos[1] + surface_y - 90 - 1,
            piece.pos[2],
        ];
        let settings = PlacementSettings {
            rotation: piece.rotation,
            mirror: BlockMirror::None,
            pivot: piece.pivot,
            bounding_box: Some(*clip),
            ignore_blocks: vec!["minecraft:structure_block".to_string()],
            integrity: 1.0,
            replace_jigsaw: false,
            blackstone_replace: false,
            ignore_entities: false,
        };
        let mut data_markers: Vec<(BlockPos, String)> = Vec::new();
        total_placed += tpl.place_with(
            shifted_origin,
            &settings,
            Some(rng.as_java_random_mut()),
            |pos, entry, nbt| {
                world.set_block(pos, entry);
                if let Some(tag) = nbt {
                    if tag.get_str("mode") == Some("DATA") {
                        if let Some(meta) = tag.get_str("metadata") {
                            data_markers.push((pos, meta.to_string()));
                        }
                    }
                }
            },
        );
        // Handle structure_block DATA markers (from template directly since structure_block is ignored)
        for block in &tpl.blocks {
            if let Some(meta) = block.data_marker() {
                if meta == "chest" {
                    let local = transform_around(block.pos, BlockMirror::None, piece.rotation, piece.pivot);
                    let pos = [
                        shifted_origin[0] + local[0],
                        shifted_origin[1] + local[1],
                        shifted_origin[2] + local[2],
                    ];
                    if clip.contains(pos) {
                        world.set_block(pos, &blk("minecraft:air"));
                        let chest_pos = [pos[0], pos[1] - 1, pos[2]];
                        world.set_loot_table(
                            chest_pos,
                            "minecraft:chests/igloo_chest",
                            rng.next_long(),
                        );
                    }
                }
            }
        }
        // Seal basement shaft opening with snow_block if no ladder underneath
        if piece.template_id == IGLOO_TOP_TEMPLATE {
            let cap_local = transform_around([3, 0, 5], BlockMirror::None, piece.rotation, piece.pivot);
            let cap_pos = [
                shifted_origin[0] + cap_local[0],
                shifted_origin[1] + cap_local[1],
                shifted_origin[2] + cap_local[2],
            ];
            let below = world.get_block_name([cap_pos[0], cap_pos[1] - 1, cap_pos[2]]);
            if !is_air(below) && !mc_names_eq(below, "ladder") && clip.contains(cap_pos) {
                world.set_block(cap_pos, &blk("minecraft:snow_block"));
            }
        }
    }
    Ok(total_placed)
}

// ============================================================================
// 2. ShipwreckGenerator
// ============================================================================

pub const SHIPWRECK_PIVOT: BlockPos = [4, 0, 15];

/// Exact `ShipwreckGenerator.BEACHED_TEMPLATES` (11 templates).
pub const SHIPWRECK_BEACHED_TEMPLATES: [&str; 11] = [
    "shipwreck/with_mast",
    "shipwreck/sideways_full",
    "shipwreck/sideways_fronthalf",
    "shipwreck/sideways_backhalf",
    "shipwreck/rightsideup_full",
    "shipwreck/rightsideup_fronthalf",
    "shipwreck/rightsideup_backhalf",
    "shipwreck/with_mast_degraded",
    "shipwreck/rightsideup_full_degraded",
    "shipwreck/rightsideup_fronthalf_degraded",
    "shipwreck/rightsideup_backhalf_degraded",
];

/// Exact `ShipwreckGenerator.REGULAR_TEMPLATES` (all 20 templates).
pub const SHIPWRECK_REGULAR_TEMPLATES: [&str; 20] = [
    "shipwreck/with_mast",
    "shipwreck/upsidedown_full",
    "shipwreck/upsidedown_fronthalf",
    "shipwreck/upsidedown_backhalf",
    "shipwreck/sideways_full",
    "shipwreck/sideways_fronthalf",
    "shipwreck/sideways_backhalf",
    "shipwreck/rightsideup_full",
    "shipwreck/rightsideup_fronthalf",
    "shipwreck/rightsideup_backhalf",
    "shipwreck/with_mast_degraded",
    "shipwreck/upsidedown_full_degraded",
    "shipwreck/upsidedown_fronthalf_degraded",
    "shipwreck/upsidedown_backhalf_degraded",
    "shipwreck/sideways_full_degraded",
    "shipwreck/sideways_fronthalf_degraded",
    "shipwreck/sideways_backhalf_degraded",
    "shipwreck/rightsideup_full_degraded",
    "shipwreck/rightsideup_fronthalf_degraded",
    "shipwreck/rightsideup_backhalf_degraded",
];

/// Verified from `BeachBiome.java` and `SnowyBeachBiome.java`.
#[inline]
pub fn is_beached_shipwreck_biome(biome: BiomeId) -> bool {
    biome.is_beach()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShipwreckPlan {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub template_id: &'static str,
    pub pos: BlockPos,
    pub pivot: BlockPos,
    pub rotation: BlockRotation,
    pub is_beached: bool,
}

/// Exact `ShipwreckFeature.Start::init` + `ShipwreckGenerator.addParts`.
pub fn plan_shipwreck(
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    is_beached: bool,
) -> ShipwreckPlan {
    let mut rng = ChunkRandom::new();
    rng.set_carver_seed(world_seed, chunk_x, chunk_z);
    let rotation = BlockRotation::ALL[rng.next_int_bound(BlockRotation::ALL.len() as i32) as usize];
    let pos = [chunk_x * 16, 90, chunk_z * 16];
    let template_id = if is_beached {
        SHIPWRECK_BEACHED_TEMPLATES
            [rng.next_int_bound(SHIPWRECK_BEACHED_TEMPLATES.len() as i32) as usize]
    } else {
        SHIPWRECK_REGULAR_TEMPLATES
            [rng.next_int_bound(SHIPWRECK_REGULAR_TEMPLATES.len() as i32) as usize]
    };
    ShipwreckPlan {
        chunk_x,
        chunk_z,
        template_id,
        pos,
        pivot: SHIPWRECK_PIVOT,
        rotation,
        is_beached,
    }
}

/// Exact `ShipwreckGenerator.Piece::generate` (supports 8-palette plural shipwreck `.nbt` files).
pub fn place_shipwreck(
    plan: &ShipwreckPlan,
    template: &StructureTemplate,
    world: &mut impl StructureWorld,
    clip: &BlockBox,
    rng: &mut ChunkRandom,
) -> usize {
    let size = template.size;
    let area = size[0] * size[2];
    let mut min_y = 256;
    let avg_y = if area == 0 {
        if plan.is_beached {
            world.world_surface_y(plan.pos[0], plan.pos[2])
        } else {
            world.ocean_floor_y(plan.pos[0], plan.pos[2])
        }
    } else {
        let mut sum = 0i64;
        for x in plan.pos[0]..(plan.pos[0] + size[0]) {
            for z in plan.pos[2]..(plan.pos[2] + size[2]) {
                let h = if plan.is_beached {
                    world.world_surface_y(x, z)
                } else {
                    world.ocean_floor_y(x, z)
                };
                sum += h as i64;
                if h < min_y {
                    min_y = h;
                }
            }
        }
        (sum / area as i64) as i32
    };

    let y = if plan.is_beached {
        min_y - size[1] / 2 - rng.next_int_bound(3)
    } else {
        avg_y
    };
    let origin = [plan.pos[0], y, plan.pos[2]];
    let settings = PlacementSettings {
        rotation: plan.rotation,
        mirror: BlockMirror::None,
        pivot: plan.pivot,
        bounding_box: Some(*clip),
        ignore_blocks: vec![
            "minecraft:air".to_string(),
            "minecraft:structure_block".to_string(),
        ],
        integrity: 1.0,
        replace_jigsaw: false,
        blackstone_replace: false,
        ignore_entities: false,
    };

    let placed = template.place_with(
        origin,
        &settings,
        Some(rng.as_java_random_mut()),
        |pos, entry, _nbt| {
            world.set_block(pos, entry);
        },
    );

    // Handle metadata chests ("map_chest", "treasure_chest", "supply_chest")
    for block in &template.blocks {
        if let Some(meta) = block.data_marker() {
            let loot = match meta {
                "map_chest" => Some("minecraft:chests/shipwreck_map"),
                "treasure_chest" => Some("minecraft:chests/shipwreck_treasure"),
                "supply_chest" => Some("minecraft:chests/shipwreck_supply"),
                _ => None,
            };
            if let Some(table) = loot {
                let local = transform_around(block.pos, BlockMirror::None, plan.rotation, plan.pivot);
                let chest_pos = [
                    origin[0] + local[0],
                    origin[1] + local[1] - 1,
                    origin[2] + local[2],
                ];
                if clip.contains(chest_pos) {
                    world.set_loot_table(chest_pos, table, rng.next_long());
                }
            }
        }
    }
    placed
}

// ============================================================================
// 3. DesertTempleGenerator (exact 1:1 port)
// ============================================================================

#[derive(Clone, Debug)]
pub struct DesertTemplePiece {
    pub piece: OrientedPiece,
    pub has_placed_chest: [bool; 4],
}

impl DesertTemplePiece {
    /// Exact `DesertPyramidFeature.Start::init` + `DesertTempleGenerator(random, x, z)`.
    pub fn new(world_seed: i64, chunk_x: i32, chunk_z: i32) -> Self {
        let mut rng = ChunkRandom::new();
        rng.set_carver_seed(world_seed, chunk_x, chunk_z);
        Self {
            piece: OrientedPiece::new(&mut rng, chunk_x * 16, 64, chunk_z * 16, 21, 15, 21),
            has_placed_chest: [false; 4],
        }
    }

    pub fn generate(
        &mut self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        rng: &mut ChunkRandom,
    ) -> bool {
        let p = &self.piece;
        let w = p.width;
        let d = p.depth;
        let sandstone = blk("minecraft:sandstone");
        let cut = blk("minecraft:cut_sandstone");
        let chiseled = blk("minecraft:chiseled_sandstone");
        let slab = blk("minecraft:sandstone_slab");
        let orange = blk("minecraft:orange_terracotta");
        let blue = blk("minecraft:blue_terracotta");
        let air = blk("minecraft:air");
        let tnt = blk("minecraft:tnt");
        let plate = blk("minecraft:stone_pressure_plate");

        p.fill_with_outline(world, clip, 0, -4, 0, w - 1, 0, d - 1, &sandstone, &sandstone, false);

        for i in 1..=9 {
            p.fill_with_outline(world, clip, i, i, i, w - 1 - i, i, d - 1 - i, &sandstone, &sandstone, false);
            p.fill_with_outline(world, clip, i + 1, i, i + 1, w - 2 - i, i, d - 2 - i, &air, &air, false);
        }

        for x in 0..w {
            for z in 0..d {
                p.fill_downwards(world, &sandstone, x, -5, z, clip);
            }
        }

        let st_n = blk_props("minecraft:sandstone_stairs", &[("facing", "north")]);
        let st_s = blk_props("minecraft:sandstone_stairs", &[("facing", "south")]);
        let st_e = blk_props("minecraft:sandstone_stairs", &[("facing", "east")]);
        let st_w = blk_props("minecraft:sandstone_stairs", &[("facing", "west")]);

        // Left tower
        p.fill_with_outline(world, clip, 0, 0, 0, 4, 9, 4, &sandstone, &air, false);
        p.fill_with_outline(world, clip, 1, 10, 1, 3, 10, 3, &sandstone, &sandstone, false);
        p.add_block(world, &st_n, 2, 10, 0, clip);
        p.add_block(world, &st_s, 2, 10, 4, clip);
        p.add_block(world, &st_e, 0, 10, 2, clip);
        p.add_block(world, &st_w, 4, 10, 2, clip);

        // Right tower
        p.fill_with_outline(world, clip, w - 5, 0, 0, w - 1, 9, 4, &sandstone, &air, false);
        p.fill_with_outline(world, clip, w - 4, 10, 1, w - 2, 10, 3, &sandstone, &sandstone, false);
        p.add_block(world, &st_n, w - 3, 10, 0, clip);
        p.add_block(world, &st_s, w - 3, 10, 4, clip);
        p.add_block(world, &st_e, w - 5, 10, 2, clip);
        p.add_block(world, &st_w, w - 1, 10, 2, clip);

        // Front entrance archway
        p.fill_with_outline(world, clip, 8, 0, 0, 12, 4, 4, &sandstone, &air, false);
        p.fill_with_outline(world, clip, 9, 1, 0, 11, 3, 4, &air, &air, false);
        p.add_block(world, &cut, 9, 1, 1, clip);
        p.add_block(world, &cut, 9, 2, 1, clip);
        p.add_block(world, &cut, 9, 3, 1, clip);
        p.add_block(world, &cut, 10, 3, 1, clip);
        p.add_block(world, &cut, 11, 3, 1, clip);
        p.add_block(world, &cut, 11, 2, 1, clip);
        p.add_block(world, &cut, 11, 1, 1, clip);

        // Corridors to towers
        p.fill_with_outline(world, clip, 4, 1, 1, 8, 3, 3, &sandstone, &air, false);
        p.fill_with_outline(world, clip, 4, 1, 2, 8, 2, 2, &air, &air, false);
        p.fill_with_outline(world, clip, 12, 1, 1, 16, 3, 3, &sandstone, &air, false);
        p.fill_with_outline(world, clip, 12, 1, 2, 16, 2, 2, &air, &air, false);

        // Interior mezzanine & pillars
        p.fill_with_outline(world, clip, 5, 4, 5, w - 6, 4, d - 6, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, 9, 4, 9, 11, 4, 11, &air, &air, false);
        p.fill_with_outline(world, clip, 8, 1, 8, 8, 3, 8, &cut, &cut, false);
        p.fill_with_outline(world, clip, 12, 1, 8, 12, 3, 8, &cut, &cut, false);
        p.fill_with_outline(world, clip, 8, 1, 12, 8, 3, 12, &cut, &cut, false);
        p.fill_with_outline(world, clip, 12, 1, 12, 12, 3, 12, &cut, &cut, false);
        p.fill_with_outline(world, clip, 1, 1, 5, 4, 4, 11, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, w - 5, 1, 5, w - 2, 4, 11, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, 6, 7, 9, 6, 7, 11, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, w - 7, 7, 9, w - 7, 7, 11, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, 5, 5, 9, 5, 7, 11, &cut, &cut, false);
        p.fill_with_outline(world, clip, w - 6, 5, 9, w - 6, 7, 11, &cut, &cut, false);
        p.add_block(world, &air, 5, 5, 10, clip);
        p.add_block(world, &air, 5, 6, 10, clip);
        p.add_block(world, &air, 6, 6, 10, clip);
        p.add_block(world, &air, w - 6, 5, 10, clip);
        p.add_block(world, &air, w - 6, 6, 10, clip);
        p.add_block(world, &air, w - 7, 6, 10, clip);

        // Tower stairwells & side passages
        p.fill_with_outline(world, clip, 2, 4, 4, 2, 6, 4, &air, &air, false);
        p.fill_with_outline(world, clip, w - 3, 4, 4, w - 3, 6, 4, &air, &air, false);
        p.add_block(world, &st_n, 2, 4, 5, clip);
        p.add_block(world, &st_n, 2, 3, 4, clip);
        p.add_block(world, &st_n, w - 3, 4, 5, clip);
        p.add_block(world, &st_n, w - 3, 3, 4, clip);
        p.fill_with_outline(world, clip, 1, 1, 3, 2, 2, 3, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, w - 3, 1, 3, w - 2, 2, 3, &sandstone, &sandstone, false);
        p.add_block(world, &sandstone, 1, 1, 2, clip);
        p.add_block(world, &sandstone, w - 2, 1, 2, clip);
        p.add_block(world, &slab, 1, 2, 2, clip);
        p.add_block(world, &slab, w - 2, 2, 2, clip);
        p.add_block(world, &st_w, 2, 1, 2, clip);
        p.add_block(world, &st_e, w - 3, 1, 2, clip);
        p.fill_with_outline(world, clip, 4, 3, 5, 4, 3, 17, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, w - 5, 3, 5, w - 5, 3, 17, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, 3, 1, 5, 4, 2, 16, &air, &air, false);
        p.fill_with_outline(world, clip, w - 6, 1, 5, w - 5, 2, 16, &air, &air, false);

        for m in (5..=17).step_by(2) {
            p.add_block(world, &cut, 4, 1, m, clip);
            p.add_block(world, &chiseled, 4, 2, m, clip);
            p.add_block(world, &cut, w - 5, 1, m, clip);
            p.add_block(world, &chiseled, w - 5, 2, m, clip);
        }

        // Floor orange/blue terracotta emblem
        for &(ox, oz) in &[
            (10, 7),
            (10, 8),
            (9, 9),
            (11, 9),
            (8, 10),
            (12, 10),
            (7, 10),
            (13, 10),
            (9, 11),
            (11, 11),
            (10, 12),
            (10, 13),
        ] {
            p.add_block(world, &orange, ox, 0, oz, clip);
        }
        p.add_block(world, &blue, 10, 0, 10, clip);

        // Tower side ankh decorations
        for n in [0, w - 1] {
            p.add_block(world, &cut, n, 2, 1, clip);
            p.add_block(world, &orange, n, 2, 2, clip);
            p.add_block(world, &cut, n, 2, 3, clip);
            p.add_block(world, &cut, n, 3, 1, clip);
            p.add_block(world, &orange, n, 3, 2, clip);
            p.add_block(world, &cut, n, 3, 3, clip);
            p.add_block(world, &orange, n, 4, 1, clip);
            p.add_block(world, &chiseled, n, 4, 2, clip);
            p.add_block(world, &orange, n, 4, 3, clip);
            p.add_block(world, &cut, n, 5, 1, clip);
            p.add_block(world, &orange, n, 5, 2, clip);
            p.add_block(world, &cut, n, 5, 3, clip);
            p.add_block(world, &orange, n, 6, 1, clip);
            p.add_block(world, &chiseled, n, 6, 2, clip);
            p.add_block(world, &orange, n, 6, 3, clip);
            p.add_block(world, &orange, n, 7, 1, clip);
            p.add_block(world, &orange, n, 7, 2, clip);
            p.add_block(world, &orange, n, 7, 3, clip);
            p.add_block(world, &cut, n, 8, 1, clip);
            p.add_block(world, &cut, n, 8, 2, clip);
            p.add_block(world, &cut, n, 8, 3, clip);
        }

        // Tower front ankh decorations
        for o in [2, w - 3] {
            p.add_block(world, &cut, o - 1, 2, 0, clip);
            p.add_block(world, &orange, o, 2, 0, clip);
            p.add_block(world, &cut, o + 1, 2, 0, clip);
            p.add_block(world, &cut, o - 1, 3, 0, clip);
            p.add_block(world, &orange, o, 3, 0, clip);
            p.add_block(world, &cut, o + 1, 3, 0, clip);
            p.add_block(world, &orange, o - 1, 4, 0, clip);
            p.add_block(world, &chiseled, o, 4, 0, clip);
            p.add_block(world, &orange, o + 1, 4, 0, clip);
            p.add_block(world, &cut, o - 1, 5, 0, clip);
            p.add_block(world, &orange, o, 5, 0, clip);
            p.add_block(world, &cut, o + 1, 5, 0, clip);
            p.add_block(world, &orange, o - 1, 6, 0, clip);
            p.add_block(world, &chiseled, o, 6, 0, clip);
            p.add_block(world, &orange, o + 1, 6, 0, clip);
            p.add_block(world, &orange, o - 1, 7, 0, clip);
            p.add_block(world, &orange, o, 7, 0, clip);
            p.add_block(world, &orange, o + 1, 7, 0, clip);
            p.add_block(world, &cut, o - 1, 8, 0, clip);
            p.add_block(world, &cut, o, 8, 0, clip);
            p.add_block(world, &cut, o + 1, 8, 0, clip);
        }

        // Front pediment
        p.fill_with_outline(world, clip, 8, 4, 0, 12, 6, 0, &cut, &cut, false);
        p.add_block(world, &air, 8, 6, 0, clip);
        p.add_block(world, &air, 12, 6, 0, clip);
        p.add_block(world, &orange, 9, 5, 0, clip);
        p.add_block(world, &chiseled, 10, 5, 0, clip);
        p.add_block(world, &orange, 11, 5, 0, clip);

        // Underground treasure chamber + TNT pit
        p.fill_with_outline(world, clip, 8, -14, 8, 12, -11, 12, &cut, &cut, false);
        p.fill_with_outline(world, clip, 8, -10, 8, 12, -10, 12, &chiseled, &chiseled, false);
        p.fill_with_outline(world, clip, 8, -9, 8, 12, -9, 12, &cut, &cut, false);
        p.fill_with_outline(world, clip, 8, -8, 8, 12, -1, 12, &sandstone, &sandstone, false);
        p.fill_with_outline(world, clip, 9, -11, 9, 11, -1, 11, &air, &air, false);
        p.add_block(world, &plate, 10, -11, 10, clip);
        p.fill_with_outline(world, clip, 9, -13, 9, 11, -13, 11, &tnt, &air, false);

        // 4 chest alcoves
        for &(ax, az, bx, bz) in &[(8, 10, 7, 10), (12, 10, 13, 10), (10, 8, 10, 7), (10, 12, 10, 13)] {
            p.add_block(world, &air, ax, -11, az, clip);
            p.add_block(world, &air, ax, -10, az, clip);
            p.add_block(world, &chiseled, bx, -10, bz, clip);
            p.add_block(world, &cut, bx, -11, bz, clip);
        }

        // 4 loot chests
        for dir in Direction::HORIZONTAL {
            let idx = dir_horizontal_index(dir);
            if !self.has_placed_chest[idx] {
                let [ox, _, oz] = dir.offset();
                self.has_placed_chest[idx] = p.add_chest(
                    world,
                    clip,
                    rng,
                    10 + ox * 2,
                    -11,
                    10 + oz * 2,
                    "minecraft:chests/desert_pyramid",
                );
            }
        }
        true
    }
}

// ============================================================================
// 4. JungleTempleGenerator (exact 1:1 port)
// ============================================================================

#[derive(Clone, Debug)]
pub struct JungleTemplePiece {
    pub piece: OrientedPiece,
    pub placed_main_chest: bool,
    pub placed_hidden_chest: bool,
    pub placed_trap1: bool,
    pub placed_trap2: bool,
}

impl JungleTemplePiece {
    /// Exact `JungleTempleFeature.Start::init` + `JungleTempleGenerator(random, x, z)`.
    pub fn new(world_seed: i64, chunk_x: i32, chunk_z: i32) -> Self {
        let mut rng = ChunkRandom::new();
        rng.set_carver_seed(world_seed, chunk_x, chunk_z);
        Self {
            piece: OrientedPiece::new(&mut rng, chunk_x * 16, 64, chunk_z * 16, 12, 10, 15),
            placed_main_chest: false,
            placed_hidden_chest: false,
            placed_trap1: false,
            placed_trap2: false,
        }
    }

    pub fn generate(
        &mut self,
        world: &mut impl StructureWorld,
        clip: &BlockBox,
        rng: &mut ChunkRandom,
    ) -> bool {
        if !self.piece.adjust_to_average_height(world, clip, 0) {
            return false;
        }
        let p = &self.piece;
        let w = p.width;
        let d = p.depth;
        let air = blk("minecraft:air");
        let mossy = blk("minecraft:mossy_cobblestone");
        let chiseled = blk("minecraft:chiseled_stone_bricks");

        p.fill_with_outline_cobble(world, clip, 0, -4, 0, w - 1, 0, d - 1, false, rng);
        p.fill_with_outline_cobble(world, clip, 2, 1, 2, 9, 2, 2, false, rng);
        p.fill_with_outline_cobble(world, clip, 2, 1, 12, 9, 2, 12, false, rng);
        p.fill_with_outline_cobble(world, clip, 2, 1, 3, 2, 2, 11, false, rng);
        p.fill_with_outline_cobble(world, clip, 9, 1, 3, 9, 2, 11, false, rng);
        p.fill_with_outline_cobble(world, clip, 1, 3, 1, 10, 6, 1, false, rng);
        p.fill_with_outline_cobble(world, clip, 1, 3, 13, 10, 6, 13, false, rng);
        p.fill_with_outline_cobble(world, clip, 1, 3, 2, 1, 6, 12, false, rng);
        p.fill_with_outline_cobble(world, clip, 10, 3, 2, 10, 6, 12, false, rng);
        p.fill_with_outline_cobble(world, clip, 2, 3, 2, 9, 3, 12, false, rng);
        p.fill_with_outline_cobble(world, clip, 2, 6, 2, 9, 6, 12, false, rng);
        p.fill_with_outline_cobble(world, clip, 3, 7, 3, 8, 7, 11, false, rng);
        p.fill_with_outline_cobble(world, clip, 4, 8, 4, 7, 8, 10, false, rng);

        p.fill_air(world, clip, 3, 1, 3, 8, 2, 11);
        p.fill_air(world, clip, 4, 3, 6, 7, 3, 9);
        p.fill_air(world, clip, 2, 4, 2, 9, 5, 12);
        p.fill_air(world, clip, 4, 6, 5, 7, 6, 9);
        p.fill_air(world, clip, 5, 7, 6, 6, 7, 8);
        p.fill_air(world, clip, 5, 1, 2, 6, 2, 2);
        p.fill_air(world, clip, 5, 2, 12, 6, 2, 12);
        p.fill_air(world, clip, 5, 5, 1, 6, 5, 1);
        p.fill_air(world, clip, 5, 5, 13, 6, 5, 13);
        p.add_block(world, &air, 1, 5, 5, clip);
        p.add_block(world, &air, 10, 5, 5, clip);
        p.add_block(world, &air, 1, 5, 9, clip);
        p.add_block(world, &air, 10, 5, 9, clip);

        for i in [0, 14] {
            p.fill_with_outline_cobble(world, clip, 2, 4, i, 2, 5, i, false, rng);
            p.fill_with_outline_cobble(world, clip, 4, 4, i, 4, 5, i, false, rng);
            p.fill_with_outline_cobble(world, clip, 7, 4, i, 7, 5, i, false, rng);
            p.fill_with_outline_cobble(world, clip, 9, 4, i, 9, 5, i, false, rng);
        }
        p.fill_with_outline_cobble(world, clip, 5, 6, 0, 6, 6, 0, false, rng);

        for j in [0, 11] {
            for k in (2..=12).step_by(2) {
                p.fill_with_outline_cobble(world, clip, j, 4, k, j, 5, k, false, rng);
            }
            p.fill_with_outline_cobble(world, clip, j, 6, 5, j, 6, 5, false, rng);
            p.fill_with_outline_cobble(world, clip, j, 6, 9, j, 6, 9, false, rng);
        }

        for &(cx, cz) in &[(2, 2), (9, 2), (2, 12), (9, 12)] {
            p.fill_with_outline_cobble(world, clip, cx, 7, cz, cx, 9, cz, false, rng);
        }
        for &(cx, cz) in &[(4, 4), (7, 4), (4, 10), (7, 10)] {
            p.fill_with_outline_cobble(world, clip, cx, 9, cz, cx, 9, cz, false, rng);
        }
        p.fill_with_outline_cobble(world, clip, 5, 9, 7, 6, 9, 7, false, rng);

        let st_e = blk_props("minecraft:cobblestone_stairs", &[("facing", "east")]);
        let st_w = blk_props("minecraft:cobblestone_stairs", &[("facing", "west")]);
        let st_s = blk_props("minecraft:cobblestone_stairs", &[("facing", "south")]);
        let st_n = blk_props("minecraft:cobblestone_stairs", &[("facing", "north")]);

        p.add_block(world, &st_n, 5, 9, 6, clip);
        p.add_block(world, &st_n, 6, 9, 6, clip);
        p.add_block(world, &st_s, 5, 9, 8, clip);
        p.add_block(world, &st_s, 6, 9, 8, clip);
        for x in 4..=7 {
            p.add_block(world, &st_n, x, 0, 0, clip);
        }
        p.add_block(world, &st_n, 4, 1, 8, clip);
        p.add_block(world, &st_n, 4, 2, 9, clip);
        p.add_block(world, &st_n, 4, 3, 10, clip);
        p.add_block(world, &st_n, 7, 1, 8, clip);
        p.add_block(world, &st_n, 7, 2, 9, clip);
        p.add_block(world, &st_n, 7, 3, 10, clip);
        p.fill_with_outline_cobble(world, clip, 4, 1, 9, 4, 1, 9, false, rng);
        p.fill_with_outline_cobble(world, clip, 7, 1, 9, 7, 1, 9, false, rng);
        p.fill_with_outline_cobble(world, clip, 4, 1, 10, 7, 2, 10, false, rng);
        p.fill_with_outline_cobble(world, clip, 5, 4, 5, 6, 4, 5, false, rng);
        p.add_block(world, &st_e, 4, 4, 5, clip);
        p.add_block(world, &st_w, 7, 4, 5, clip);

        // Basement stairs
        for l in 0..4 {
            p.add_block(world, &st_s, 5, -l, 6 + l, clip);
            p.add_block(world, &st_s, 6, -l, 6 + l, clip);
            p.fill_air(world, clip, 5, -l, 7 + l, 6, -l, 9 + l);
        }

        // Basement corridors
        p.fill_air(world, clip, 1, -3, 12, 10, -1, 13);
        p.fill_air(world, clip, 1, -3, 1, 3, -1, 13);
        p.fill_air(world, clip, 1, -3, 1, 9, -1, 5);
        for m in (1..=13).step_by(2) {
            p.fill_with_outline_cobble(world, clip, 1, -3, m, 1, -2, m, false, rng);
        }
        for n in (2..=12).step_by(2) {
            p.fill_with_outline_cobble(world, clip, 1, -1, n, 3, -1, n, false, rng);
        }
        p.fill_with_outline_cobble(world, clip, 2, -2, 1, 5, -2, 1, false, rng);
        p.fill_with_outline_cobble(world, clip, 7, -2, 1, 9, -2, 1, false, rng);
        p.fill_with_outline_cobble(world, clip, 6, -3, 1, 6, -3, 1, false, rng);
        p.fill_with_outline_cobble(world, clip, 6, -1, 1, 6, -1, 1, false, rng);

        // Tripwire trap 1
        p.add_block(
            world,
            &blk_props("minecraft:tripwire_hook", &[("facing", "east"), ("attached", "true")]),
            1,
            -3,
            8,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:tripwire_hook", &[("facing", "west"), ("attached", "true")]),
            4,
            -3,
            8,
            clip,
        );
        let wire_ew = blk_props("minecraft:tripwire", &[("east", "true"), ("west", "true"), ("attached", "true")]);
        p.add_block(world, &wire_ew, 2, -3, 8, clip);
        p.add_block(world, &wire_ew, 3, -3, 8, clip);

        let rd_ns = blk_props("minecraft:redstone_wire", &[("north", "side"), ("south", "side")]);
        for z in 2..=7 {
            p.add_block(world, &rd_ns, 5, -3, z, clip);
        }
        p.add_block(
            world,
            &blk_props("minecraft:redstone_wire", &[("north", "side"), ("west", "side")]),
            5,
            -3,
            1,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:redstone_wire", &[("east", "side"), ("west", "side")]),
            4,
            -3,
            1,
            clip,
        );
        p.add_block(world, &mossy, 3, -3, 1, clip);
        if !self.placed_trap1 {
            self.placed_trap1 = p.add_dispenser(
                world,
                clip,
                rng,
                3,
                -2,
                1,
                Direction::North,
                "minecraft:chests/jungle_temple_dispenser",
            );
        }
        p.add_block(world, &blk_props("minecraft:vine", &[("south", "true")]), 3, -2, 2, clip);

        // Tripwire trap 2
        p.add_block(
            world,
            &blk_props("minecraft:tripwire_hook", &[("facing", "north"), ("attached", "true")]),
            7,
            -3,
            1,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:tripwire_hook", &[("facing", "south"), ("attached", "true")]),
            7,
            -3,
            5,
            clip,
        );
        let wire_ns = blk_props("minecraft:tripwire", &[("north", "true"), ("south", "true"), ("attached", "true")]);
        p.add_block(world, &wire_ns, 7, -3, 2, clip);
        p.add_block(world, &wire_ns, 7, -3, 3, clip);
        p.add_block(world, &wire_ns, 7, -3, 4, clip);
        p.add_block(
            world,
            &blk_props("minecraft:redstone_wire", &[("east", "side"), ("west", "side")]),
            8,
            -3,
            6,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:redstone_wire", &[("west", "side"), ("south", "side")]),
            9,
            -3,
            6,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:redstone_wire", &[("north", "side"), ("south", "up")]),
            9,
            -3,
            5,
            clip,
        );
        p.add_block(world, &mossy, 9, -3, 4, clip);
        p.add_block(world, &rd_ns, 9, -2, 4, clip);
        if !self.placed_trap2 {
            self.placed_trap2 = p.add_dispenser(
                world,
                clip,
                rng,
                9,
                -2,
                3,
                Direction::West,
                "minecraft:chests/jungle_temple_dispenser",
            );
        }
        p.add_block(world, &blk_props("minecraft:vine", &[("east", "true")]), 8, -1, 3, clip);
        p.add_block(world, &blk_props("minecraft:vine", &[("east", "true")]), 8, -2, 3, clip);

        if !self.placed_main_chest {
            self.placed_main_chest = p.add_chest(
                world,
                clip,
                rng,
                8,
                -3,
                3,
                "minecraft:chests/jungle_temple",
            );
        }

        for &(mx, my, mz) in &[
            (9, -3, 2),
            (8, -3, 1),
            (4, -3, 5),
            (5, -2, 5),
            (5, -1, 5),
            (6, -3, 5),
            (7, -2, 5),
            (7, -1, 5),
            (8, -3, 5),
        ] {
            p.add_block(world, &mossy, mx, my, mz, clip);
        }
        p.fill_with_outline_cobble(world, clip, 9, -1, 1, 9, -1, 5, false, rng);

        // Lever puzzle room & hidden chest
        p.fill_air(world, clip, 8, -3, 8, 10, -1, 10);
        p.add_block(world, &chiseled, 8, -2, 11, clip);
        p.add_block(world, &chiseled, 9, -2, 11, clip);
        p.add_block(world, &chiseled, 10, -2, 11, clip);
        let lever = blk_props("minecraft:lever", &[("facing", "north"), ("face", "wall")]);
        p.add_block(world, &lever, 8, -2, 12, clip);
        p.add_block(world, &lever, 9, -2, 12, clip);
        p.add_block(world, &lever, 10, -2, 12, clip);
        p.fill_with_outline_cobble(world, clip, 8, -3, 8, 8, -3, 10, false, rng);
        p.fill_with_outline_cobble(world, clip, 10, -3, 8, 10, -3, 10, false, rng);
        p.add_block(world, &mossy, 10, -2, 9, clip);
        p.add_block(world, &rd_ns, 8, -2, 9, clip);
        p.add_block(world, &rd_ns, 8, -2, 10, clip);
        p.add_block(
            world,
            &blk_props(
                "minecraft:redstone_wire",
                &[
                    ("north", "side"),
                    ("south", "side"),
                    ("east", "side"),
                    ("west", "side"),
                ],
            ),
            10,
            -1,
            9,
            clip,
        );
        p.add_block(world, &blk_props("minecraft:sticky_piston", &[("facing", "up")]), 9, -2, 8, clip);
        p.add_block(world, &blk_props("minecraft:sticky_piston", &[("facing", "west")]), 10, -2, 8, clip);
        p.add_block(world, &blk_props("minecraft:sticky_piston", &[("facing", "west")]), 10, -1, 8, clip);
        p.add_block(world, &blk_props("minecraft:repeater", &[("facing", "north")]), 10, -2, 10, clip);
        if !self.placed_hidden_chest {
            self.placed_hidden_chest = p.add_chest(
                world,
                clip,
                rng,
                9,
                -3,
                10,
                "minecraft:chests/jungle_temple",
            );
        }
        true
    }
}

// ============================================================================
// 5. SwampHutGenerator (exact 1:1 port)
// ============================================================================

#[derive(Clone, Debug)]
pub struct SwampHutPiece {
    pub piece: OrientedPiece,
    pub has_witch: bool,
    pub has_cat: bool,
}

impl SwampHutPiece {
    /// Exact `SwampHutFeature.Start::init` + `SwampHutGenerator(random, x, z)`.
    pub fn new(world_seed: i64, chunk_x: i32, chunk_z: i32) -> Self {
        let mut rng = ChunkRandom::new();
        rng.set_carver_seed(world_seed, chunk_x, chunk_z);
        Self {
            piece: OrientedPiece::new(&mut rng, chunk_x * 16, 64, chunk_z * 16, 7, 7, 9),
            has_witch: false,
            has_cat: false,
        }
    }

    pub fn generate(&mut self, world: &mut impl StructureWorld, clip: &BlockBox) -> bool {
        if !self.piece.adjust_to_average_height(world, clip, 0) {
            return false;
        }
        let p = &self.piece;
        let planks = blk("minecraft:spruce_planks");
        let log = blk("minecraft:oak_log");
        let fence = blk("minecraft:oak_fence");
        let air = blk("minecraft:air");
        let potted = blk("minecraft:potted_red_mushroom");
        let table = blk("minecraft:crafting_table");
        let cauldron = blk("minecraft:cauldron");

        p.fill_with_outline(world, clip, 1, 1, 1, 5, 1, 7, &planks, &planks, false);
        p.fill_with_outline(world, clip, 1, 4, 2, 5, 4, 7, &planks, &planks, false);
        p.fill_with_outline(world, clip, 2, 1, 0, 4, 1, 0, &planks, &planks, false);
        p.fill_with_outline(world, clip, 2, 2, 2, 3, 3, 2, &planks, &planks, false);
        p.fill_with_outline(world, clip, 1, 2, 3, 1, 3, 6, &planks, &planks, false);
        p.fill_with_outline(world, clip, 5, 2, 3, 5, 3, 6, &planks, &planks, false);
        p.fill_with_outline(world, clip, 2, 2, 7, 4, 3, 7, &planks, &planks, false);

        p.fill_with_outline(world, clip, 1, 0, 2, 1, 3, 2, &log, &log, false);
        p.fill_with_outline(world, clip, 5, 0, 2, 5, 3, 2, &log, &log, false);
        p.fill_with_outline(world, clip, 1, 0, 7, 1, 3, 7, &log, &log, false);
        p.fill_with_outline(world, clip, 5, 0, 7, 5, 3, 7, &log, &log, false);

        p.add_block(world, &fence, 2, 3, 2, clip);
        p.add_block(world, &fence, 3, 3, 7, clip);
        p.add_block(world, &air, 1, 3, 4, clip);
        p.add_block(world, &air, 5, 3, 4, clip);
        p.add_block(world, &air, 5, 3, 5, clip);
        p.add_block(world, &potted, 1, 3, 5, clip);
        p.add_block(world, &table, 3, 2, 6, clip);
        p.add_block(world, &cauldron, 4, 2, 6, clip);
        p.add_block(world, &fence, 1, 2, 1, clip);
        p.add_block(world, &fence, 5, 2, 1, clip);

        let st_n = blk_props("minecraft:spruce_stairs", &[("facing", "north")]);
        let st_e = blk_props("minecraft:spruce_stairs", &[("facing", "east")]);
        let st_w = blk_props("minecraft:spruce_stairs", &[("facing", "west")]);
        let st_s = blk_props("minecraft:spruce_stairs", &[("facing", "south")]);
        p.fill_with_outline(world, clip, 0, 4, 1, 6, 4, 1, &st_n, &st_n, false);
        p.fill_with_outline(world, clip, 0, 4, 2, 0, 4, 7, &st_e, &st_e, false);
        p.fill_with_outline(world, clip, 6, 4, 2, 6, 4, 7, &st_w, &st_w, false);
        p.fill_with_outline(world, clip, 0, 4, 8, 6, 4, 8, &st_s, &st_s, false);
        p.add_block(
            world,
            &blk_props("minecraft:spruce_stairs", &[("facing", "north"), ("shape", "outer_right")]),
            0,
            4,
            1,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:spruce_stairs", &[("facing", "north"), ("shape", "outer_left")]),
            6,
            4,
            1,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:spruce_stairs", &[("facing", "south"), ("shape", "outer_left")]),
            0,
            4,
            8,
            clip,
        );
        p.add_block(
            world,
            &blk_props("minecraft:spruce_stairs", &[("facing", "south"), ("shape", "outer_right")]),
            6,
            4,
            8,
            clip,
        );

        // Stilts down to ground
        for z in [2, 7] {
            for x in [1, 5] {
                p.fill_downwards(world, &log, x, -1, z, clip);
            }
        }

        let spawn_wp = p.world_pos(2, 2, 5);
        if clip.contains(spawn_wp) {
            let spawn_f = [spawn_wp[0] as f64 + 0.5, spawn_wp[1] as f64, spawn_wp[2] as f64 + 0.5];
            if !self.has_witch {
                self.has_witch = true;
                world.spawn_entity("minecraft:witch", spawn_f);
            }
            if !self.has_cat {
                self.has_cat = true;
                world.spawn_entity("minecraft:cat", spawn_f);
            }
        }
        true
    }
}

// ============================================================================
// 6. BuriedTreasureGenerator (exact 1:1 port)
// ============================================================================

#[inline]
fn is_buried_treasure_floor(name: &str) -> bool {
    matches!(
        normalize_mc_name(name),
        "sandstone" | "stone" | "andesite" | "granite" | "diorite"
    )
}

/// Exact `(chunk_x * 16 + 9, y, chunk_z * 16 + 9)` chest coordinate and
/// `BuriedTreasureGenerator.Piece::generate`.
pub fn place_buried_treasure(
    chunk_x: i32,
    chunk_z: i32,
    world: &mut impl StructureWorld,
    clip: &BlockBox,
    rng: &mut ChunkRandom,
) -> Option<BlockPos> {
    let x = chunk_x * 16 + 9;
    let z = chunk_z * 16 + 9;
    let mut y = world.ocean_floor_y(x, z);

    while y > 0 {
        let pos = [x, y, z];
        let below_pos = [x, y - 1, z];
        let cur_name = world.get_block_name(pos).to_string();
        let below_name = world.get_block_name(below_pos).to_string();
        if is_buried_treasure_floor(&below_name) {
            let fill_name = if !is_air(&cur_name) && !is_liquid(&cur_name) {
                cur_name
            } else {
                "minecraft:sand".to_string()
            };
            let fill_entry = blk(&fill_name);
            let below_entry = blk(&below_name);

            for dir in Direction::ALL {
                let [dx, dy, dz] = dir.offset();
                let nb = [x + dx, y + dy, z + dz];
                let nb_name = world.get_block_name(nb);
                if is_air(nb_name) || is_liquid(nb_name) {
                    let nb_down = world.get_block_name([nb[0], nb[1] - 1, nb[2]]);
                    if (is_air(nb_down) || is_liquid(nb_down)) && dir != Direction::Up {
                        world.set_block(nb, &below_entry);
                    } else {
                        world.set_block(nb, &fill_entry);
                    }
                }
            }

            if clip.contains(pos) && !mc_names_eq(world.get_block_name(pos), "chest") {
                let chest = orient_chest(world, pos);
                world.set_block(pos, &chest);
                world.set_loot_table(pos, "minecraft:chests/buried_treasure", rng.next_long());
                return Some(pos);
            }
            return None;
        }
        y -= 1;
    }
    None
}

/// Ensure a template's raw size is valid before calling `place_shipwreck` via `TemplateManager`.
pub fn load_and_place_shipwreck(
    plan: &ShipwreckPlan,
    templates: &mut TemplateManager,
    world: &mut impl StructureWorld,
    clip: &BlockBox,
    rng: &mut ChunkRandom,
) -> Result<usize, String> {
    let tpl: &StructureTemplate = templates.get_or_load(plan.template_id)?;
    let cloned = tpl.clone();
    Ok(place_shipwreck(plan, &cloned, world, clip, rng))
}

#[allow(dead_code)]
fn _assert_nbt_and_rng_types(_: &NbtCompound, _: &mut JavaRandom) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn igloo_and_shipwreck_template_counts_match_vanilla() {
        assert_eq!(SHIPWRECK_BEACHED_TEMPLATES.len(), 11);
        assert_eq!(SHIPWRECK_REGULAR_TEMPLATES.len(), 20);
        assert_eq!(igloo_pivot(IGLOO_TOP_TEMPLATE), [3, 5, 5]);
        assert_eq!(igloo_pivot(IGLOO_MIDDLE_TEMPLATE), [1, 3, 1]);
        assert_eq!(igloo_pivot(IGLOO_BOTTOM_TEMPLATE), [3, 6, 7]);
        assert_eq!(igloo_offset(IGLOO_TOP_TEMPLATE), [0, 0, 0]);
        assert_eq!(igloo_offset(IGLOO_MIDDLE_TEMPLATE), [2, -3, 4]);
        assert_eq!(igloo_offset(IGLOO_BOTTOM_TEMPLATE), [0, -3, -2]);
    }

    #[test]
    fn igloo_rng_parity_and_basement_rate() {
        let mut with_basement = 0usize;
        for s in 0..200 {
            let plan = plan_igloo(s, 3, -2);
            if plan.has_basement {
                with_basement += 1;
                assert!((4..=11).contains(&plan.shaft_segments));
                assert_eq!(plan.pieces.len(), 1 + (plan.shaft_segments as usize - 1) + 1);
                assert_eq!(plan.pieces[0].template_id, IGLOO_BOTTOM_TEMPLATE);
                assert_eq!(plan.pieces[0].y_offset, plan.shaft_segments * 3);
                assert_eq!(plan.pieces.last().unwrap().template_id, IGLOO_TOP_TEMPLATE);
            } else {
                assert_eq!(plan.pieces.len(), 1);
                assert_eq!(plan.pieces[0].template_id, IGLOO_TOP_TEMPLATE);
            }
        }
        assert!(with_basement > 60 && with_basement < 140, "basement rate out of range: {with_basement}");

        // Exact RNG parity check
        let mut ref_rng = ChunkRandom::new();
        ref_rng.set_carver_seed(999, 1, 2);
        let exp_rot = BlockRotation::ALL[ref_rng.next_int_bound(4) as usize];
        let exp_base = ref_rng.next_double() < 0.5;
        let plan = plan_igloo(999, 1, 2);
        assert_eq!(plan.rotation, exp_rot);
        assert_eq!(plan.has_basement, exp_base);
    }

    #[test]
    fn shipwreck_rng_parity() {
        let mut ref_rng = ChunkRandom::new();
        ref_rng.set_carver_seed(777, -4, 5);
        let exp_rot = BlockRotation::ALL[ref_rng.next_int_bound(4) as usize];
        let exp_tpl = SHIPWRECK_BEACHED_TEMPLATES
            [ref_rng.next_int_bound(SHIPWRECK_BEACHED_TEMPLATES.len() as i32) as usize];
        let plan = plan_shipwreck(777, -4, 5, true);
        assert_eq!(plan.rotation, exp_rot);
        assert_eq!(plan.template_id, exp_tpl);
        assert!(is_beached_shipwreck_biome(BiomeId::BEACH));
        assert!(is_beached_shipwreck_biome(BiomeId::SNOWY_BEACH));
        assert!(!is_beached_shipwreck_biome(BiomeId::OCEAN));
    }

    #[test]
    fn desert_temple_generates_tnt_plate_terracotta_and_4_chests() {
        let mut world = MemoryStructureWorld::flat(64);
        let mut dt = DesertTemplePiece::new(42, 0, 0);
        let clip = BlockBox::infinite();
        let mut rng = ChunkRandom::with_seed(42);
        assert!(dt.generate(&mut world, &clip, &mut rng));
        assert!(world.blocks.len() > 2000);
        assert_eq!(world.loot_tables.len(), 4);
        assert!(world.loot_tables.iter().all(|(_, t, _)| t == "minecraft:chests/desert_pyramid"));
        let count_of = |name: &str| world.blocks.values().filter(|b| mc_names_eq(&b.name, name)).count();
        assert_eq!(count_of("tnt"), 9);
        assert_eq!(count_of("stone_pressure_plate"), 1);
        assert_eq!(count_of("blue_terracotta"), 1);
        assert!(count_of("orange_terracotta") > 20);
        assert_eq!(count_of("chest"), 4);
    }

    #[test]
    fn jungle_temple_generates_dispensers_tripwires_and_chests() {
        let mut world = MemoryStructureWorld::flat(64);
        let mut jt = JungleTemplePiece::new(101, 1, 1);
        let clip = BlockBox::infinite();
        let mut rng = ChunkRandom::with_seed(101);
        assert!(jt.generate(&mut world, &clip, &mut rng));
        let count_of = |name: &str| world.blocks.values().filter(|b| mc_names_eq(&b.name, name)).count();
        assert_eq!(count_of("dispenser"), 2);
        assert_eq!(count_of("chest"), 2);
        assert_eq!(count_of("lever"), 3);
        assert_eq!(count_of("sticky_piston"), 3);
        assert_eq!(count_of("repeater"), 1);
        assert_eq!(count_of("tripwire_hook"), 4);
        assert_eq!(count_of("tripwire"), 5);
        assert_eq!(world.loot_tables.len(), 4); // 2 dispensers + 2 chests
    }

    #[test]
    fn swamp_hut_generates_cauldron_table_stilts_and_spawns() {
        let mut world = MemoryStructureWorld::flat(60);
        let mut hut = SwampHutPiece::new(7, 2, -1);
        // Set ground lower than hut floor (64) to verify stilts extend downward
        let clip = BlockBox::infinite();
        assert!(hut.generate(&mut world, &clip));
        let count_of = |name: &str| world.blocks.values().filter(|b| mc_names_eq(&b.name, name)).count();
        assert_eq!(count_of("cauldron"), 1);
        assert_eq!(count_of("crafting_table"), 1);
        assert_eq!(count_of("potted_red_mushroom"), 1);
        assert_eq!(count_of("oak_fence"), 4);
        assert!(count_of("spruce_stairs") >= 20);
        assert_eq!(world.entities.len(), 2);
        assert_eq!(world.entities[0].0, "minecraft:witch");
        assert_eq!(world.entities[1].0, "minecraft:cat");
    }

    #[test]
    fn buried_treasure_places_chest_at_exact_9_9() {
        let mut world = MemoryStructureWorld::ocean(62, 63);
        let clip = BlockBox::infinite();
        let mut rng = ChunkRandom::with_seed(55);
        let pos = place_buried_treasure(3, -2, &mut world, &clip, &mut rng)
            .expect("buried treasure should place");
        assert_eq!(pos[0], 3 * 16 + 9);
        assert_eq!(pos[2], -2 * 16 + 9);
        assert_eq!(world.loot_tables.len(), 1);
        assert_eq!(world.loot_tables[0].1, "minecraft:chests/buried_treasure");
        assert!(mc_names_eq(world.get_block_name(pos), "chest"));
    }

    #[test]
    fn real_client_jar_igloo_and_shipwreck_if_present() {
        let jar = r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";
        let Some(mut mgr) = TemplateManager::open_jar_optional(jar) else {
            return;
        };
        for id in [IGLOO_TOP_TEMPLATE, IGLOO_MIDDLE_TEMPLATE, IGLOO_BOTTOM_TEMPLATE] {
            let tpl = mgr.get_or_load(id).unwrap_or_else(|e| panic!("failed {id}: {e}"));
            assert!(!tpl.blocks.is_empty());
        }
        for id in SHIPWRECK_REGULAR_TEMPLATES {
            let tpl = mgr.get_or_load(id).unwrap_or_else(|e| panic!("failed {id}: {e}"));
            assert_eq!(tpl.palette_count(), 8, "shipwreck {id} should have 8 palettes");
            assert!(!tpl.blocks.is_empty());
        }

        let mut world = MemoryStructureWorld::flat(64);
        let clip = BlockBox::infinite();
        let mut rng = ChunkRandom::with_seed(42);
        let igloo = plan_igloo(42, 0, 0);
        let placed = place_igloo(&igloo, &mut mgr, &mut world, &clip, &mut rng).expect("igloo place");
        assert!(placed > 0);

        let mut sw_world = MemoryStructureWorld::ocean(45, 63);
        let sw = plan_shipwreck(42, 2, 3, false);
        let sw_placed = load_and_place_shipwreck(&sw, &mut mgr, &mut sw_world, &clip, &mut rng)
            .expect("shipwreck place");
        assert!(sw_placed > 0);
        assert_eq!(sw_world.loot_tables.len(), 3);
    }
}
