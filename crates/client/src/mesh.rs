//! Fast Horizon-style culled voxel chunk mesher with smooth 4-corner AO,
//! Vanilla-proportioned sub-box geometry for non-full `BlockShape`s,
//! separate opaque & translucent buffers, and `ColumnHeader` frustum culling.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use mc116::biomes::BiomeId;
use mc116::blocks::{BlockId, BlockShape, Face, TintKind};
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

/// Shared emission context passed to sub-box geometry builders.
struct EmitCtx<'a> {
    verts: &'a mut Vec<ChunkVertex>,
    indices: &'a mut Vec<u32>,
    assets: &'a AssetPack,
    wx: f32,
    fy: f32,
    wz: f32,
    sky: u8,
    blk: u8,
    tint: [u8; 3],
    alpha: u8,
    cutout: bool,
    translucent: bool,
}

impl<'a> EmitCtx<'a> {
    /// Emit a single axis-aligned sub-box `[x0,x1] x [y0,y1] x [z0,z1]` in local `[0,1]^3` coords.
    /// Side faces automatically crop UVs to the box span so textures never squash.
    fn emit_box(&mut self, block: BlockId, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) {
        let layers = [
            self.assets.layer_for(block, Face::Top),
            self.assets.layer_for(block, Face::Bottom),
            self.assets.layer_for(block, Face::South),
            self.assets.layer_for(block, Face::North),
            self.assets.layer_for(block, Face::East),
            self.assets.layer_for(block, Face::West),
        ];
        self.emit_box_layers(layers, x0, y0, z0, x1, y1, z1, true);
    }

    /// Emit a sub-box with explicit per-face texture array layers and optional UV span cropping.
    #[allow(clippy::too_many_arguments)]
    fn emit_box_layers(
        &mut self,
        layers: [u16; 6],
        x0: f32,
        y0: f32,
        z0: f32,
        x1: f32,
        y1: f32,
        z1: f32,
        crop_uv: bool,
    ) {
        let wx = self.wx;
        let fy = self.fy;
        let wz = self.wz;

        let faces: [([f32; 3], [f32; 3], [f32; 3], [f32; 3], [[f32; 2]; 4], Face); 6] = [
            // Up (+Y)
            (
                [x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0],
                if crop_uv { [[x0, 1.0 - z1], [x1, 1.0 - z1], [x1, 1.0 - z0], [x0, 1.0 - z0]] } else { FACE_UVS },
                Face::Top,
            ),
            // Down (-Y)
            (
                [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1],
                if crop_uv { [[x0, z0], [x1, z0], [x1, z1], [x0, z1]] } else { FACE_UVS },
                Face::Bottom,
            ),
            // South (+Z)
            (
                [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
                if crop_uv { [[x0, 1.0 - y0], [x1, 1.0 - y0], [x1, 1.0 - y1], [x0, 1.0 - y1]] } else { FACE_UVS },
                Face::South,
            ),
            // North (-Z)
            (
                [x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0],
                if crop_uv { [[1.0 - x1, 1.0 - y0], [1.0 - x0, 1.0 - y0], [1.0 - x0, 1.0 - y1], [1.0 - x1, 1.0 - y1]] } else { FACE_UVS },
                Face::North,
            ),
            // East (+X)
            (
                [x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1],
                if crop_uv { [[1.0 - z1, 1.0 - y0], [1.0 - z0, 1.0 - y0], [1.0 - z0, 1.0 - y1], [1.0 - z1, 1.0 - y1]] } else { FACE_UVS },
                Face::East,
            ),
            // West (-X)
            (
                [x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0],
                if crop_uv { [[z0, 1.0 - y0], [z1, 1.0 - y0], [z1, 1.0 - y1], [z0, 1.0 - y1]] } else { FACE_UVS },
                Face::West,
            ),
        ];

        for (fi, (p0, p1, p2, p3, uvs, face)) in faces.into_iter().enumerate() {
            let pts = [p0, p1, p2, p3];
            let face_id = face_to_index(face) as u8;
            let layer = layers[fi];
            let base = self.verts.len() as u32;
            for c in 0..4 {
                self.verts.push(ChunkVertex::pack(
                    [wx + pts[c][0], fy + pts[c][1], wz + pts[c][2]],
                    uvs[c][0],
                    uvs[c][1],
                    layer,
                    self.sky,
                    self.blk,
                    face_id,
                    3,
                    self.alpha,
                    self.cutout,
                    self.translucent,
                    self.tint,
                ));
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// Emit a single sub-box face-by-face with custom `[u0, v0, u1, v1]` UV rect per face.
    #[allow(clippy::too_many_arguments)]
    fn emit_box_uv_rects(
        &mut self,
        layers: [u16; 6],
        uv_rects: [[f32; 4]; 6],
        x0: f32,
        y0: f32,
        z0: f32,
        x1: f32,
        y1: f32,
        z1: f32,
    ) {
        let wx = self.wx;
        let fy = self.fy;
        let wz = self.wz;

        let faces: [([[f32; 3]; 4], Face); 6] = [
            ([[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], Face::Top),
            ([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], Face::Bottom),
            ([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], Face::South),
            ([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], Face::North),
            ([[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], Face::East),
            ([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], Face::West),
        ];

        for (fi, (pts, face)) in faces.into_iter().enumerate() {
            let [u0, v0, u1, v1] = uv_rects[fi];
            let uvs = [[u0, v1], [u1, v1], [u1, v0], [u0, v0]];
            let face_id = face_to_index(face) as u8;
            let layer = layers[fi];
            let base = self.verts.len() as u32;
            for c in 0..4 {
                self.verts.push(ChunkVertex::pack(
                    [wx + pts[c][0], fy + pts[c][1], wz + pts[c][2]],
                    uvs[c][0],
                    uvs[c][1],
                    layer,
                    self.sky,
                    self.blk,
                    face_id,
                    3,
                    self.alpha,
                    self.cutout,
                    self.translucent,
                    self.tint,
                ));
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// Emit a double-sided quad (used for vines, ladders, cross plants, campfire fire).
    fn emit_double_quad(&mut self, pts: [[f32; 3]; 4], uvs: [[f32; 2]; 4], layer: u16, face_id: u8) {
        let base = self.verts.len() as u32;
        for c in 0..4 {
            self.verts.push(ChunkVertex::pack(
                [self.wx + pts[c][0], self.fy + pts[c][1], self.wz + pts[c][2]],
                uvs[c][0],
                uvs[c][1],
                layer,
                self.sky,
                self.blk,
                face_id,
                3,
                self.alpha,
                true,
                false,
                self.tint,
            ));
        }
        self.indices.extend_from_slice(&[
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
                let shape = block.shape();
                if shape == BlockShape::Air {
                    continue;
                }

                // Track live pie-chart block entity / particle emitter counts.
                match block {
                    BlockId::Furnace | BlockId::BlastFurnace | BlockId::Smoker => {
                        pie_counts.furnaces += 1;
                    }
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
                let is_trans = is_translucent_block(block);
                let is_cutout = is_cutout_block(block);
                let alpha: u8 = 255;

                let tint_for = |face: Face| -> [u8; 3] {
                    match block {
                        // Exact vanilla 1.16.1 BlockColors.java constant tints.
                        BlockId::SpruceLeaves => [97, 153, 97],
                        BlockId::BirchLeaves => [128, 167, 85],
                        BlockId::LilyPad => [32, 128, 48],
                        BlockId::MelonStem | BlockId::PumpkinStem => [224, 199, 28],
                        _ => match block.tint(face) {
                            TintKind::Grass => grass_tints[col_idx],
                            TintKind::Foliage => foliage_tints[col_idx],
                            TintKind::Water => [63, 118, 228],
                            TintKind::None => [255, 255, 255],
                        },
                    }
                };

                let sl = light.get_sky(x, y, z);
                let bl = light.get_block(x, y, z).max(block.light_emission());

                // Non-full custom shapes (Vanilla sub-boxes & auto-connecting fences/walls/panes).
                if !matches!(shape, BlockShape::FullCube | BlockShape::Fluid) {
                    let (verts, indices) = if is_trans {
                        (&mut translucent_verts, &mut translucent_indices)
                    } else {
                        (&mut opaque_verts, &mut opaque_indices)
                    };
                    let mut ctx = EmitCtx {
                        verts,
                        indices,
                        assets,
                        wx,
                        fy,
                        wz,
                        sky: sl,
                        blk: bl,
                        tint: tint_for(Face::North),
                        alpha,
                        cutout: is_cutout,
                        translucent: is_trans,
                    };

                    match shape {
                        BlockShape::CrossPlant => {
                            let layer = assets.layer_for(block, Face::North);
                            if matches!(
                                block,
                                BlockId::Wheat
                                    | BlockId::Carrots
                                    | BlockId::Potatoes
                                    | BlockId::Beetroots
                            ) {
                                // Vanilla 1.16.1 models/block/crop.json: 4 orthogonal planes
                                // at x/z = 4/16 & 12/16, shifted -1/16 Y to sit on Farmland.
                                emit_crop(&mut ctx, layer);
                            } else {
                                emit_cross(ctx.verts, ctx.indices, [wx, fy, wz], layer, sl, bl, ctx.tint);
                            }
                        }
                        BlockShape::SlabBottom => {
                            ctx.emit_box(block, 0.0, 0.0, 0.0, 1.0, 0.5, 1.0);
                        }
                        BlockShape::Path15 => {
                            let top_tint = tint_for(Face::Top);
                            ctx.tint = top_tint;
                            ctx.emit_box(block, 0.0, 0.0, 0.0, 1.0, 15.0 / 16.0, 1.0);
                        }
                        BlockShape::SnowLayer => {
                            ctx.emit_box(block, 0.0, 0.0, 0.0, 1.0, 0.125, 1.0);
                        }
                        BlockShape::Carpet => match block {
                            BlockId::LilyPad => {
                                // Vanilla 1.16.1 models/block/lily_pad.json: thin cutout quad at y=0.25/16.
                                let layer = assets.layer_for(block, Face::Top);
                                let y0 = 0.25 / 16.0;
                                ctx.emit_double_quad(
                                    [[0.0, y0, 1.0], [1.0, y0, 1.0], [1.0, y0, 0.0], [0.0, y0, 0.0]],
                                    FACE_UVS,
                                    layer,
                                    0,
                                );
                            }
                            BlockId::OakPressurePlate
                            | BlockId::SprucePressurePlate
                            | BlockId::AcaciaPressurePlate
                            | BlockId::StonePressurePlate => {
                                ctx.emit_box(block, 1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 1.0 / 16.0, 15.0 / 16.0);
                            }
                            BlockId::JungleButton | BlockId::StoneButton => {
                                ctx.emit_box(block, 5.0 / 16.0, 0.0, 6.0 / 16.0, 11.0 / 16.0, 2.0 / 16.0, 10.0 / 16.0);
                            }
                            _ => {
                                ctx.emit_box(block, 0.0, 0.0, 0.0, 1.0, 1.0 / 16.0, 1.0);
                            }
                        },
                        BlockShape::Stairs => {
                            ctx.emit_box(block, 0.0, 0.0, 0.0, 1.0, 0.5, 1.0);
                            ctx.emit_box(block, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0);
                        }
                        BlockShape::Fence => {
                            // Center 4x16x4 post.
                            ctx.emit_box(block, 6.0 / 16.0, 0.0, 6.0 / 16.0, 10.0 / 16.0, 1.0, 10.0 / 16.0);
                            let connects = |nx: i32, nz: i32| {
                                let nb = get_block_rel(chunk, neighbors, nx, y as i32, nz);
                                is_connector_neighbor(nb)
                            };
                            let (xi, zi) = (x as i32, z as i32);
                            if connects(xi, zi - 1) {
                                ctx.emit_box(block, 7.0 / 16.0, 6.0 / 16.0, 0.0, 9.0 / 16.0, 9.0 / 16.0, 6.0 / 16.0);
                                ctx.emit_box(block, 7.0 / 16.0, 12.0 / 16.0, 0.0, 9.0 / 16.0, 15.0 / 16.0, 6.0 / 16.0);
                            }
                            if connects(xi, zi + 1) {
                                ctx.emit_box(block, 7.0 / 16.0, 6.0 / 16.0, 10.0 / 16.0, 9.0 / 16.0, 9.0 / 16.0, 1.0);
                                ctx.emit_box(block, 7.0 / 16.0, 12.0 / 16.0, 10.0 / 16.0, 9.0 / 16.0, 15.0 / 16.0, 1.0);
                            }
                            if connects(xi - 1, zi) {
                                ctx.emit_box(block, 0.0, 6.0 / 16.0, 7.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0, 9.0 / 16.0);
                                ctx.emit_box(block, 0.0, 12.0 / 16.0, 7.0 / 16.0, 6.0 / 16.0, 15.0 / 16.0, 9.0 / 16.0);
                            }
                            if connects(xi + 1, zi) {
                                ctx.emit_box(block, 10.0 / 16.0, 6.0 / 16.0, 7.0 / 16.0, 1.0, 9.0 / 16.0, 9.0 / 16.0);
                                ctx.emit_box(block, 10.0 / 16.0, 12.0 / 16.0, 7.0 / 16.0, 1.0, 15.0 / 16.0, 9.0 / 16.0);
                            }
                        }
                        BlockShape::Wall => {
                            // Center 8x16x8 pillar.
                            ctx.emit_box(block, 4.0 / 16.0, 0.0, 4.0 / 16.0, 12.0 / 16.0, 1.0, 12.0 / 16.0);
                            let connects = |nx: i32, nz: i32| {
                                let nb = get_block_rel(chunk, neighbors, nx, y as i32, nz);
                                is_connector_neighbor(nb)
                            };
                            let (xi, zi) = (x as i32, z as i32);
                            if connects(xi, zi - 1) {
                                ctx.emit_box(block, 5.0 / 16.0, 0.0, 0.0, 11.0 / 16.0, 14.0 / 16.0, 4.0 / 16.0);
                            }
                            if connects(xi, zi + 1) {
                                ctx.emit_box(block, 5.0 / 16.0, 0.0, 12.0 / 16.0, 11.0 / 16.0, 14.0 / 16.0, 1.0);
                            }
                            if connects(xi - 1, zi) {
                                ctx.emit_box(block, 0.0, 0.0, 5.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 11.0 / 16.0);
                            }
                            if connects(xi + 1, zi) {
                                ctx.emit_box(block, 12.0 / 16.0, 0.0, 5.0 / 16.0, 1.0, 14.0 / 16.0, 11.0 / 16.0);
                            }
                        }
                        BlockShape::ThinPane => {
                            let (xi, zi) = (x as i32, z as i32);
                            match block {
                                BlockId::Chain => {
                                    // Vanilla 1.16.1 models/block/chain.json: two orthogonal 3x16 planes.
                                    let layer = assets.layer_for(block, Face::North);
                                    let x0 = 6.5 / 16.0;
                                    let x1 = 9.5 / 16.0;
                                    let ns_uv = [[0.0, 1.0], [3.0 / 16.0, 1.0], [3.0 / 16.0, 0.0], [0.0, 0.0]];
                                    let we_uv = [[3.0 / 16.0, 1.0], [6.0 / 16.0, 1.0], [6.0 / 16.0, 0.0], [3.0 / 16.0, 0.0]];
                                    ctx.emit_double_quad([[x0, 0.0, 0.5], [x1, 0.0, 0.5], [x1, 1.0, 0.5], [x0, 1.0, 0.5]], ns_uv, layer, 2);
                                    ctx.emit_double_quad([[0.5, 0.0, x0], [0.5, 0.0, x1], [0.5, 1.0, x1], [0.5, 1.0, x0]], we_uv, layer, 4);
                                }
                                BlockId::Ladder | BlockId::Vine => {
                                    let layer = assets.layer_for(block, Face::North);
                                    let uvs = FACE_UVS;
                                    let o = 0.04;
                                    if get_block_rel(chunk, neighbors, xi, y as i32, zi - 1).is_opaque() {
                                        ctx.emit_double_quad([[0.0, 0.0, o], [1.0, 0.0, o], [1.0, 1.0, o], [0.0, 1.0, o]], uvs, layer, 2);
                                    } else if get_block_rel(chunk, neighbors, xi, y as i32, zi + 1).is_opaque() {
                                        ctx.emit_double_quad([[1.0, 0.0, 1.0 - o], [0.0, 0.0, 1.0 - o], [0.0, 1.0, 1.0 - o], [1.0, 1.0, 1.0 - o]], uvs, layer, 3);
                                    } else if get_block_rel(chunk, neighbors, xi - 1, y as i32, zi).is_opaque() {
                                        ctx.emit_double_quad([[o, 0.0, 1.0], [o, 0.0, 0.0], [o, 1.0, 0.0], [o, 1.0, 1.0]], uvs, layer, 4);
                                    } else {
                                        ctx.emit_double_quad([[1.0 - o, 0.0, 0.0], [1.0 - o, 0.0, 1.0], [1.0 - o, 1.0, 1.0], [1.0 - o, 1.0, 0.0]], uvs, layer, 5);
                                    }
                                }
                                BlockId::OakWallSign | BlockId::SpruceWallSign => {
                                    ctx.emit_box(block, 1.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0, 12.0 / 16.0, 1.0);
                                }
                                BlockId::WhiteWallBanner | BlockId::BrownWallBanner => {
                                    ctx.emit_box(block, 1.0 / 16.0, 0.0, 14.0 / 16.0, 15.0 / 16.0, 1.0, 1.0);
                                }
                                _ => {
                                    // Glass panes & iron bars: 2px thin auto-connecting pane.
                                    ctx.emit_box(block, 7.0 / 16.0, 0.0, 7.0 / 16.0, 9.0 / 16.0, 1.0, 9.0 / 16.0);
                                    let connects = |nx: i32, nz: i32| {
                                        let nb = get_block_rel(chunk, neighbors, nx, y as i32, nz);
                                        is_connector_neighbor(nb)
                                    };
                                    if connects(xi, zi - 1) {
                                        ctx.emit_box(block, 7.0 / 16.0, 0.0, 0.0, 9.0 / 16.0, 1.0, 7.0 / 16.0);
                                    }
                                    if connects(xi, zi + 1) {
                                        ctx.emit_box(block, 7.0 / 16.0, 0.0, 9.0 / 16.0, 9.0 / 16.0, 1.0, 1.0);
                                    }
                                    if connects(xi - 1, zi) {
                                        ctx.emit_box(block, 0.0, 0.0, 7.0 / 16.0, 7.0 / 16.0, 1.0, 9.0 / 16.0);
                                    }
                                    if connects(xi + 1, zi) {
                                        ctx.emit_box(block, 9.0 / 16.0, 0.0, 7.0 / 16.0, 1.0, 1.0, 9.0 / 16.0);
                                    }
                                }
                            }
                        }
                        BlockShape::Torch => {
                            // Authentic Vanilla 2x10x2 torch model with exact flame/shaft UV crop.
                            let layer = assets.layer_for(block, Face::North);
                            let layers = [layer; 6];
                            let side_uv = [7.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0, 1.0];
                            let uv_rects = [
                                [7.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0, 8.0 / 16.0],  // Top (flame!)
                                [7.0 / 16.0, 13.0 / 16.0, 9.0 / 16.0, 15.0 / 16.0], // Bottom (template_torch.json)
                                side_uv,
                                side_uv,
                                side_uv,
                                side_uv,
                            ];
                            ctx.emit_box_uv_rects(
                                layers,
                                uv_rects,
                                7.0 / 16.0,
                                0.0,
                                7.0 / 16.0,
                                9.0 / 16.0,
                                10.0 / 16.0,
                                9.0 / 16.0,
                            );
                        }
                        BlockShape::Lantern => {
                            let layer = assets.layer_for(block, Face::North);
                            let layers = [layer; 6];
                            let above = get_block_rel(chunk, neighbors, x as i32, y as i32 + 1, z as i32);
                            let below = get_block_rel(chunk, neighbors, x as i32, y as i32 - 1, z as i32);
                            let hanging = !below.is_solid() && (above.is_solid() || above == BlockId::Chain);
                            let dy = if hanging { 1.0 / 16.0 } else { 0.0 };

                            let body_uvs = [
                                [0.0, 9.0 / 16.0, 6.0 / 16.0, 15.0 / 16.0],
                                [0.0, 9.0 / 16.0, 6.0 / 16.0, 15.0 / 16.0],
                                [0.0, 2.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0],
                                [0.0, 2.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0],
                                [0.0, 2.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0],
                                [0.0, 2.0 / 16.0, 6.0 / 16.0, 9.0 / 16.0],
                            ];
                            ctx.emit_box_uv_rects(
                                layers,
                                body_uvs,
                                5.0 / 16.0,
                                dy,
                                5.0 / 16.0,
                                11.0 / 16.0,
                                dy + 7.0 / 16.0,
                                11.0 / 16.0,
                            );
                            let cap_uvs = [
                                [1.0 / 16.0, 10.0 / 16.0, 5.0 / 16.0, 14.0 / 16.0],
                                [1.0 / 16.0, 10.0 / 16.0, 5.0 / 16.0, 14.0 / 16.0],
                                [1.0 / 16.0, 0.0, 5.0 / 16.0, 2.0 / 16.0],
                                [1.0 / 16.0, 0.0, 5.0 / 16.0, 2.0 / 16.0],
                                [1.0 / 16.0, 0.0, 5.0 / 16.0, 2.0 / 16.0],
                                [1.0 / 16.0, 0.0, 5.0 / 16.0, 2.0 / 16.0],
                            ];
                            ctx.emit_box_uv_rects(
                                layers,
                                cap_uvs,
                                6.0 / 16.0,
                                dy + 7.0 / 16.0,
                                6.0 / 16.0,
                                10.0 / 16.0,
                                dy + 9.0 / 16.0,
                                10.0 / 16.0,
                            );
                            if hanging {
                                // Vanilla 1.16.1 models/block/template_hanging_lantern.json.
                                let ns_uv = [[11.0 / 16.0, 5.0 / 16.0], [14.0 / 16.0, 5.0 / 16.0], [14.0 / 16.0, 1.0 / 16.0], [11.0 / 16.0, 1.0 / 16.0]];
                                let we_uv = [[11.0 / 16.0, 12.0 / 16.0], [14.0 / 16.0, 12.0 / 16.0], [14.0 / 16.0, 6.0 / 16.0], [11.0 / 16.0, 6.0 / 16.0]];
                                ctx.emit_double_quad(
                                    [[6.5 / 16.0, 11.0 / 16.0, 0.5], [9.5 / 16.0, 11.0 / 16.0, 0.5], [9.5 / 16.0, 15.0 / 16.0, 0.5], [6.5 / 16.0, 15.0 / 16.0, 0.5]],
                                    ns_uv,
                                    layer,
                                    2,
                                );
                                ctx.emit_double_quad(
                                    [[0.5, 10.0 / 16.0, 6.5 / 16.0], [0.5, 10.0 / 16.0, 9.5 / 16.0], [0.5, 1.0, 9.5 / 16.0], [0.5, 1.0, 6.5 / 16.0]],
                                    we_uv,
                                    layer,
                                    4,
                                );
                            } else {
                                // Vanilla 1.16.1 models/block/template_lantern.json top handle ring.
                                let ns_uv = [[11.0 / 16.0, 3.0 / 16.0], [14.0 / 16.0, 3.0 / 16.0], [14.0 / 16.0, 1.0 / 16.0], [11.0 / 16.0, 1.0 / 16.0]];
                                let we_uv = [[11.0 / 16.0, 12.0 / 16.0], [14.0 / 16.0, 12.0 / 16.0], [14.0 / 16.0, 10.0 / 16.0], [11.0 / 16.0, 10.0 / 16.0]];
                                ctx.emit_double_quad(
                                    [[6.5 / 16.0, 9.0 / 16.0, 0.5], [9.5 / 16.0, 9.0 / 16.0, 0.5], [9.5 / 16.0, 11.0 / 16.0, 0.5], [6.5 / 16.0, 11.0 / 16.0, 0.5]],
                                    ns_uv,
                                    layer,
                                    2,
                                );
                                ctx.emit_double_quad(
                                    [[0.5, 9.0 / 16.0, 6.5 / 16.0], [0.5, 9.0 / 16.0, 9.5 / 16.0], [0.5, 11.0 / 16.0, 9.5 / 16.0], [0.5, 11.0 / 16.0, 6.5 / 16.0]],
                                    we_uv,
                                    layer,
                                    4,
                                );
                            }
                        }
                        BlockShape::Bed => {
                            // Mattress box (3..9/16 high) in matching wool color.
                            ctx.emit_box(block, 0.0, 3.0 / 16.0, 0.0, 1.0, 9.0 / 16.0, 1.0);
                            // 4 oak wooden corner legs.
                            let leg = 3.0 / 16.0;
                            ctx.emit_box(BlockId::OakPlanks, 0.0, 0.0, 0.0, leg, leg, leg);
                            ctx.emit_box(BlockId::OakPlanks, 1.0 - leg, 0.0, 0.0, 1.0, leg, leg);
                            ctx.emit_box(BlockId::OakPlanks, 0.0, 0.0, 1.0 - leg, leg, leg, 1.0);
                            ctx.emit_box(BlockId::OakPlanks, 1.0 - leg, 0.0, 1.0 - leg, 1.0, leg, 1.0);
                        }
                        BlockShape::Chest => {
                            ctx.emit_box(block, 1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0);
                            // Front iron latch nub.
                            ctx.emit_box(BlockId::IronBlock, 7.0 / 16.0, 7.0 / 16.0, 0.0, 9.0 / 16.0, 11.0 / 16.0, 1.0 / 16.0);
                        }
                        BlockShape::Campfire => {
                            // Vanilla 1.16.1 models/block/template_campfire.json geometry.
                            let log_layer = assets.layer_for(BlockId::Campfire, Face::South);
                            let fire_layer = assets.layer_for(BlockId::Campfire, Face::Top);
                            ctx.emit_box_layers([log_layer; 6], 1.0 / 16.0, 0.0, 0.0, 5.0 / 16.0, 4.0 / 16.0, 1.0, true);
                            ctx.emit_box_layers([log_layer; 6], 11.0 / 16.0, 0.0, 0.0, 15.0 / 16.0, 4.0 / 16.0, 1.0, true);
                            ctx.emit_box_layers([log_layer; 6], 0.0, 3.0 / 16.0, 11.0 / 16.0, 1.0, 7.0 / 16.0, 15.0 / 16.0, true);
                            ctx.emit_box_layers([log_layer; 6], 0.0, 3.0 / 16.0, 1.0 / 16.0, 1.0, 7.0 / 16.0, 5.0 / 16.0, true);
                            ctx.emit_box_layers([log_layer; 6], 5.0 / 16.0, 0.0, 0.0, 11.0 / 16.0, 1.0 / 16.0, 1.0, true);
                            ctx.emit_double_quad([[0.8 / 16.0, 1.0 / 16.0, 0.5], [15.2 / 16.0, 1.0 / 16.0, 0.5], [15.2 / 16.0, 17.0 / 16.0, 0.5], [0.8 / 16.0, 17.0 / 16.0, 0.5]], FACE_UVS, fire_layer, 0);
                            ctx.emit_double_quad([[0.5, 1.0 / 16.0, 0.8 / 16.0], [0.5, 1.0 / 16.0, 15.2 / 16.0], [0.5, 17.0 / 16.0, 15.2 / 16.0], [0.5, 17.0 / 16.0, 0.8 / 16.0]], FACE_UVS, fire_layer, 0);
                        }
                        BlockShape::Door => {
                            ctx.emit_box_layers(
                                [assets.layer_for(block, Face::North); 6],
                                0.0,
                                0.0,
                                0.0,
                                1.0,
                                1.0,
                                3.0 / 16.0,
                                false,
                            );
                        }
                        BlockShape::Trapdoor => {
                            ctx.emit_box_layers(
                                [assets.layer_for(block, Face::Top); 6],
                                0.0,
                                0.0,
                                0.0,
                                1.0,
                                3.0 / 16.0,
                                1.0,
                                false,
                            );
                        }
                        BlockShape::Bell => {
                            // Bell body connected cleanly to crossbar at y=13..15/16 (bell_between_walls.json).
                            ctx.emit_box(block, 5.0 / 16.0, 3.0 / 16.0, 5.0 / 16.0, 11.0 / 16.0, 13.0 / 16.0, 11.0 / 16.0);
                            ctx.emit_box(block, 4.0 / 16.0, 1.0 / 16.0, 4.0 / 16.0, 12.0 / 16.0, 3.0 / 16.0, 12.0 / 16.0);
                            ctx.emit_box(BlockId::DarkOakPlanks, 0.0, 13.0 / 16.0, 7.0 / 16.0, 1.0, 15.0 / 16.0, 9.0 / 16.0);
                        }
                        BlockShape::Air | BlockShape::FullCube | BlockShape::Fluid => {}
                    }
                    continue;
                }

                // Vanilla 1.16.1 FluidState still height is 8/9 (~0.8889) with a 0.001 top offset.
                let y_top = match shape {
                    BlockShape::Fluid => {
                        let above = get_block_rel(chunk, neighbors, x as i32, y as i32 + 1, z as i32);
                        if above == block { 1.0 } else { (8.0 / 9.0) - 0.001 }
                    }
                    _ => 1.0,
                };

                let (verts, indices) = if is_trans {
                    (&mut translucent_verts, &mut translucent_indices)
                } else {
                    (&mut opaque_verts, &mut opaque_indices)
                };

                // Vanilla 1.16.1 models/block/cactus.json: top/bottom span [0,1];
                // only the perpendicular axis of each side face is inset 1/16.
                let is_cactus = block == BlockId::Cactus;
                let is_fluid = shape == BlockShape::Fluid;
                let self_emits = block.light_emission();

                for f_idx in 0..6usize {
                    let face = FACE_ORDER[f_idx];
                    let (dx, dy, dz) = FACE_NORMALS[f_idx];
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;

                    let neighbor = get_block_rel(chunk, neighbors, nx, ny, nz);
                    let cull_allowed = !is_cactus || matches!(face, Face::Top | Face::Bottom);
                    if cull_allowed && should_cull_face(block, neighbor, is_trans) {
                        continue;
                    }

                    let (mut nsl, mut nbl) = get_light_rel(light, neighbors, nx, ny, nz);
                    if is_fluid {
                        // FluidRenderer.java:275-283: max light between neighbor and neighbor.up().
                        let (usl, ubl) = get_light_rel(light, neighbors, nx, ny + 1, nz);
                        nsl = nsl.max(usl);
                        nbl = nbl.max(ubl);
                    }
                    let fbl = nbl.max(self_emits);

                    let layer = assets.layer_for(block, face);
                    let tint = tint_for(face);

                    // Vanilla 1.16.1 BlockModelRenderer.java: disable AO for fluids,
                    // translucent/cutout blocks, and emissive blocks (getLuminance() > 0).
                    let ao_vals = if !is_trans && !is_cutout && !is_fluid && !is_cactus && self_emits == 0 {
                        compute_face_ao(chunk, neighbors, x as i32, y as i32, z as i32, f_idx)
                    } else {
                        [3, 3, 3, 3]
                    };

                    let corners = FACE_CORNERS[f_idx];
                    let uvs = FACE_UVS;
                    let face_id = face_to_index(face) as u8;
                    let base = verts.len() as u32;
                    let inset = 1.0 / 16.0;

                    for c in 0..4 {
                        let [cx, cy, cz] = corners[c];
                        let px = if is_cactus && matches!(face, Face::East | Face::West) {
                            if cx > 0.5 { 1.0 - inset } else { inset }
                        } else {
                            cx
                        };
                        let pz = if is_cactus && matches!(face, Face::North | Face::South) {
                            if cz > 0.5 { 1.0 - inset } else { inset }
                        } else {
                            cz
                        };
                        let py = if cy > 0.5 { y_top } else { 0.0 };
                        verts.push(ChunkVertex::pack(
                            [wx + px, fy + py, wz + pz],
                            uvs[c][0],
                            uvs[c][1],
                            layer,
                            nsl,
                            fbl,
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

/// Vanilla 1.16.1 `models/block/crop.json`: 4 orthogonal planes shifted -1/16 Y
/// so wheat/carrots/potatoes/beetroots rest directly on 15/16-tall farmland.
fn emit_crop(ctx: &mut EmitCtx<'_>, layer: u16) {
    let y0 = -1.0 / 16.0;
    let y1 = 15.0 / 16.0;
    let a = 4.0 / 16.0;
    let b = 12.0 / 16.0;
    ctx.emit_double_quad([[a, y0, 0.0], [a, y0, 1.0], [a, y1, 1.0], [a, y1, 0.0]], FACE_UVS, layer, 4);
    ctx.emit_double_quad([[b, y0, 0.0], [b, y0, 1.0], [b, y1, 1.0], [b, y1, 0.0]], FACE_UVS, layer, 4);
    ctx.emit_double_quad([[0.0, y0, a], [1.0, y0, a], [1.0, y1, a], [0.0, y1, a]], FACE_UVS, layer, 2);
    ctx.emit_double_quad([[0.0, y0, b], [1.0, y0, b], [1.0, y1, b], [0.0, y1, b]], FACE_UVS, layer, 2);
}

#[inline]
fn is_connector_neighbor(nb: BlockId) -> bool {
    nb.is_opaque()
        || matches!(nb.shape(), BlockShape::Fence | BlockShape::Wall)
        || matches!(
            nb,
            BlockId::GlassPane
                | BlockId::WhiteStainedGlassPane
                | BlockId::OrangeStainedGlassPane
                | BlockId::YellowStainedGlassPane
                | BlockId::IronBars
        )
}

#[inline]
fn should_cull_face(self_block: BlockId, neighbor: BlockId, self_trans: bool) -> bool {
    if neighbor == BlockId::Air {
        return false;
    }
    if neighbor.is_opaque() {
        return true;
    }
    // Hide interior faces between identical fluids (Water-Water, Lava-Lava — FluidRenderer.java)
    // and identical transparent full-cube blocks (Glass, Ice, StainedGlass — TransparentBlock.java).
    if self_block.is_liquid()
        || self_trans
        || matches!(self_block, BlockId::Glass | BlockId::Cactus)
    {
        return neighbor == self_block;
    }
    false
}

#[inline]
pub fn is_translucent_block(b: BlockId) -> bool {
    // Matches Vanilla 1.16.1 RenderLayers.java: clear Glass/GlassPane are Cutout;
    // Water, Ice, and StainedGlass/StainedGlassPane are Translucent.
    matches!(
        b,
        BlockId::Water
            | BlockId::Ice
            | BlockId::WhiteStainedGlass
            | BlockId::OrangeStainedGlass
            | BlockId::YellowStainedGlass
            | BlockId::WhiteStainedGlassPane
            | BlockId::OrangeStainedGlassPane
            | BlockId::YellowStainedGlassPane
    )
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
            | BlockId::Glass
            | BlockId::GlassPane
            | BlockId::MobSpawner
            | BlockId::IronBars
            | BlockId::Chain
            | BlockId::Ladder
            | BlockId::Vine
            | BlockId::LilyPad
            | BlockId::Campfire
            | BlockId::Repeater
            | BlockId::Comparator
            | BlockId::Tripwire
    ) || matches!(
        b.shape(),
        BlockShape::CrossPlant
            | BlockShape::Torch
            | BlockShape::Lantern
            | BlockShape::Door
            | BlockShape::Trapdoor
    )
}

#[inline]
pub fn is_cross_model(b: BlockId) -> bool {
    matches!(b.shape(), BlockShape::CrossPlant)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::ChunkLight;

    #[test]
    fn chunk_vertex_size_is_24_bytes() {
        assert_eq!(std::mem::size_of::<ChunkVertex>(), 24);
    }

    #[test]
    fn fluid_and_transparent_culling_matches_1161() {
        // Adjacent identical fluids (Water-Water, Lava-Lava) cull interior faces.
        assert!(should_cull_face(BlockId::Water, BlockId::Water, true));
        assert!(should_cull_face(BlockId::Lava, BlockId::Lava, false));
        assert!(!should_cull_face(BlockId::Water, BlockId::Lava, true));
        assert!(!should_cull_face(BlockId::Lava, BlockId::Water, false));

        // Partial blocks never cull opaque neighbor faces.
        for partial in [
            BlockId::CobblestoneSlab,
            BlockId::OakStairs,
            BlockId::OakFence,
            BlockId::CobblestoneWall,
            BlockId::GrassPath,
            BlockId::Farmland,
            BlockId::Snow,
            BlockId::WhiteCarpet,
            BlockId::RedBed,
            BlockId::Chest,
            BlockId::Bell,
            BlockId::Lava,
            BlockId::Water,
        ] {
            assert!(
                !should_cull_face(BlockId::Stone, partial, false),
                "Stone face must not be culled behind {partial:?}"
            );
        }

        // Clear Glass culls Glass-Glass and belongs to cutout pass; stained glass & Ice are translucent.
        assert!(should_cull_face(BlockId::Glass, BlockId::Glass, false));
        assert!(is_cutout_block(BlockId::Glass));
        assert!(!is_translucent_block(BlockId::Glass));
        assert!(is_cutout_block(BlockId::GlassPane));
        assert!(!is_translucent_block(BlockId::GlassPane));
        assert!(is_cutout_block(BlockId::LilyPad));
        assert!(is_translucent_block(BlockId::Water));
        assert!(is_translucent_block(BlockId::Ice));
        assert!(is_translucent_block(BlockId::WhiteStainedGlass));
        assert!(is_translucent_block(BlockId::WhiteStainedGlassPane));

        // Stacked cactus culls shared Top/Bottom faces.
        assert!(should_cull_face(BlockId::Cactus, BlockId::Cactus, false));

        // Leaves keep interior faces (Fancy cutout behavior).
        assert!(!should_cull_face(BlockId::OakLeaves, BlockId::OakLeaves, false));
        assert!(is_cutout_block(BlockId::OakLeaves));

        // Panes/fences/walls do not connect to ladders, vines, or chains.
        assert!(!is_connector_neighbor(BlockId::Ladder));
        assert!(!is_connector_neighbor(BlockId::Vine));
        assert!(!is_connector_neighbor(BlockId::Chain));
        assert!(is_connector_neighbor(BlockId::IronBars));
        assert!(is_connector_neighbor(BlockId::GlassPane));
        assert!(is_connector_neighbor(BlockId::Stone));
    }

    #[test]
    fn lava_column_culls_interior_faces_and_uses_8_ninths_height() {
        let mut chunk = Chunk::empty(0, 0);
        chunk.set_block(4, 10, 4, BlockId::Lava);
        chunk.set_block(4, 11, 4, BlockId::Lava);
        let light = ChunkLight::new();
        let assets = AssetPack::fallback_only();
        let mesh = mesh_chunk(&chunk, &light, &NeighborChunks::none(), &assets);

        // 2 stacked lava blocks share 1 interior top/bottom seam -> 10 faces (40 verts), not 12 (48 verts).
        assert_eq!(mesh.opaque_verts.len(), 40);
        assert_eq!(mesh.opaque_indices.len(), 60);

        let max_y = mesh
            .opaque_verts
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let expected = 11.0 + (8.0 / 9.0) - 0.001;
        assert!((max_y - expected).abs() < 1e-4, "expected top {expected}, got {max_y}");

        // Lava is self-lit and must not get AO darkening (all AO = 3).
        for v in &mesh.opaque_verts {
            let ao = (v.light_ao_face >> 11) & 3;
            assert_eq!(ao, 3);
        }
    }

    #[test]
    fn crop_rests_on_farmland_and_chain_is_narrow() {
        let mut chunk = Chunk::empty(0, 0);
        chunk.set_block(2, 10, 2, BlockId::Wheat);
        chunk.set_block(5, 10, 5, BlockId::Chain);
        let light = ChunkLight::new();
        let assets = AssetPack::fallback_only();
        let mesh = mesh_chunk(&chunk, &light, &NeighborChunks::none(), &assets);

        // Wheat = 4 double-sided quads (16 verts), Chain = 2 double-sided quads (8 verts).
        assert_eq!(mesh.opaque_verts.len(), 24);
        let min_wheat_y = mesh
            .opaque_verts
            .iter()
            .filter(|v| v.pos[0] < 3.5)
            .map(|v| v.pos[1])
            .fold(f32::INFINITY, f32::min);
        assert!((min_wheat_y - (10.0 - 1.0 / 16.0)).abs() < 1e-4);

        let chain_xs: Vec<f32> = mesh
            .opaque_verts
            .iter()
            .filter(|v| v.pos[0] > 4.5)
            .map(|v| v.pos[0])
            .collect();
        let min_x = chain_xs.iter().copied().fold(f32::INFINITY, f32::min);
        let max_x = chain_xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!((min_x - (5.0 + 6.5 / 16.0)).abs() < 1e-4);
        assert!((max_x - (5.0 + 9.5 / 16.0)).abs() < 1e-4);
    }

    #[test]
    fn emissive_blocks_disable_ao() {
        let mut chunk = Chunk::empty(0, 0);
        chunk.set_block(4, 10, 4, BlockId::Glowstone);
        // Place opaque block adjacent to upper corner that would normally darken AO.
        chunk.set_block(5, 11, 4, BlockId::Stone);
        chunk.set_block(4, 11, 5, BlockId::Stone);
        let light = ChunkLight::new();
        let assets = AssetPack::fallback_only();
        let mesh = mesh_chunk(&chunk, &light, &NeighborChunks::none(), &assets);

        for v in &mesh.opaque_verts {
            // Glowstone vertices live inside [4..5, 10..11, 4..5]
            if v.pos[0] <= 5.0 && v.pos[1] <= 11.0 && v.pos[2] <= 5.0 {
                // Only check faces belonging to Glowstone itself (all emitted vertices have block_light=15).
                let bl = (v.light_ao_face >> 4) & 0xF;
                if bl == 15 {
                    assert_eq!((v.light_ao_face >> 11) & 3, 3);
                }
            }
        }
    }
}
