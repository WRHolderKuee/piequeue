//! Runtime Vanilla Minecraft 1.16.1 `.nbt` structure template loader & placement engine.
//!
//! Direct port of:
//! - `net.minecraft.structure.Structure`
//! - `net.minecraft.structure.StructurePlacementData`
//! - `net.minecraft.structure.processor.*` (ignore, rot/integrity, jigsaw replacement,
//!   blackstone replacement)
//! - `net.minecraft.util.BlockRotation`, `BlockMirror`, `util.math.BlockBox`
//!
//! Zero Mojang `.nbt` files are bundled in the repository; `TemplateManager` loads
//! `data/minecraft/structures/<id>.nbt` directly from the user's `client.jar` at runtime.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::ZipArchive;

use crate::nbt::{read_gzipped_nbt, NbtCompound};
use crate::rng::JavaRandom;

/// Integer block coordinate `[x, y, z]`.
pub type BlockPos = [i32; 3];

/// Exact `net.minecraft.util.math.Direction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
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

    pub const HORIZONTAL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];

    #[inline]
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "down" | "DOWN" => Some(Direction::Down),
            "up" | "UP" => Some(Direction::Up),
            "north" | "NORTH" => Some(Direction::North),
            "south" | "SOUTH" => Some(Direction::South),
            "west" | "WEST" => Some(Direction::West),
            "east" | "EAST" => Some(Direction::East),
            _ => None,
        }
    }

    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Down => "down",
            Direction::Up => "up",
            Direction::North => "north",
            Direction::South => "south",
            Direction::West => "west",
            Direction::East => "east",
        }
    }

    #[inline]
    pub fn is_horizontal(self) -> bool {
        !matches!(self, Direction::Down | Direction::Up)
    }

    #[inline]
    pub fn offset(self) -> BlockPos {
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
    pub fn opposite(self) -> Self {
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
    pub fn rotate_y_clockwise(self) -> Self {
        match self {
            Direction::North => Direction::East,
            Direction::East => Direction::South,
            Direction::South => Direction::West,
            Direction::West => Direction::North,
            other => other,
        }
    }

    #[inline]
    pub fn rotate_y_counterclockwise(self) -> Self {
        match self {
            Direction::North => Direction::West,
            Direction::West => Direction::South,
            Direction::South => Direction::East,
            Direction::East => Direction::North,
            other => other,
        }
    }

    #[inline]
    pub fn is_x_axis(self) -> bool {
        matches!(self, Direction::West | Direction::East)
    }

    #[inline]
    pub fn is_z_axis(self) -> bool {
        matches!(self, Direction::North | Direction::South)
    }
}

/// Exact `net.minecraft.util.BlockRotation`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlockRotation {
    #[default]
    None,
    Clockwise90,
    Clockwise180,
    Counterclockwise90,
}

impl BlockRotation {
    pub const ALL: [BlockRotation; 4] = [
        BlockRotation::None,
        BlockRotation::Clockwise90,
        BlockRotation::Clockwise180,
        BlockRotation::Counterclockwise90,
    ];

    #[inline]
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "NONE" | "none" => Some(BlockRotation::None),
            "CLOCKWISE_90" | "clockwise_90" => Some(BlockRotation::Clockwise90),
            "CLOCKWISE_180" | "clockwise_180" => Some(BlockRotation::Clockwise180),
            "COUNTERCLOCKWISE_90" | "counterclockwise_90" => Some(BlockRotation::Counterclockwise90),
            _ => None,
        }
    }

    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            BlockRotation::None => "NONE",
            BlockRotation::Clockwise90 => "CLOCKWISE_90",
            BlockRotation::Clockwise180 => "CLOCKWISE_180",
            BlockRotation::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        }
    }

    #[inline]
    pub fn rotate(self, rotation: BlockRotation) -> BlockRotation {
        match rotation {
            BlockRotation::Clockwise180 => match self {
                BlockRotation::None => BlockRotation::Clockwise180,
                BlockRotation::Clockwise90 => BlockRotation::Counterclockwise90,
                BlockRotation::Clockwise180 => BlockRotation::None,
                BlockRotation::Counterclockwise90 => BlockRotation::Clockwise90,
            },
            BlockRotation::Counterclockwise90 => match self {
                BlockRotation::None => BlockRotation::Counterclockwise90,
                BlockRotation::Clockwise90 => BlockRotation::None,
                BlockRotation::Clockwise180 => BlockRotation::Clockwise90,
                BlockRotation::Counterclockwise90 => BlockRotation::Clockwise180,
            },
            BlockRotation::Clockwise90 => match self {
                BlockRotation::None => BlockRotation::Clockwise90,
                BlockRotation::Clockwise90 => BlockRotation::Clockwise180,
                BlockRotation::Clockwise180 => BlockRotation::Counterclockwise90,
                BlockRotation::Counterclockwise90 => BlockRotation::None,
            },
            BlockRotation::None => self,
        }
    }

    #[inline]
    pub fn rotate_dir(self, direction: Direction) -> Direction {
        if !direction.is_horizontal() {
            return direction;
        }
        match self {
            BlockRotation::Clockwise90 => direction.rotate_y_clockwise(),
            BlockRotation::Clockwise180 => direction.opposite(),
            BlockRotation::Counterclockwise90 => direction.rotate_y_counterclockwise(),
            BlockRotation::None => direction,
        }
    }

    #[inline]
    pub fn rotate_index(self, rotation: i32, full_turn: i32) -> i32 {
        match self {
            BlockRotation::Clockwise90 => (rotation + full_turn / 4) % full_turn,
            BlockRotation::Clockwise180 => (rotation + full_turn / 2) % full_turn,
            BlockRotation::Counterclockwise90 => (rotation + full_turn * 3 / 4) % full_turn,
            BlockRotation::None => rotation,
        }
    }

    #[inline]
    pub fn random(rng: &mut JavaRandom) -> BlockRotation {
        Self::ALL[rng.next_int_bound(4) as usize]
    }

    /// Exact match for `BlockRotation.randomRotationOrder(Random)` (`Collections.shuffle`).
    pub fn random_rotation_order(rng: &mut JavaRandom) -> [BlockRotation; 4] {
        let mut order = Self::ALL;
        for i in (1..order.len()).rev() {
            let j = rng.next_int_bound((i + 1) as i32) as usize;
            order.swap(i, j);
        }
        order
    }
}

/// Exact `net.minecraft.util.BlockMirror`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlockMirror {
    #[default]
    None,
    LeftRight,
    FrontBack,
}

impl BlockMirror {
    #[inline]
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "NONE" | "none" => Some(BlockMirror::None),
            "LEFT_RIGHT" | "left_right" => Some(BlockMirror::LeftRight),
            "FRONT_BACK" | "front_back" => Some(BlockMirror::FrontBack),
            _ => None,
        }
    }

    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            BlockMirror::None => "NONE",
            BlockMirror::LeftRight => "LEFT_RIGHT",
            BlockMirror::FrontBack => "FRONT_BACK",
        }
    }

    #[inline]
    pub fn mirror_index(self, rotation: i32, full_turn: i32) -> i32 {
        let k = full_turn / 2;
        let l = if rotation > k {
            rotation - full_turn
        } else {
            rotation
        };
        match self {
            BlockMirror::FrontBack => (full_turn - l) % full_turn,
            BlockMirror::LeftRight => (k - l + full_turn) % full_turn,
            BlockMirror::None => rotation,
        }
    }

    #[inline]
    pub fn get_rotation(self, direction: Direction) -> BlockRotation {
        if (self == BlockMirror::LeftRight && direction.is_z_axis())
            || (self == BlockMirror::FrontBack && direction.is_x_axis())
        {
            BlockRotation::Clockwise180
        } else {
            BlockRotation::None
        }
    }

    #[inline]
    pub fn apply(self, direction: Direction) -> Direction {
        if self == BlockMirror::FrontBack && direction.is_x_axis() {
            direction.opposite()
        } else if self == BlockMirror::LeftRight && direction.is_z_axis() {
            direction.opposite()
        } else {
            direction
        }
    }
}

/// Exact `net.minecraft.util.math.BlockBox` (inclusive bounds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockBox {
    pub min_x: i32,
    pub min_y: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_z: i32,
}

impl BlockBox {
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
    pub const fn empty() -> Self {
        Self::new(i32::MAX, i32::MAX, i32::MAX, i32::MIN, i32::MIN, i32::MIN)
    }

    #[inline]
    pub const fn infinite() -> Self {
        Self::new(i32::MIN, i32::MIN, i32::MIN, i32::MAX, i32::MAX, i32::MAX)
    }

    #[inline]
    pub fn create(x1: i32, y1: i32, z1: i32, x2: i32, y2: i32, z2: i32) -> Self {
        Self::new(
            x1.min(x2),
            y1.min(y2),
            z1.min(z2),
            x1.max(x2),
            y1.max(y2),
            z1.max(z2),
        )
    }

    #[inline]
    pub fn from_corners(v1: BlockPos, v2: BlockPos) -> Self {
        Self::create(v1[0], v1[1], v1[2], v2[0], v2[1], v2[2])
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn rotated(
        x: i32,
        y: i32,
        z: i32,
        offset_x: i32,
        offset_y: i32,
        offset_z: i32,
        size_x: i32,
        size_y: i32,
        size_z: i32,
        facing: Direction,
    ) -> Self {
        match facing {
            Direction::North => Self::new(
                x + offset_x,
                y + offset_y,
                z - size_z + 1 + offset_z,
                x + size_x - 1 + offset_x,
                y + size_y - 1 + offset_y,
                z + offset_z,
            ),
            Direction::South => Self::new(
                x + offset_x,
                y + offset_y,
                z + offset_z,
                x + size_x - 1 + offset_x,
                y + size_y - 1 + offset_y,
                z + size_z - 1 + offset_z,
            ),
            Direction::West => Self::new(
                x - size_z + 1 + offset_z,
                y + offset_y,
                z + offset_x,
                x + offset_z,
                y + size_y - 1 + offset_y,
                z + size_x - 1 + offset_x,
            ),
            Direction::East => Self::new(
                x + offset_z,
                y + offset_y,
                z + offset_x,
                x + size_z - 1 + offset_z,
                y + size_y - 1 + offset_y,
                z + size_x - 1 + offset_x,
            ),
            _ => Self::new(
                x + offset_x,
                y + offset_y,
                z + offset_z,
                x + size_x - 1 + offset_x,
                y + size_y - 1 + offset_y,
                z + size_z - 1 + offset_z,
            ),
        }
    }

    #[inline]
    pub fn intersects(&self, other: &BlockBox) -> bool {
        self.max_x >= other.min_x
            && self.min_x <= other.max_x
            && self.max_z >= other.min_z
            && self.min_z <= other.max_z
            && self.max_y >= other.min_y
            && self.min_y <= other.max_y
    }

    #[inline]
    pub fn intersects_xz(&self, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> bool {
        self.max_x >= min_x && self.min_x <= max_x && self.max_z >= min_z && self.min_z <= max_z
    }

    #[inline]
    pub fn encompass(&mut self, region: &BlockBox) {
        self.min_x = self.min_x.min(region.min_x);
        self.min_y = self.min_y.min(region.min_y);
        self.min_z = self.min_z.min(region.min_z);
        self.max_x = self.max_x.max(region.max_x);
        self.max_y = self.max_y.max(region.max_y);
        self.max_z = self.max_z.max(region.max_z);
    }

    #[inline]
    pub fn offset(&mut self, dx: i32, dy: i32, dz: i32) {
        self.min_x += dx;
        self.min_y += dy;
        self.min_z += dz;
        self.max_x += dx;
        self.max_y += dy;
        self.max_z += dz;
    }

    #[inline]
    pub fn translated(&self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(
            self.min_x + dx,
            self.min_y + dy,
            self.min_z + dz,
            self.max_x + dx,
            self.max_y + dy,
            self.max_z + dz,
        )
    }

    #[inline]
    pub fn contains(&self, pos: BlockPos) -> bool {
        pos[0] >= self.min_x
            && pos[0] <= self.max_x
            && pos[2] >= self.min_z
            && pos[2] <= self.max_z
            && pos[1] >= self.min_y
            && pos[1] <= self.max_y
    }

    #[inline]
    pub fn block_count_x(&self) -> i32 {
        self.max_x - self.min_x + 1
    }

    #[inline]
    pub fn block_count_y(&self) -> i32 {
        self.max_y - self.min_y + 1
    }

    #[inline]
    pub fn block_count_z(&self) -> i32 {
        self.max_z - self.min_z + 1
    }

    #[inline]
    pub fn center(&self) -> BlockPos {
        [
            self.min_x + (self.max_x - self.min_x + 1) / 2,
            self.min_y + (self.max_y - self.min_y + 1) / 2,
            self.min_z + (self.max_z - self.min_z + 1) / 2,
        ]
    }
}

/// Exact `net.minecraft.util.math.MathHelper.hashCode(int x, int y, int z)`.
#[inline]
pub fn math_hash_code(pos: BlockPos) -> i64 {
    let x = pos[0] as i64;
    let y = pos[1] as i64;
    let z = pos[2] as i64;
    let mut l = (x.wrapping_mul(3_129_871) as i32 as i64)
        ^ z.wrapping_mul(116_129_781)
        ^ y;
    l = l.wrapping_mul(l).wrapping_mul(42_317_861).wrapping_add(l.wrapping_mul(11));
    l >> 16
}

/// Exact `Structure.transformAround(BlockPos, BlockMirror, BlockRotation, BlockPos)`.
#[inline]
pub fn transform_around(
    pos: BlockPos,
    mirror: BlockMirror,
    rotation: BlockRotation,
    pivot: BlockPos,
) -> BlockPos {
    let mut i = pos[0];
    let j = pos[1];
    let mut k = pos[2];
    let mirrored = match mirror {
        BlockMirror::LeftRight => {
            k = -k;
            true
        }
        BlockMirror::FrontBack => {
            i = -i;
            true
        }
        BlockMirror::None => false,
    };

    let l = pivot[0];
    let m = pivot[2];
    match rotation {
        BlockRotation::Counterclockwise90 => [l - m + k, j, l + m - i],
        BlockRotation::Clockwise90 => [l + m - k, j, m - l + i],
        BlockRotation::Clockwise180 => [l + l - i, j, m + m - k],
        BlockRotation::None => {
            if mirrored {
                [i, j, k]
            } else {
                pos
            }
        }
    }
}

/// Exact `Structure.transformAround(Vec3d, BlockMirror, BlockRotation, BlockPos)`.
#[inline]
pub fn transform_vec_around(
    point: [f64; 3],
    mirror: BlockMirror,
    rotation: BlockRotation,
    pivot: BlockPos,
) -> [f64; 3] {
    let mut d = point[0];
    let e = point[1];
    let mut f = point[2];
    let mirrored = match mirror {
        BlockMirror::LeftRight => {
            f = 1.0 - f;
            true
        }
        BlockMirror::FrontBack => {
            d = 1.0 - d;
            true
        }
        BlockMirror::None => false,
    };

    let i = pivot[0] as f64;
    let j = pivot[2] as f64;
    match rotation {
        BlockRotation::Counterclockwise90 => [i - j + f, e, i + j + 1.0 - d],
        BlockRotation::Clockwise90 => [i + j + 1.0 - f, e, j - i + d],
        BlockRotation::Clockwise180 => [i + i + 1.0 - d, e, j + j + 1.0 - f],
        BlockRotation::None => {
            if mirrored {
                [d, e, f]
            } else {
                point
            }
        }
    }
}

/// Exact `Structure.applyTransformedOffset(BlockPos, BlockMirror, BlockRotation, int, int)`.
#[inline]
pub fn apply_transformed_offset(
    pos: BlockPos,
    mirror: BlockMirror,
    rotation: BlockRotation,
    mut offset_x: i32,
    mut offset_z: i32,
) -> BlockPos {
    offset_x -= 1;
    offset_z -= 1;
    let k = if mirror == BlockMirror::FrontBack {
        offset_x
    } else {
        0
    };
    let l = if mirror == BlockMirror::LeftRight {
        offset_z
    } else {
        0
    };
    match rotation {
        BlockRotation::Counterclockwise90 => [pos[0] + l, pos[1], pos[2] + offset_x - k],
        BlockRotation::Clockwise90 => [pos[0] + offset_z - l, pos[1], pos[2] + k],
        BlockRotation::Clockwise180 => [pos[0] + offset_x - k, pos[1], pos[2] + offset_z - l],
        BlockRotation::None => [pos[0] + k, pos[1], pos[2] + l],
    }
}

#[inline]
pub fn normalize_mc_name(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

#[inline]
pub fn mc_names_eq(a: &str, b: &str) -> bool {
    normalize_mc_name(a) == normalize_mc_name(b)
}

#[inline]
pub fn mirror_rotate_direction(
    dir: Direction,
    mirror: BlockMirror,
    rotation: BlockRotation,
) -> Direction {
    rotation.rotate_dir(mirror.apply(dir))
}

/// A single block state entry from a structure template's `palette`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteEntry {
    pub name: String,
    pub properties: Vec<(String, String)>,
}

impl PaletteEntry {
    #[inline]
    pub fn get_property(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn with_property(&self, key: &str, value: &str) -> Self {
        let mut out = self.clone();
        if let Some((_, v)) = out.properties.iter_mut().find(|(k, _)| k == key) {
            *v = value.to_string();
        } else {
            out.properties.push((key.to_string(), value.to_string()));
        }
        out
    }

    #[inline]
    pub fn is_block(&self, name: &str) -> bool {
        mc_names_eq(&self.name, name)
    }

    /// Parse a Vanilla block-state string such as Jigsaw `final_state`
    /// (e.g. `"minecraft:oak_planks"` or `"minecraft:cobblestone_stairs[facing=north,half=bottom]"`).
    pub fn parse_block_state_str(s: &str) -> Self {
        let trimmed = s.trim();
        if let Some(bracket) = trimmed.find('[') {
            let name = trimmed[..bracket].trim().to_string();
            let rest = trimmed[bracket + 1..].trim_end_matches(']');
            let mut properties = Vec::new();
            for pair in rest.split(',') {
                let pair = pair.trim();
                if pair.is_empty() {
                    continue;
                }
                if let Some((k, v)) = pair.split_once('=') {
                    properties.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
            Self { name, properties }
        } else {
            Self {
                name: trimmed.to_string(),
                properties: Vec::new(),
            }
        }
    }

    /// Apply Vanilla `state.mirror(mirror).rotate(rotation)` to directional/axis/connection properties.
    pub fn transformed(&self, mirror: BlockMirror, rotation: BlockRotation) -> Self {
        transform_block_name_and_props(self, mirror, rotation)
    }
}

/// Transform a `PaletteEntry`'s blockstate properties matching Vanilla's
/// `BlockState.mirror(mirror).rotate(rotation)`.
pub fn transform_block_name_and_props(
    entry: &PaletteEntry,
    mirror: BlockMirror,
    rotation: BlockRotation,
) -> PaletteEntry {
    if mirror == BlockMirror::None && rotation == BlockRotation::None {
        return entry.clone();
    }
    let mut new_props = Vec::with_capacity(entry.properties.len());
    let mut rotate_conn_90 = false;
    let mut rotate_conn_270 = false;

    match rotation {
        BlockRotation::None => {}
        BlockRotation::Clockwise180 => {}
        BlockRotation::Clockwise90 => {
            rotate_conn_90 = true;
        }
        BlockRotation::Counterclockwise90 => {
            rotate_conn_270 = true;
        }
    }

    // Track horizontal connection properties (fences, panes, walls, redstone) so they remap atomically.
    let mut conn_n: Option<String> = None;
    let mut conn_s: Option<String> = None;
    let mut conn_e: Option<String> = None;
    let mut conn_w: Option<String> = None;

    for (k, v) in &entry.properties {
        match k.as_str() {
            "north" => conn_n = Some(v.clone()),
            "south" => conn_s = Some(v.clone()),
            "east" => conn_e = Some(v.clone()),
            "west" => conn_w = Some(v.clone()),
            "facing" => {
                let mapped = Direction::from_name(v)
                    .map(|d| mirror_rotate_direction(d, mirror, rotation).as_str().to_string())
                    .unwrap_or_else(|| v.clone());
                new_props.push((k.clone(), mapped));
            }
            "axis" => {
                let mapped = match (rotation, v.as_str()) {
                    (BlockRotation::Clockwise90 | BlockRotation::Counterclockwise90, "x") => "z",
                    (BlockRotation::Clockwise90 | BlockRotation::Counterclockwise90, "z") => "x",
                    (_, other) => other,
                };
                new_props.push((k.clone(), mapped.to_string()));
            }
            "orientation" => {
                // Jigsaw block orientation: "<front>_<top>"
                let mapped = if let Some((front_s, top_s)) = v.split_once('_') {
                    if let (Some(front), Some(top)) =
                        (Direction::from_name(front_s), Direction::from_name(top_s))
                    {
                        let nf = mirror_rotate_direction(front, mirror, rotation);
                        let nt = mirror_rotate_direction(top, mirror, rotation);
                        format!("{}_{}", nf.as_str(), nt.as_str())
                    } else {
                        v.clone()
                    }
                } else {
                    v.clone()
                };
                new_props.push((k.clone(), mapped));
            }
            "rotation" => {
                if let Ok(r) = v.parse::<i32>() {
                    let m = mirror.mirror_index(r, 16);
                    let nr = rotation.rotate_index(m, 16);
                    new_props.push((k.clone(), nr.to_string()));
                } else {
                    new_props.push((k.clone(), v.clone()));
                }
            }
            "shape" => {
                // Rail shapes transform when present; stairs inner/outer shapes also depend on neighbor post-process.
                let mapped = if entry.name.ends_with("_rail") || entry.name == "minecraft:rail" || entry.name == "rail" {
                    transform_rail_shape(v, mirror, rotation).to_string()
                } else {
                    v.clone()
                };
                new_props.push((k.clone(), mapped));
            }
            _ => new_props.push((k.clone(), v.clone())),
        }
    }

    if conn_n.is_some() || conn_s.is_some() || conn_e.is_some() || conn_w.is_some() {
        // Apply mirror first
        if mirror == BlockMirror::LeftRight {
            std::mem::swap(&mut conn_n, &mut conn_s);
        } else if mirror == BlockMirror::FrontBack {
            std::mem::swap(&mut conn_e, &mut conn_w);
        }
        // Apply rotation (note: mirror flags above are kept for clarity; apply directly from mirror/rotation)
        let (rn, rs, re, rw) = if rotate_conn_90 {
            // North moves to East, East->South, South->West, West->North
            (conn_w, conn_e, conn_n, conn_s)
        } else if rotate_conn_270 {
            // North moves to West, West->South, South->East, East->North
            (conn_e, conn_w, conn_s, conn_n)
        } else if rotation == BlockRotation::Clockwise180 {
            (conn_s, conn_n, conn_w, conn_e)
        } else {
            (conn_n, conn_s, conn_e, conn_w)
        };
        if let Some(v) = rn {
            new_props.push(("north".to_string(), v));
        }
        if let Some(v) = rs {
            new_props.push(("south".to_string(), v));
        }
        if let Some(v) = re {
            new_props.push(("east".to_string(), v));
        }
        if let Some(v) = rw {
            new_props.push(("west".to_string(), v));
        }
    }

    PaletteEntry {
        name: entry.name.clone(),
        properties: new_props,
    }
}

fn transform_rail_shape<'a>(shape: &'a str, mirror: BlockMirror, rotation: BlockRotation) -> &'a str {
    let mirrored = match (mirror, shape) {
        (BlockMirror::LeftRight, "ascending_north") => "ascending_south",
        (BlockMirror::LeftRight, "ascending_south") => "ascending_north",
        (BlockMirror::LeftRight, "south_east") => "north_east",
        (BlockMirror::LeftRight, "south_west") => "north_west",
        (BlockMirror::LeftRight, "north_west") => "south_west",
        (BlockMirror::LeftRight, "north_east") => "south_east",
        (BlockMirror::FrontBack, "ascending_east") => "ascending_west",
        (BlockMirror::FrontBack, "ascending_west") => "ascending_east",
        (BlockMirror::FrontBack, "south_east") => "south_west",
        (BlockMirror::FrontBack, "south_west") => "south_east",
        (BlockMirror::FrontBack, "north_west") => "north_east",
        (BlockMirror::FrontBack, "north_east") => "north_west",
        (_, other) => other,
    };
    match (rotation, mirrored) {
        (BlockRotation::Clockwise180, "ascending_east") => "ascending_west",
        (BlockRotation::Clockwise180, "ascending_west") => "ascending_east",
        (BlockRotation::Clockwise180, "ascending_north") => "ascending_south",
        (BlockRotation::Clockwise180, "ascending_south") => "ascending_north",
        (BlockRotation::Clockwise180, "south_east") => "north_west",
        (BlockRotation::Clockwise180, "south_west") => "north_east",
        (BlockRotation::Clockwise180, "north_west") => "south_east",
        (BlockRotation::Clockwise180, "north_east") => "south_west",
        (BlockRotation::Counterclockwise90, "north_south") => "east_west",
        (BlockRotation::Counterclockwise90, "east_west") => "north_south",
        (BlockRotation::Counterclockwise90, "ascending_east") => "ascending_north",
        (BlockRotation::Counterclockwise90, "ascending_west") => "ascending_south",
        (BlockRotation::Counterclockwise90, "ascending_north") => "ascending_west",
        (BlockRotation::Counterclockwise90, "ascending_south") => "ascending_east",
        (BlockRotation::Counterclockwise90, "south_east") => "north_east",
        (BlockRotation::Counterclockwise90, "south_west") => "south_east",
        (BlockRotation::Counterclockwise90, "north_west") => "south_west",
        (BlockRotation::Counterclockwise90, "north_east") => "north_west",
        (BlockRotation::Clockwise90, "north_south") => "east_west",
        (BlockRotation::Clockwise90, "east_west") => "north_south",
        (BlockRotation::Clockwise90, "ascending_east") => "ascending_south",
        (BlockRotation::Clockwise90, "ascending_west") => "ascending_north",
        (BlockRotation::Clockwise90, "ascending_north") => "ascending_east",
        (BlockRotation::Clockwise90, "ascending_south") => "ascending_west",
        (BlockRotation::Clockwise90, "south_east") => "south_west",
        (BlockRotation::Clockwise90, "south_west") => "north_west",
        (BlockRotation::Clockwise90, "north_west") => "north_east",
        (BlockRotation::Clockwise90, "north_east") => "south_east",
        (_, other) => other,
    }
}

/// Exact mapping table from `net.minecraft.structure.processor.BlackstoneReplacementStructureProcessor`.
pub fn blackstone_replacement_name(name: &str) -> Option<&'static str> {
    match normalize_mc_name(name) {
        "cobblestone" => Some("minecraft:blackstone"),
        "mossy_cobblestone" => Some("minecraft:blackstone"),
        "stone" => Some("minecraft:polished_blackstone"),
        "stone_bricks" => Some("minecraft:polished_blackstone_bricks"),
        "mossy_stone_bricks" => Some("minecraft:polished_blackstone_bricks"),
        "cobblestone_stairs" => Some("minecraft:blackstone_stairs"),
        "mossy_cobblestone_stairs" => Some("minecraft:blackstone_stairs"),
        "stone_stairs" => Some("minecraft:polished_blackstone_stairs"),
        "stone_brick_stairs" => Some("minecraft:polished_blackstone_brick_stairs"),
        "mossy_stone_brick_stairs" => Some("minecraft:polished_blackstone_brick_stairs"),
        "cobblestone_slab" => Some("minecraft:blackstone_slab"),
        "mossy_cobblestone_slab" => Some("minecraft:blackstone_slab"),
        "smooth_stone_slab" => Some("minecraft:polished_blackstone_slab"),
        "stone_slab" => Some("minecraft:polished_blackstone_slab"),
        "stone_brick_slab" => Some("minecraft:polished_blackstone_brick_slab"),
        "mossy_stone_brick_slab" => Some("minecraft:polished_blackstone_brick_slab"),
        "stone_brick_wall" => Some("minecraft:polished_blackstone_brick_wall"),
        "mossy_stone_brick_wall" => Some("minecraft:polished_blackstone_brick_wall"),
        "cobblestone_wall" => Some("minecraft:blackstone_wall"),
        "mossy_cobblestone_wall" => Some("minecraft:blackstone_wall"),
        "chiseled_stone_bricks" => Some("minecraft:chiseled_polished_blackstone"),
        "cracked_stone_bricks" => Some("minecraft:cracked_polished_blackstone_bricks"),
        "iron_bars" => Some("minecraft:chain"),
        _ => None,
    }
}

/// Parsed fields of a `minecraft:jigsaw` block entity NBT compound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JigsawBlockInfo {
    pub name: String,
    pub target: String,
    pub pool: String,
    /// Raw `"joint"` NBT value (`None` when absent or empty, matching `JigsawBlockEntity.java:104-105` / Horizon `#13654`).
    pub joint: Option<String>,
    pub final_state: String,
}

impl JigsawBlockInfo {
    /// Resolve `"joint"` following Vanilla 1.16.1 `JigsawBlockEntity.fromTag`:
    /// horizontal facing defaults to `"aligned"`, vertical facing defaults to `"rollable"`.
    #[inline]
    pub fn joint_or_default(&self, facing: Direction) -> &'static str {
        match self.joint.as_deref() {
            Some("rollable") => "rollable",
            Some("aligned") => "aligned",
            _ if facing.is_horizontal() => "aligned",
            _ => "rollable",
        }
    }
}

/// A single block entry in a `StructureTemplate`.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateBlock {
    pub pos: BlockPos,
    pub state: usize,
    pub nbt: Option<NbtCompound>,
}

impl TemplateBlock {
    /// Extract jigsaw metadata (`name`, `target`, `pool`, `joint`, `final_state`) if present.
    /// Preserves absent/empty `"joint"` as `None` (never coerces to `"rollable"`, matching `#13654`).
    pub fn jigsaw_info(&self) -> Option<JigsawBlockInfo> {
        let tag = self.nbt.as_ref()?;
        let id = tag.get_str("id").unwrap_or("");
        if !(mc_names_eq(id, "jigsaw") || (tag.get_str("pool").is_some() && tag.get_str("target").is_some())) {
            return None;
        }
        let joint = tag
            .get_str("joint")
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(JigsawBlockInfo {
            name: tag.get_str("name").unwrap_or("minecraft:empty").to_string(),
            target: tag.get_str("target").unwrap_or("minecraft:empty").to_string(),
            pool: tag.get_str("pool").unwrap_or("minecraft:empty").to_string(),
            joint,
            final_state: tag.get_str("final_state").unwrap_or("minecraft:air").to_string(),
        })
    }

    /// Return the `LootTable` ID if this block entity NBT is a loot container (e.g. chest/barrel).
    #[inline]
    pub fn loot_table(&self) -> Option<&str> {
        self.nbt.as_ref()?.get_str("LootTable")
    }

    /// Return the `metadata` string if this block entity NBT is a `DATA`-mode structure block marker
    /// (e.g. `"chest"`, `"supply_chest"`, `"map_chest"`, `"treasure_chest"`).
    #[inline]
    pub fn data_marker(&self) -> Option<&str> {
        let tag = self.nbt.as_ref()?;
        if tag.get_str("mode") == Some("DATA") {
            tag.get_str("metadata")
        } else {
            None
        }
    }
}

/// A single entity entry in a `StructureTemplate`.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateEntity {
    pub pos: [f64; 3],
    pub block_pos: BlockPos,
    pub nbt: NbtCompound,
}

/// Options controlling `StructureTemplate::place_with`.
#[derive(Clone, Debug)]
pub struct PlacementSettings {
    pub rotation: BlockRotation,
    pub mirror: BlockMirror,
    pub pivot: BlockPos,
    pub bounding_box: Option<BlockBox>,
    pub ignore_blocks: Vec<String>,
    /// Block integrity in `[0.0, 1.0]` (`BlockRotStructureProcessor`). `1.0` keeps all blocks.
    pub integrity: f32,
    /// When true, replaces `minecraft:jigsaw` with parsed `final_state` (`JigsawReplacementStructureProcessor`).
    pub replace_jigsaw: bool,
    /// When true, applies `BlackstoneReplacementStructureProcessor` (for Nether ruined portals).
    pub blackstone_replace: bool,
    pub ignore_entities: bool,
}

impl Default for PlacementSettings {
    fn default() -> Self {
        Self {
            rotation: BlockRotation::None,
            mirror: BlockMirror::None,
            pivot: [0, 0, 0],
            bounding_box: None,
            ignore_blocks: Vec::new(),
            integrity: 1.0,
            replace_jigsaw: false,
            blackstone_replace: false,
            ignore_entities: false,
        }
    }
}

impl PlacementSettings {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn with_rotation(mut self, rotation: BlockRotation) -> Self {
        self.rotation = rotation;
        self
    }

    #[inline]
    pub fn with_mirror(mut self, mirror: BlockMirror) -> Self {
        self.mirror = mirror;
        self
    }

    #[inline]
    pub fn with_pivot(mut self, pivot: BlockPos) -> Self {
        self.pivot = pivot;
        self
    }

    #[inline]
    pub fn with_bounding_box(mut self, bbox: BlockBox) -> Self {
        self.bounding_box = Some(bbox);
        self
    }

    #[inline]
    pub fn ignore_block(mut self, block_name: impl Into<String>) -> Self {
        self.ignore_blocks.push(block_name.into());
        self
    }

    #[inline]
    pub fn ignore_structure_blocks(self) -> Self {
        self.ignore_block("minecraft:structure_block")
    }

    #[inline]
    pub fn ignore_air(self) -> Self {
        self.ignore_block("minecraft:air")
    }

    #[inline]
    pub fn with_integrity(mut self, integrity: f32) -> Self {
        self.integrity = integrity;
        self
    }

    #[inline]
    pub fn with_jigsaw_replacement(mut self, enabled: bool) -> Self {
        self.replace_jigsaw = enabled;
        self
    }

    #[inline]
    pub fn with_blackstone_replacement(mut self, enabled: bool) -> Self {
        self.blackstone_replace = enabled;
        self
    }
}

/// Decoded Vanilla Minecraft 1.16.1 `.nbt` structure template (`net.minecraft.structure.Structure`).
#[derive(Clone, Debug, PartialEq)]
pub struct StructureTemplate {
    pub id: String,
    pub size: BlockPos,
    pub palette: Vec<PaletteEntry>,
    pub extra_palettes: Vec<Vec<PaletteEntry>>,
    pub blocks: Vec<TemplateBlock>,
    pub entities: Vec<TemplateEntity>,
}

impl StructureTemplate {
    /// Parse a `StructureTemplate` from gzipped `.nbt` bytes.
    pub fn from_gzipped_nbt(id: impl Into<String>, bytes: &[u8]) -> Result<Self, String> {
        let root = read_gzipped_nbt(bytes)?;
        Self::from_nbt(id, &root)
    }

    /// Parse a `StructureTemplate` from a decoded root NBT compound tag.
    pub fn from_nbt(id: impl Into<String>, tag: &NbtCompound) -> Result<Self, String> {
        let id = id.into();
        let size_list = tag
            .get_list("size")
            .ok_or_else(|| format!("Template '{id}' missing 'size' list"))?;
        if size_list.len() < 3 {
            return Err(format!("Template '{id}' has invalid 'size' len {}", size_list.len()));
        }
        let size = [
            size_list[0].as_int().unwrap_or(0),
            size_list[1].as_int().unwrap_or(0),
            size_list[2].as_int().unwrap_or(0),
        ];

        let mut palette = Vec::new();
        let mut extra_palettes = Vec::new();
        if let Some(palettes_tag) = tag.get_list("palettes") {
            for (idx, p_tag) in palettes_tag.iter().enumerate() {
                if let Some(list) = p_tag.as_list() {
                    let parsed = parse_palette_list(list);
                    if idx == 0 {
                        palette = parsed;
                    } else {
                        extra_palettes.push(parsed);
                    }
                }
            }
        } else if let Some(palette_tag) = tag.get_list("palette") {
            palette = parse_palette_list(palette_tag);
        }

        let mut blocks = Vec::new();
        if let Some(blocks_tag) = tag.get_list("blocks") {
            blocks.reserve(blocks_tag.len());
            for b_tag in blocks_tag {
                let Some(bc) = b_tag.as_compound() else {
                    continue;
                };
                let Some(pos_list) = bc.get_list("pos") else {
                    continue;
                };
                if pos_list.len() < 3 {
                    continue;
                }
                let pos = [
                    pos_list[0].as_int().unwrap_or(0),
                    pos_list[1].as_int().unwrap_or(0),
                    pos_list[2].as_int().unwrap_or(0),
                ];
                let state = bc.get_int("state").unwrap_or(0).max(0) as usize;
                let nbt = bc.get_compound("nbt").cloned();
                blocks.push(TemplateBlock { pos, state, nbt });
            }
        }

        let mut entities = Vec::new();
        if let Some(entities_tag) = tag.get_list("entities") {
            entities.reserve(entities_tag.len());
            for e_tag in entities_tag {
                let Some(ec) = e_tag.as_compound() else {
                    continue;
                };
                let Some(pos_list) = ec.get_list("pos") else {
                    continue;
                };
                let Some(bpos_list) = ec.get_list("blockPos") else {
                    continue;
                };
                if pos_list.len() < 3 || bpos_list.len() < 3 {
                    continue;
                }
                let Some(nbt) = ec.get_compound("nbt").cloned() else {
                    continue;
                };
                let pos = [
                    pos_list[0].as_double().unwrap_or(0.0),
                    pos_list[1].as_double().unwrap_or(0.0),
                    pos_list[2].as_double().unwrap_or(0.0),
                ];
                let block_pos = [
                    bpos_list[0].as_int().unwrap_or(0),
                    bpos_list[1].as_int().unwrap_or(0),
                    bpos_list[2].as_int().unwrap_or(0),
                ];
                entities.push(TemplateEntity {
                    pos,
                    block_pos,
                    nbt,
                });
            }
        }

        Ok(Self {
            id,
            size,
            palette,
            extra_palettes,
            blocks,
            entities,
        })
    }

    #[inline]
    pub fn palette_count(&self) -> usize {
        if self.palette.is_empty() && self.extra_palettes.is_empty() {
            0
        } else {
            1 + self.extra_palettes.len()
        }
    }

    #[inline]
    pub fn palette_at(&self, index: usize) -> &[PaletteEntry] {
        if index == 0 {
            &self.palette
        } else {
            self.extra_palettes
                .get(index - 1)
                .map(|v| v.as_slice())
                .unwrap_or(&self.palette)
        }
    }

    #[inline]
    pub fn block_entry(&self, block: &TemplateBlock) -> Option<&PaletteEntry> {
        self.palette.get(block.state)
    }

    /// Exact `Structure.getRotatedSize(BlockRotation)`.
    #[inline]
    pub fn get_rotated_size(&self, rotation: BlockRotation) -> BlockPos {
        match rotation {
            BlockRotation::Counterclockwise90 | BlockRotation::Clockwise90 => {
                [self.size[2], self.size[1], self.size[0]]
            }
            BlockRotation::None | BlockRotation::Clockwise180 => self.size,
        }
    }

    /// Exact `Structure.offsetByTransformedSize(BlockPos, BlockMirror, BlockRotation)`.
    #[inline]
    pub fn offset_by_transformed_size(
        &self,
        pos: BlockPos,
        mirror: BlockMirror,
        rotation: BlockRotation,
    ) -> BlockPos {
        apply_transformed_offset(pos, mirror, rotation, self.size[0], self.size[2])
    }

    /// Exact `Structure.method_27267(BlockPos, BlockRotation, BlockPos pivot, BlockMirror)`.
    pub fn calculate_bounding_box(
        &self,
        pos: BlockPos,
        rotation: BlockRotation,
        pivot: BlockPos,
        mirror: BlockMirror,
    ) -> BlockBox {
        let rot_size = self.get_rotated_size(rotation);
        let i = pivot[0];
        let j = pivot[2];
        let k = rot_size[0] - 1;
        let l = rot_size[1] - 1;
        let m = rot_size[2] - 1;
        let mut bbox = match rotation {
            BlockRotation::Counterclockwise90 => {
                BlockBox::new(i - j, 0, i + j - m, i - j + k, l, i + j)
            }
            BlockRotation::Clockwise90 => {
                BlockBox::new(i + j - k, 0, j - i, i + j, l, j - i + m)
            }
            BlockRotation::Clockwise180 => {
                BlockBox::new(i + i - k, 0, j + j - m, i + i, l, j + j)
            }
            BlockRotation::None => BlockBox::new(0, 0, 0, k, l, m),
        };

        match mirror {
            BlockMirror::LeftRight => {
                mirror_bounding_box(rotation, m, k, &mut bbox, Direction::North, Direction::South);
            }
            BlockMirror::FrontBack => {
                mirror_bounding_box(rotation, k, m, &mut bbox, Direction::West, Direction::East);
            }
            BlockMirror::None => {}
        }

        bbox.offset(pos[0], pos[1], pos[2]);
        bbox
    }

    /// Collect all blocks matching `block_name` (with or without `minecraft:` prefix).
    pub fn blocks_of_name(&self, block_name: &str) -> Vec<&TemplateBlock> {
        let target = normalize_mc_name(block_name);
        self.blocks
            .iter()
            .filter(|b| {
                self.palette
                    .get(b.state)
                    .map(|p| normalize_mc_name(&p.name) == target)
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Collect all `minecraft:jigsaw` blocks with their palette entry and parsed NBT info.
    pub fn jigsaw_blocks(&self) -> Vec<(&TemplateBlock, &PaletteEntry, JigsawBlockInfo)> {
        let mut out = Vec::new();
        for b in &self.blocks {
            if let Some(entry) = self.palette.get(b.state) {
                if entry.is_block("jigsaw") {
                    if let Some(info) = b.jigsaw_info() {
                        out.push((b, entry, info));
                    }
                }
            }
        }
        out
    }

    /// Place this template using Vanilla transforms and processors, returning the number of blocks placed.
    ///
    /// - Transforms local block positions with `transform_around(pos, mirror, rotation, pivot) + origin`.
    /// - Clips to `settings.bounding_box` if set.
    /// - Selects palette randomly when `extra_palettes` is non-empty (matching `StructurePlacementData`).
    /// - Applies `ignore_blocks`, `integrity` (`BlockRotStructureProcessor`), optional
    ///   `JigsawReplacementStructureProcessor`, and optional `BlackstoneReplacementStructureProcessor`.
    /// - Transforms directional/axis/connection block properties via mirror then rotation.
    pub fn place_with<F>(
        &self,
        origin: BlockPos,
        settings: &PlacementSettings,
        rng: Option<&mut JavaRandom>,
        mut set_block: F,
    ) -> usize
    where
        F: FnMut(BlockPos, &PaletteEntry, Option<&NbtCompound>),
    {
        if self.size[0] < 1 || self.size[1] < 1 || self.size[2] < 1 || self.blocks.is_empty() {
            return 0;
        }
        let palette_count = self.palette_count();
        if palette_count == 0 {
            return 0;
        }

        let mut fallback_rng;
        let active_rng: &mut JavaRandom = match rng {
            Some(r) => r,
            None => {
                fallback_rng = JavaRandom::new(math_hash_code(origin));
                &mut fallback_rng
            }
        };

        let palette_idx = if palette_count == 1 {
            0
        } else {
            active_rng.next_int_bound(palette_count as i32) as usize
        };
        let palette = self.palette_at(palette_idx);
        let fallback_air = PaletteEntry {
            name: "minecraft:air".to_string(),
            properties: Vec::new(),
        };

        let mut placed = 0usize;
        for block in &self.blocks {
            let local_tx = transform_around(block.pos, settings.mirror, settings.rotation, settings.pivot);
            let world_pos = [
                origin[0] + local_tx[0],
                origin[1] + local_tx[1],
                origin[2] + local_tx[2],
            ];
            if let Some(bbox) = &settings.bounding_box {
                if !bbox.contains(world_pos) {
                    continue;
                }
            }

            let raw_entry = palette.get(block.state).unwrap_or(&fallback_air);

            // BlockIgnoreStructureProcessor check (pre-jigsaw-replacement, matching Vanilla processor order)
            if settings
                .ignore_blocks
                .iter()
                .any(|ign| mc_names_eq(ign, &raw_entry.name))
            {
                continue;
            }

            // BlockRotStructureProcessor check
            if settings.integrity < 1.0 && active_rng.next_float() > settings.integrity {
                continue;
            }

            // JigsawReplacementStructureProcessor (optional)
            let (effective_entry, effective_nbt): (PaletteEntry, Option<&NbtCompound>) =
                if settings.replace_jigsaw && raw_entry.is_block("jigsaw") {
                    let final_state = block
                        .nbt
                        .as_ref()
                        .and_then(|n| n.get_str("final_state"))
                        .unwrap_or("minecraft:air");
                    let parsed = PaletteEntry::parse_block_state_str(final_state);
                    if parsed.is_block("structure_void") {
                        continue;
                    }
                    (parsed, None)
                } else {
                    (raw_entry.clone(), block.nbt.as_ref())
                };

            // BlackstoneReplacementStructureProcessor (optional)
            let processed_entry = if settings.blackstone_replace {
                if let Some(rep) = blackstone_replacement_name(&effective_entry.name) {
                    let mut props = Vec::new();
                    for (k, v) in &effective_entry.properties {
                        if matches!(k.as_str(), "facing" | "half" | "type") {
                            props.push((k.clone(), v.clone()));
                        }
                    }
                    PaletteEntry {
                        name: rep.to_string(),
                        properties: props,
                    }
                } else {
                    effective_entry
                }
            } else {
                effective_entry
            };

            let final_entry = transform_block_name_and_props(
                &processed_entry,
                settings.mirror,
                settings.rotation,
            );
            set_block(world_pos, &final_entry, effective_nbt);
            placed += 1;
        }

        placed
    }
}

fn mirror_bounding_box(
    rotation: BlockRotation,
    offset_x: i32,
    offset_z: i32,
    bbox: &mut BlockBox,
    dir1: Direction,
    dir2: Direction,
) {
    let shift_dir = if rotation == BlockRotation::Clockwise90
        || rotation == BlockRotation::Counterclockwise90
    {
        let amt = offset_z;
        let d = rotation.rotate_dir(dir1);
        let o = d.offset();
        bbox.offset(o[0] * amt, 0, o[2] * amt);
        return;
    } else if rotation == BlockRotation::Clockwise180 {
        dir2
    } else {
        dir1
    };
    let o = shift_dir.offset();
    bbox.offset(o[0] * offset_x, 0, o[2] * offset_x);
}

fn parse_palette_list(list: &[crate::nbt::Tag]) -> Vec<PaletteEntry> {
    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        let Some(c) = entry.as_compound() else {
            out.push(PaletteEntry {
                name: "minecraft:air".to_string(),
                properties: Vec::new(),
            });
            continue;
        };
        let name = c.get_str("Name").unwrap_or("minecraft:air").to_string();
        let mut properties = Vec::new();
        if let Some(props) = c.get_compound("Properties") {
            for (k, v) in props.iter() {
                if let Some(s) = v.as_str() {
                    properties.push((k.clone(), s.to_string()));
                }
            }
        }
        out.push(PaletteEntry { name, properties });
    }
    out
}

const STRUCTURE_PREFIX: &str = "data/minecraft/structures/";
const STRUCTURE_SUFFIX: &str = ".nbt";

/// Runtime loader and cache for Vanilla `.nbt` structure templates inside the user's `client.jar`.
pub struct TemplateManager {
    archive: ZipArchive<File>,
    template_ids: Vec<String>,
    cache: HashMap<String, StructureTemplate>,
}

impl TemplateManager {
    /// Open a Minecraft 1.16.1 JAR archive and index all `data/minecraft/structures/**/*.nbt` entries.
    pub fn open_jar(jar_path: impl AsRef<Path>) -> Result<Self, String> {
        let file = File::open(jar_path.as_ref())
            .map_err(|e| format!("Failed to open JAR '{}': {e}", jar_path.as_ref().display()))?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| format!("Failed to read ZIP archive: {e}"))?;

        let mut template_ids = Vec::new();
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                if let Ok(name_cow) = entry.name() {
                    let name = name_cow.as_ref();
                    if let Some(rest) = name.strip_prefix(STRUCTURE_PREFIX) {
                        if let Some(id) = rest.strip_suffix(STRUCTURE_SUFFIX) {
                            template_ids.push(id.to_string());
                        }
                    }
                }
            }
        }
        template_ids.sort();

        Ok(Self {
            archive,
            template_ids,
            cache: HashMap::new(),
        })
    }

    /// Open a JAR if it exists and is readable, returning `None` otherwise.
    pub fn open_jar_optional(jar_path: impl AsRef<Path>) -> Option<Self> {
        Self::open_jar(jar_path).ok()
    }

    /// Normalize `"minecraft:village/plains/houses/..."` or `"village/plains/houses/..."`.
    #[inline]
    pub fn normalize_id(id: &str) -> &str {
        normalize_mc_name(id)
            .strip_prefix(STRUCTURE_PREFIX)
            .unwrap_or_else(|| normalize_mc_name(id))
            .strip_suffix(STRUCTURE_SUFFIX)
            .unwrap_or_else(|| {
                normalize_mc_name(id)
                    .strip_prefix(STRUCTURE_PREFIX)
                    .unwrap_or_else(|| normalize_mc_name(id))
            })
    }

    /// List all indexed template IDs starting with `prefix` (e.g. `"village/plains/"`).
    pub fn list_templates(&self, prefix: &str) -> Vec<String> {
        let p = normalize_mc_name(prefix);
        self.template_ids
            .iter()
            .filter(|id| id.starts_with(p))
            .cloned()
            .collect()
    }

    #[inline]
    pub fn contains(&self, id: &str) -> bool {
        let norm = Self::normalize_id(id);
        self.template_ids.binary_search_by(|s| s.as_str().cmp(norm)).is_ok()
    }

    #[inline]
    pub fn cached_count(&self) -> usize {
        self.cache.len()
    }

    /// Load (or retrieve from cache) a `StructureTemplate` by ID.
    pub fn get_or_load(&mut self, id: &str) -> Result<&StructureTemplate, String> {
        let norm = Self::normalize_id(id).to_string();
        if !self.cache.contains_key(&norm) {
            let entry_name = format!("{STRUCTURE_PREFIX}{norm}{STRUCTURE_SUFFIX}");
            let mut bytes = Vec::new();
            {
                let mut entry = self
                    .archive
                    .by_name(&entry_name)
                    .map_err(|e| format!("Template '{norm}' ({entry_name}) not found in JAR: {e}"))?;
                entry
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("Failed reading '{entry_name}': {e}"))?;
            }
            let tpl = StructureTemplate::from_gzipped_nbt(norm.clone(), &bytes)?;
            self.cache.insert(norm.clone(), tpl);
        }
        Ok(self.cache.get(&norm).expect("just inserted"))
    }

    /// Load (or retrieve from cache) a cloned `StructureTemplate` by ID.
    pub fn load_cloned(&mut self, id: &str) -> Result<StructureTemplate, String> {
        self.get_or_load(id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_CLIENT_JAR: &str =
        r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";

    #[test]
    fn transform_around_matches_vanilla_java() {
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::None, BlockRotation::None, [0, 0, 0]),
            [2, 3, 4]
        );
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::None, BlockRotation::Clockwise90, [0, 0, 0]),
            [-4, 3, 2]
        );
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::None, BlockRotation::Clockwise180, [0, 0, 0]),
            [-2, 3, -4]
        );
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::None, BlockRotation::Counterclockwise90, [0, 0, 0]),
            [4, 3, -2]
        );
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::LeftRight, BlockRotation::Clockwise90, [5, 0, 7]),
            [16, 3, 4]
        );
        assert_eq!(
            transform_around([2, 3, 4], BlockMirror::FrontBack, BlockRotation::Counterclockwise90, [5, 0, 7]),
            [2, 3, 14]
        );
    }

    #[test]
    fn property_rotation_handles_facing_axis_and_jigsaw_orientation() {
        let stairs = PaletteEntry::parse_block_state_str(
            "minecraft:oak_stairs[facing=north,half=bottom,shape=straight]",
        );
        let rot = stairs.transformed(BlockMirror::None, BlockRotation::Clockwise90);
        assert_eq!(rot.get_property("facing"), Some("east"));
        assert_eq!(rot.get_property("half"), Some("bottom"));

        let jig = PaletteEntry::parse_block_state_str("minecraft:jigsaw[orientation=north_up]");
        let jig_rot = jig.transformed(BlockMirror::LeftRight, BlockRotation::Clockwise90);
        // mirror LEFT_RIGHT flips north -> south; CW90 rotates south -> west
        assert_eq!(jig_rot.get_property("orientation"), Some("west_up"));
    }

    #[test]
    fn loads_real_vanilla_templates_from_jar() {
        if !Path::new(DEFAULT_CLIENT_JAR).exists() {
            eprintln!("Skipping JAR template test: {DEFAULT_CLIENT_JAR} not present");
            return;
        }
        let mut mgr = TemplateManager::open_jar(DEFAULT_CLIENT_JAR).expect("open client.jar");
        assert!(mgr.list_templates("village/").len() > 400);

        for id in [
            "ruined_portal/portal_1",
            "village/plains/houses/plains_weaponsmith_1",
            "igloo/top",
            "shipwreck/with_mast",
        ] {
            let tpl = mgr.get_or_load(id).expect(id);
            assert!(
                tpl.size[0] > 0 && tpl.size[1] > 0 && tpl.size[2] > 0,
                "{id} size: {:?}",
                tpl.size
            );
            assert!(!tpl.palette.is_empty(), "{id} palette empty");
            assert!(!tpl.blocks.is_empty(), "{id} blocks empty");
            eprintln!(
                "Loaded {id}: size={:?} palette={} extra_palettes={} blocks={} entities={} jigsaws={}",
                tpl.size,
                tpl.palette.len(),
                tpl.extra_palettes.len(),
                tpl.blocks.len(),
                tpl.entities.len(),
                tpl.jigsaw_blocks().len(),
            );
        }

        // Verify chest LootTable preservation on ruined_portal/portal_1
        {
            let portal = mgr.get_or_load("ruined_portal/portal_1").unwrap();
            let has_loot_chest = portal
                .blocks
                .iter()
                .any(|b| b.loot_table().is_some());
            assert!(has_loot_chest, "ruined_portal/portal_1 should preserve chest LootTable");
        }

        // Verify plural `palettes` loading on shipwreck/with_mast
        {
            let ship = mgr.get_or_load("shipwreck/with_mast").unwrap();
            assert!(
                ship.palette_count() > 1,
                "shipwreck/with_mast should have multiple wood palettes, got {}",
                ship.palette_count()
            );
        }

        // Verify DATA marker helper on igloo/bottom
        {
            let igloo_bottom = mgr.get_or_load("igloo/bottom").unwrap();
            let has_chest_marker = igloo_bottom
                .blocks
                .iter()
                .any(|b| b.data_marker() == Some("chest"));
            assert!(has_chest_marker, "igloo/bottom should contain a DATA marker 'chest'");
        }

        // Verify jigsaw NBT extraction & place_with on village weaponsmith
        let smith = mgr
            .get_or_load("village/plains/houses/plains_weaponsmith_1")
            .unwrap();
        let jigsaws = smith.jigsaw_blocks();
        assert!(!jigsaws.is_empty(), "plains_weaponsmith_1 should have jigsaw blocks");
        for (_, _, info) in &jigsaws {
            assert!(!info.pool.is_empty());
            assert!(!info.target.is_empty());
            assert!(!info.final_state.is_empty());
        }

        // Verify place_with respects ignore_blocks, bounding_box, integrity, and jigsaw replacement
        let mut placed_blocks = 0usize;
        let bbox = smith.calculate_bounding_box([100, 64, 200], BlockRotation::Clockwise90, [0, 0, 0], BlockMirror::None);
        let settings = PlacementSettings::new()
            .with_rotation(BlockRotation::Clockwise90)
            .with_bounding_box(bbox)
            .ignore_structure_blocks()
            .with_jigsaw_replacement(true)
            .with_integrity(0.75);
        let mut rng = JavaRandom::new(12345);
        let count = smith.place_with([100, 64, 200], &settings, Some(&mut rng), |pos, entry, _nbt| {
            assert!(bbox.contains(pos));
            assert!(!entry.is_block("structure_block"));
            assert!(!entry.is_block("jigsaw"));
            placed_blocks += 1;
        });
        assert_eq!(count, placed_blocks);
        assert!(count > 0 && count < smith.blocks.len());
    }

    #[test]
    fn jigsaw_info_preserves_absent_or_empty_joint_tag() {
        let mut nbt = NbtCompound::new();
        nbt.insert("id", crate::nbt::Tag::String("minecraft:jigsaw".into()));
        nbt.insert("name", crate::nbt::Tag::String("minecraft:street".into()));
        nbt.insert("target", crate::nbt::Tag::String("minecraft:street".into()));
        nbt.insert("pool", crate::nbt::Tag::String("minecraft:empty".into()));

        let tb_absent = TemplateBlock {
            pos: [0, 0, 0],
            state: 0,
            nbt: Some(nbt.clone()),
        };
        let info = tb_absent.jigsaw_info().expect("jigsaw_info");
        assert_eq!(info.joint, None);
        assert_eq!(info.joint_or_default(Direction::East), "aligned");
        assert_eq!(info.joint_or_default(Direction::Up), "rollable");

        nbt.insert("joint", crate::nbt::Tag::String(String::new()));
        let tb_empty = TemplateBlock {
            pos: [0, 0, 0],
            state: 0,
            nbt: Some(nbt.clone()),
        };
        assert_eq!(tb_empty.jigsaw_info().unwrap().joint, None);

        nbt.insert("joint", crate::nbt::Tag::String("rollable".into()));
        let tb_explicit = TemplateBlock {
            pos: [0, 0, 0],
            state: 0,
            nbt: Some(nbt),
        };
        let info_exp = tb_explicit.jigsaw_info().unwrap();
        assert_eq!(info_exp.joint.as_deref(), Some("rollable"));
        assert_eq!(info_exp.joint_or_default(Direction::East), "rollable");
    }
}
