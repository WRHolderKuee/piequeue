//! Direct 1:1 port of Vanilla Minecraft 1.16.1 `OceanMonumentGenerator.java`
//! and `OceanMonumentFeature.Start`.
//!
//! Produces exact:
//! - Monument orientation (`Direction::random_horizontal`)
//! - Exact room graph (`5×3×5` grid, passage carving, room factory precedence)
//! - Exact `Base`, `Entry`, `CoreRoom` (with 8 `GoldBlock`s), `WingRoom`s, `Penthouse`,
//!   `DoubleX/XY/Y/YZ/Z`, `SimpleRoom`, `SimpleRoomTop` (wet sponge) placement
//! - Exact 3 `ElderGuardian` spawn coordinates `(l, m, n)`.

use crate::blocks::BlockId;
use crate::jigsaw::{java_collections_shuffle, Direction, JigsawBox};
use crate::rng::{ChunkRandom, JavaRandom};
use serde::{Deserialize, Serialize};

const TWO_ZERO_ZERO_INDEX: usize = room_index(2, 0, 0);
const TWO_TWO_ZERO_INDEX: usize = room_index(2, 2, 0);
const ZERO_ONE_ZERO_INDEX: usize = room_index(0, 1, 0);
const FOUR_ONE_ZERO_INDEX: usize = room_index(4, 1, 0);

#[inline]
const fn room_index(x: usize, y: usize, z: usize) -> usize {
    y * 25 + z * 5 + x
}

#[inline]
const fn is_ice_or_water(b: BlockId) -> bool {
    matches!(b, BlockId::Ice | BlockId::PackedIce | BlockId::Water)
}

/// Trait allowing `OceanMonumentPlan::place` to write into any chunk/world container.
pub trait MonumentBlockSink {
    fn get_block(&self, x: i32, y: i32, z: i32) -> BlockId;
    fn set_block(&mut self, x: i32, y: i32, z: i32, block: BlockId);
    fn sea_level(&self) -> i32 {
        63
    }
}

/// Local-space coordinate transform helpers matching `StructurePiece`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceFrame {
    pub facing: Direction,
    pub box_bounds: JigsawBox,
}

impl PieceFrame {
    #[inline]
    pub const fn apply_x(self, x: i32, z: i32) -> i32 {
        match self.facing {
            Direction::North | Direction::South => self.box_bounds.min_x + x,
            Direction::West => self.box_bounds.max_x - z,
            Direction::East => self.box_bounds.min_x + z,
            _ => x,
        }
    }

    #[inline]
    pub const fn apply_y(self, y: i32) -> i32 {
        y + self.box_bounds.min_y
    }

    #[inline]
    pub const fn apply_z(self, x: i32, z: i32) -> i32 {
        match self.facing {
            Direction::North => self.box_bounds.max_z - z,
            Direction::South => self.box_bounds.min_z + z,
            Direction::West | Direction::East => self.box_bounds.min_z + x,
            _ => z,
        }
    }

    #[inline]
    pub const fn transform(self, x: i32, y: i32, z: i32) -> [i32; 3] {
        [self.apply_x(x, z), self.apply_y(y), self.apply_z(x, z)]
    }

    fn set_block(
        self,
        sink: &mut dyn MonumentBlockSink,
        block: BlockId,
        x: i32,
        y: i32,
        z: i32,
        clip: JigsawBox,
    ) {
        let p = self.transform(x, y, z);
        if clip.contains(p) {
            sink.set_block(p[0], p[1], p[2], block);
        }
    }

    fn get_block(
        self,
        sink: &dyn MonumentBlockSink,
        x: i32,
        y: i32,
        z: i32,
        clip: JigsawBox,
    ) -> BlockId {
        let p = self.transform(x, y, z);
        if clip.contains(p) {
            sink.get_block(p[0], p[1], p[2])
        } else {
            BlockId::Air
        }
    }

    fn fill_downwards(
        self,
        sink: &mut dyn MonumentBlockSink,
        block: BlockId,
        x: i32,
        y: i32,
        z: i32,
        clip: JigsawBox,
    ) {
        let wx = self.apply_x(x, z);
        let mut wy = self.apply_y(y);
        let wz = self.apply_z(x, z);
        if clip.contains([wx, wy, wz]) {
            while wy > 1 {
                let cur = sink.get_block(wx, wy, wz);
                if cur != BlockId::Air && !cur.is_liquid() {
                    break;
                }
                sink.set_block(wx, wy, wz, block);
                wy -= 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_with_outline(
        self,
        sink: &mut dyn MonumentBlockSink,
        clip: JigsawBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        outline: BlockId,
        inside: BlockId,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    let b = if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
                        inside
                    } else {
                        outline
                    };
                    self.set_block(sink, b, x, y, z, clip);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn set_air_and_water(
        self,
        sink: &mut dyn MonumentBlockSink,
        clip: JigsawBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
    ) {
        let sea = sink.sea_level();
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    let cur = self.get_block(sink, x, y, z, clip);
                    if !is_ice_or_water(cur) {
                        if self.apply_y(y) >= sea && cur != BlockId::Water {
                            self.set_block(sink, BlockId::Air, x, y, z, clip);
                        } else {
                            self.set_block(sink, BlockId::Water, x, y, z, clip);
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_water_only(
        self,
        sink: &mut dyn MonumentBlockSink,
        clip: JigsawBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        block: BlockId,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if self.get_block(sink, x, y, z, clip) == BlockId::Water {
                        self.set_block(sink, block, x, y, z, clip);
                    }
                }
            }
        }
    }

    fn intersects_local_xz(self, clip: JigsawBox, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        let ax = self.apply_x(x0, z0);
        let az = self.apply_z(x0, z0);
        let bx = self.apply_x(x1, z1);
        let bz = self.apply_z(x1, z1);
        let min_x = ax.min(bx);
        let max_x = ax.max(bx);
        let min_z = az.min(bz);
        let max_z = az.max(bz);
        clip.max_x >= min_x && clip.min_x <= max_x && clip.max_z >= min_z && clip.min_z <= max_z
    }

    fn place_floor_opening(
        self,
        sink: &mut dyn MonumentBlockSink,
        clip: JigsawBox,
        i: i32,
        j: i32,
        has_down: bool,
    ) {
        if has_down {
            self.fill_with_outline(sink, clip, i, 0, j, i + 2, 0, j + 7, BlockId::Prismarine, BlockId::Prismarine);
            self.fill_with_outline(sink, clip, i + 5, 0, j, i + 7, 0, j + 7, BlockId::Prismarine, BlockId::Prismarine);
            self.fill_with_outline(sink, clip, i + 3, 0, j, i + 4, 0, j + 2, BlockId::Prismarine, BlockId::Prismarine);
            self.fill_with_outline(sink, clip, i + 3, 0, j + 5, i + 4, 0, j + 7, BlockId::Prismarine, BlockId::Prismarine);
            self.fill_with_outline(sink, clip, i + 3, 0, j + 2, i + 4, 0, j + 2, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
            self.fill_with_outline(sink, clip, i + 3, 0, j + 5, i + 4, 0, j + 5, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
            self.fill_with_outline(sink, clip, i + 2, 0, j + 3, i + 2, 0, j + 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
            self.fill_with_outline(sink, clip, i + 5, 0, j + 3, i + 5, 0, j + 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        } else {
            self.fill_with_outline(sink, clip, i, 0, j, i + 7, 0, j + 7, BlockId::Prismarine, BlockId::Prismarine);
        }
    }
}

#[derive(Clone, Debug)]
struct RoomNode {
    index: usize,
    neighbors: [Option<usize>; 6],
    neighbor_presences: [bool; 6],
    used: bool,
    reachable: bool,
    visit_gen: i32,
}

impl RoomNode {
    fn new(index: usize) -> Self {
        Self {
            index,
            neighbors: [None; 6],
            neighbor_presences: [false; 6],
            used: false,
            reachable: false,
            visit_gen: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonumentPieceKind {
    Entry,
    CoreRoom,
    DoubleX,
    DoubleXY,
    DoubleY,
    DoubleYZ,
    DoubleZ,
    SimpleRoomTop,
    SimpleRoom { variant: u8 },
    WingRoom { variant: u8 },
    Penthouse,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonumentPiece {
    pub kind: MonumentPieceKind,
    pub frame: PieceFrame,
    pub room_idx: usize,
    /// Snapshot of `setting.neighborPresences` for the primary room (and secondary rooms where needed).
    pub open_main: [bool; 6],
    pub open_east: [bool; 6],
    pub open_north: [bool; 6],
    pub open_up: [bool; 6],
    pub open_east_up: [bool; 6],
    pub open_north_up: [bool; 6],
    pub has_up_main: bool,
    pub has_up_east: bool,
    pub has_up_north: bool,
    pub has_up_up: bool,
    pub has_up_east_up: bool,
    pub has_up_north_up: bool,
    pub neighbor_count: u8,
}

impl MonumentPiece {
    fn from_room(kind: MonumentPieceKind, facing: Direction, room_id: usize, nodes: &[RoomNode], sx: i32, sy: i32, sz: i32) -> Self {
        let m = room_id;
        let n = (m % 5) as i32;
        let o = ((m / 5) % 5) as i32;
        let p = (m / 25) as i32;
        let mut bb = if facing != Direction::North && facing != Direction::South {
            JigsawBox::new(0, 0, 0, sz * 8 - 1, sy * 4 - 1, sx * 8 - 1)
        } else {
            JigsawBox::new(0, 0, 0, sx * 8 - 1, sy * 4 - 1, sz * 8 - 1)
        };
        bb = match facing {
            Direction::North => bb.translated(n * 8, p * 4, -(o + sz) * 8 + 1),
            Direction::South => bb.translated(n * 8, p * 4, o * 8),
            Direction::West => bb.translated(-(o + sz) * 8 + 1, p * 4, n * 8),
            _ => bb.translated(o * 8, p * 4, n * 8),
        };
        let main = &nodes[room_id];
        let east = main.neighbors[Direction::East.id()].map(|i| &nodes[i]);
        let north = main.neighbors[Direction::North.id()].map(|i| &nodes[i]);
        let up = main.neighbors[Direction::Up.id()].map(|i| &nodes[i]);
        let east_up = east.and_then(|e| e.neighbors[Direction::Up.id()].map(|i| &nodes[i]));
        let north_up = north.and_then(|e| e.neighbors[Direction::Up.id()].map(|i| &nodes[i]));

        let count_open = |arr: [bool; 6]| arr.iter().filter(|&&b| b).count() as u8;
        Self {
            kind,
            frame: PieceFrame {
                facing,
                box_bounds: bb,
            },
            room_idx: main.index,
            open_main: main.neighbor_presences,
            open_east: east.map(|r| r.neighbor_presences).unwrap_or([false; 6]),
            open_north: north.map(|r| r.neighbor_presences).unwrap_or([false; 6]),
            open_up: up.map(|r| r.neighbor_presences).unwrap_or([false; 6]),
            open_east_up: east_up.map(|r| r.neighbor_presences).unwrap_or([false; 6]),
            open_north_up: north_up.map(|r| r.neighbor_presences).unwrap_or([false; 6]),
            has_up_main: main.neighbors[Direction::Up.id()].is_some(),
            has_up_east: east.is_some_and(|r| r.neighbors[Direction::Up.id()].is_some()),
            has_up_north: north.is_some_and(|r| r.neighbors[Direction::Up.id()].is_some()),
            has_up_up: up.is_some_and(|r| r.neighbors[Direction::Up.id()].is_some()),
            has_up_east_up: east_up.is_some_and(|r| r.neighbors[Direction::Up.id()].is_some()),
            has_up_north_up: north_up.is_some_and(|r| r.neighbors[Direction::Up.id()].is_some()),
            neighbor_count: count_open(main.neighbor_presences),
        }
    }

    fn box_only(kind: MonumentPieceKind, facing: Direction, bb: JigsawBox) -> Self {
        Self {
            kind,
            frame: PieceFrame {
                facing,
                box_bounds: bb,
            },
            room_idx: 0,
            open_main: [false; 6],
            open_east: [false; 6],
            open_north: [false; 6],
            open_up: [false; 6],
            open_east_up: [false; 6],
            open_north_up: [false; 6],
            has_up_main: false,
            has_up_east: false,
            has_up_north: false,
            has_up_up: false,
            has_up_east_up: false,
            has_up_north_up: false,
            neighbor_count: 0,
        }
    }
}

/// Complete deterministic layout of a Vanilla 1.16.1 Ocean Monument.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OceanMonumentPlan {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub base: PieceFrame,
    pub pieces: Vec<MonumentPiece>,
    /// Exact 3 Elder Guardian spawn block positions `(l, m, n)` matching
    /// `OceanMonumentGenerator.Piece.method_14772` (`WingRoom#0`, `WingRoom#1`, `Penthouse`).
    pub elder_guardian_spawns: [[i32; 3]; 3],
    /// Exact 8 gold block coordinates in the CoreRoom treasure vault.
    pub gold_block_coords: Vec<[i32; 3]>,
}

fn box_create(x1: i32, y1: i32, z1: i32, x2: i32, y2: i32, z2: i32) -> JigsawBox {
    JigsawBox::new(
        x1.min(x2),
        y1.min(y2),
        z1.min(z2),
        x1.max(x2),
        y1.max(y2),
        z1.max(z2),
    )
}

fn set_neighbor(nodes: &mut [RoomNode], a: usize, dir: Direction, b: usize) {
    nodes[a].neighbors[dir.id()] = Some(b);
    nodes[b].neighbors[dir.opposite().id()] = Some(a);
}

fn check_reachable(nodes: &mut [RoomNode], start: usize, gen: i32) -> bool {
    if nodes[start].reachable {
        return true;
    }
    nodes[start].visit_gen = gen;
    for j in 0..6 {
        if nodes[start].neighbor_presences[j] {
            if let Some(nb) = nodes[start].neighbors[j] {
                if nodes[nb].visit_gen != gen && check_reachable(nodes, nb, gen) {
                    return true;
                }
            }
        }
    }
    false
}

/// Generate the exact Vanilla 1.16.1 Ocean Monument plan for `(world_seed, chunk_x, chunk_z)`.
pub fn generate_ocean_monument(world_seed: i64, chunk_x: i32, chunk_z: i32) -> OceanMonumentPlan {
    let mut crng = ChunkRandom::new();
    crng.set_carver_seed(world_seed, chunk_x, chunk_z);
    generate_ocean_monument_with_rng(chunk_x, chunk_z, crng.as_java_random_mut())
}

/// Generate using an already-seeded `JavaRandom` (matching `OceanMonumentFeature.Start`).
pub fn generate_ocean_monument_with_rng(
    chunk_x: i32,
    chunk_z: i32,
    rng: &mut JavaRandom,
) -> OceanMonumentPlan {
    let origin_x = chunk_x * 16 - 29;
    let origin_z = chunk_z * 16 - 29;
    // `Direction.Type.HORIZONTAL.random(random)` uses `[NORTH, EAST, SOUTH, WEST]`.
    let facing = Direction::random_horizontal(rng);
    let base = PieceFrame {
        facing,
        box_bounds: JigsawBox::new(origin_x, 39, origin_z, origin_x + 57, 61, origin_z + 57),
    };

    // Nodes 0..75 = grid rooms, 75 = id 1003 (penthouse), 76 = id 1001 (left wing), 77 = id 1002 (right wing).
    let mut nodes: Vec<RoomNode> = (0..75).map(RoomNode::new).collect();
    let mut exists = [false; 75];
    for x in 0..5 {
        for z in 0..4 {
            exists[room_index(x, 0, z)] = true;
            exists[room_index(x, 1, z)] = true;
        }
    }
    for x in 1..4 {
        for z in 0..2 {
            exists[room_index(x, 2, z)] = true;
        }
    }

    for u in 0..5i32 {
        for v in 0..5i32 {
            for w in 0..3i32 {
                let x = room_index(u as usize, w as usize, v as usize);
                if !exists[x] {
                    continue;
                }
                for dir in Direction::ALL {
                    let off = dir.offset();
                    let y = u + off[0];
                    let z = w + off[1];
                    let aa = v + off[2];
                    if (0..5).contains(&y) && (0..5).contains(&aa) && (0..3).contains(&z) {
                        let ab = room_index(y as usize, z as usize, aa as usize);
                        if exists[ab] {
                            let d = if aa == v { dir } else { dir.opposite() };
                            set_neighbor(&mut nodes, x, d, ab);
                        }
                    }
                }
            }
        }
    }

    let id_1003 = nodes.len();
    nodes.push(RoomNode::new(1003));
    let id_1001 = nodes.len();
    nodes.push(RoomNode::new(1001));
    let id_1002 = nodes.len();
    nodes.push(RoomNode::new(1002));
    set_neighbor(&mut nodes, TWO_TWO_ZERO_INDEX, Direction::Up, id_1003);
    set_neighbor(&mut nodes, ZERO_ONE_ZERO_INDEX, Direction::South, id_1001);
    set_neighbor(&mut nodes, FOUR_ONE_ZERO_INDEX, Direction::South, id_1002);
    nodes[id_1003].used = true;
    nodes[id_1001].used = true;
    nodes[id_1002].used = true;

    let entry_id = TWO_ZERO_ZERO_INDEX;
    nodes[entry_id].reachable = true;

    // Exact CoreRoom X selection: random.nextInt(4)
    let core_x = rng.next_int_bound(4) as usize;
    let core_id = room_index(core_x, 0, 2);
    let e_id = nodes[core_id].neighbors[Direction::East.id()].unwrap();
    let n_id = nodes[core_id].neighbors[Direction::North.id()].unwrap();
    let en_id = nodes[e_id].neighbors[Direction::North.id()].unwrap();
    let u_id = nodes[core_id].neighbors[Direction::Up.id()].unwrap();
    let eu_id = nodes[e_id].neighbors[Direction::Up.id()].unwrap();
    let nu_id = nodes[n_id].neighbors[Direction::Up.id()].unwrap();
    let enu_id = nodes[en_id].neighbors[Direction::Up.id()].unwrap();
    for id in [core_id, e_id, n_id, en_id, u_id, eu_id, nu_id, enu_id] {
        nodes[id].used = true;
    }

    let mut list: Vec<usize> = Vec::new();
    for (idx, ex) in exists.iter().enumerate() {
        if *ex {
            for j in 0..6 {
                nodes[idx].neighbor_presences[j] = nodes[idx].neighbors[j].is_some();
            }
            list.push(idx);
        }
    }
    for j in 0..6 {
        nodes[id_1003].neighbor_presences[j] = nodes[id_1003].neighbors[j].is_some();
    }

    java_collections_shuffle(&mut list, rng);
    let mut visit_gen = 1i32;
    for &node_id in &list {
        let mut carved = 0;
        let mut tries = 0;
        while carved < 2 && tries < 5 {
            tries += 1;
            let af = rng.next_int_bound(6) as usize;
            if nodes[node_id].neighbor_presences[af] {
                let opp = Direction::by_id(af).opposite().id();
                let nb_id = nodes[node_id].neighbors[af].unwrap();
                nodes[node_id].neighbor_presences[af] = false;
                nodes[nb_id].neighbor_presences[opp] = false;
                let ok1 = check_reachable(&mut nodes, node_id, visit_gen);
                visit_gen += 1;
                let ok2 = check_reachable(&mut nodes, nb_id, visit_gen);
                visit_gen += 1;
                if ok1 && ok2 {
                    carved += 1;
                } else {
                    nodes[node_id].neighbor_presences[af] = true;
                    nodes[nb_id].neighbor_presences[opp] = true;
                }
            }
        }
    }
    list.push(id_1003);
    list.push(id_1001);
    list.push(id_1002);

    nodes[entry_id].used = true;
    let mut pieces = Vec::new();
    pieces.push(MonumentPiece::from_room(MonumentPieceKind::Entry, facing, entry_id, &nodes, 1, 1, 1));
    pieces.push(MonumentPiece::from_room(MonumentPieceKind::CoreRoom, facing, core_id, &nodes, 2, 2, 2));

    for &rid in &list {
        if nodes[rid].used || nodes[rid].index >= 75 {
            continue;
        }
        // Factory precedence: DoubleXY, DoubleYZ, DoubleZ, DoubleX, DoubleY, SimpleRoomTop, SimpleRoom
        let east_opt = nodes[rid].neighbors[Direction::East.id()];
        let north_opt = nodes[rid].neighbors[Direction::North.id()];
        let up_opt = nodes[rid].neighbors[Direction::Up.id()];

        let can_dxy = nodes[rid].neighbor_presences[Direction::East.id()]
            && east_opt.is_some_and(|e| !nodes[e].used)
            && nodes[rid].neighbor_presences[Direction::Up.id()]
            && up_opt.is_some_and(|u| !nodes[u].used)
            && east_opt.is_some_and(|e| {
                nodes[e].neighbor_presences[Direction::Up.id()]
                    && nodes[e].neighbors[Direction::Up.id()].is_some_and(|eu| !nodes[eu].used)
            });

        if can_dxy {
            let e = east_opt.unwrap();
            let u = up_opt.unwrap();
            let eu = nodes[e].neighbors[Direction::Up.id()].unwrap();
            nodes[rid].used = true;
            nodes[e].used = true;
            nodes[u].used = true;
            nodes[eu].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::DoubleXY, facing, rid, &nodes, 2, 2, 1));
            continue;
        }

        let can_dyz = nodes[rid].neighbor_presences[Direction::North.id()]
            && north_opt.is_some_and(|n| !nodes[n].used)
            && nodes[rid].neighbor_presences[Direction::Up.id()]
            && up_opt.is_some_and(|u| !nodes[u].used)
            && north_opt.is_some_and(|n| {
                nodes[n].neighbor_presences[Direction::Up.id()]
                    && nodes[n].neighbors[Direction::Up.id()].is_some_and(|nu| !nodes[nu].used)
            });

        if can_dyz {
            let n = north_opt.unwrap();
            let u = up_opt.unwrap();
            let nu = nodes[n].neighbors[Direction::Up.id()].unwrap();
            nodes[rid].used = true;
            nodes[n].used = true;
            nodes[u].used = true;
            nodes[nu].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::DoubleYZ, facing, rid, &nodes, 1, 2, 2));
            continue;
        }

        let can_dz = nodes[rid].neighbor_presences[Direction::North.id()]
            && north_opt.is_some_and(|n| !nodes[n].used);
        if can_dz {
            let n = north_opt.unwrap();
            nodes[rid].used = true;
            nodes[n].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::DoubleZ, facing, rid, &nodes, 1, 1, 2));
            continue;
        }

        let can_dx = nodes[rid].neighbor_presences[Direction::East.id()]
            && east_opt.is_some_and(|e| !nodes[e].used);
        if can_dx {
            let e = east_opt.unwrap();
            nodes[rid].used = true;
            nodes[e].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::DoubleX, facing, rid, &nodes, 2, 1, 1));
            continue;
        }

        let can_dy = nodes[rid].neighbor_presences[Direction::Up.id()]
            && up_opt.is_some_and(|u| !nodes[u].used);
        if can_dy {
            let u = up_opt.unwrap();
            nodes[rid].used = true;
            nodes[u].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::DoubleY, facing, rid, &nodes, 1, 2, 1));
            continue;
        }

        let can_top = !nodes[rid].neighbor_presences[Direction::West.id()]
            && !nodes[rid].neighbor_presences[Direction::East.id()]
            && !nodes[rid].neighbor_presences[Direction::North.id()]
            && !nodes[rid].neighbor_presences[Direction::South.id()]
            && !nodes[rid].neighbor_presences[Direction::Up.id()];
        if can_top {
            nodes[rid].used = true;
            pieces.push(MonumentPiece::from_room(MonumentPieceKind::SimpleRoomTop, facing, rid, &nodes, 1, 1, 1));
            continue;
        }

        nodes[rid].used = true;
        let variant = rng.next_int_bound(3) as u8;
        pieces.push(MonumentPiece::from_room(MonumentPieceKind::SimpleRoom { variant }, facing, rid, &nodes, 1, 1, 1));
    }

    let off_x = base.apply_x(9, 22);
    let off_y = base.box_bounds.min_y;
    let off_z = base.apply_z(9, 22);
    for p in &mut pieces {
        p.frame.box_bounds = p.frame.box_bounds.translated(off_x, off_y, off_z);
    }

    let wing1_box = box_create(
        base.apply_x(1, 1),
        base.apply_y(1),
        base.apply_z(1, 1),
        base.apply_x(23, 21),
        base.apply_y(8),
        base.apply_z(23, 21),
    );
    let wing2_box = box_create(
        base.apply_x(34, 1),
        base.apply_y(1),
        base.apply_z(34, 1),
        base.apply_x(56, 21),
        base.apply_y(8),
        base.apply_z(56, 21),
    );
    let penthouse_box = box_create(
        base.apply_x(22, 22),
        base.apply_y(13),
        base.apply_z(22, 22),
        base.apply_x(35, 35),
        base.apply_y(17),
        base.apply_z(35, 35),
    );

    let wing_seed = rng.next_int();
    let v1 = (wing_seed & 1) as u8;
    let v2 = (wing_seed.wrapping_add(1) & 1) as u8;
    let wing1 = MonumentPiece::box_only(MonumentPieceKind::WingRoom { variant: v1 }, facing, wing1_box);
    let wing2 = MonumentPiece::box_only(MonumentPieceKind::WingRoom { variant: v2 }, facing, wing2_box);
    let penthouse = MonumentPiece::box_only(MonumentPieceKind::Penthouse, facing, penthouse_box);

    let eg1 = if v1 == 0 {
        wing1.frame.transform(11, 2, 16)
    } else {
        wing1.frame.transform(11, 5, 13)
    };
    let eg2 = if v2 == 0 {
        wing2.frame.transform(11, 2, 16)
    } else {
        wing2.frame.transform(11, 5, 13)
    };
    let eg3 = penthouse.frame.transform(6, 1, 6);

    let core_frame = pieces[1].frame;
    let mut gold_block_coords = Vec::with_capacity(8);
    for y in 4..=5 {
        for x in 7..=8 {
            for z in 7..=8 {
                gold_block_coords.push(core_frame.transform(x, y, z));
            }
        }
    }

    pieces.push(wing1);
    pieces.push(wing2);
    pieces.push(penthouse);

    OceanMonumentPlan {
        chunk_x,
        chunk_z,
        base,
        pieces,
        elder_guardian_spawns: [eg1, eg2, eg3],
        gold_block_coords,
    }
}

impl OceanMonumentPlan {
    /// Place the entire Ocean Monument clipped to `clip` (e.g. a chunk bounding box).
    pub fn place(&self, sink: &mut dyn MonumentBlockSink, clip: JigsawBox, rng: &mut JavaRandom) {
        if !self.base.box_bounds.intersects(clip) {
            return;
        }
        let b = self.base;
        let top_y = sink.sea_level().max(64) - b.box_bounds.min_y;
        b.set_air_and_water(sink, clip, 0, 0, 0, 58, top_y, 58);
        place_wing_shell(b, false, 0, sink, clip);
        place_wing_shell(b, true, 33, sink, clip);
        place_center_arch(b, sink, clip);
        place_front_gable(b, sink, clip);
        place_upper_pyramid(b, sink, clip);
        place_outer_wings(b, sink, clip);
        place_mid_corridors(b, sink, clip);
        place_inner_corridors(b, sink, clip);

        // Pillars under monument corners and edges
        for j in 0..7i32 {
            let mut k = 0i32;
            while k < 7 {
                if k == 0 && j == 3 {
                    k = 6;
                }
                let l = j * 9;
                let m = k * 9;
                for n in 0..4 {
                    for o in 0..4 {
                        b.set_block(sink, BlockId::PrismarineBricks, l + n, 0, m + o, clip);
                        b.fill_downwards(sink, BlockId::PrismarineBricks, l + n, -1, m + o, clip);
                    }
                }
                if j != 0 && j != 6 {
                    k += 6;
                } else {
                    k += 1;
                }
            }
        }

        // Stepped perimeter clearing
        for p in 0..5i32 {
            b.set_air_and_water(sink, clip, -1 - p, p * 2, -1 - p, -1 - p, 23, 58 + p);
            b.set_air_and_water(sink, clip, 58 + p, p * 2, -1 - p, 58 + p, 23, 58 + p);
            b.set_air_and_water(sink, clip, -p, p * 2, -1 - p, 57 + p, 23, -1 - p);
            b.set_air_and_water(sink, clip, -p, p * 2, 58 + p, 57 + p, 23, 58 + p);
        }

        for piece in &self.pieces {
            if piece.frame.box_bounds.intersects(clip) {
                place_piece(piece, sink, clip, rng);
            }
        }
    }
}

fn place_wing_shell(b: PieceFrame, right: bool, i: i32, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if !b.intersects_local_xz(clip, i, 0, i + 23, 20) {
        return;
    }
    b.fill_with_outline(sink, clip, i, 0, 0, i + 24, 0, 20, BlockId::Prismarine, BlockId::Prismarine);
    b.set_air_and_water(sink, clip, i, 1, 0, i + 24, 10, 20);
    for k in 0..4 {
        b.fill_with_outline(sink, clip, i + k, k + 1, k, i + k, k + 1, 20, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, i + k + 7, k + 5, k + 7, i + k + 7, k + 5, 20, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, i + 17 - k, k + 5, k + 7, i + 17 - k, k + 5, 20, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, i + 24 - k, k + 1, k, i + 24 - k, k + 1, 20, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, i + k + 1, k + 1, k, i + 23 - k, k + 1, k, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, i + k + 8, k + 5, k + 7, i + 16 - k, k + 5, k + 7, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    }
    b.fill_with_outline(sink, clip, i + 4, 4, 4, i + 6, 4, 20, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, i + 7, 4, 4, i + 17, 4, 6, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, i + 18, 4, 4, i + 20, 4, 20, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, i + 11, 8, 11, i + 13, 8, 20, BlockId::Prismarine, BlockId::Prismarine);
    b.set_block(sink, BlockId::PrismarineBricks, i + 12, 9, 12, clip);
    b.set_block(sink, BlockId::PrismarineBricks, i + 12, 9, 15, clip);
    b.set_block(sink, BlockId::PrismarineBricks, i + 12, 9, 18, clip);
    let l = i + if right { 19 } else { 5 };
    let m = i + if right { 5 } else { 19 };
    for n in (5..=20).rev().step_by(3) {
        b.set_block(sink, BlockId::PrismarineBricks, l, 5, n, clip);
    }
    for o in (7..=19).rev().step_by(3) {
        b.set_block(sink, BlockId::PrismarineBricks, m, 5, o, clip);
    }
    for p in 0..4 {
        let q = if right { i + 24 - (17 - p * 3) } else { i + 17 - p * 3 };
        b.set_block(sink, BlockId::PrismarineBricks, q, 5, 5, clip);
    }
    b.set_block(sink, BlockId::PrismarineBricks, m, 5, 5, clip);
    b.fill_with_outline(sink, clip, i + 11, 1, 12, i + 13, 7, 12, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, i + 12, 1, 11, i + 12, 7, 13, BlockId::Prismarine, BlockId::Prismarine);
}

fn place_center_arch(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if !b.intersects_local_xz(clip, 22, 5, 35, 17) {
        return;
    }
    b.set_air_and_water(sink, clip, 25, 0, 0, 32, 8, 20);
    for i in 0..4 {
        b.fill_with_outline(sink, clip, 24, 2, 5 + i * 4, 24, 4, 5 + i * 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 22, 4, 5 + i * 4, 23, 4, 5 + i * 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.set_block(sink, BlockId::PrismarineBricks, 25, 5, 5 + i * 4, clip);
        b.set_block(sink, BlockId::PrismarineBricks, 26, 6, 5 + i * 4, clip);
        b.set_block(sink, BlockId::SeaLantern, 26, 5, 5 + i * 4, clip);
        b.fill_with_outline(sink, clip, 33, 2, 5 + i * 4, 33, 4, 5 + i * 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 34, 4, 5 + i * 4, 35, 4, 5 + i * 4, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.set_block(sink, BlockId::PrismarineBricks, 32, 5, 5 + i * 4, clip);
        b.set_block(sink, BlockId::PrismarineBricks, 31, 6, 5 + i * 4, clip);
        b.set_block(sink, BlockId::SeaLantern, 31, 5, 5 + i * 4, clip);
        b.fill_with_outline(sink, clip, 27, 6, 5 + i * 4, 30, 6, 5 + i * 4, BlockId::Prismarine, BlockId::Prismarine);
    }
}

fn place_front_gable(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if !b.intersects_local_xz(clip, 15, 20, 42, 21) {
        return;
    }
    b.fill_with_outline(sink, clip, 15, 0, 21, 42, 0, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.set_air_and_water(sink, clip, 26, 1, 21, 31, 3, 21);
    b.fill_with_outline(sink, clip, 21, 12, 21, 36, 12, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 17, 11, 21, 40, 11, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 16, 10, 21, 41, 10, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 15, 7, 21, 42, 9, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 16, 6, 21, 41, 6, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 17, 5, 21, 40, 5, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 21, 4, 21, 36, 4, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 22, 3, 21, 26, 3, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 31, 3, 21, 35, 3, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 23, 2, 21, 25, 2, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 32, 2, 21, 34, 2, 21, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 28, 4, 20, 29, 4, 21, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    b.set_block(sink, BlockId::PrismarineBricks, 27, 3, 21, clip);
    b.set_block(sink, BlockId::PrismarineBricks, 30, 3, 21, clip);
    b.set_block(sink, BlockId::PrismarineBricks, 26, 2, 21, clip);
    b.set_block(sink, BlockId::PrismarineBricks, 31, 2, 21, clip);
    b.set_block(sink, BlockId::PrismarineBricks, 25, 1, 21, clip);
    b.set_block(sink, BlockId::PrismarineBricks, 32, 1, 21, clip);
    for i in 0..7 {
        b.set_block(sink, BlockId::DarkPrismarine, 28 - i, 6 + i, 21, clip);
        b.set_block(sink, BlockId::DarkPrismarine, 29 + i, 6 + i, 21, clip);
    }
    for j in 0..4 {
        b.set_block(sink, BlockId::DarkPrismarine, 28 - j, 9 + j, 21, clip);
        b.set_block(sink, BlockId::DarkPrismarine, 29 + j, 9 + j, 21, clip);
    }
    b.set_block(sink, BlockId::DarkPrismarine, 28, 12, 21, clip);
    b.set_block(sink, BlockId::DarkPrismarine, 29, 12, 21, clip);
    for k in 0..3 {
        b.set_block(sink, BlockId::DarkPrismarine, 22 - k * 2, 8, 21, clip);
        b.set_block(sink, BlockId::DarkPrismarine, 22 - k * 2, 9, 21, clip);
        b.set_block(sink, BlockId::DarkPrismarine, 35 + k * 2, 8, 21, clip);
        b.set_block(sink, BlockId::DarkPrismarine, 35 + k * 2, 9, 21, clip);
    }
    b.set_air_and_water(sink, clip, 15, 13, 21, 42, 15, 21);
    b.set_air_and_water(sink, clip, 15, 1, 21, 15, 6, 21);
    b.set_air_and_water(sink, clip, 16, 1, 21, 16, 5, 21);
    b.set_air_and_water(sink, clip, 17, 1, 21, 20, 4, 21);
    b.set_air_and_water(sink, clip, 21, 1, 21, 21, 3, 21);
    b.set_air_and_water(sink, clip, 22, 1, 21, 22, 2, 21);
    b.set_air_and_water(sink, clip, 23, 1, 21, 24, 1, 21);
    b.set_air_and_water(sink, clip, 42, 1, 21, 42, 6, 21);
    b.set_air_and_water(sink, clip, 41, 1, 21, 41, 5, 21);
    b.set_air_and_water(sink, clip, 37, 1, 21, 40, 4, 21);
    b.set_air_and_water(sink, clip, 36, 1, 21, 36, 3, 21);
    b.set_air_and_water(sink, clip, 33, 1, 21, 34, 1, 21);
    b.set_air_and_water(sink, clip, 35, 1, 21, 35, 2, 21);
}

fn place_upper_pyramid(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if !b.intersects_local_xz(clip, 21, 21, 36, 36) {
        return;
    }
    b.fill_with_outline(sink, clip, 21, 0, 22, 36, 0, 36, BlockId::Prismarine, BlockId::Prismarine);
    b.set_air_and_water(sink, clip, 21, 1, 22, 36, 23, 36);
    for i in 0..4 {
        b.fill_with_outline(sink, clip, 21 + i, 13 + i, 21 + i, 36 - i, 13 + i, 21 + i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 21 + i, 13 + i, 36 - i, 36 - i, 13 + i, 36 - i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 21 + i, 13 + i, 22 + i, 21 + i, 13 + i, 35 - i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 36 - i, 13 + i, 22 + i, 36 - i, 13 + i, 35 - i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    }
    b.fill_with_outline(sink, clip, 25, 16, 25, 32, 16, 32, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 25, 17, 25, 25, 19, 25, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    b.fill_with_outline(sink, clip, 32, 17, 25, 32, 19, 25, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    b.fill_with_outline(sink, clip, 25, 17, 32, 25, 19, 32, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    b.fill_with_outline(sink, clip, 32, 17, 32, 32, 19, 32, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
    for (x, z, dx, dz) in [(26, 26, 1, 1), (26, 31, 1, -1), (31, 31, -1, -1), (31, 26, -1, 1)] {
        b.set_block(sink, BlockId::PrismarineBricks, x, 20, z, clip);
        b.set_block(sink, BlockId::PrismarineBricks, x + dx, 21, z + dz, clip);
        b.set_block(sink, BlockId::SeaLantern, x + dx, 20, z + dz, clip);
    }
    b.fill_with_outline(sink, clip, 28, 21, 27, 29, 21, 27, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 27, 21, 28, 27, 21, 29, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 28, 21, 30, 29, 21, 30, BlockId::Prismarine, BlockId::Prismarine);
    b.fill_with_outline(sink, clip, 30, 21, 28, 30, 21, 29, BlockId::Prismarine, BlockId::Prismarine);
}

fn place_outer_wings(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if b.intersects_local_xz(clip, 0, 21, 6, 58) {
        b.fill_with_outline(sink, clip, 0, 0, 21, 6, 0, 57, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 0, 1, 21, 6, 7, 57);
        b.fill_with_outline(sink, clip, 4, 4, 21, 6, 4, 53, BlockId::Prismarine, BlockId::Prismarine);
        for i in 0..4 {
            b.fill_with_outline(sink, clip, i, i + 1, 21, i, i + 1, 57 - i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for j in (23..53).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 5, 5, j, clip);
        }
        b.set_block(sink, BlockId::PrismarineBricks, 5, 5, 52, clip);
        b.fill_with_outline(sink, clip, 4, 1, 52, 6, 3, 52, BlockId::Prismarine, BlockId::Prismarine);
        b.fill_with_outline(sink, clip, 5, 1, 51, 5, 3, 53, BlockId::Prismarine, BlockId::Prismarine);
    }
    if b.intersects_local_xz(clip, 51, 21, 58, 58) {
        b.fill_with_outline(sink, clip, 51, 0, 21, 57, 0, 57, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 51, 1, 21, 57, 7, 57);
        b.fill_with_outline(sink, clip, 51, 4, 21, 53, 4, 53, BlockId::Prismarine, BlockId::Prismarine);
        for l in 0..4 {
            b.fill_with_outline(sink, clip, 57 - l, l + 1, 21, 57 - l, l + 1, 57 - l, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for m in (23..53).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 52, 5, m, clip);
        }
        b.set_block(sink, BlockId::PrismarineBricks, 52, 5, 52, clip);
        b.fill_with_outline(sink, clip, 51, 1, 52, 53, 3, 52, BlockId::Prismarine, BlockId::Prismarine);
        b.fill_with_outline(sink, clip, 52, 1, 51, 52, 3, 53, BlockId::Prismarine, BlockId::Prismarine);
    }
    if b.intersects_local_xz(clip, 0, 51, 57, 57) {
        b.fill_with_outline(sink, clip, 7, 0, 51, 50, 0, 57, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 7, 1, 51, 50, 10, 57);
        for n in 0..4 {
            b.fill_with_outline(sink, clip, n + 1, n + 1, 57 - n, 56 - n, n + 1, 57 - n, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
    }
}

fn place_mid_corridors(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if b.intersects_local_xz(clip, 7, 21, 13, 50) {
        b.fill_with_outline(sink, clip, 7, 0, 21, 13, 0, 50, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 7, 1, 21, 13, 10, 50);
        b.fill_with_outline(sink, clip, 11, 8, 21, 13, 8, 53, BlockId::Prismarine, BlockId::Prismarine);
        for i in 0..4 {
            b.fill_with_outline(sink, clip, i + 7, i + 5, 21, i + 7, i + 5, 54, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for j in (21..=45).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 12, 9, j, clip);
        }
    }
    if b.intersects_local_xz(clip, 44, 21, 50, 54) {
        b.fill_with_outline(sink, clip, 44, 0, 21, 50, 0, 50, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 44, 1, 21, 50, 10, 50);
        b.fill_with_outline(sink, clip, 44, 8, 21, 46, 8, 53, BlockId::Prismarine, BlockId::Prismarine);
        for k in 0..4 {
            b.fill_with_outline(sink, clip, 50 - k, k + 5, 21, 50 - k, k + 5, 54, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for l in (21..=45).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 45, 9, l, clip);
        }
    }
    if b.intersects_local_xz(clip, 8, 44, 49, 54) {
        b.fill_with_outline(sink, clip, 14, 0, 44, 43, 0, 50, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 14, 1, 44, 43, 10, 50);
        for m in (12..=45).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, m, 9, 45, clip);
            b.set_block(sink, BlockId::PrismarineBricks, m, 9, 52, clip);
            if matches!(m, 12 | 18 | 24 | 33 | 39 | 45) {
                for (y, z) in [(9, 47), (9, 50), (10, 45), (10, 46), (10, 51), (10, 52), (11, 47), (11, 50), (12, 48), (12, 49)] {
                    b.set_block(sink, BlockId::PrismarineBricks, m, y, z, clip);
                }
            }
        }
        for n in 0..3 {
            b.fill_with_outline(sink, clip, 8 + n, 5 + n, 54, 49 - n, 5 + n, 54, BlockId::Prismarine, BlockId::Prismarine);
        }
        b.fill_with_outline(sink, clip, 11, 8, 54, 46, 8, 54, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        b.fill_with_outline(sink, clip, 14, 8, 44, 43, 8, 53, BlockId::Prismarine, BlockId::Prismarine);
    }
}

fn place_inner_corridors(b: PieceFrame, sink: &mut dyn MonumentBlockSink, clip: JigsawBox) {
    if b.intersects_local_xz(clip, 14, 21, 20, 43) {
        b.fill_with_outline(sink, clip, 14, 0, 21, 20, 0, 43, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 14, 1, 22, 20, 14, 43);
        b.fill_with_outline(sink, clip, 18, 12, 22, 20, 12, 39, BlockId::Prismarine, BlockId::Prismarine);
        b.fill_with_outline(sink, clip, 18, 12, 21, 20, 12, 21, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        for i in 0..4 {
            b.fill_with_outline(sink, clip, i + 14, i + 9, 21, i + 14, i + 9, 43 - i, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for j in (23..=39).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 19, 13, j, clip);
        }
    }
    if b.intersects_local_xz(clip, 37, 21, 43, 43) {
        b.fill_with_outline(sink, clip, 37, 0, 21, 43, 0, 43, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 37, 1, 22, 43, 14, 43);
        b.fill_with_outline(sink, clip, 37, 12, 22, 39, 12, 39, BlockId::Prismarine, BlockId::Prismarine);
        b.fill_with_outline(sink, clip, 37, 12, 21, 39, 12, 21, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        for k in 0..4 {
            b.fill_with_outline(sink, clip, 43 - k, k + 9, 21, 43 - k, k + 9, 43 - k, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for l in (23..=39).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, 38, 13, l, clip);
        }
    }
    if b.intersects_local_xz(clip, 15, 37, 42, 43) {
        b.fill_with_outline(sink, clip, 21, 0, 37, 36, 0, 43, BlockId::Prismarine, BlockId::Prismarine);
        b.set_air_and_water(sink, clip, 21, 1, 37, 36, 14, 43);
        b.fill_with_outline(sink, clip, 21, 12, 37, 36, 12, 39, BlockId::Prismarine, BlockId::Prismarine);
        for m in 0..4 {
            b.fill_with_outline(sink, clip, 15 + m, m + 9, 43 - m, 42 - m, m + 9, 43 - m, BlockId::PrismarineBricks, BlockId::PrismarineBricks);
        }
        for n in (21..=36).step_by(3) {
            b.set_block(sink, BlockId::PrismarineBricks, n, 13, 38, clip);
        }
    }
}

fn place_piece(piece: &MonumentPiece, sink: &mut dyn MonumentBlockSink, clip: JigsawBox, rng: &mut JavaRandom) {
    let f = piece.frame;
    let d = Direction::Down.id();
    let n = Direction::North.id();
    let s = Direction::South.id();
    let w = Direction::West.id();
    let e = Direction::East.id();
    let pb = BlockId::PrismarineBricks;
    let pr = BlockId::Prismarine;
    let dp = BlockId::DarkPrismarine;
    let sl = BlockId::SeaLantern;

    match piece.kind {
        MonumentPieceKind::Entry => {
            f.fill_with_outline(sink, clip, 0, 3, 0, 2, 3, 7, pb, pb);
            f.fill_with_outline(sink, clip, 5, 3, 0, 7, 3, 7, pb, pb);
            f.fill_with_outline(sink, clip, 0, 2, 0, 1, 2, 7, pb, pb);
            f.fill_with_outline(sink, clip, 6, 2, 0, 7, 2, 7, pb, pb);
            f.fill_with_outline(sink, clip, 0, 1, 0, 0, 1, 7, pb, pb);
            f.fill_with_outline(sink, clip, 7, 1, 0, 7, 1, 7, pb, pb);
            f.fill_with_outline(sink, clip, 0, 1, 7, 7, 3, 7, pb, pb);
            f.fill_with_outline(sink, clip, 1, 1, 0, 2, 3, 0, pb, pb);
            f.fill_with_outline(sink, clip, 5, 1, 0, 6, 3, 0, pb, pb);
            if piece.open_main[n] { f.set_air_and_water(sink, clip, 3, 1, 7, 4, 2, 7); }
            if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 1, 2, 4); }
            if piece.open_main[e] { f.set_air_and_water(sink, clip, 6, 1, 3, 7, 2, 4); }
        }
        MonumentPieceKind::CoreRoom => {
            f.fill_water_only(sink, clip, 1, 8, 0, 14, 8, 14, pr);
            f.fill_with_outline(sink, clip, 0, 7, 0, 0, 7, 15, pb, pb);
            f.fill_with_outline(sink, clip, 15, 7, 0, 15, 7, 15, pb, pb);
            f.fill_with_outline(sink, clip, 1, 7, 0, 15, 7, 0, pb, pb);
            f.fill_with_outline(sink, clip, 1, 7, 15, 14, 7, 15, pb, pb);
            for j in 1..=6 {
                let lv = if j == 2 || j == 6 { pr } else { pb };
                for k in [0, 15] {
                    f.fill_with_outline(sink, clip, k, j, 0, k, j, 1, lv, lv);
                    f.fill_with_outline(sink, clip, k, j, 6, k, j, 9, lv, lv);
                    f.fill_with_outline(sink, clip, k, j, 14, k, j, 15, lv, lv);
                }
                f.fill_with_outline(sink, clip, 1, j, 0, 1, j, 0, lv, lv);
                f.fill_with_outline(sink, clip, 6, j, 0, 9, j, 0, lv, lv);
                f.fill_with_outline(sink, clip, 14, j, 0, 14, j, 0, lv, lv);
                f.fill_with_outline(sink, clip, 1, j, 15, 14, j, 15, lv, lv);
            }
            f.fill_with_outline(sink, clip, 6, 3, 6, 9, 6, 9, dp, dp);
            f.fill_with_outline(sink, clip, 7, 4, 7, 8, 5, 8, BlockId::GoldBlock, BlockId::GoldBlock);
            for l in [3, 6] {
                for m in [6, 9] {
                    f.set_block(sink, sl, m, l, 6, clip);
                    f.set_block(sink, sl, m, l, 9, clip);
                }
            }
            for (x0, y0, z0, x1, y1, z1) in [
                (5, 1, 6, 5, 2, 6), (5, 1, 9, 5, 2, 9), (10, 1, 6, 10, 2, 6), (10, 1, 9, 10, 2, 9),
                (6, 1, 5, 6, 2, 5), (9, 1, 5, 9, 2, 5), (6, 1, 10, 6, 2, 10), (9, 1, 10, 9, 2, 10),
                (5, 2, 5, 5, 6, 5), (5, 2, 10, 5, 6, 10), (10, 2, 5, 10, 6, 5), (10, 2, 10, 10, 6, 10),
                (5, 7, 1, 5, 7, 6), (10, 7, 1, 10, 7, 6), (5, 7, 9, 5, 7, 14), (10, 7, 9, 10, 7, 14),
                (1, 7, 5, 6, 7, 5), (1, 7, 10, 6, 7, 10), (9, 7, 5, 14, 7, 5), (9, 7, 10, 14, 7, 10),
                (2, 1, 2, 2, 1, 3), (3, 1, 2, 3, 1, 2), (13, 1, 2, 13, 1, 3), (12, 1, 2, 12, 1, 2),
                (2, 1, 12, 2, 1, 13), (3, 1, 13, 3, 1, 13), (13, 1, 12, 13, 1, 13), (12, 1, 13, 12, 1, 13),
            ] {
                f.fill_with_outline(sink, clip, x0, y0, z0, x1, y1, z1, pb, pb);
            }
        }
        MonumentPieceKind::DoubleX => {
            if piece.room_idx / 25 > 0 {
                f.place_floor_opening(sink, clip, 8, 0, piece.open_east[d]);
                f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]);
            }
            if !piece.has_up_main { f.fill_water_only(sink, clip, 1, 4, 1, 7, 4, 6, pr); }
            if !piece.has_up_east { f.fill_water_only(sink, clip, 8, 4, 1, 14, 4, 6, pr); }
            for (y, b) in [(3, pb), (2, pr), (1, pb)] {
                f.fill_with_outline(sink, clip, 0, y, 0, 0, y, 7, b, b);
                f.fill_with_outline(sink, clip, 15, y, 0, 15, y, 7, b, b);
                f.fill_with_outline(sink, clip, 1, y, 0, 15, y, 0, b, b);
                f.fill_with_outline(sink, clip, 1, y, 7, 14, y, 7, b, b);
            }
            f.fill_with_outline(sink, clip, 5, 1, 0, 10, 1, 4, pb, pb);
            f.fill_with_outline(sink, clip, 6, 2, 0, 9, 2, 3, pr, pr);
            f.fill_with_outline(sink, clip, 5, 3, 0, 10, 3, 4, pb, pb);
            f.set_block(sink, sl, 6, 2, 3, clip);
            f.set_block(sink, sl, 9, 2, 3, clip);
            if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
            if piece.open_main[n] { f.set_air_and_water(sink, clip, 3, 1, 7, 4, 2, 7); }
            if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 0, 2, 4); }
            if piece.open_east[s] { f.set_air_and_water(sink, clip, 11, 1, 0, 12, 2, 0); }
            if piece.open_east[n] { f.set_air_and_water(sink, clip, 11, 1, 7, 12, 2, 7); }
            if piece.open_east[e] { f.set_air_and_water(sink, clip, 15, 1, 3, 15, 2, 4); }
        }
        MonumentPieceKind::DoubleXY => {
            if piece.room_idx / 25 > 0 {
                f.place_floor_opening(sink, clip, 8, 0, piece.open_east[d]);
                f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]);
            }
            if !piece.has_up_up { f.fill_water_only(sink, clip, 1, 8, 1, 7, 8, 6, pr); }
            if !piece.has_up_east_up { f.fill_water_only(sink, clip, 8, 8, 1, 14, 8, 6, pr); }
            for i in 1..=7 {
                let lv = if i == 2 || i == 6 { pr } else { pb };
                f.fill_with_outline(sink, clip, 0, i, 0, 0, i, 7, lv, lv);
                f.fill_with_outline(sink, clip, 15, i, 0, 15, i, 7, lv, lv);
                f.fill_with_outline(sink, clip, 1, i, 0, 15, i, 0, lv, lv);
                f.fill_with_outline(sink, clip, 1, i, 7, 14, i, 7, lv, lv);
            }
            for (x0, y0, z0, x1, y1, z1) in [
                (2, 1, 3, 2, 7, 4), (3, 1, 2, 4, 7, 2), (3, 1, 5, 4, 7, 5),
                (13, 1, 3, 13, 7, 4), (11, 1, 2, 12, 7, 2), (11, 1, 5, 12, 7, 5),
                (5, 1, 3, 5, 3, 4), (10, 1, 3, 10, 3, 4), (5, 7, 2, 10, 7, 5),
                (5, 5, 2, 5, 7, 2), (10, 5, 2, 10, 7, 2), (5, 5, 5, 5, 7, 5), (10, 5, 5, 10, 7, 5),
                (5, 4, 3, 6, 4, 4), (9, 4, 3, 10, 4, 4),
            ] {
                f.fill_with_outline(sink, clip, x0, y0, z0, x1, y1, z1, pb, pb);
            }
            for (x, y, z) in [(6, 6, 2), (9, 6, 2), (6, 6, 5), (9, 6, 5)] { f.set_block(sink, pb, x, y, z, clip); }
            for (x, y, z) in [(5, 4, 2), (5, 4, 5), (10, 4, 2), (10, 4, 5)] { f.set_block(sink, sl, x, y, z, clip); }
            if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
            if piece.open_main[n] { f.set_air_and_water(sink, clip, 3, 1, 7, 4, 2, 7); }
            if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 0, 2, 4); }
            if piece.open_east[s] { f.set_air_and_water(sink, clip, 11, 1, 0, 12, 2, 0); }
            if piece.open_east[n] { f.set_air_and_water(sink, clip, 11, 1, 7, 12, 2, 7); }
            if piece.open_east[e] { f.set_air_and_water(sink, clip, 15, 1, 3, 15, 2, 4); }
            if piece.open_up[s] { f.set_air_and_water(sink, clip, 3, 5, 0, 4, 6, 0); }
            if piece.open_up[n] { f.set_air_and_water(sink, clip, 3, 5, 7, 4, 6, 7); }
            if piece.open_up[w] { f.set_air_and_water(sink, clip, 0, 5, 3, 0, 6, 4); }
            if piece.open_east_up[s] { f.set_air_and_water(sink, clip, 11, 5, 0, 12, 6, 0); }
            if piece.open_east_up[n] { f.set_air_and_water(sink, clip, 11, 5, 7, 12, 6, 7); }
            if piece.open_east_up[e] { f.set_air_and_water(sink, clip, 15, 5, 3, 15, 6, 4); }
        }
        MonumentPieceKind::DoubleY => {
            if piece.room_idx / 25 > 0 { f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]); }
            if !piece.has_up_up { f.fill_water_only(sink, clip, 1, 8, 1, 6, 8, 6, pr); }
            f.fill_with_outline(sink, clip, 0, 4, 0, 0, 4, 7, pb, pb);
            f.fill_with_outline(sink, clip, 7, 4, 0, 7, 4, 7, pb, pb);
            f.fill_with_outline(sink, clip, 1, 4, 0, 6, 4, 0, pb, pb);
            f.fill_with_outline(sink, clip, 1, 4, 7, 6, 4, 7, pb, pb);
            for (x0, z0, x1, z1) in [(2, 1, 2, 2), (1, 2, 1, 2), (5, 1, 5, 2), (6, 2, 6, 2), (2, 5, 2, 6), (1, 5, 1, 5), (5, 5, 5, 6), (6, 5, 6, 5)] {
                f.fill_with_outline(sink, clip, x0, 4, z0, x1, 4, z1, pb, pb);
            }
            for (i, open) in [(1, piece.open_main), (5, piece.open_up)] {
                if open[s] {
                    f.fill_with_outline(sink, clip, 2, i, 0, 2, i + 2, 0, pb, pb);
                    f.fill_with_outline(sink, clip, 5, i, 0, 5, i + 2, 0, pb, pb);
                    f.fill_with_outline(sink, clip, 3, i + 2, 0, 4, i + 2, 0, pb, pb);
                } else {
                    f.fill_with_outline(sink, clip, 0, i, 0, 7, i + 2, 0, pb, pb);
                    f.fill_with_outline(sink, clip, 0, i + 1, 0, 7, i + 1, 0, pr, pr);
                }
                if open[n] {
                    f.fill_with_outline(sink, clip, 2, i, 7, 2, i + 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, 5, i, 7, 5, i + 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, 3, i + 2, 7, 4, i + 2, 7, pb, pb);
                } else {
                    f.fill_with_outline(sink, clip, 0, i, 7, 7, i + 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, 0, i + 1, 7, 7, i + 1, 7, pr, pr);
                }
                if open[w] {
                    f.fill_with_outline(sink, clip, 0, i, 2, 0, i + 2, 2, pb, pb);
                    f.fill_with_outline(sink, clip, 0, i, 5, 0, i + 2, 5, pb, pb);
                    f.fill_with_outline(sink, clip, 0, i + 2, 3, 0, i + 2, 4, pb, pb);
                } else {
                    f.fill_with_outline(sink, clip, 0, i, 0, 0, i + 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, 0, i + 1, 0, 0, i + 1, 7, pr, pr);
                }
                if open[e] {
                    f.fill_with_outline(sink, clip, 7, i, 2, 7, i + 2, 2, pb, pb);
                    f.fill_with_outline(sink, clip, 7, i, 5, 7, i + 2, 5, pb, pb);
                    f.fill_with_outline(sink, clip, 7, i + 2, 3, 7, i + 2, 4, pb, pb);
                } else {
                    f.fill_with_outline(sink, clip, 7, i, 0, 7, i + 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, 7, i + 1, 0, 7, i + 1, 7, pr, pr);
                }
            }
        }
        MonumentPieceKind::DoubleYZ => {
            if piece.room_idx / 25 > 0 {
                f.place_floor_opening(sink, clip, 0, 8, piece.open_north[d]);
                f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]);
            }
            if !piece.has_up_up { f.fill_water_only(sink, clip, 1, 8, 1, 6, 8, 7, pr); }
            if !piece.has_up_north_up { f.fill_water_only(sink, clip, 1, 8, 8, 6, 8, 14, pr); }
            for i in 1..=7 {
                let lv = if i == 2 || i == 6 { pr } else { pb };
                f.fill_with_outline(sink, clip, 0, i, 0, 0, i, 15, lv, lv);
                f.fill_with_outline(sink, clip, 7, i, 0, 7, i, 15, lv, lv);
                f.fill_with_outline(sink, clip, 1, i, 0, 6, i, 0, lv, lv);
                f.fill_with_outline(sink, clip, 1, i, 15, 6, i, 15, lv, lv);
                let col = if i == 2 || i == 6 { sl } else { dp };
                f.fill_with_outline(sink, clip, 3, i, 7, 4, i, 8, col, col);
            }
            if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
            if piece.open_main[e] { f.set_air_and_water(sink, clip, 7, 1, 3, 7, 2, 4); }
            if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 0, 2, 4); }
            if piece.open_north[n] { f.set_air_and_water(sink, clip, 3, 1, 15, 4, 2, 15); }
            if piece.open_north[w] { f.set_air_and_water(sink, clip, 0, 1, 11, 0, 2, 12); }
            if piece.open_north[e] { f.set_air_and_water(sink, clip, 7, 1, 11, 7, 2, 12); }
            if piece.open_up[s] { f.set_air_and_water(sink, clip, 3, 5, 0, 4, 6, 0); }
            if piece.open_up[e] {
                f.set_air_and_water(sink, clip, 7, 5, 3, 7, 6, 4);
                f.fill_with_outline(sink, clip, 5, 4, 2, 6, 4, 5, pb, pb);
                f.fill_with_outline(sink, clip, 6, 1, 2, 6, 3, 2, pb, pb);
                f.fill_with_outline(sink, clip, 6, 1, 5, 6, 3, 5, pb, pb);
            }
            if piece.open_up[w] {
                f.set_air_and_water(sink, clip, 0, 5, 3, 0, 6, 4);
                f.fill_with_outline(sink, clip, 1, 4, 2, 2, 4, 5, pb, pb);
                f.fill_with_outline(sink, clip, 1, 1, 2, 1, 3, 2, pb, pb);
                f.fill_with_outline(sink, clip, 1, 1, 5, 1, 3, 5, pb, pb);
            }
            if piece.open_north_up[n] { f.set_air_and_water(sink, clip, 3, 5, 15, 4, 6, 15); }
            if piece.open_north_up[w] {
                f.set_air_and_water(sink, clip, 0, 5, 11, 0, 6, 12);
                f.fill_with_outline(sink, clip, 1, 4, 10, 2, 4, 13, pb, pb);
                f.fill_with_outline(sink, clip, 1, 1, 10, 1, 3, 10, pb, pb);
                f.fill_with_outline(sink, clip, 1, 1, 13, 1, 3, 13, pb, pb);
            }
            if piece.open_north_up[e] {
                f.set_air_and_water(sink, clip, 7, 5, 11, 7, 6, 12);
                f.fill_with_outline(sink, clip, 5, 4, 10, 6, 4, 13, pb, pb);
                f.fill_with_outline(sink, clip, 6, 1, 10, 6, 3, 10, pb, pb);
                f.fill_with_outline(sink, clip, 6, 1, 13, 6, 3, 13, pb, pb);
            }
        }
        MonumentPieceKind::DoubleZ => {
            if piece.room_idx / 25 > 0 {
                f.place_floor_opening(sink, clip, 0, 8, piece.open_north[d]);
                f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]);
            }
            if !piece.has_up_main { f.fill_water_only(sink, clip, 1, 4, 1, 6, 4, 7, pr); }
            if !piece.has_up_north { f.fill_water_only(sink, clip, 1, 4, 8, 6, 4, 14, pr); }
            for (y, b) in [(3, pb), (2, pr), (1, pb)] {
                f.fill_with_outline(sink, clip, 0, y, 0, 0, y, 15, b, b);
                f.fill_with_outline(sink, clip, 7, y, 0, 7, y, 15, b, b);
                f.fill_with_outline(sink, clip, 1, y, 0, 7, y, 0, b, b);
                f.fill_with_outline(sink, clip, 1, y, 15, 6, y, 15, b, b);
            }
            for (x0, y0, z0, x1, y1, z1) in [
                (1, 1, 1, 1, 1, 2), (6, 1, 1, 6, 1, 2), (1, 3, 1, 1, 3, 2), (6, 3, 1, 6, 3, 2),
                (1, 1, 13, 1, 1, 14), (6, 1, 13, 6, 1, 14), (1, 3, 13, 1, 3, 14), (6, 3, 13, 6, 3, 14),
                (2, 1, 6, 2, 3, 6), (5, 1, 6, 5, 3, 6), (2, 1, 9, 2, 3, 9), (5, 1, 9, 5, 3, 9),
                (3, 2, 6, 4, 2, 6), (3, 2, 9, 4, 2, 9), (2, 2, 7, 2, 2, 8), (5, 2, 7, 5, 2, 8),
            ] {
                f.fill_with_outline(sink, clip, x0, y0, z0, x1, y1, z1, pb, pb);
            }
            for (x, z) in [(2, 5), (5, 5), (2, 10), (5, 10)] {
                f.set_block(sink, sl, x, 2, z, clip);
                f.set_block(sink, pb, x, 3, z, clip);
            }
            if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
            if piece.open_main[e] { f.set_air_and_water(sink, clip, 7, 1, 3, 7, 2, 4); }
            if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 0, 2, 4); }
            if piece.open_north[n] { f.set_air_and_water(sink, clip, 3, 1, 15, 4, 2, 15); }
            if piece.open_north[w] { f.set_air_and_water(sink, clip, 0, 1, 11, 0, 2, 12); }
            if piece.open_north[e] { f.set_air_and_water(sink, clip, 7, 1, 11, 7, 2, 12); }
        }
        MonumentPieceKind::SimpleRoomTop => {
            if piece.room_idx / 25 > 0 { f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]); }
            if !piece.has_up_main { f.fill_water_only(sink, clip, 1, 4, 1, 6, 4, 6, pr); }
            for i in 1..=6 {
                for j in 1..=6 {
                    if rng.next_int_bound(3) != 0 {
                        let k = 2 + if rng.next_int_bound(4) == 0 { 0 } else { 1 };
                        f.fill_with_outline(sink, clip, i, k, j, i, 3, j, BlockId::Sponge, BlockId::Sponge);
                    }
                }
            }
            for (y, b) in [(1, pb), (2, dp), (3, pb)] {
                f.fill_with_outline(sink, clip, 0, y, 0, 0, y, 7, b, b);
                f.fill_with_outline(sink, clip, 7, y, 0, 7, y, 7, b, b);
                f.fill_with_outline(sink, clip, 1, y, 0, 6, y, 0, b, b);
                f.fill_with_outline(sink, clip, 1, y, 7, 6, y, 7, b, b);
            }
            f.fill_with_outline(sink, clip, 0, 1, 3, 0, 2, 4, dp, dp);
            f.fill_with_outline(sink, clip, 7, 1, 3, 7, 2, 4, dp, dp);
            f.fill_with_outline(sink, clip, 3, 1, 0, 4, 2, 0, dp, dp);
            f.fill_with_outline(sink, clip, 3, 1, 7, 4, 2, 7, dp, dp);
            if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
        }
        MonumentPieceKind::SimpleRoom { variant } => {
            if piece.room_idx / 25 > 0 { f.place_floor_opening(sink, clip, 0, 0, piece.open_main[d]); }
            if !piece.has_up_main { f.fill_water_only(sink, clip, 1, 4, 1, 6, 4, 6, pr); }
            let pillar = variant != 0
                && rng.next_boolean()
                && !piece.open_main[d]
                && !piece.open_main[Direction::Up.id()]
                && piece.neighbor_count > 1;
            if variant == 0 {
                for (cx, cz, lx, lz) in [(0, 0, 1, 1), (5, 0, 6, 1), (0, 5, 1, 6), (5, 5, 6, 6)] {
                    f.fill_with_outline(sink, clip, cx, 1, cz, cx + 2, 1, cz + 2, pb, pb);
                    f.fill_with_outline(sink, clip, cx, 3, cz, cx + 2, 3, cz + 2, pb, pb);
                    let wx = if cx == 0 { 0 } else { 7 };
                    let wz = if cz == 0 { 0 } else { 7 };
                    f.fill_with_outline(sink, clip, wx, 2, cz, wx, 2, cz + 2, pr, pr);
                    f.fill_with_outline(sink, clip, if cx == 0 { 1 } else { 5 }, 2, wz, if cx == 0 { 2 } else { 6 }, 2, wz, pr, pr);
                    f.set_block(sink, sl, lx, 2, lz, clip);
                }
                if piece.open_main[s] { f.fill_with_outline(sink, clip, 3, 3, 0, 4, 3, 0, pb, pb); }
                else { f.fill_with_outline(sink, clip, 3, 3, 0, 4, 3, 1, pb, pb); f.fill_with_outline(sink, clip, 3, 2, 0, 4, 2, 0, pr, pr); f.fill_with_outline(sink, clip, 3, 1, 0, 4, 1, 1, pb, pb); }
                if piece.open_main[n] { f.fill_with_outline(sink, clip, 3, 3, 7, 4, 3, 7, pb, pb); }
                else { f.fill_with_outline(sink, clip, 3, 3, 6, 4, 3, 7, pb, pb); f.fill_with_outline(sink, clip, 3, 2, 7, 4, 2, 7, pr, pr); f.fill_with_outline(sink, clip, 3, 1, 6, 4, 1, 7, pb, pb); }
                if piece.open_main[w] { f.fill_with_outline(sink, clip, 0, 3, 3, 0, 3, 4, pb, pb); }
                else { f.fill_with_outline(sink, clip, 0, 3, 3, 1, 3, 4, pb, pb); f.fill_with_outline(sink, clip, 0, 2, 3, 0, 2, 4, pr, pr); f.fill_with_outline(sink, clip, 0, 1, 3, 1, 1, 4, pb, pb); }
                if piece.open_main[e] { f.fill_with_outline(sink, clip, 7, 3, 3, 7, 3, 4, pb, pb); }
                else { f.fill_with_outline(sink, clip, 6, 3, 3, 7, 3, 4, pb, pb); f.fill_with_outline(sink, clip, 7, 2, 3, 7, 2, 4, pr, pr); f.fill_with_outline(sink, clip, 6, 1, 3, 7, 1, 4, pb, pb); }
            } else if variant == 1 {
                for (x, z) in [(2, 2), (2, 5), (5, 5), (5, 2)] {
                    f.fill_with_outline(sink, clip, x, 1, z, x, 3, z, pb, pb);
                    f.set_block(sink, sl, x, 2, z, clip);
                }
                for (x0, z0, x1, z1) in [(0, 0, 1, 0), (0, 1, 0, 1), (0, 7, 1, 7), (0, 6, 0, 6), (6, 7, 7, 7), (7, 6, 7, 6), (6, 0, 7, 0), (7, 1, 7, 1)] {
                    f.fill_with_outline(sink, clip, x0, 1, z0, x1, 3, z1, pb, pb);
                }
                for (x, z) in [(1, 0), (0, 1), (1, 7), (0, 6), (6, 7), (7, 6), (6, 0), (7, 1)] { f.set_block(sink, pr, x, 2, z, clip); }
                if !piece.open_main[s] { f.fill_with_outline(sink, clip, 1, 3, 0, 6, 3, 0, pb, pb); f.fill_with_outline(sink, clip, 1, 2, 0, 6, 2, 0, pr, pr); f.fill_with_outline(sink, clip, 1, 1, 0, 6, 1, 0, pb, pb); }
                if !piece.open_main[n] { f.fill_with_outline(sink, clip, 1, 3, 7, 6, 3, 7, pb, pb); f.fill_with_outline(sink, clip, 1, 2, 7, 6, 2, 7, pr, pr); f.fill_with_outline(sink, clip, 1, 1, 7, 6, 1, 7, pb, pb); }
                if !piece.open_main[w] { f.fill_with_outline(sink, clip, 0, 3, 1, 0, 3, 6, pb, pb); f.fill_with_outline(sink, clip, 0, 2, 1, 0, 2, 6, pr, pr); f.fill_with_outline(sink, clip, 0, 1, 1, 0, 1, 6, pb, pb); }
                if !piece.open_main[e] { f.fill_with_outline(sink, clip, 7, 3, 1, 7, 3, 6, pb, pb); f.fill_with_outline(sink, clip, 7, 2, 1, 7, 2, 6, pr, pr); f.fill_with_outline(sink, clip, 7, 1, 1, 7, 1, 6, pb, pb); }
            } else {
                for (y, b) in [(1, pb), (2, dp), (3, pb)] {
                    f.fill_with_outline(sink, clip, 0, y, 0, 0, y, 7, b, b);
                    f.fill_with_outline(sink, clip, 7, y, 0, 7, y, 7, b, b);
                    f.fill_with_outline(sink, clip, 1, y, 0, 6, y, 0, b, b);
                    f.fill_with_outline(sink, clip, 1, y, 7, 6, y, 7, b, b);
                }
                f.fill_with_outline(sink, clip, 0, 1, 3, 0, 2, 4, dp, dp);
                f.fill_with_outline(sink, clip, 7, 1, 3, 7, 2, 4, dp, dp);
                f.fill_with_outline(sink, clip, 3, 1, 0, 4, 2, 0, dp, dp);
                f.fill_with_outline(sink, clip, 3, 1, 7, 4, 2, 7, dp, dp);
                if piece.open_main[s] { f.set_air_and_water(sink, clip, 3, 1, 0, 4, 2, 0); }
                if piece.open_main[n] { f.set_air_and_water(sink, clip, 3, 1, 7, 4, 2, 7); }
                if piece.open_main[w] { f.set_air_and_water(sink, clip, 0, 1, 3, 0, 2, 4); }
                if piece.open_main[e] { f.set_air_and_water(sink, clip, 7, 1, 3, 7, 2, 4); }
            }
            if pillar {
                f.fill_with_outline(sink, clip, 3, 1, 3, 4, 1, 4, pb, pb);
                f.fill_with_outline(sink, clip, 3, 2, 3, 4, 2, 4, pr, pr);
                f.fill_with_outline(sink, clip, 3, 3, 3, 4, 3, 4, pb, pb);
            }
        }
        MonumentPieceKind::WingRoom { variant } => {
            if variant == 0 {
                for i in 0..4 {
                    f.fill_with_outline(sink, clip, 10 - i, 3 - i, 20 - i, 12 + i, 3 - i, 20, pb, pb);
                }
                for (x0, y0, z0, x1, y1, z1) in [
                    (7, 0, 6, 15, 0, 16), (6, 0, 6, 6, 3, 20), (16, 0, 6, 16, 3, 20),
                    (7, 1, 7, 7, 1, 20), (15, 1, 7, 15, 1, 20), (7, 1, 6, 9, 3, 6), (13, 1, 6, 15, 3, 6),
                    (8, 1, 7, 9, 1, 7), (13, 1, 7, 14, 1, 7), (9, 0, 5, 13, 0, 5),
                    (6, 0, 21, 7, 4, 21), (15, 0, 21, 16, 4, 21),
                ] {
                    f.fill_with_outline(sink, clip, x0, y0, z0, x1, y1, z1, pb, pb);
                }
                f.fill_with_outline(sink, clip, 10, 0, 7, 12, 0, 7, dp, dp);
                f.fill_with_outline(sink, clip, 8, 0, 10, 8, 0, 12, dp, dp);
                f.fill_with_outline(sink, clip, 14, 0, 10, 14, 0, 12, dp, dp);
                for j in (7..=18).rev().step_by(3) {
                    f.set_block(sink, sl, 6, 3, j, clip);
                    f.set_block(sink, sl, 16, 3, j, clip);
                }
                for (x, y, z) in [(10, 0, 10), (12, 0, 10), (10, 0, 12), (12, 0, 12), (8, 3, 6), (14, 3, 6)] {
                    f.set_block(sink, sl, x, y, z, clip);
                }
                for (x, z) in [(4, 4), (18, 4), (4, 18), (18, 18)] {
                    f.set_block(sink, pb, x, 2, z, clip);
                    f.set_block(sink, sl, x, 1, z, clip);
                    f.set_block(sink, pb, x, 0, z, clip);
                }
                f.set_block(sink, pb, 9, 7, 20, clip);
                f.set_block(sink, pb, 13, 7, 20, clip);
            } else {
                f.fill_with_outline(sink, clip, 9, 3, 18, 13, 3, 20, pb, pb);
                f.fill_with_outline(sink, clip, 9, 0, 18, 9, 2, 18, pb, pb);
                f.fill_with_outline(sink, clip, 13, 0, 18, 13, 2, 18, pb, pb);
                for k in [9, 13] {
                    f.set_block(sink, pb, k, 6, 20, clip);
                    f.set_block(sink, sl, k, 5, 20, clip);
                    f.set_block(sink, pb, k, 4, 20, clip);
                }
                f.fill_with_outline(sink, clip, 7, 3, 7, 15, 3, 14, pb, pb);
                for x in [10, 12] {
                    f.fill_with_outline(sink, clip, x, 0, 10, x, 6, 10, pb, pb);
                    f.fill_with_outline(sink, clip, x, 0, 12, x, 6, 12, pb, pb);
                    for (y, z) in [(0, 10), (0, 12), (4, 10), (4, 12)] {
                        f.set_block(sink, sl, x, y, z, clip);
                    }
                }
                for x in [8, 14] {
                    f.fill_with_outline(sink, clip, x, 0, 7, x, 2, 7, pb, pb);
                    f.fill_with_outline(sink, clip, x, 0, 14, x, 2, 14, pb, pb);
                }
                f.fill_with_outline(sink, clip, 8, 3, 8, 8, 3, 13, dp, dp);
                f.fill_with_outline(sink, clip, 14, 3, 8, 14, 3, 13, dp, dp);
            }
        }
        MonumentPieceKind::Penthouse => {
            f.fill_with_outline(sink, clip, 2, -1, 2, 11, -1, 11, pb, pb);
            f.fill_with_outline(sink, clip, 0, -1, 0, 1, -1, 11, pr, pr);
            f.fill_with_outline(sink, clip, 12, -1, 0, 13, -1, 11, pr, pr);
            f.fill_with_outline(sink, clip, 2, -1, 0, 11, -1, 1, pr, pr);
            f.fill_with_outline(sink, clip, 2, -1, 12, 11, -1, 13, pr, pr);
            f.fill_with_outline(sink, clip, 0, 0, 0, 0, 0, 13, pb, pb);
            f.fill_with_outline(sink, clip, 13, 0, 0, 13, 0, 13, pb, pb);
            f.fill_with_outline(sink, clip, 1, 0, 0, 12, 0, 0, pb, pb);
            f.fill_with_outline(sink, clip, 1, 0, 13, 12, 0, 13, pb, pb);
            for i in (2..=11).step_by(3) {
                f.set_block(sink, sl, 0, 0, i, clip);
                f.set_block(sink, sl, 13, 0, i, clip);
                f.set_block(sink, sl, i, 0, 0, clip);
            }
            f.fill_with_outline(sink, clip, 2, 0, 3, 4, 0, 9, pb, pb);
            f.fill_with_outline(sink, clip, 9, 0, 3, 11, 0, 9, pb, pb);
            f.fill_with_outline(sink, clip, 4, 0, 9, 9, 0, 11, pb, pb);
            for (x, z) in [(5, 8), (8, 8), (10, 10), (3, 10)] { f.set_block(sink, pb, x, 0, z, clip); }
            f.fill_with_outline(sink, clip, 3, 0, 3, 3, 0, 7, dp, dp);
            f.fill_with_outline(sink, clip, 10, 0, 3, 10, 0, 7, dp, dp);
            f.fill_with_outline(sink, clip, 6, 0, 10, 7, 0, 10, dp, dp);
            for j in [3, 10] {
                for l in (2..=8).step_by(3) {
                    f.fill_with_outline(sink, clip, j, 0, l, j, 2, l, pb, pb);
                }
            }
            f.fill_with_outline(sink, clip, 5, 0, 10, 5, 2, 10, pb, pb);
            f.fill_with_outline(sink, clip, 8, 0, 10, 8, 2, 10, pb, pb);
            f.fill_with_outline(sink, clip, 6, -1, 7, 7, -1, 8, dp, dp);
            f.set_air_and_water(sink, clip, 6, -1, 3, 7, -1, 4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct SparseWorld {
        blocks: HashMap<(i32, i32, i32), BlockId>,
    }

    impl MonumentBlockSink for SparseWorld {
        fn get_block(&self, x: i32, y: i32, z: i32) -> BlockId {
            self.blocks.get(&(x, y, z)).copied().unwrap_or(BlockId::Water)
        }
        fn set_block(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
            self.blocks.insert((x, y, z), block);
        }
    }

    #[test]
    fn monument_has_exact_3_elder_guardians_and_8_gold_blocks() {
        let plan = generate_ocean_monument(42, 10, -8);
        assert_eq!(plan.elder_guardian_spawns.len(), 3);
        assert_eq!(plan.gold_block_coords.len(), 8);
        assert_eq!(plan.base.box_bounds.block_count_x(), 58);
        assert_eq!(plan.base.box_bounds.block_count_z(), 58);
        assert_eq!(plan.base.box_bounds.min_y, 39);
        assert_eq!(plan.base.box_bounds.max_y, 61);

        // All 3 Elder Guardian spawn coords lie inside the monument's bounding box.
        for eg in plan.elder_guardian_spawns {
            assert!(plan.base.box_bounds.contains(eg), "EG {eg:?} outside base {:?}", plan.base.box_bounds);
        }
        // All 3 Elder Guardian spawns are distinct.
        assert_ne!(plan.elder_guardian_spawns[0], plan.elder_guardian_spawns[1]);
        assert_ne!(plan.elder_guardian_spawns[0], plan.elder_guardian_spawns[2]);
        assert_ne!(plan.elder_guardian_spawns[1], plan.elder_guardian_spawns[2]);

        // Place monument into sparse world and verify prismarine, sea lanterns, and 8 gold blocks.
        let mut world = SparseWorld { blocks: HashMap::new() };
        let mut rng = JavaRandom::new(99);
        let full = plan.base.box_bounds;
        plan.place(&mut world, full, &mut rng);

        let gold_count = plan
            .gold_block_coords
            .iter()
            .filter(|c| world.get_block(c[0], c[1], c[2]) == BlockId::GoldBlock)
            .count();
        assert_eq!(gold_count, 8, "CoreRoom must contain 8 gold blocks");
        let prismarine_count = world.blocks.values().filter(|&&b| b == BlockId::Prismarine).count();
        let sea_lantern_count = world.blocks.values().filter(|&&b| b == BlockId::SeaLantern).count();
        assert!(prismarine_count > 500, "too few prismarine blocks: {prismarine_count}");
        assert!(sea_lantern_count > 20, "too few sea lanterns: {sea_lantern_count}");
    }
}
