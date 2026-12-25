//! Exact 1:1 port of Vanilla Minecraft 1.16.1 Jigsaw pool assembly:
//! - `net.minecraft.structure.pool.StructurePoolBasedGenerator`
//! - `net.minecraft.structure.pool.StructurePool`
//! - `net.minecraft.structure.pool.StructurePoolElement` (`Single`, `LegacySingle`, `Feature`, `Empty`)
//! - `net.minecraft.block.JigsawBlock.attachmentMatches`
//! - `net.minecraft.block.enums.JigsawOrientation`
//! - `net.minecraft.util.BlockRotation`
//!
//! Zero Mojang `.nbt` files are stored in this repository; template sizes and jigsaw
//! block metadata are supplied at runtime via [`JigsawTemplateSource`] (backed by
//! `TemplateManager` reading the user's `client.jar`).

use crate::blocks::BlockId;
use crate::rng::JavaRandom;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// Normalize a resource identifier by stripping an optional leading `"minecraft:"`.
#[inline]
pub fn normalize_id(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// Vanilla `net.minecraft.util.math.Direction` with exact `id` (`0..=5`) and
/// `horizontal` (`0..=3`) orderings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Direction {
    pub const ALL: [Direction; 6] = [
        Direction::Down,
        Direction::Up,
        Direction::North,
        Direction::South,
        Direction::West,
        Direction::East,
    ];

    /// Exact `Direction.HORIZONTAL` order: `SOUTH(0), WEST(1), NORTH(2), EAST(3)`.
    pub const HORIZONTAL: [Direction; 4] = [
        Direction::South,
        Direction::West,
        Direction::North,
        Direction::East,
    ];

    #[inline]
    pub const fn id(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn by_id(id: usize) -> Self {
        match id % 6 {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            _ => Direction::East,
        }
    }

    #[inline]
    pub const fn horizontal_id(self) -> Option<i32> {
        match self {
            Direction::South => Some(0),
            Direction::West => Some(1),
            Direction::North => Some(2),
            Direction::East => Some(3),
            Direction::Down | Direction::Up => None,
        }
    }

    #[inline]
    pub const fn is_horizontal(self) -> bool {
        !matches!(self, Direction::Down | Direction::Up)
    }

    #[inline]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Direction::Down | Direction::Up)
    }

    #[inline]
    pub const fn opposite(self) -> Self {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
        }
    }

    #[inline]
    pub const fn offset(self) -> [i32; 3] {
        match self {
            Direction::Down => [0, -1, 0],
            Direction::Up => [0, 1, 0],
            Direction::North => [0, 0, -1],
            Direction::South => [0, 0, 1],
            Direction::West => [-1, 0, 0],
            Direction::East => [1, 0, 0],
        }
    }

    #[inline]
    pub const fn offset_y(self) -> i32 {
        match self {
            Direction::Down => -1,
            Direction::Up => 1,
            _ => 0,
        }
    }

    #[inline]
    pub const fn rotate_y_clockwise(self) -> Self {
        match self {
            Direction::North => Direction::East,
            Direction::East => Direction::South,
            Direction::South => Direction::West,
            Direction::West => Direction::North,
            other => other,
        }
    }

    #[inline]
    pub const fn rotate_y_counterclockwise(self) -> Self {
        match self {
            Direction::North => Direction::West,
            Direction::West => Direction::South,
            Direction::South => Direction::East,
            Direction::East => Direction::North,
            other => other,
        }
    }

    /// Exact `Direction.Type.HORIZONTAL.facingArray` order: `NORTH(0), EAST(1), SOUTH(2), WEST(3)`.
    pub const TYPE_HORIZONTAL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];

    /// `Direction.Type.HORIZONTAL.random(random)`.
    #[inline]
    pub fn random_horizontal(rng: &mut JavaRandom) -> Self {
        Self::TYPE_HORIZONTAL[rng.next_int_bound(4) as usize]
    }
}

/// Vanilla `net.minecraft.util.BlockRotation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JigsawRotation {
    None,
    Clockwise90,
    Clockwise180,
    Counterclockwise90,
}

impl JigsawRotation {
    pub const ALL: [JigsawRotation; 4] = [
        JigsawRotation::None,
        JigsawRotation::Clockwise90,
        JigsawRotation::Clockwise180,
        JigsawRotation::Counterclockwise90,
    ];

    /// Exact `BlockRotation.random(Random)`.
    #[inline]
    pub fn random(rng: &mut JavaRandom) -> Self {
        Self::ALL[rng.next_int_bound(4) as usize]
    }

    /// Exact `BlockRotation.randomRotationOrder(Random)` (uses `Collections.shuffle`).
    pub fn random_order(rng: &mut JavaRandom) -> [JigsawRotation; 4] {
        let mut order = Self::ALL;
        java_collections_shuffle(&mut order, rng);
        order
    }

    /// Exact `BlockRotation.rotate(Direction)`.
    #[inline]
    pub const fn rotate_dir(self, dir: Direction) -> Direction {
        if dir.is_vertical() {
            return dir;
        }
        match self {
            JigsawRotation::None => dir,
            JigsawRotation::Clockwise90 => dir.rotate_y_clockwise(),
            JigsawRotation::Clockwise180 => dir.opposite(),
            JigsawRotation::Counterclockwise90 => dir.rotate_y_counterclockwise(),
        }
    }

    /// Exact `Structure.transformAround(pos, BlockMirror.NONE, rotation, BlockPos.ORIGIN)`.
    #[inline]
    pub const fn transform_pos(self, pos: [i32; 3]) -> [i32; 3] {
        let [x, y, z] = pos;
        match self {
            JigsawRotation::None => [x, y, z],
            JigsawRotation::Clockwise90 => [-z, y, x],
            JigsawRotation::Clockwise180 => [-x, y, -z],
            JigsawRotation::Counterclockwise90 => [z, y, -x],
        }
    }

    /// Exact `Structure.getRotatedSize(rotation)`.
    #[inline]
    pub const fn rotated_size(self, size: [i32; 3]) -> [i32; 3] {
        match self {
            JigsawRotation::Clockwise90 | JigsawRotation::Counterclockwise90 => {
                [size[2], size[1], size[0]]
            }
            JigsawRotation::None | JigsawRotation::Clockwise180 => size,
        }
    }

    /// Exact `Structure.calculateBoundingBox` with `pivot = (0,0,0)` and `mirror = NONE`.
    #[inline]
    pub const fn bounding_box(self, origin: [i32; 3], size: [i32; 3]) -> JigsawBox {
        let r = self.rotated_size(size);
        let k = r[0] - 1;
        let l = r[1] - 1;
        let m = r[2] - 1;
        let (min_x, max_x, min_z, max_z) = match self {
            JigsawRotation::Counterclockwise90 => (0, k, -m, 0),
            JigsawRotation::Clockwise90 => (-k, 0, 0, m),
            JigsawRotation::Clockwise180 => (-k, 0, -m, 0),
            JigsawRotation::None => (0, k, 0, m),
        };
        JigsawBox {
            min_x: min_x + origin[0],
            min_y: origin[1],
            min_z: min_z + origin[2],
            max_x: max_x + origin[0],
            max_y: l + origin[1],
            max_z: max_z + origin[2],
        }
    }
}

/// Vanilla `net.minecraft.util.math.BlockBox` (inclusive min/max integer bounds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JigsawBox {
    pub min_x: i32,
    pub min_y: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_z: i32,
}

impl JigsawBox {
    #[inline]
    pub const fn new(
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> Self {
        Self {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    #[inline]
    pub fn empty() -> Self {
        Self {
            min_x: i32::MAX,
            min_y: i32::MAX,
            min_z: i32::MAX,
            max_x: i32::MIN,
            max_y: i32::MIN,
            max_z: i32::MIN,
        }
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.min_x > self.max_x || self.min_y > self.max_y || self.min_z > self.max_z
    }

    #[inline]
    pub const fn contains(self, pos: [i32; 3]) -> bool {
        pos[0] >= self.min_x
            && pos[0] <= self.max_x
            && pos[1] >= self.min_y
            && pos[1] <= self.max_y
            && pos[2] >= self.min_z
            && pos[2] <= self.max_z
    }

    #[inline]
    pub const fn intersects(self, other: JigsawBox) -> bool {
        self.max_x >= other.min_x
            && self.min_x <= other.max_x
            && self.max_y >= other.min_y
            && self.min_y <= other.max_y
            && self.max_z >= other.min_z
            && self.min_z <= other.max_z
    }

    #[inline]
    pub const fn translated(self, dx: i32, dy: i32, dz: i32) -> Self {
        Self {
            min_x: self.min_x + dx,
            min_y: self.min_y + dy,
            min_z: self.min_z + dz,
            max_x: self.max_x + dx,
            max_y: self.max_y + dy,
            max_z: self.max_z + dz,
        }
    }

    #[inline]
    pub const fn block_count_x(self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.max_x.saturating_sub(self.min_x).saturating_add(1)
        }
    }

    #[inline]
    pub const fn block_count_y(self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.max_y.saturating_sub(self.min_y).saturating_add(1)
        }
    }

    #[inline]
    pub const fn block_count_z(self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.max_z.saturating_sub(self.min_z).saturating_add(1)
        }
    }

    #[inline]
    pub fn encompass(&mut self, other: JigsawBox) {
        if other.is_empty() {
            return;
        }
        self.min_x = self.min_x.min(other.min_x);
        self.min_y = self.min_y.min(other.min_y);
        self.min_z = self.min_z.min(other.min_z);
        self.max_x = self.max_x.max(other.max_x);
        self.max_y = self.max_y.max(other.max_y);
        self.max_z = self.max_z.max(other.max_z);
    }

    #[inline]
    pub const fn contains_box(self, inner: JigsawBox) -> bool {
        inner.min_x >= self.min_x
            && inner.max_x <= self.max_x
            && inner.min_y >= self.min_y
            && inner.max_y <= self.max_y
            && inner.min_z >= self.min_z
            && inner.max_z <= self.max_z
    }
}

/// Vanilla `net.minecraft.block.enums.JigsawOrientation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JigsawOrientation {
    pub facing: Direction,
    pub rotation: Direction,
}

impl JigsawOrientation {
    pub const NORTH_UP: Self = Self {
        facing: Direction::North,
        rotation: Direction::Up,
    };

    pub fn from_name(name: &str) -> Self {
        let mut parts = name.split('_');
        let f = parts.next().unwrap_or("north");
        let r = parts.next().unwrap_or("up");
        let facing = match f {
            "down" => Direction::Down,
            "up" => Direction::Up,
            "north" => Direction::North,
            "south" => Direction::South,
            "west" => Direction::West,
            "east" => Direction::East,
            _ => Direction::North,
        };
        let rotation = match r {
            "down" => Direction::Down,
            "up" => Direction::Up,
            "north" => Direction::North,
            "south" => Direction::South,
            "west" => Direction::West,
            "east" => Direction::East,
            _ => Direction::Up,
        };
        Self { facing, rotation }
    }

    /// Exact `DirectionTransformation.mapJigsawOrientation` for Y-axis `BlockRotation`.
    #[inline]
    pub const fn rotate(self, rot: JigsawRotation) -> Self {
        Self {
            facing: rot.rotate_dir(self.facing),
            rotation: rot.rotate_dir(self.rotation),
        }
    }
}

/// Vanilla `JigsawBlockEntity.Joint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JointType {
    Rollable,
    Aligned,
}

impl JointType {
    pub fn from_name_or_default(name: Option<&str>, facing: Direction) -> Self {
        match name {
            Some("rollable") => JointType::Rollable,
            Some("aligned") => JointType::Aligned,
            _ => {
                if facing.is_horizontal() {
                    JointType::Aligned
                } else {
                    JointType::Rollable
                }
            }
        }
    }
}

/// Metadata extracted from a single `minecraft:jigsaw` block inside a structure template.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JigsawBlockInfo {
    pub pos: [i32; 3],
    pub orientation: JigsawOrientation,
    pub name: String,
    pub target: String,
    pub pool: String,
    pub joint: Option<String>,
    pub final_state: String,
}

impl JigsawBlockInfo {
    /// Exact `JigsawBlock.attachmentMatches(info1, info2)`.
    pub fn attachment_matches(&self, other: &JigsawBlockInfo) -> bool {
        let f1 = self.orientation.facing;
        let f2 = other.orientation.facing;
        let r1 = self.orientation.rotation;
        let r2 = other.orientation.rotation;
        let joint = JointType::from_name_or_default(self.joint.as_deref(), f1);
        let rollable = joint == JointType::Rollable;
        f1 == f2.opposite()
            && (rollable || r1 == r2)
            && normalize_id(&self.target) == normalize_id(&other.name)
    }

    pub fn rotated_and_translated(&self, origin: [i32; 3], rot: JigsawRotation) -> Self {
        let tp = rot.transform_pos(self.pos);
        Self {
            pos: [tp[0] + origin[0], tp[1] + origin[1], tp[2] + origin[2]],
            orientation: self.orientation.rotate(rot),
            name: self.name.clone(),
            target: self.target.clone(),
            pool: self.pool.clone(),
            joint: self.joint.clone(),
            final_state: self.final_state.clone(),
        }
    }
}

/// Lightweight template descriptor required by the Jigsaw assembly engine.
#[derive(Clone, Debug)]
pub struct JigsawTemplateInfo {
    pub size: [i32; 3],
    pub jigsaws: Vec<JigsawBlockInfo>,
}

/// Trait abstracting template lookup so `jigsaw.rs` works both with `TemplateManager`
/// (reading real `client.jar` `.nbt` files) and with synthetic templates in unit tests.
pub trait JigsawTemplateSource {
    fn template_info(&mut self, template_id: &str) -> Option<JigsawTemplateInfo>;
}

fn extract_jigsaw_template_info(tmpl: &crate::structure_template::StructureTemplate) -> JigsawTemplateInfo {
    let mut jigsaws = Vec::new();
    for blk in &tmpl.blocks {
        let Some(pal) = tmpl.palette.get(blk.state) else {
            continue;
        };
        if !pal.is_block("jigsaw") {
            continue;
        }
        let Some(tag) = blk.nbt.as_ref() else {
            continue;
        };
        let id = tag.get_str("id").unwrap_or("");
        if !(crate::structure_template::mc_names_eq(id, "jigsaw")
            || (tag.get_str("pool").is_some() && tag.get_str("target").is_some()))
        {
            continue;
        }
        let orient_name = pal.get_property("orientation").unwrap_or("north_up");
        // Preserve absence of `joint` (matches Vanilla 1.16.1 JigsawBlock.java:81-82 / Horizon #13654):
        // TemplateBlock::jigsaw_info() coerces missing `joint` to "rollable", which breaks
        // horizontal joints that must default to `aligned`.
        let joint = tag
            .get_str("joint")
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        jigsaws.push(JigsawBlockInfo {
            pos: blk.pos,
            orientation: JigsawOrientation::from_name(orient_name),
            name: tag.get_str("name").unwrap_or("minecraft:empty").to_string(),
            target: tag.get_str("target").unwrap_or("minecraft:empty").to_string(),
            pool: tag.get_str("pool").unwrap_or("minecraft:empty").to_string(),
            joint,
            final_state: tag
                .get_str("final_state")
                .unwrap_or("minecraft:air")
                .to_string(),
        });
    }
    JigsawTemplateInfo {
        size: tmpl.size,
        jigsaws,
    }
}

impl JigsawTemplateSource for crate::structure_template::TemplateManager {
    fn template_info(&mut self, template_id: &str) -> Option<JigsawTemplateInfo> {
        let tmpl = self.get_or_load(template_id).ok()?;
        Some(extract_jigsaw_template_info(tmpl))
    }
}

impl From<crate::structure_template::BlockRotation> for JigsawRotation {
    #[inline]
    fn from(r: crate::structure_template::BlockRotation) -> Self {
        match r {
            crate::structure_template::BlockRotation::None => JigsawRotation::None,
            crate::structure_template::BlockRotation::Clockwise90 => JigsawRotation::Clockwise90,
            crate::structure_template::BlockRotation::Clockwise180 => JigsawRotation::Clockwise180,
            crate::structure_template::BlockRotation::Counterclockwise90 => {
                JigsawRotation::Counterclockwise90
            }
        }
    }
}

impl From<JigsawRotation> for crate::structure_template::BlockRotation {
    #[inline]
    fn from(r: JigsawRotation) -> Self {
        match r {
            JigsawRotation::None => crate::structure_template::BlockRotation::None,
            JigsawRotation::Clockwise90 => crate::structure_template::BlockRotation::Clockwise90,
            JigsawRotation::Clockwise180 => crate::structure_template::BlockRotation::Clockwise180,
            JigsawRotation::Counterclockwise90 => {
                crate::structure_template::BlockRotation::Counterclockwise90
            }
        }
    }
}

impl From<crate::structure_template::BlockBox> for JigsawBox {
    #[inline]
    fn from(b: crate::structure_template::BlockBox) -> Self {
        JigsawBox {
            min_x: b.min_x,
            min_y: b.min_y,
            min_z: b.min_z,
            max_x: b.max_x,
            max_y: b.max_y,
            max_z: b.max_z,
        }
    }
}

impl From<JigsawBox> for crate::structure_template::BlockBox {
    #[inline]
    fn from(b: JigsawBox) -> Self {
        crate::structure_template::BlockBox::new(
            b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z,
        )
    }
}

/// Vanilla `StructurePool.Projection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Projection {
    Rigid,
    TerrainMatching,
}

impl Projection {
    pub fn as_str(self) -> &'static str {
        match self {
            Projection::Rigid => "rigid",
            Projection::TerrainMatching => "terrain_matching",
        }
    }
}

/// Named processor lists matching Vanilla 1.16.1 `*VillageData.java`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProcessorSet {
    None,
    /// `cobblestone -> mossy_cobblestone (10%)`
    Mossify10Percent,
    /// `cobblestone -> mossy_cobblestone (20%)`
    Mossify20Percent,
    /// `cobblestone -> mossy_cobblestone (70%)`
    Mossify70Percent,
    /// `PlainsVillageData` street processor (`grass_path` over water -> `oak_planks`, 10% grass, etc.)
    StreetPlains,
    /// `SavannaVillageData` street processor (`grass_path` over water -> `acacia_planks`, 20% grass, etc.)
    StreetSavanna,
    /// `SnowyVillageData` / `TaigaVillageData` street processor (`grass_path` over water -> `spruce_planks`, 20% grass, etc.)
    StreetSnowyTaiga,
    /// `PlainsVillageData` farm processor (`wheat` -> `carrots` 30% / `potatoes` 20% / `beetroots` 10%)
    FarmPlains,
    /// `DesertVillageData` farm processor (`wheat` -> `beetroots` 20% / `melon_stem` 10%)
    FarmDesert,
    /// `SavannaVillageData` farm processor (`wheat` -> `melon_stem` 10%)
    FarmSavanna,
    /// `SnowyVillageData` farm processor (`wheat` -> `carrots` 10% / `potatoes` 80%)
    FarmSnowy,
    /// `TaigaVillageData` farm processor (`wheat` -> `pumpkin_stem` 30% / `potatoes` 20%)
    FarmTaiga,
    /// `PlainsVillageData` zombie decay processor list
    ZombiePlains,
    /// `DesertVillageData` zombie decay processor list
    ZombieDesert,
    /// `SavannaVillageData` zombie decay processor list
    ZombieSavanna,
    /// `SnowyVillageData` zombie decay processor list
    ZombieSnowy,
    /// `TaigaVillageData` zombie decay processor list
    ZombieTaiga,
}

impl ProcessorSet {
    /// Apply this Vanilla 1.16.1 processor rule set to a single block placement.
    /// Returns `None` if the block is removed (not used by village rules; doors/torches become `Air`).
    pub fn apply(
        self,
        block: BlockId,
        existing_block: BlockId,
        rng: &mut JavaRandom,
    ) -> BlockId {
        match self {
            ProcessorSet::None => block,
            ProcessorSet::Mossify10Percent => {
                if block == BlockId::Cobblestone && rng.next_float() < 0.1 {
                    BlockId::MossyCobblestone
                } else {
                    block
                }
            }
            ProcessorSet::Mossify20Percent => {
                if block == BlockId::Cobblestone && rng.next_float() < 0.2 {
                    BlockId::MossyCobblestone
                } else {
                    block
                }
            }
            ProcessorSet::Mossify70Percent => {
                if block == BlockId::Cobblestone && rng.next_float() < 0.7 {
                    BlockId::MossyCobblestone
                } else {
                    block
                }
            }
            ProcessorSet::StreetPlains => {
                apply_street_processor(block, existing_block, BlockId::OakPlanks, 0.1, rng)
            }
            ProcessorSet::StreetSavanna => {
                apply_street_processor(block, existing_block, BlockId::AcaciaPlanks, 0.2, rng)
            }
            ProcessorSet::StreetSnowyTaiga => {
                apply_street_processor(block, existing_block, BlockId::SprucePlanks, 0.2, rng)
            }
            ProcessorSet::FarmPlains => {
                if block == BlockId::HayBlock {
                    return block;
                }
                block
            }
            ProcessorSet::FarmDesert
            | ProcessorSet::FarmSavanna
            | ProcessorSet::FarmSnowy
            | ProcessorSet::FarmTaiga => block,
            ProcessorSet::ZombiePlains => {
                if block == BlockId::Cobblestone && rng.next_float() < 0.8 {
                    BlockId::MossyCobblestone
                } else if block == BlockId::Torch {
                    BlockId::Air
                } else {
                    block
                }
            }
            ProcessorSet::ZombieDesert => {
                if block == BlockId::Torch {
                    BlockId::Air
                } else {
                    block
                }
            }
            ProcessorSet::ZombieSavanna => {
                if block == BlockId::Torch {
                    BlockId::Air
                } else {
                    block
                }
            }
            ProcessorSet::ZombieSnowy => {
                if block == BlockId::Torch {
                    BlockId::Air
                } else {
                    block
                }
            }
            ProcessorSet::ZombieTaiga => {
                if block == BlockId::Cobblestone && rng.next_float() < 0.8 {
                    BlockId::MossyCobblestone
                } else if block == BlockId::Torch {
                    BlockId::Air
                } else {
                    block
                }
            }
        }
    }

    /// Name-level processor for string Minecraft block IDs (preserves crops/doors/cobwebs/lanterns
    /// when placing full Vanilla `.nbt` templates).
    pub fn apply_mc_name<'a>(
        self,
        mc_name: &'a str,
        existing_mc_name: &str,
        rng: &mut JavaRandom,
    ) -> &'a str {
        let name = normalize_id(mc_name);
        let existing = normalize_id(existing_mc_name);
        let is_door = name.ends_with("_door");
        let is_water = existing == "water";

        match self {
            ProcessorSet::None => name,
            ProcessorSet::Mossify10Percent => {
                if name == "cobblestone" && rng.next_float() < 0.1 {
                    "mossy_cobblestone"
                } else {
                    name
                }
            }
            ProcessorSet::Mossify20Percent => {
                if name == "cobblestone" && rng.next_float() < 0.2 {
                    "mossy_cobblestone"
                } else {
                    name
                }
            }
            ProcessorSet::Mossify70Percent => {
                if name == "cobblestone" && rng.next_float() < 0.7 {
                    "mossy_cobblestone"
                } else {
                    name
                }
            }
            ProcessorSet::StreetPlains => {
                apply_street_mc_name(name, is_water, "oak_planks", 0.1, rng)
            }
            ProcessorSet::StreetSavanna => {
                apply_street_mc_name(name, is_water, "acacia_planks", 0.2, rng)
            }
            ProcessorSet::StreetSnowyTaiga => {
                apply_street_mc_name(name, is_water, "spruce_planks", 0.2, rng)
            }
            ProcessorSet::FarmPlains => {
                if name == "wheat" {
                    if rng.next_float() < 0.3 {
                        return "carrots";
                    }
                    if rng.next_float() < 0.2 {
                        return "potatoes";
                    }
                    if rng.next_float() < 0.1 {
                        return "beetroots";
                    }
                }
                name
            }
            ProcessorSet::FarmDesert => {
                if name == "wheat" {
                    if rng.next_float() < 0.2 {
                        return "beetroots";
                    }
                    if rng.next_float() < 0.1 {
                        return "melon_stem";
                    }
                }
                name
            }
            ProcessorSet::FarmSavanna => {
                if name == "wheat" && rng.next_float() < 0.1 {
                    return "melon_stem";
                }
                name
            }
            ProcessorSet::FarmSnowy => {
                if name == "wheat" {
                    if rng.next_float() < 0.1 {
                        return "carrots";
                    }
                    if rng.next_float() < 0.8 {
                        return "potatoes";
                    }
                }
                name
            }
            ProcessorSet::FarmTaiga => {
                if name == "wheat" {
                    if rng.next_float() < 0.3 {
                        return "pumpkin_stem";
                    }
                    if rng.next_float() < 0.2 {
                        return "potatoes";
                    }
                }
                name
            }
            ProcessorSet::ZombiePlains => {
                if name == "cobblestone" && rng.next_float() < 0.8 {
                    return "mossy_cobblestone";
                }
                if is_door || name == "torch" || name == "wall_torch" {
                    return "air";
                }
                match name {
                    "cobblestone" | "mossy_cobblestone" | "white_terracotta"
                        if rng.next_float() < 0.07 =>
                    {
                        "cobweb"
                    }
                    "oak_log" if rng.next_float() < 0.05 => "cobweb",
                    "oak_planks" | "oak_stairs" if rng.next_float() < 0.1 => "cobweb",
                    "stripped_oak_log" if rng.next_float() < 0.02 => "cobweb",
                    "glass_pane" if rng.next_float() < 0.5 => "cobweb",
                    "glass_pane" => "brown_stained_glass_pane",
                    "wheat" if rng.next_float() < 0.3 => "carrots",
                    "wheat" if rng.next_float() < 0.2 => "potatoes",
                    "wheat" if rng.next_float() < 0.1 => "beetroots",
                    _ => name,
                }
            }
            ProcessorSet::ZombieDesert => {
                if is_door || name == "torch" || name == "wall_torch" {
                    return "air";
                }
                match name {
                    "smooth_sandstone"
                    | "terracotta"
                    | "smooth_sandstone_stairs"
                    | "smooth_sandstone_slab"
                        if rng.next_float() < 0.08 =>
                    {
                        "cobweb"
                    }
                    "cut_sandstone" if rng.next_float() < 0.1 => "cobweb",
                    "wheat" if rng.next_float() < 0.2 => "beetroots",
                    "wheat" if rng.next_float() < 0.1 => "melon_stem",
                    _ => name,
                }
            }
            ProcessorSet::ZombieSavanna => {
                if is_door || name == "torch" || name == "wall_torch" {
                    return "air";
                }
                match name {
                    "acacia_planks" | "acacia_stairs" if rng.next_float() < 0.2 => "cobweb",
                    "acacia_log"
                    | "acacia_wood"
                    | "orange_terracotta"
                    | "yellow_terracotta"
                    | "red_terracotta"
                        if rng.next_float() < 0.05 =>
                    {
                        "cobweb"
                    }
                    "glass_pane" if rng.next_float() < 0.5 => "cobweb",
                    "glass_pane" => "brown_stained_glass_pane",
                    "wheat" if rng.next_float() < 0.1 => "melon_stem",
                    _ => name,
                }
            }
            ProcessorSet::ZombieSnowy => {
                if is_door || name == "torch" || name == "wall_torch" || name == "lantern" {
                    return "air";
                }
                match name {
                    "spruce_planks" if rng.next_float() < 0.2 => "cobweb",
                    "spruce_slab" if rng.next_float() < 0.4 => "cobweb",
                    "stripped_spruce_log" | "stripped_spruce_wood" if rng.next_float() < 0.05 => {
                        "cobweb"
                    }
                    "glass_pane" if rng.next_float() < 0.5 => "cobweb",
                    "glass_pane" => "brown_stained_glass_pane",
                    "wheat" if rng.next_float() < 0.1 => "carrots",
                    "wheat" if rng.next_float() < 0.8 => "potatoes",
                    _ => name,
                }
            }
            ProcessorSet::ZombieTaiga => {
                if name == "cobblestone" && rng.next_float() < 0.8 {
                    return "mossy_cobblestone";
                }
                if is_door || name == "torch" || name == "wall_torch" {
                    return "air";
                }
                // Note: Vanilla 1.16.1 TaigaVillageData.java:40-42 extinguishes campfires
                // (`campfire[lit=false]`) instead of removing them, so keep `"campfire"`.
                match name {
                    "cobblestone" | "spruce_log" if rng.next_float() < 0.08 => "cobweb",
                    "glass_pane" if rng.next_float() < 0.5 => "cobweb",
                    "glass_pane" => "brown_stained_glass_pane",
                    "wheat" if rng.next_float() < 0.3 => "pumpkin_stem",
                    "wheat" if rng.next_float() < 0.2 => "potatoes",
                    _ => name,
                }
            }
        }
    }
}

#[inline]
fn apply_street_processor(
    block: BlockId,
    existing: BlockId,
    bridge_planks: BlockId,
    grass_chance: f32,
    rng: &mut JavaRandom,
) -> BlockId {
    if block == BlockId::Dirt && existing == BlockId::Water {
        return BlockId::Water;
    }
    if block == BlockId::GrassBlock && existing == BlockId::Water {
        return BlockId::Water;
    }
    let _ = (bridge_planks, grass_chance, rng);
    block
}

#[inline]
fn apply_street_mc_name<'a>(
    name: &'a str,
    is_water: bool,
    bridge_planks: &'a str,
    grass_chance: f32,
    rng: &mut JavaRandom,
) -> &'a str {
    if name == "grass_path" {
        if is_water {
            return bridge_planks;
        }
        if rng.next_float() < grass_chance {
            return "grass_block";
        }
    }
    if (name == "grass_block" || name == "dirt") && is_water {
        return "water";
    }
    name
}

/// Vanilla `StructurePoolElement` variants used in Overworld generation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PoolElement {
    Single {
        template_id: String,
        processor_set: ProcessorSet,
        projection: Projection,
    },
    LegacySingle {
        template_id: String,
        processor_set: ProcessorSet,
        projection: Projection,
    },
    /// Vanilla `FeaturePoolElement` (trees, flowers, hay piles, pumpkins, cacti, etc.).
    Feature {
        feature_id: String,
        projection: Projection,
    },
    Empty,
}

impl PoolElement {
    pub fn template_id(&self) -> Option<&str> {
        match self {
            PoolElement::Single { template_id, .. }
            | PoolElement::LegacySingle { template_id, .. } => Some(template_id.as_str()),
            PoolElement::Feature { .. } | PoolElement::Empty => None,
        }
    }

    pub fn is_legacy(&self) -> bool {
        matches!(self, PoolElement::LegacySingle { .. })
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, PoolElement::Empty)
    }

    pub fn processor_set(&self) -> ProcessorSet {
        match self {
            PoolElement::Single { processor_set, .. }
            | PoolElement::LegacySingle { processor_set, .. } => *processor_set,
            PoolElement::Feature { .. } | PoolElement::Empty => ProcessorSet::None,
        }
    }

    pub fn projection(&self) -> Projection {
        match self {
            PoolElement::Single { projection, .. }
            | PoolElement::LegacySingle { projection, .. }
            | PoolElement::Feature { projection, .. } => *projection,
            PoolElement::Empty => Projection::TerrainMatching,
        }
    }

    pub fn with_projection(self, projection: Projection) -> Self {
        match self {
            PoolElement::Single {
                template_id,
                processor_set,
                ..
            } => PoolElement::Single {
                template_id,
                processor_set,
                projection,
            },
            PoolElement::LegacySingle {
                template_id,
                processor_set,
                ..
            } => PoolElement::LegacySingle {
                template_id,
                processor_set,
                projection,
            },
            PoolElement::Feature { feature_id, .. } => PoolElement::Feature {
                feature_id,
                projection,
            },
            PoolElement::Empty => PoolElement::Empty,
        }
    }

    /// Exact `StructurePoolElement.getGroundLevelDelta()` (always `1` in 1.16.1).
    #[inline]
    pub const fn ground_level_delta(&self) -> i32 {
        1
    }

    /// Synthetic 1×1×1 bounding box for `FeaturePoolElement` (matching 1.16.1 `FeaturePoolElement.getBoundingBox`).
    pub fn bounding_box(
        &self,
        templates: &mut dyn JigsawTemplateSource,
        pos: [i32; 3],
        rot: JigsawRotation,
    ) -> JigsawBox {
        match self {
            PoolElement::Single { template_id, .. }
            | PoolElement::LegacySingle { template_id, .. } => {
                let size = templates
                    .template_info(template_id)
                    .map(|t| t.size)
                    .unwrap_or([0, 0, 0]);
                if size[0] <= 0 || size[1] <= 0 || size[2] <= 0 {
                    return JigsawBox::new(pos[0], pos[1], pos[2], pos[0], pos[1], pos[2]);
                }
                rot.bounding_box(pos, size)
            }
            PoolElement::Feature { .. } => {
                JigsawBox::new(pos[0], pos[1], pos[2], pos[0], pos[1], pos[2])
            }
            PoolElement::Empty => JigsawBox::empty(),
        }
    }

    /// Exact `SinglePoolElement.getStructureBlockInfos` (shuffled by `Collections.shuffle`).
    /// For `FeaturePoolElement`, exposes a single upward `minecraft:bottom` jigsaw socket at `(0,0,0)`.
    pub fn jigsaw_blocks(
        &self,
        templates: &mut dyn JigsawTemplateSource,
        origin: [i32; 3],
        rot: JigsawRotation,
        rng: &mut JavaRandom,
    ) -> Vec<JigsawBlockInfo> {
        match self {
            PoolElement::Single { template_id, .. }
            | PoolElement::LegacySingle { template_id, .. } => {
                let Some(info) = templates.template_info(template_id) else {
                    return Vec::new();
                };
                let mut out: Vec<JigsawBlockInfo> = info
                    .jigsaws
                    .iter()
                    .map(|j| j.rotated_and_translated(origin, rot))
                    .collect();
                java_collections_shuffle(&mut out, rng);
                out
            }
            PoolElement::Feature { .. } => {
                // Exact FeaturePoolElement.java:44-66 default socket (DOWN + SOUTH, rollable, air).
                vec![JigsawBlockInfo {
                    pos: origin,
                    orientation: JigsawOrientation {
                        facing: Direction::Down,
                        rotation: Direction::South,
                    },
                    name: "minecraft:bottom".to_string(),
                    target: "minecraft:empty".to_string(),
                    pool: "minecraft:empty".to_string(),
                    joint: Some("rollable".to_string()),
                    final_state: "minecraft:air".to_string(),
                }]
            }
            PoolElement::Empty => Vec::new(),
        }
    }
}

/// Maximum allowed weight for a single `StructurePool` element entry.
/// Matches Vanilla 1.16.1 village maximum (`150` in savanna/snowy town centers) and prevents
/// unbounded OOM allocation from untrusted/corrupt pool weights (Horizon `#22372`).
pub const MAX_POOL_ELEMENT_WEIGHT: u32 = 150;

/// Exact Vanilla 1.16.1 `StructurePoolBasedGenerator` horizontal/vertical range limit (`80` blocks).
pub const MAX_JIGSAW_RANGE: i32 = 80;

/// Vanilla `net.minecraft.structure.pool.StructurePool`.
#[derive(Clone, Debug)]
pub struct StructurePool {
    pub id: String,
    pub fallback: String,
    pub projection: Projection,
    /// Original weighted element entries `(element, weight)`.
    pub weighted_elements: Vec<(PoolElement, u32)>,
    /// Deduplicated elements with pool projection applied (one per `weighted_elements` entry).
    projected_elements: Vec<PoolElement>,
    /// Weight-expanded index table into `projected_elements` (avoids cloning strings per weight copy).
    element_indices: Vec<usize>,
    highest_y: Option<i32>,
}

impl StructurePool {
    pub fn new(
        id: impl Into<String>,
        fallback: impl Into<String>,
        weighted_elements: Vec<(PoolElement, u32)>,
        projection: Projection,
    ) -> Self {
        let mut projected_elements = Vec::with_capacity(weighted_elements.len());
        let mut total = 0usize;
        for (_, weight) in &weighted_elements {
            total += (*weight).min(MAX_POOL_ELEMENT_WEIGHT) as usize;
        }
        let mut element_indices = Vec::with_capacity(total);
        for (idx, (elem, weight)) in weighted_elements.iter().enumerate() {
            projected_elements.push(elem.clone().with_projection(projection));
            let clamped = (*weight).min(MAX_POOL_ELEMENT_WEIGHT);
            for _ in 0..clamped {
                element_indices.push(idx);
            }
        }
        Self {
            id: id.into(),
            fallback: fallback.into(),
            projection,
            weighted_elements,
            projected_elements,
            element_indices,
            highest_y: None,
        }
    }

    pub fn empty() -> Self {
        Self::new("empty", "empty", Vec::new(), Projection::Rigid)
    }

    #[inline]
    pub fn element_count(&self) -> usize {
        self.element_indices.len()
    }

    /// Deduplicated projected elements referenced by `get_element_indices_in_random_order`.
    #[inline]
    pub fn elements(&self) -> &[PoolElement] {
        &self.projected_elements
    }

    /// Exact `StructurePool.getRandomElement(Random)`.
    pub fn get_random_element(&self, rng: &mut JavaRandom) -> Option<&PoolElement> {
        if self.element_indices.is_empty() {
            return None;
        }
        let pick = rng.next_int_bound(self.element_indices.len() as i32) as usize;
        Some(&self.projected_elements[self.element_indices[pick]])
    }

    /// Exact `StructurePool.getElementIndicesInRandomOrder(Random)` returning shuffled indices
    /// into `self.elements()` without cloning any `PoolElement` strings.
    /// Uses fastutil `ObjectArrays.shuffle(a, random)` order:
    /// `for (i = len; i-- != 0;) { p = random.nextInt(i + 1); swap(i, p); }`
    pub fn get_element_indices_in_random_order(&self, rng: &mut JavaRandom) -> Vec<usize> {
        let mut out = self.element_indices.clone();
        fastutil_object_arrays_shuffle(&mut out, rng);
        out
    }

    /// Exact `StructurePool.getElementIndicesInRandomOrder(Random)` returning owned elements.
    pub fn get_elements_in_random_order(&self, rng: &mut JavaRandom) -> Vec<PoolElement> {
        self.get_element_indices_in_random_order(rng)
            .into_iter()
            .map(|idx| self.projected_elements[idx].clone())
            .collect()
    }

    /// Exact `StructurePool.getHighestY(StructureManager)` (cached per pool instance).
    pub fn get_highest_y(&mut self, templates: &mut dyn JigsawTemplateSource) -> i32 {
        if let Some(y) = self.highest_y {
            return y;
        }
        let max_y = self
            .projected_elements
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.weighted_elements[*idx].1 > 0)
            .map(|(_, e)| {
                e.bounding_box(templates, [0, 0, 0], JigsawRotation::None)
                    .block_count_y()
                    .max(0)
            })
            .max()
            .unwrap_or(0);
        self.highest_y = Some(max_y);
        max_y
    }
}

/// Registry of named `StructurePool`s (equivalent to `StructurePoolBasedGenerator.REGISTRY`).
#[derive(Clone, Debug, Default)]
pub struct StructurePoolRegistry {
    pools: HashMap<String, StructurePool>,
}

impl StructurePoolRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            pools: HashMap::new(),
        };
        reg.register(StructurePool::empty());
        reg
    }

    pub fn register(&mut self, pool: StructurePool) {
        let key = normalize_id(&pool.id).to_string();
        self.pools.insert(key, pool);
    }

    pub fn get(&self, id: &str) -> Option<&StructurePool> {
        self.pools.get(normalize_id(id))
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut StructurePool> {
        self.pools.get_mut(normalize_id(id))
    }

    pub fn len(&self) -> usize {
        self.pools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pools.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.pools.keys().map(String::as_str)
    }
}

/// Exact `java.util.Collections.shuffle(List<?>, Random)`.
#[inline]
pub fn java_collections_shuffle<T>(slice: &mut [T], rng: &mut JavaRandom) {
    let mut i = slice.len();
    while i > 1 {
        let j = rng.next_int_bound(i as i32) as usize;
        slice.swap(i - 1, j);
        i -= 1;
    }
}

/// Exact `it.unimi.dsi.fastutil.objects.ObjectArrays.shuffle(K[], Random)`.
/// Note: calls `rng.next_int_bound(1)` on the final iteration (`i = 0`) just like fastutil.
#[inline]
pub fn fastutil_object_arrays_shuffle<T>(slice: &mut [T], rng: &mut JavaRandom) {
    let mut i = slice.len();
    while i != 0 {
        i -= 1;
        let p = rng.next_int_bound((i + 1) as i32) as usize;
        slice.swap(i, p);
    }
}

/// A junction recorded between two connected Jigsaw pieces (`JigsawJunction`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JigsawJunction {
    pub source_x: i32,
    pub source_ground_y: i32,
    pub source_z: i32,
    pub delta_y: i32,
    pub dest_projection: Projection,
}

/// Output piece produced by [`generate_jigsaw`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedJigsawPiece {
    /// Template ID (e.g. `"village/plains/houses/plains_weaponsmith_1"`) or feature ID.
    pub template_id: String,
    pub is_feature: bool,
    pub is_legacy: bool,
    pub pos: [i32; 3],
    pub rotation: JigsawRotation,
    pub projection: Projection,
    pub processor_set: ProcessorSet,
    pub box_bounds: JigsawBox,
    pub ground_level_delta: i32,
    pub depth: usize,
    pub junctions: Vec<JigsawJunction>,
}

/// Exact integer equivalent of `MutableObject<VoxelShape>` storing `outer \ union(occupied)`.
///
/// Crucially, when a street piece has an interior jigsaw (e.g. `building_entrance` facing into
/// the street's own flat empty plot), Vanilla initializes `inner_shape = VoxelShapes.cuboid(parent_box)`
/// — meaning **free space IS the parent bounding box**, and children are placed *inside* it without
/// overlapping previously placed children!
#[derive(Clone, Debug)]
struct FreeSpaceShape {
    outer: Option<JigsawBox>,
    occupied: Vec<JigsawBox>,
}

impl FreeSpaceShape {
    /// Outer mode (root village area `±80`): free space is `outer \ union(occupied)`.
    fn new_outer(outer: JigsawBox, initial_occupied: JigsawBox) -> Self {
        let mut occupied = Vec::new();
        if !initial_occupied.is_empty() {
            occupied.push(initial_occupied);
        }
        Self {
            outer: Some(outer),
            occupied,
        }
    }

    /// Inner mode (`inside_parent == true`): free space starts as `parent_box` itself,
    /// with NO blocks occupied yet (matching `VoxelShapes.cuboid(Box.from(lv5))`!).
    fn new_inner(parent_box: JigsawBox) -> Self {
        Self {
            outer: Some(parent_box),
            occupied: Vec::new(),
        }
    }

    /// Exact equivalent of:
    /// `!VoxelShapes.matchesAnywhere(shape, VoxelShapes.cuboid(Box.from(cand).contract(0.25)), ONLY_SECOND)`
    fn can_fit(&self, cand: JigsawBox) -> bool {
        if cand.is_empty() {
            return true;
        }
        if let Some(outer) = self.outer {
            if !outer.contains_box(cand) {
                return false;
            }
        }
        for occ in &self.occupied {
            if occ.intersects(cand) {
                return false;
            }
        }
        true
    }

    fn occupy(&mut self, placed: JigsawBox) {
        if !placed.is_empty() {
            self.occupied.push(placed);
        }
    }
}

struct QueuedPiece {
    piece_idx: usize,
    free_space: Rc<RefCell<FreeSpaceShape>>,
    max_y_bound: i32,
    current_size: usize,
}

#[derive(Clone, Copy)]
struct SocketView {
    idx: usize,
    pos: [i32; 3],
    orientation: JigsawOrientation,
}

struct CachedTemplates<'a> {
    inner: &'a mut dyn JigsawTemplateSource,
    cache: HashMap<String, Option<Rc<JigsawTemplateInfo>>>,
    feature_info: Rc<JigsawTemplateInfo>,
}

impl<'a> CachedTemplates<'a> {
    fn new(inner: &'a mut dyn JigsawTemplateSource) -> Self {
        let feature_info = Rc::new(JigsawTemplateInfo {
            size: [1, 1, 1],
            jigsaws: vec![JigsawBlockInfo {
                pos: [0, 0, 0],
                orientation: JigsawOrientation {
                    facing: Direction::Down,
                    rotation: Direction::South,
                },
                name: "minecraft:bottom".to_string(),
                target: "minecraft:empty".to_string(),
                pool: "minecraft:empty".to_string(),
                joint: Some("rollable".to_string()),
                final_state: "minecraft:air".to_string(),
            }],
        });
        Self {
            inner,
            cache: HashMap::new(),
            feature_info,
        }
    }

    fn get_template(&mut self, template_id: &str) -> Option<Rc<JigsawTemplateInfo>> {
        let key = normalize_id(template_id);
        if let Some(cached) = self.cache.get(key) {
            return cached.clone();
        }
        let loaded = self.inner.template_info(template_id).map(Rc::new);
        self.cache.insert(key.to_string(), loaded.clone());
        loaded
    }

    fn get_element_info(&mut self, elem: &PoolElement) -> Option<Rc<JigsawTemplateInfo>> {
        match elem {
            PoolElement::Single { template_id, .. }
            | PoolElement::LegacySingle { template_id, .. } => self.get_template(template_id),
            PoolElement::Feature { .. } => Some(self.feature_info.clone()),
            PoolElement::Empty => None,
        }
    }

    fn element_box(
        &mut self,
        elem: &PoolElement,
        pos: [i32; 3],
        rot: JigsawRotation,
    ) -> JigsawBox {
        match elem {
            PoolElement::Single { template_id, .. }
            | PoolElement::LegacySingle { template_id, .. } => {
                let size = self
                    .get_template(template_id)
                    .map(|t| t.size)
                    .unwrap_or([0, 0, 0]);
                element_box_from_size(pos, size, rot)
            }
            PoolElement::Feature { .. } => {
                JigsawBox::new(pos[0], pos[1], pos[2], pos[0], pos[1], pos[2])
            }
            PoolElement::Empty => JigsawBox::empty(),
        }
    }

    fn shuffled_sockets(
        info: Option<&JigsawTemplateInfo>,
        origin: [i32; 3],
        rot: JigsawRotation,
        rng: &mut JavaRandom,
    ) -> Vec<SocketView> {
        let Some(info) = info else {
            return Vec::new();
        };
        let mut out: Vec<SocketView> = info
            .jigsaws
            .iter()
            .enumerate()
            .map(|(idx, j)| {
                let tp = rot.transform_pos(j.pos);
                SocketView {
                    idx,
                    pos: [tp[0] + origin[0], tp[1] + origin[1], tp[2] + origin[2]],
                    orientation: j.orientation.rotate(rot),
                }
            })
            .collect();
        java_collections_shuffle(&mut out, rng);
        out
    }

    fn pool_highest_y(
        &mut self,
        registry: &StructurePoolRegistry,
        cache: &mut HashMap<String, i32>,
        pool_id: &str,
    ) -> i32 {
        let key = normalize_id(pool_id);
        if let Some(&y) = cache.get(key) {
            return y;
        }
        let Some(pool) = registry.get(key) else {
            return 0;
        };
        let mut max_y = 0i32;
        for (idx, elem) in pool.elements().iter().enumerate() {
            if pool.weighted_elements[idx].1 == 0 {
                continue;
            }
            let h = self
                .element_box(elem, [0, 0, 0], JigsawRotation::None)
                .block_count_y()
                .max(0);
            if h > max_y {
                max_y = h;
            }
        }
        cache.insert(key.to_string(), max_y);
        max_y
    }
}

#[inline]
fn element_box_from_size(pos: [i32; 3], size: [i32; 3], rot: JigsawRotation) -> JigsawBox {
    if size[0] <= 0 || size[1] <= 0 || size[2] <= 0 {
        return JigsawBox::new(pos[0], pos[1], pos[2], pos[0], pos[1], pos[2]);
    }
    rot.bounding_box(pos, size)
}

#[inline]
fn attachment_matches_info(
    j1: &JigsawBlockInfo,
    o1: JigsawOrientation,
    j2: &JigsawBlockInfo,
    o2: JigsawOrientation,
) -> bool {
    let f1 = o1.facing;
    let f2 = o2.facing;
    let r1 = o1.rotation;
    let r2 = o2.rotation;
    let joint = JointType::from_name_or_default(j1.joint.as_deref(), f1);
    let rollable = joint == JointType::Rollable;
    f1 == f2.opposite()
        && (rollable || r1 == r2)
        && normalize_id(&j1.target) == normalize_id(&j2.name)
}

/// Run Vanilla Minecraft 1.16.1 `StructurePoolBasedGenerator.addPieces(...)`.
///
/// - `start_pool_id`: e.g. `"village/plains/town_centers"`
/// - `max_size`: `6` for all Overworld villages (`VillageFeature` config `size = 6`)
/// - `start_pos`: `[chunk_x * 16, 0, chunk_z * 16]` for villages
/// - `use_expansion_hack`: `true` for villages (`bl` parameter in Java)
/// - `project_start_to_heightmap`: `true` for villages (`bl2` parameter in Java)
#[allow(clippy::too_many_arguments)]
pub fn generate_jigsaw<H>(
    registry: &mut StructurePoolRegistry,
    templates: &mut dyn JigsawTemplateSource,
    start_pool_id: &str,
    max_size: usize,
    start_pos: [i32; 3],
    rng: &mut JavaRandom,
    use_expansion_hack: bool,
    project_start_to_heightmap: bool,
    mut height_fn: H,
) -> Vec<PlacedJigsawPiece>
where
    H: FnMut(i32, i32) -> i32,
{
    let mut cached_templates = CachedTemplates::new(templates);
    let mut highest_y_cache: HashMap<String, i32> = HashMap::new();

    let start_rot = JigsawRotation::random(rng);
    let Some(start_pool) = registry.get(start_pool_id) else {
        return Vec::new();
    };
    let Some(start_elem) = start_pool.get_random_element(rng).cloned() else {
        return Vec::new();
    };
    if start_elem.is_empty() {
        return Vec::new();
    }

    let mut start_box = cached_templates.element_box(&start_elem, start_pos, start_rot);
    let center_x = (start_box.max_x + start_box.min_x) / 2;
    let center_z = (start_box.max_z + start_box.min_z) / 2;
    let target_y = if project_start_to_heightmap {
        start_pos[1] + height_fn(center_x, center_z)
    } else {
        start_pos[1]
    };
    let gld = start_elem.ground_level_delta();
    let dy = target_y - (start_box.min_y + gld);
    start_box = start_box.translated(0, dy, 0);
    let placed_start_pos = [start_pos[0], start_pos[1] + dy, start_pos[2]];

    let mut pieces = vec![PlacedJigsawPiece {
        template_id: element_id_str(&start_elem).to_string(),
        is_feature: matches!(start_elem, PoolElement::Feature { .. }),
        is_legacy: start_elem.is_legacy(),
        pos: placed_start_pos,
        rotation: start_rot,
        projection: start_elem.projection(),
        processor_set: start_elem.processor_set(),
        box_bounds: start_box,
        ground_level_delta: gld,
        depth: 0,
        junctions: Vec::new(),
    }];
    let mut elements_per_piece = vec![start_elem];

    if max_size == 0 {
        return pieces;
    }

    // Java: Box(j - 80, l - 80, k - 80, j + 80 + 1, l + 80 + 1, k + 80 + 1)
    let outer = JigsawBox::new(
        center_x - MAX_JIGSAW_RANGE,
        target_y - MAX_JIGSAW_RANGE,
        center_z - MAX_JIGSAW_RANGE,
        center_x + MAX_JIGSAW_RANGE,
        target_y + MAX_JIGSAW_RANGE,
        center_z + MAX_JIGSAW_RANGE,
    );
    let root_shape = Rc::new(RefCell::new(FreeSpaceShape::new_outer(outer, start_box)));
    let mut queue = VecDeque::new();
    queue.push_back(QueuedPiece {
        piece_idx: 0,
        free_space: root_shape,
        max_y_bound: target_y + MAX_JIGSAW_RANGE,
        current_size: 0,
    });

    while let Some(queued) = queue.pop_front() {
        let piece_idx = queued.piece_idx;
        let parent_pos = pieces[piece_idx].pos;
        let parent_rot = pieces[piece_idx].rotation;
        let parent_proj = elements_per_piece[piece_idx].projection();
        let parent_rigid = parent_proj == Projection::Rigid;
        let parent_box = pieces[piece_idx].box_bounds;
        let parent_min_y = parent_box.min_y;
        let mut inner_shape: Option<Rc<RefCell<FreeSpaceShape>>> = None;

        let parent_info = cached_templates.get_element_info(&elements_per_piece[piece_idx]);
        let parent_jigsaws =
            CachedTemplates::shuffled_sockets(parent_info.as_deref(), parent_pos, parent_rot, rng);
        let Some(parent_info) = parent_info else {
            continue;
        };

        'jigsaw_loop: for j1_view in &parent_jigsaws {
            let j1 = &parent_info.jigsaws[j1_view.idx];
            let dir = j1_view.orientation.facing;
            let p1 = j1_view.pos;
            let off = dir.offset();
            let p2 = [p1[0] + off[0], p1[1] + off[1], p1[2] + off[2]];
            let local_y1 = p1[1] - parent_min_y;
            let mut cached_ground_y: i32 = -1;

            let pool_id = normalize_id(&j1.pool);
            let Some(pool) = registry.get(pool_id) else {
                continue;
            };
            if pool.element_count() == 0 && pool_id != "empty" {
                continue;
            }
            let fallback_id = pool.fallback.as_str();
            let fallback_pool = registry.get(fallback_id);

            let inside_parent = parent_box.contains(p2);
            let (target_shape, child_max_y) = if inside_parent {
                let s = inner_shape
                    .get_or_insert_with(|| {
                        Rc::new(RefCell::new(FreeSpaceShape::new_inner(parent_box)))
                    })
                    .clone();
                (s, parent_min_y)
            } else {
                (queued.free_space.clone(), queued.max_y_bound)
            };

            let mut candidate_refs: Vec<(bool, usize)> = Vec::new();
            if queued.current_size != max_size {
                let main_idxs = pool.get_element_indices_in_random_order(rng);
                candidate_refs.reserve(main_idxs.len());
                candidate_refs.extend(main_idxs.into_iter().map(|idx| (false, idx)));
            }
            if let Some(fb) = fallback_pool {
                let fb_idxs = fb.get_element_indices_in_random_order(rng);
                candidate_refs.reserve(fb_idxs.len());
                candidate_refs.extend(fb_idxs.into_iter().map(|idx| (true, idx)));
            }

            for (is_fb, elem_idx) in candidate_refs {
                let cand_elem = if is_fb {
                    &fallback_pool.expect("fallback checked").elements()[elem_idx]
                } else {
                    &pool.elements()[elem_idx]
                };
                if cand_elem.is_empty() {
                    break;
                }
                let cand_info = cached_templates.get_element_info(cand_elem);
                let cand_size = cand_info.as_ref().map(|t| t.size).unwrap_or([0, 0, 0]);
                let is_feature = matches!(cand_elem, PoolElement::Feature { .. });

                for cand_rot in JigsawRotation::random_order(rng) {
                    let cand_jigsaws = CachedTemplates::shuffled_sockets(
                        cand_info.as_deref(),
                        [0, 0, 0],
                        cand_rot,
                        rng,
                    );
                    let cand_origin_box = if is_feature {
                        JigsawBox::new(0, 0, 0, 0, 0, 0)
                    } else {
                        element_box_from_size([0, 0, 0], cand_size, cand_rot)
                    };

                    let expand_height = if use_expansion_hack && cand_origin_box.block_count_y() <= 16
                    {
                        if let Some(cinfo) = cand_info.as_deref() {
                            cand_jigsaws
                                .iter()
                                .map(|cj_view| {
                                    let coff = cj_view.orientation.facing.offset();
                                    let target_pos = [
                                        cj_view.pos[0] + coff[0],
                                        cj_view.pos[1] + coff[1],
                                        cj_view.pos[2] + coff[2],
                                    ];
                                    if !cand_origin_box.contains(target_pos) {
                                        return 0;
                                    }
                                    let sub_id = normalize_id(&cinfo.jigsaws[cj_view.idx].pool);
                                    let h1 = cached_templates.pool_highest_y(
                                        registry,
                                        &mut highest_y_cache,
                                        sub_id,
                                    );
                                    let h2 = registry
                                        .get(sub_id)
                                        .map(|p| {
                                            cached_templates.pool_highest_y(
                                                registry,
                                                &mut highest_y_cache,
                                                &p.fallback,
                                            )
                                        })
                                        .unwrap_or(0);
                                    h1.max(h2)
                                })
                                .max()
                                .unwrap_or(0)
                        } else {
                            0
                        }
                    } else {
                        0
                    };

                    let Some(cinfo) = cand_info.as_deref() else {
                        continue;
                    };
                    for j2_view in &cand_jigsaws {
                        let j2 = &cinfo.jigsaws[j2_view.idx];
                        if !attachment_matches_info(
                            j1,
                            j1_view.orientation,
                            j2,
                            j2_view.orientation,
                        ) {
                            continue;
                        }
                        let j2_pos = j2_view.pos;
                        let delta_pos = [
                            p2[0] - j2_pos[0],
                            p2[1] - j2_pos[1],
                            p2[2] - j2_pos[2],
                        ];
                        let cand_box = if is_feature {
                            JigsawBox::new(
                                delta_pos[0],
                                delta_pos[1],
                                delta_pos[2],
                                delta_pos[0],
                                delta_pos[1],
                                delta_pos[2],
                            )
                        } else {
                            element_box_from_size(delta_pos, cand_size, cand_rot)
                        };
                        let cand_min_y = cand_box.min_y;
                        let cand_proj = cand_elem.projection();
                        let cand_rigid = cand_proj == Projection::Rigid;
                        let j2_y = j2_pos[1];
                        let delta_y = local_y1 - j2_y + dir.offset_y();
                        let placed_j2_y = if parent_rigid && cand_rigid {
                            parent_min_y + delta_y
                        } else {
                            if cached_ground_y == -1 {
                                cached_ground_y = height_fn(p1[0], p1[2]);
                            }
                            cached_ground_y - j2_y
                        };
                        let y_shift = placed_j2_y - cand_min_y;
                        let mut final_box = cand_box.translated(0, y_shift, 0);
                        let final_pos = [delta_pos[0], delta_pos[1] + y_shift, delta_pos[2]];

                        if expand_height > 0 {
                            let h = (expand_height + 1).max(final_box.max_y - final_box.min_y);
                            final_box.max_y = final_box.min_y + h;
                        }

                        if target_shape.borrow().can_fit(final_box) {
                            target_shape.borrow_mut().occupy(final_box);
                            let parent_gld = pieces[piece_idx].ground_level_delta;
                            let child_gld = if cand_rigid {
                                parent_gld - delta_y
                            } else {
                                cand_elem.ground_level_delta()
                            };
                            let junction_y = if parent_rigid {
                                parent_min_y + local_y1
                            } else if cand_rigid {
                                placed_j2_y + j2_y
                            } else {
                                if cached_ground_y == -1 {
                                    cached_ground_y = height_fn(p1[0], p1[2]);
                                }
                                cached_ground_y + delta_y / 2
                            };

                            pieces[piece_idx].junctions.push(JigsawJunction {
                                source_x: p2[0],
                                source_ground_y: junction_y - local_y1 + parent_gld,
                                source_z: p2[2],
                                delta_y,
                                dest_projection: cand_proj,
                            });

                            let child_idx = pieces.len();
                            pieces.push(PlacedJigsawPiece {
                                template_id: element_id_str(cand_elem).to_string(),
                                is_feature,
                                is_legacy: cand_elem.is_legacy(),
                                pos: final_pos,
                                rotation: cand_rot,
                                projection: cand_proj,
                                processor_set: cand_elem.processor_set(),
                                box_bounds: final_box,
                                ground_level_delta: child_gld,
                                depth: queued.current_size + 1,
                                junctions: vec![JigsawJunction {
                                    source_x: p1[0],
                                    source_ground_y: junction_y - j2_y + child_gld,
                                    source_z: p1[2],
                                    delta_y: -delta_y,
                                    dest_projection: parent_proj,
                                }],
                            });
                            elements_per_piece.push(cand_elem.clone());

                            if queued.current_size + 1 <= max_size {
                                queue.push_back(QueuedPiece {
                                    piece_idx: child_idx,
                                    free_space: target_shape,
                                    max_y_bound: child_max_y,
                                    current_size: queued.current_size + 1,
                                });
                            }
                            continue 'jigsaw_loop;
                        }
                    }
                }
            }
        }
    }

    pieces
}

#[inline]
fn element_id_str(elem: &PoolElement) -> &str {
    match elem {
        PoolElement::Single { template_id, .. }
        | PoolElement::LegacySingle { template_id, .. } => template_id.as_str(),
        PoolElement::Feature { feature_id, .. } => feature_id.as_str(),
        PoolElement::Empty => "empty",
    }
}

/// Callback target for placing assembled Jigsaw pieces into a world/chunk buffer.
pub trait JigsawBlockSink {
    fn get_mc_block_name(&self, x: i32, y: i32, z: i32) -> &str {
        let _ = (x, y, z);
        "air"
    }
    fn set_block_by_name(&mut self, x: i32, y: i32, z: i32, mc_name: &str, properties: &[(String, String)]);
    fn ground_y(&self, x: i32, z: i32) -> i32;
}

/// Helper to place a slice of [`PlacedJigsawPiece`]s returned by `generate_jigsaw`
/// using a caller-provided block emitter closure (works cleanly with `TemplateManager`).
///
/// The closure `place_piece(piece, rng)` is expected to load `piece.template_id` from
/// `TemplateManager`, transform by `piece.rotation` at `piece.pos`, apply `piece.processor_set`
/// and `Projection::TerrainMatching` gravity snapping, and drop `jigsaw` blocks to `final_state`
/// (replacing `structure_void` with no-op and `structure_block` with skip).
pub fn place_jigsaw_village<F>(pieces: &[PlacedJigsawPiece], rng: &mut JavaRandom, mut place_piece: F)
where
    F: FnMut(&PlacedJigsawPiece, &mut JavaRandom),
{
    for piece in pieces {
        if piece.is_feature || piece.template_id == "empty" {
            continue;
        }
        place_piece(piece, rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTemplates {
        map: HashMap<String, JigsawTemplateInfo>,
    }

    impl JigsawTemplateSource for MockTemplates {
        fn template_info(&mut self, template_id: &str) -> Option<JigsawTemplateInfo> {
            self.map.get(normalize_id(template_id)).cloned()
        }
    }

    #[test]
    fn fastutil_shuffle_matches_java_rng_calls() {
        let mut r1 = JavaRandom::new(12345);
        let mut items = vec![0, 1, 2, 3, 4];
        fastutil_object_arrays_shuffle(&mut items, &mut r1);

        let mut r2 = JavaRandom::new(12345);
        let mut expected = vec![0, 1, 2, 3, 4];
        for i in (0..5).rev() {
            let p = r2.next_int_bound((i + 1) as i32) as usize;
            expected.swap(i, p);
        }
        assert_eq!(items, expected);
        assert_eq!(r1.raw_state(), r2.raw_state());
    }

    #[test]
    fn jigsaw_socket_matching_respects_joint_and_facing() {
        let a = JigsawBlockInfo {
            pos: [0, 1, 4],
            orientation: JigsawOrientation::from_name("east_up"),
            name: "minecraft:street".into(),
            target: "minecraft:street".into(),
            pool: "minecraft:village/plains/streets".into(),
            joint: None,
            final_state: "minecraft:structure_void".into(),
        };
        let b_good = JigsawBlockInfo {
            pos: [0, 1, 0],
            orientation: JigsawOrientation::from_name("west_up"),
            name: "minecraft:street".into(),
            target: "minecraft:street".into(),
            pool: "minecraft:village/plains/streets".into(),
            joint: None,
            final_state: "minecraft:structure_void".into(),
        };
        let b_wrong_dir = JigsawBlockInfo {
            orientation: JigsawOrientation::from_name("east_up"),
            ..b_good.clone()
        };
        let b_wrong_name = JigsawBlockInfo {
            name: "minecraft:building_entrance".into(),
            ..b_good.clone()
        };
        assert!(a.attachment_matches(&b_good));
        assert!(!a.attachment_matches(&b_wrong_dir));
        assert!(!a.attachment_matches(&b_wrong_name));

        // Vertical joints default to Rollable so horizontal rotation may differ.
        let up = JigsawBlockInfo {
            orientation: JigsawOrientation::from_name("up_north"),
            name: "minecraft:bottom".into(),
            target: "minecraft:bottom".into(),
            ..a
        };
        let down = JigsawBlockInfo {
            orientation: JigsawOrientation::from_name("down_east"),
            name: "minecraft:bottom".into(),
            target: "minecraft:bottom".into(),
            ..b_good
        };
        assert!(up.attachment_matches(&down));
    }

    #[test]
    fn jigsaw_assembles_center_and_street_and_house() {
        let mut templates = MockTemplates {
            map: HashMap::new(),
        };
        templates.map.insert(
            "test/center".into(),
            JigsawTemplateInfo {
                size: [5, 4, 5],
                jigsaws: vec![JigsawBlockInfo {
                    pos: [4, 1, 2],
                    orientation: JigsawOrientation::from_name("east_up"),
                    name: "minecraft:street".into(),
                    target: "minecraft:street".into(),
                    pool: "minecraft:test/streets".into(),
                    joint: None,
                    final_state: "minecraft:structure_void".into(),
                }],
            },
        );
        templates.map.insert(
            "test/street".into(),
            JigsawTemplateInfo {
                size: [5, 2, 5],
                jigsaws: vec![
                    JigsawBlockInfo {
                        pos: [0, 1, 2],
                        orientation: JigsawOrientation::from_name("west_up"),
                        name: "minecraft:street".into(),
                        target: "minecraft:street".into(),
                        pool: "minecraft:test/streets".into(),
                        joint: None,
                        final_state: "minecraft:structure_void".into(),
                    },
                    JigsawBlockInfo {
                        pos: [2, 1, 4],
                        orientation: JigsawOrientation::from_name("south_up"),
                        name: "minecraft:building_entrance".into(),
                        target: "minecraft:building_entrance".into(),
                        pool: "minecraft:test/houses".into(),
                        joint: None,
                        final_state: "minecraft:structure_void".into(),
                    },
                ],
            },
        );
        templates.map.insert(
            "test/house".into(),
            JigsawTemplateInfo {
                size: [5, 6, 5],
                jigsaws: vec![JigsawBlockInfo {
                    pos: [0, 1, 2],
                    orientation: JigsawOrientation::from_name("west_up"),
                    name: "minecraft:building_entrance".into(),
                    target: "minecraft:building_entrance".into(),
                    pool: "minecraft:empty".into(),
                    joint: None,
                    final_state: "minecraft:cobblestone".into(),
                }],
            },
        );

        let mut reg = StructurePoolRegistry::new();
        reg.register(StructurePool::new(
            "test/centers",
            "empty",
            vec![(
                PoolElement::LegacySingle {
                    template_id: "test/center".into(),
                    processor_set: ProcessorSet::None,
                    projection: Projection::Rigid,
                },
                1,
            )],
            Projection::Rigid,
        ));
        reg.register(StructurePool::new(
            "test/streets",
            "empty",
            vec![(
                PoolElement::LegacySingle {
                    template_id: "test/street".into(),
                    processor_set: ProcessorSet::StreetPlains,
                    projection: Projection::TerrainMatching,
                },
                1,
            )],
            Projection::TerrainMatching,
        ));
        reg.register(StructurePool::new(
            "test/houses",
            "empty",
            vec![(
                PoolElement::LegacySingle {
                    template_id: "test/house".into(),
                    processor_set: ProcessorSet::Mossify10Percent,
                    projection: Projection::Rigid,
                },
                1,
            )],
            Projection::Rigid,
        ));

        let mut rng = JavaRandom::new(42);
        let pieces = generate_jigsaw(
            &mut reg,
            &mut templates,
            "test/centers",
            6,
            [0, 0, 0],
            &mut rng,
            true,
            true,
            |_x, _z| 64,
        );
        assert!(pieces.len() >= 3, "expected center+street+house, got {}", pieces.len());
        assert_eq!(pieces[0].template_id, "test/center");
        assert!(pieces.iter().any(|p| p.template_id == "test/street"));
        assert!(pieces.iter().any(|p| p.template_id == "test/house"));
    }

    #[test]
    fn missing_joint_defaults_from_facing_and_weight_is_clamped() {
        // Horizontal jigsaw loaded without `joint` must default to Aligned (matching #13654).
        let h_a = JigsawBlockInfo {
            pos: [0, 0, 0],
            orientation: JigsawOrientation::from_name("east_up"),
            name: "minecraft:street".into(),
            target: "minecraft:street".into(),
            pool: "empty".into(),
            joint: None,
            final_state: "minecraft:air".into(),
        };
        let h_b_diff_rot = JigsawBlockInfo {
            orientation: JigsawOrientation::from_name("west_north"),
            ..h_a.clone()
        };
        assert!(!h_a.attachment_matches(&h_b_diff_rot));

        // Verify FeaturePoolElement matches FeaturePoolElement.java (DOWN + SOUTH, rollable, air).
        let mut rng = JavaRandom::new(1);
        let feat_js = PoolElement::Feature {
            feature_id: "oak".into(),
            projection: Projection::Rigid,
        }
        .jigsaw_blocks(&mut MockTemplates { map: HashMap::new() }, [0, 0, 0], JigsawRotation::None, &mut rng);
        assert_eq!(feat_js.len(), 1);
        assert_eq!(feat_js[0].orientation.facing, Direction::Down);
        assert_eq!(feat_js[0].orientation.rotation, Direction::South);
        assert_eq!(feat_js[0].joint.as_deref(), Some("rollable"));
        assert_eq!(feat_js[0].final_state, "minecraft:air");

        // Verify extreme pool weights are clamped safely (#22372).
        let pool = StructurePool::new(
            "test/huge_weight",
            "empty",
            vec![(PoolElement::Empty, 2_000_000_000)],
            Projection::Rigid,
        );
        assert_eq!(pool.element_count(), MAX_POOL_ELEMENT_WEIGHT as usize);
        assert_eq!(pool.elements().len(), 1);

        // Verify total-range bound MAX_JIGSAW_RANGE = 80 (#22645).
        assert_eq!(MAX_JIGSAW_RANGE, 80);
    }

    #[test]
    fn template_manager_preserves_absent_joint_tag() {
        let mut nbt = crate::nbt::NbtCompound::new();
        nbt.insert("id", crate::nbt::Tag::String("minecraft:jigsaw".into()));
        nbt.insert("name", crate::nbt::Tag::String("minecraft:street".into()));
        nbt.insert("target", crate::nbt::Tag::String("minecraft:street".into()));
        nbt.insert("pool", crate::nbt::Tag::String("minecraft:empty".into()));
        // Intentionally omit "joint" key.
        let tpl = crate::structure_template::StructureTemplate {
            id: "test/no_joint".into(),
            size: [1, 1, 1],
            palette: vec![crate::structure_template::PaletteEntry::parse_block_state_str(
                "minecraft:jigsaw[orientation=east_up]",
            )],
            extra_palettes: Vec::new(),
            blocks: vec![crate::structure_template::TemplateBlock {
                pos: [0, 0, 0],
                state: 0,
                nbt: Some(nbt),
            }],
            entities: Vec::new(),
        };
        let info = extract_jigsaw_template_info(&tpl);
        assert_eq!(info.jigsaws[0].joint, None);
        assert_eq!(
            JointType::from_name_or_default(info.jigsaws[0].joint.as_deref(), info.jigsaws[0].orientation.facing),
            JointType::Aligned
        );
    }
}
