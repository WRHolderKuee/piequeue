//! Fast Horizon-style culled voxel chunk mesher with smooth 4-corner AO,
//! separate opaque & translucent buffers, and `ColumnHeader` frustum culling.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use mc116::biomes::BiomeId;
use mc116::blocks::{BlockId, Face, TintKind};
use mc116::terrain::Chunk;

use crate::assets::{face_to_index, AssetPack};
use crate::light::ChunkLight;

/// Compact 24-byte vertex matching `vs_terrain` in `shader.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ChunkVertex {
    pub pos: [f32; 3],
    /// bits 0..8 = u (0..255), 8..16 = v (0..255), 16..32 = texture array layer.
    pub uv_layer: u32,
    /// bits 0..4 = sky_light, 4..8 = block_light, 8..11 = face, 11..13 = ao,
    /// 13 = cutout, 14 = translucent, 16..24 = alpha.
    pub light_ao_face: u32,
    /// packed `0x00RRGGBB` biome tint color.
    pub tint_rgb: u32,
}

impl ChunkVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ChunkVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Uint32,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 2,
                format: wgpu::VertexFormat::Uint32,
            },
            wgpu::VertexAttribute {
                offset: 20,
                shader_location: 3,
                format: wgpu::VertexFormat::Uint32,
            },
        ],
    };

    #[inline]
    pub fn pack(
        pos: [f32; 3],
        u: f32,
        v: f32,
        layer: u16,
        sky_light: u8,
        block_light: u8,
        face: u8,
        ao: u8,
        alpha: u8,
        cutout: bool,
        translucent: bool,
        tint: [u8; 3],
    ) -> Self {
        let uu = (u.clamp(0.0, 1.0) * 255.0).round() as u32;
        let vv = (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let uv_layer = uu | (vv << 8) | ((layer as u32) << 16);
        let light_ao_face = (sky_light.min(15) as u32)
            | ((block_light.min(15) as u32) << 4)
            | (((face & 7) as u32) << 8)
            | (((ao & 3) as u32) << 11)
            | ((cutout as u32) << 13)
            | ((translucent as u32) << 14)
            | ((alpha as u32) << 16);
        let tint_rgb = ((tint[0] as u32) << 16) | ((tint[1] as u32) << 8) | (tint[2] as u32);
        Self {
            pos,
            uv_layer,
            light_ao_face,
            tint_rgb,
        }
    }
}

/// Live block-entity & emitter telemetry counted during meshing for the F3 Pie Chart.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChunkPieCounts {
    pub furnaces: u32,
    pub chests: u32,
    pub campfires: u32,
    pub spawners: u32,
    pub lava_blocks: u32,
    pub crying_obs: u32,
}

impl ChunkPieCounts {
    #[inline]
    pub fn total_block_entities(&self) -> u32 {
        self.furnaces + self.chests + self.campfires + self.spawners
    }

    pub fn add_assign(&mut self, other: ChunkPieCounts) {
        self.furnaces += other.furnaces;
        self.chests += other.chests;
        self.campfires += other.campfires;
        self.spawners += other.spawners;
        self.lava_blocks += other.lava_blocks;
        self.crying_obs += other.crying_obs;
    }
}

/// Meshed chunk buffers separated into opaque/cutout and translucent passes.
pub struct ChunkMesh {
    pub cx: i32,
    pub cz: i32,
    pub opaque_verts: Vec<ChunkVertex>,
    pub opaque_indices: Vec<u32>,
    pub translucent_verts: Vec<ChunkVertex>,
    pub translucent_indices: Vec<u32>,
    pub min_y: f32,
    pub max_y: f32,
    pub pie_counts: ChunkPieCounts,
}

/// Optional adjacent chunks for seamless border culling, smooth AO, and lighting.
pub struct NeighborChunks<'a> {
    pub pos_x: Option<&'a Chunk>,
    pub neg_x: Option<&'a Chunk>,
    pub pos_z: Option<&'a Chunk>,
    pub neg_z: Option<&'a Chunk>,
    pub light_pos_x: Option<&'a ChunkLight>,
    pub light_neg_x: Option<&'a ChunkLight>,
    pub light_pos_z: Option<&'a ChunkLight>,
    pub light_neg_z: Option<&'a ChunkLight>,
}

impl<'a> NeighborChunks<'a> {
    pub fn none() -> Self {
        Self {
            pos_x: None,
            neg_x: None,
            pos_z: None,
            neg_z: None,
            light_pos_x: None,
            light_neg_x: None,
            light_pos_z: None,
            light_neg_z: None,
        }
    }
}

/// Compact column bounding box header (mirrors Horizon's `ColumnHeader` frustum cull).
#[derive(Clone, Copy, Debug)]
pub struct ColumnHeader {
    pub cx: i32,
    pub cz: i32,
    pub min_y: f32,
    pub max_y: f32,
}

/// 6-plane viewing frustum extracted via Gribb-Hartmann method.
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);
        let raw = [
            r3 + r0, // left
            r3 - r0, // right
            r3 + r1, // bottom
            r3 - r1, // top
            r2,      // near (wgpu 0..1 depth!)
            r3 - r2, // far
        ];
        let mut planes = [Vec4::ZERO; 6];
        for i in 0..6 {
            let len = raw[i].truncate().length().max(1e-6);
            planes[i] = raw[i] / len;
        }
        Self { planes }
    }

    /// Fast AABB-vs-frustum test for a `16 x (max_y-min_y) x 16` chunk column.
    #[inline]
    pub fn intersects_column(&self, col: &ColumnHeader) -> bool {
        let min_x = (col.cx * 16) as f32;
        let max_x = min_x + 16.0;
        let min_y = col.min_y;
        let max_y = col.max_y;
        let min_z = (col.cz * 16) as f32;
        let max_z = min_z + 16.0;

        for p in &self.planes {
            let px = if p.x >= 0.0 { max_x } else { min_x };
            let py = if p.y >= 0.0 { max_y } else { min_y };
            let pz = if p.z >= 0.0 { max_z } else { min_z };
            if p.x * px + p.y * py + p.z * pz + p.w < 0.0 {
                return false;
            }
        }
        true
    }
}

/// Build a culled, AO-shaded voxel mesh for `chunk`.
pub fn mesh_chunk(
    chunk: &Chunk,
    light: &ChunkLight,
    neighbors: &NeighborChunks<'_>,
    assets: &AssetPack,
) -> ChunkMesh {
    let mut opaque_verts = Vec::with_capacity(4096);
    let mut opaque_indices = Vec::with_capacity(6144);
    let mut translucent_verts = Vec::with_capacity(512);
    let mut translucent_indices = Vec::with_capacity(768);
    let mut pie_counts = ChunkPieCounts::default();

    let world_x0 = (chunk.cx * 16) as f32;
    let world_z0 = (chunk.cz * 16) as f32;

    let mut min_y = 256.0f32;
    let mut max_y = 0.0f32;

    // Precompute biome tint table per (x, z) column for zero redundant lookups.
    let mut grass_tints = [[121u8, 192, 90]; 256];
    let mut foliage_tints = [[89u8, 174, 48]; 256];
    for z in 0..16usize {
        for x in 0..16usize {
            let b = chunk.biome_at(x, z);
            let (temp, down) = biome_climate(b);
            grass_tints[z * 16 + x] = assets.sample_tint(TintKind::Grass, temp, down);
            foliage_tints[z * 16 + x] = assets.sample_tint(TintKind::Foliage, temp, down);
        }
    }

    // Track tight height range to avoid iterating empty air above max terrain.
    let mut top_scan = 0usize;
    for z in 0..16usize {
        for x in 0..16usize {
            let sy = chunk.surface_y(x, z) as usize;
            if sy > top_scan {
                top_scan = sy;
            }
        }
    }
    let y_limit = (top_scan + 20).min(255);

    for y in 0..=y_limit {
        for z in 0..16usize {
            for x in 0..16usize {
                let block = chunk.get_block(x, y, z);
                if block == BlockId::Air {
                    continue;
                }

                // Track live pie-chart block entity / particle emitter counts.
                match block {
                    BlockId::Furnace | BlockId::BlastFurnace => pie_counts.furnaces += 1,
                    BlockId::Chest => pie_counts.chests += 1,
                    BlockId::Campfire => pie_counts.campfires += 1,
                    BlockId::MobSpawner => pie_counts.spawners += 1,
                    BlockId::Lava => pie_counts.lava_blocks += 1,
                    BlockId::CryingObsidian => pie_counts.crying_obs += 1,
                    _ => {}
                }

                let fy = y as f32;
                if fy < min_y {
                    min_y = fy;
                }
                if fy + 1.0 > max_y {
                    max_y = fy + 1.0;
                }

                let wx = world_x0 + x as f32;
                let wz = world_z0 + z as f32;
                let col_idx = z * 16 + x;

                // Cross-shaped flora / torches.
                if is_cross_model(block) {
                    let layer = assets.layer_for(block, Face::North);
                    let tint = match block.tint(Face::North) {
                        TintKind::Grass => grass_tints[col_idx],
                        TintKind::Foliage => foliage_tints[col_idx],
                        TintKind::Water => [63, 118, 228],
                        TintKind::None => [255, 255, 255],
                    };
                    let sl = light.get_sky(x, y, z);
                    let bl = light.get_block(x, y, z).max(block.light_emission());
                    emit_cross(
                        &mut opaque_verts,
                        &mut opaque_indices,
                        [wx, fy, wz],
                        layer,
                        sl,
                        bl,
                        tint,
                    );
                    continue;
                }

                let is_trans = is_translucent_block(block);
                let is_cutout = is_cutout_block(block);
                let alpha: u8 = match block {
                    BlockId::Water => 176,
                    BlockId::Ice => 185,
                    BlockId::Glass => 115,
                    _ => 255,
                };

                // Slight height adjustments for fluid surfaces, snow layers, and slabs.
                let y_top = match block {
                    BlockId::Water | BlockId::Lava => {
                        let above = get_block_rel(chunk, neighbors, x as i32, y as i32 + 1, z as i32);
                        if above == block { 1.0 } else { 0.875 }
                    }
                    BlockId::Snow => 0.125,
                    BlockId::CobblestoneSlab => 0.5,
                    BlockId::Campfire => 0.44,
                    _ => 1.0,
                };

                let (verts, indices) = if is_trans {
                    (&mut translucent_verts, &mut translucent_indices)
                } else {
                    (&mut opaque_verts, &mut opaque_indices)
                };

                for f_idx in 0..6usize {
                    let face = FACE_ORDER[f_idx];
                    let (dx, dy, dz) = FACE_NORMALS[f_idx];
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;

                    let neighbor = get_block_rel(chunk, neighbors, nx, ny, nz);
                    if should_cull_face(block, neighbor, is_trans) {
                        continue;
                    }

                    let (sl, bl) = get_light_rel(light, neighbors, nx, ny, nz);
                    let bl = bl.max(block.light_emission());

                    let layer = assets.layer_for(block, face);
                    let tint = match block {
                        // Exact vanilla 1.16.1 constant foliage tints for spruce/birch leaves.
                        BlockId::SpruceLeaves => [97, 153, 97],
                        BlockId::BirchLeaves => [128, 167, 85],
                        _ => match block.tint(face) {
                            TintKind::Grass => grass_tints[col_idx],
                            TintKind::Foliage => foliage_tints[col_idx],
                            TintKind::Water => [63, 118, 228],
                            TintKind::None => [255, 255, 255],
                        },
                    };

                    // Compute smooth 4-corner AO for opaque/cutout blocks (skip on translucent water).
                    let ao_vals = if !is_trans && !is_cutout {
                        compute_face_ao(chunk, neighbors, x as i32, y as i32, z as i32, f_idx)
                    } else {
                        [3, 3, 3, 3]
                    };

                    let corners = FACE_CORNERS[f_idx];
                    let uvs = FACE_UVS;
                    let face_id = face_to_index(face) as u8;
                    let base = verts.len() as u32;

                    for c in 0..4 {
                        let [cx, cy, cz] = corners[c];
                        let py = if cy > 0.5 { y_top } else { 0.0 };
                        verts.push(ChunkVertex::pack(
                            [wx + cx, fy + py, wz + cz],
                            uvs[c][0],
                            uvs[c][1],
                            layer,
                            sl,
                            bl,
                            face_id,
                            ao_vals[c],
                            alpha,
                            is_cutout,
                            is_trans,
                            tint,
                        ));
                    }

                    // Diagonal flip to eliminate AO anisotropy artifacts.
                    if ao_vals[0] + ao_vals[2] > ao_vals[1] + ao_vals[3] {
                        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    } else {
                        indices.extend_from_slice(&[base + 1, base + 2, base + 3, base + 1, base + 3, base]);
                    }
                }
            }
        }
    }

    if min_y > max_y {
        min_y = 0.0;
        max_y = 1.0;
    }

    ChunkMesh {
        cx: chunk.cx,
        cz: chunk.cz,
        opaque_verts,
        opaque_indices,
        translucent_verts,
        translucent_indices,
        min_y,
        max_y,
        pie_counts,
    }
}

fn emit_cross(
    verts: &mut Vec<ChunkVertex>,
    indices: &mut Vec<u32>,
    pos: [f32; 3],
    layer: u16,
    sky: u8,
    blk: u8,
    tint: [u8; 3],
) {
    let [x, y, z] = pos;
    let p = 0.14;
    let q = 1.0 - p;
    let quads: [[[f32; 3]; 4]; 2] = [
        [
            [x + p, y, z + p],
            [x + q, y, z + q],
            [x + q, y + 1.0, z + q],
            [x + p, y + 1.0, z + p],
        ],
        [
            [x + q, y, z + p],
            [x + p, y, z + q],
            [x + p, y + 1.0, z + q],
            [x + q, y + 1.0, z + p],
        ],
    ];
    let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

    for quad in quads {
        // Emit front & back faces (cross plants are visible from both sides).
        let base = verts.len() as u32;
        for c in 0..4 {
            verts.push(ChunkVertex::pack(
                quad[c], uvs[c][0], uvs[c][1], layer, sky, blk, 0, 3, 255, true, false, tint,
            ));
        }
        indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
            base,
            base + 2,
            base + 1,
            base,
            base + 3,
            base + 2,
        ]);
    }
}

#[inline]
fn should_cull_face(self_block: BlockId, neighbor: BlockId, self_trans: bool) -> bool {
    if neighbor == BlockId::Air {
        return false;
    }
    if self_trans {
        // Hide interior seams between identical translucent blocks (e.g. water-water, ice-ice).
        neighbor == self_block || neighbor.is_opaque()
    } else {
        neighbor.is_opaque()
    }
}

#[inline]
pub fn is_translucent_block(b: BlockId) -> bool {
    matches!(b, BlockId::Water | BlockId::Ice | BlockId::Glass)
}

#[inline]
pub fn is_cutout_block(b: BlockId) -> bool {
    matches!(
        b,
        BlockId::OakLeaves
            | BlockId::SpruceLeaves
            | BlockId::BirchLeaves
            | BlockId::JungleLeaves
            | BlockId::AcaciaLeaves
            | BlockId::DarkOakLeaves
            | BlockId::MobSpawner
            | BlockId::Grass
            | BlockId::DeadBush
            | BlockId::SugarCane
            | BlockId::Torch
    )
}

#[inline]
pub fn is_cross_model(b: BlockId) -> bool {
    matches!(
        b,
        BlockId::Grass | BlockId::DeadBush | BlockId::SugarCane | BlockId::Torch
    )
}

#[inline]
fn get_block_rel(chunk: &Chunk, n: &NeighborChunks<'_>, x: i32, y: i32, z: i32) -> BlockId {
    if y < 0 || y >= 256 {
        return BlockId::Air;
    }
    if x < 0 {
        return n
            .neg_x
            .map(|c| c.get_block((x + 16) as usize, y as usize, z.clamp(0, 15) as usize))
            .unwrap_or(BlockId::Air);
    }
    if x >= 16 {
        return n
            .pos_x
            .map(|c| c.get_block((x - 16) as usize, y as usize, z.clamp(0, 15) as usize))
            .unwrap_or(BlockId::Air);
    }
    if z < 0 {
        return n
            .neg_z
            .map(|c| c.get_block(x.clamp(0, 15) as usize, y as usize, (z + 16) as usize))
            .unwrap_or(BlockId::Air);
    }
    if z >= 16 {
        return n
            .pos_z
            .map(|c| c.get_block(x.clamp(0, 15) as usize, y as usize, (z - 16) as usize))
            .unwrap_or(BlockId::Air);
    }
    chunk.get_block(x as usize, y as usize, z as usize)
}

#[inline]
fn get_light_rel(light: &ChunkLight, n: &NeighborChunks<'_>, x: i32, y: i32, z: i32) -> (u8, u8) {
    if y >= 256 {
        return (15, 0);
    }
    if y < 0 {
        return (0, 0);
    }
    if x < 0 {
        if let Some(nl) = n.light_neg_x {
            let nx = (x + 16) as usize;
            let nz = z.clamp(0, 15) as usize;
            return (nl.get_sky(nx, y as usize, nz), nl.get_block(nx, y as usize, nz));
        }
        return (15, 0);
    }
    if x >= 16 {
        if let Some(nl) = n.light_pos_x {
            let nx = (x - 16) as usize;
            let nz = z.clamp(0, 15) as usize;
            return (nl.get_sky(nx, y as usize, nz), nl.get_block(nx, y as usize, nz));
        }
        return (15, 0);
    }
    if z < 0 {
        if let Some(nl) = n.light_neg_z {
            let nx = x.clamp(0, 15) as usize;
            let nz = (z + 16) as usize;
            return (nl.get_sky(nx, y as usize, nz), nl.get_block(nx, y as usize, nz));
        }
        return (15, 0);
    }
    if z >= 16 {
        if let Some(nl) = n.light_pos_z {
            let nx = x.clamp(0, 15) as usize;
            let nz = (z - 16) as usize;
            return (nl.get_sky(nx, y as usize, nz), nl.get_block(nx, y as usize, nz));
        }
        return (15, 0);
    }
    (
        light.get_sky(x as usize, y as usize, z as usize),
        light.get_block(x as usize, y as usize, z as usize),
    )
}

#[inline]
fn vertex_ao(side1: bool, side2: bool, corner: bool) -> u8 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u8 + side2 as u8 + corner as u8)
    }
}

fn compute_face_ao(
    chunk: &Chunk,
    n: &NeighborChunks<'_>,
    x: i32,
    y: i32,
    z: i32,
    f_idx: usize,
) -> [u8; 4] {
    let (dx, dy, dz) = FACE_NORMALS[f_idx];
    let nx = x + dx;
    let ny = y + dy;
    let nz = z + dz;
    let corners = FACE_CORNERS[f_idx];
    let mut out = [3u8; 4];

    for c in 0..4 {
        let [cx, cy, cz] = corners[c];
        // Tangent offsets from face center toward corner (-1 or +1 on the 2 tangent axes).
        let ox = if dx != 0 { 0 } else if cx > 0.5 { 1 } else { -1 };
        let oy = if dy != 0 { 0 } else if cy > 0.5 { 1 } else { -1 };
        let oz = if dz != 0 { 0 } else if cz > 0.5 { 1 } else { -1 };

        let (s1, s2, cr) = if dx != 0 {
            (
                get_block_rel(chunk, n, nx, ny + oy, nz).is_opaque(),
                get_block_rel(chunk, n, nx, ny, nz + oz).is_opaque(),
                get_block_rel(chunk, n, nx, ny + oy, nz + oz).is_opaque(),
            )
        } else if dy != 0 {
            (
                get_block_rel(chunk, n, nx + ox, ny, nz).is_opaque(),
                get_block_rel(chunk, n, nx, ny, nz + oz).is_opaque(),
                get_block_rel(chunk, n, nx + ox, ny, nz + oz).is_opaque(),
            )
        } else {
            (
                get_block_rel(chunk, n, nx + ox, ny, nz).is_opaque(),
                get_block_rel(chunk, n, nx, ny + oy, nz).is_opaque(),
                get_block_rel(chunk, n, nx + ox, ny + oy, nz).is_opaque(),
            )
        };
        out[c] = vertex_ao(s1, s2, cr);
    }
    out
}

/// Fast Minecraft 1.16.1 biome climate `(temperature, downfall)` from `mc116::biomes`.
pub fn biome_climate(biome: BiomeId) -> (f32, f32) {
    let temp = biome.temperature().clamp(0.0, 1.0);
    let downfall = match biome.info().map(|i| i.precipitation) {
        Some(mc116::biomes::Precipitation::None) => 0.0,
        Some(mc116::biomes::Precipitation::Snow) => 0.5,
        _ => match biome.0 {
            21 | 22 | 23 | 149 | 151 | 168 | 169 | 6 | 134 => 0.9,
            4 | 18 | 27 | 28 | 29 | 5 | 19 | 32 | 33 => 0.8,
            _ => 0.4,
        },
    };
    (temp, downfall)
}

const FACE_ORDER: [Face; 6] = [
    Face::Top,
    Face::Bottom,
    Face::South,
    Face::North,
    Face::East,
    Face::West,
];

const FACE_NORMALS: [(i32, i32, i32); 6] = [
    (0, 1, 0),  // Up (+Y)
    (0, -1, 0), // Down (-Y)
    (0, 0, 1),  // South (+Z)
    (0, 0, -1), // North (-Z)
    (1, 0, 0),  // East (+X)
    (-1, 0, 0), // West (-X)
];

// CCW outward-facing quads matching our right-handed culling setup.
const FACE_CORNERS: [[[f32; 3]; 4]; 6] = [
    // Up (+Y)
    [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
    // Down (-Y)
    [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
    // South (+Z)
    [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
    // North (-Z)
    [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
    // East (+X)
    [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]],
    // West (-X)
    [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
];

const FACE_UVS: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
