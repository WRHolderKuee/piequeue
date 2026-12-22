//! Fast Dual Front+Back CPU Voxel Preview Renderer for Screen 2 (SeedQueue Wall).
//!
//! Pure-Rust thread-safe Amanatides-Woo DDA voxel raycaster:
//! - Flat contiguous `ChunkGrid` (zero `HashMap`/SipHash lookups per ray step!).
//! - Cached current chunk across steps + 16-bit uniform-Air section fast-skip!
//! - Smart `pick_best_front_yaw` aiming toward the nearest speedrun structure
//!   (blacksmith/village, ruined portal, monument, igloo, desert pyramid, shipwreck)
//!   falling back to an 8-ray horizon check!
//! - Samples real `client.jar` block textures + biome colormaps + exact vanilla leaf tints.
//! - Supports Quake Pro FOV (110°) & stretched aspect ratio!

use std::time::Instant;

use glam::Vec3;
use mc116::biomes::BiomeId;
use mc116::blocks::{BlockId, Face, TintKind};
use mc116::structures::{StructureHit, StructureKind};
use mc116::terrain::{Chunk, WorldGen};
use rayon::prelude::*;

use crate::assets::AssetPack;
use crate::mesh::biome_climate;

/// Configuration for dual front+back preview rendering.
#[derive(Clone, Debug)]
pub struct PreviewConfig {
    pub width: u32,
    pub height: u32,
    /// Vertical FOV in degrees (e.g. `110.0` for Quake Pro feel, or `70.0` vanilla).
    pub fov_deg: f32,
    /// Horizontal stretch multiplier (`1.0` = normal, `1.25` / `1.6` = MCSR stretched res).
    pub stretched_aspect: f32,
    /// Maximum ray distance in blocks.
    pub max_dist: f32,
    /// Radius in chunks generated around spawn (`2` = 5x5 chunks, `3` = 7x7 chunks).
    pub chunk_radius: i32,
    /// Camera pitch in degrees (slight downward tilt shows terrain nicely).
    pub pitch_deg: f32,
    /// Extra camera height above spawn surface.
    pub eye_height: f32,
    /// Override front camera yaw in degrees (`None` = aim at nearest structure / open horizon).
    pub front_yaw_deg: Option<f32>,
    /// Minecraft Brightness / Gamma (`0.0` = Moody, `1.0` = Bright).
    pub gamma: f32,
    /// Enable distance horizon fog in previews.
    pub fog_enabled: bool,
    /// Optional independent Back-preview overrides (when `None`, mirrors Front settings).
    pub back_fov_deg: Option<f32>,
    pub back_pitch_deg: Option<f32>,
    pub back_eye_height: Option<f32>,
    pub back_gamma: Option<f32>,
    pub back_fog_enabled: Option<bool>,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            width: 320,
            height: 180,
            fov_deg: 110.0,
            stretched_aspect: 1.0,
            max_dist: 56.0,
            chunk_radius: 3,
            pitch_deg: -10.0,
            eye_height: 3.5,
            front_yaw_deg: None,
            gamma: 0.5,
            fog_enabled: true,
            back_fov_deg: None,
            back_pitch_deg: None,
            back_eye_height: None,
            back_gamma: None,
            back_fog_enabled: None,
        }
    }
}

/// Crisp RGBA8 image buffer ready to upload as an `egui::ColorImage` or save as PNG.
#[derive(Clone, Debug)]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Paired Front + Back views of a single seed's spawn area.
#[derive(Clone, Debug)]
pub struct DualPreview {
    pub seed: i64,
    pub spawn: [i32; 3],
    pub front_yaw_deg: f32,
    pub front: PreviewImage,
    pub back: PreviewImage,
    pub render_ms: f32,
}

/// Contiguous `(side x side)` chunk grid eliminating per-step `HashMap` hashing.
struct ChunkGrid {
    x0: i32,
    z0: i32,
    side: i32,
    chunks: Vec<Chunk>,
    /// Bit `sy` is `1` when section `sy` (`0..16`) is uniform `BlockId::Air`.
    air_masks: Vec<u16>,
}

impl ChunkGrid {
    fn generate(world: &WorldGen, scx: i32, scz: i32, radius: i32) -> Self {
        let r = radius.clamp(1, 5);
        let side = 2 * r + 1;
        let x0 = scx - r;
        let z0 = scz - r;
        let total = (side * side) as usize;
        let mut chunks = Vec::with_capacity(total);
        let mut air_masks = Vec::with_capacity(total);

        for dz in 0..side {
            for dx in 0..side {
                let ch = world.generate_chunk(x0 + dx, z0 + dz);
                let mut mask = 0u16;
                for sy in 0..ch.sections.len().min(16) {
                    if ch.sections[sy].uniform_block() == Some(BlockId::Air) {
                        mask |= 1u16 << sy;
                    }
                }
                air_masks.push(mask);
                chunks.push(ch);
            }
        }
        Self {
            x0,
            z0,
            side,
            chunks,
            air_masks,
        }
    }

    #[inline]
    fn idx(&self, cx: i32, cz: i32) -> Option<usize> {
        let rx = cx - self.x0;
        let rz = cz - self.z0;
        if rx >= 0 && rx < self.side && rz >= 0 && rz < self.side {
            Some((rz * self.side + rx) as usize)
        } else {
            None
        }
    }

    #[inline]
    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if !(0..256).contains(&wy) {
            return BlockId::Air;
        }
        let cx = wx >> 4;
        let cz = wz >> 4;
        if let Some(i) = self.idx(cx, cz) {
            let sy = (wy >> 4) as usize;
            if (self.air_masks[i] >> sy) & 1 != 0 {
                return BlockId::Air;
            }
            self.chunks[i].get_block((wx & 15) as usize, wy as usize, (wz & 15) as usize)
        } else {
            BlockId::Air
        }
    }

    #[inline]
    fn get_biome(&self, wx: i32, wz: i32) -> BiomeId {
        let cx = wx >> 4;
        let cz = wz >> 4;
        if let Some(i) = self.idx(cx, cz) {
            self.chunks[i].biome_at((wx & 15) as usize, (wz & 15) as usize)
        } else {
            BiomeId(1)
        }
    }
}

/// Render BOTH a Front view and a Back view (`yaw + 180°`) for `seed`.
pub fn render_dual_preview(seed: i64, assets: &AssetPack, cfg: &PreviewConfig) -> DualPreview {
    let t0 = Instant::now();
    let world = WorldGen::new(seed);
    let sp = world.spawn();
    let spawn = [sp.spawn_x, sp.spawn_y, sp.spawn_z];
    let scx = sp.spawn_x.div_euclid(16);
    let scz = sp.spawn_z.div_euclid(16);

    let grid = ChunkGrid::generate(&world, scx, scz, cfg.chunk_radius);

    let ground_hint = world.surface_height_at(sp.spawn_x, sp.spawn_z).max(sp.spawn_y);
    let cam_pos = find_clear_camera_pos(&grid, sp.spawn_x, sp.spawn_z, ground_hint, cfg.eye_height);

    // Aim Front view toward nearest notable structure (or best open horizon via 8-ray check).
    let front_yaw = cfg
        .front_yaw_deg
        .unwrap_or_else(|| pick_best_front_yaw(&grid, cam_pos, world.structures_near_spawn()));
    let back_yaw = (front_yaw + 180.0).rem_euclid(360.0);

    let front = raycast_view(&grid, cam_pos, front_yaw, cfg.pitch_deg, assets, cfg);
    let back_cam_pos = if let Some(b_eye) = cfg.back_eye_height {
        find_clear_camera_pos(&grid, sp.spawn_x, sp.spawn_z, ground_hint, b_eye)
    } else {
        cam_pos
    };
    let mut back_cfg = cfg.clone();
    if let Some(v) = cfg.back_fov_deg { back_cfg.fov_deg = v; }
    if let Some(v) = cfg.back_gamma { back_cfg.gamma = v; }
    if let Some(v) = cfg.back_fog_enabled { back_cfg.fog_enabled = v; }
    let back_pitch = cfg.back_pitch_deg.unwrap_or(cfg.pitch_deg);
    let back = raycast_view(&grid, back_cam_pos, back_yaw, back_pitch, assets, &back_cfg);

    DualPreview {
        seed,
        spawn,
        front_yaw_deg: front_yaw,
        front,
        back,
        render_ms: t0.elapsed().as_secs_f32() * 1000.0,
    }
}

/// Parallel batch renderer for populating SeedQueue Screen 2 walls across all CPU cores.
pub fn render_dual_preview_batch(
    seeds: &[i64],
    assets: &AssetPack,
    cfg: &PreviewConfig,
) -> Vec<DualPreview> {
    seeds
        .par_iter()
        .map(|&s| render_dual_preview(s, assets, cfg))
        .collect()
}

/// Prefer aiming toward the nearest speedrun structure (within ~96 m), prioritizing blacksmiths,
/// ruined portals, monuments, and igloos; fall back to an 8-ray open-horizon score.
fn pick_best_front_yaw(grid: &ChunkGrid, origin: Vec3, structures: &[StructureHit]) -> f32 {
    let mut best_struct_yaw: Option<f32> = None;
    let mut best_priority = f32::INFINITY;

    for s in structures {
        let base_weight = match s.kind {
            StructureKind::Village if s.likely_blacksmith => 0.45,
            StructureKind::Village => 0.85,
            StructureKind::RuinedPortal => 0.65,
            StructureKind::OceanMonument => 0.70,
            StructureKind::Igloo => 0.80,
            StructureKind::DesertPyramid => 0.85,
            StructureKind::Shipwreck => 0.95,
            StructureKind::BuriedTreasure => 1.05,
            _ => 1.25,
        };
        let dx = (s.block_x as f32 + 0.5) - origin.x;
        let dz = (s.block_z as f32 + 0.5) - origin.z;
        let dist = (dx * dx + dz * dz).sqrt();
        if (6.0..=96.0).contains(&dist) {
            let score = dist * base_weight;
            if score < best_priority {
                best_priority = score;
                // Matches forward = (-sin(yaw), 0, cos(yaw)).
                best_struct_yaw = Some((-dx).atan2(dz).to_degrees().rem_euclid(360.0));
            }
        }
    }
    if let Some(yaw) = best_struct_yaw {
        return yaw;
    }

    // Fallback: 8-ray horizon check favoring open views or visible structure blocks.
    let mut best_yaw = 0.0f32;
    let mut best_score = -1.0f32;
    for k in 0..8 {
        let yaw = k as f32 * 45.0;
        let rad = yaw.to_radians();
        let dir = Vec3::new(-rad.sin(), -0.08, rad.cos()).normalize();
        let mut score = 0.0f32;
        for step in 2..=32 {
            let p = origin + dir * step as f32;
            let b = grid.get_block(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            if b == BlockId::Air {
                score += 1.0;
            } else {
                score += match b {
                    BlockId::Lava
                    | BlockId::Obsidian
                    | BlockId::CryingObsidian
                    | BlockId::Furnace
                    | BlockId::OakPlanks
                    | BlockId::SprucePlanks
                    | BlockId::Prismarine
                    | BlockId::SeaLantern => 18.0,
                    BlockId::Water => 4.0,
                    _ => 0.0,
                };
                break;
            }
        }
        if score > best_score {
            best_score = score;
            best_yaw = yaw;
        }
    }
    best_yaw
}

fn raycast_view(
    grid: &ChunkGrid,
    origin: Vec3,
    yaw_deg: f32,
    pitch_deg: f32,
    assets: &AssetPack,
    cfg: &PreviewConfig,
) -> PreviewImage {
    let w = cfg.width.max(16);
    let h = cfg.height.max(16);
    let mut rgba = vec![0u8; (w * h * 4) as usize];

    let yaw = yaw_deg.to_radians();
    let pitch = pitch_deg.to_radians();
    let forward = Vec3::new(
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
    .normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();

    let tan_half_fov = (cfg.fov_deg.clamp(45.0, 130.0).to_radians() * 0.5).tan();
    let aspect = (w as f32 / h as f32) * cfg.stretched_aspect.clamp(0.5, 2.5);
    let max_dist = cfg.max_dist.max(16.0);
    let fog_start = if cfg.fog_enabled { max_dist * 0.52 } else { max_dist * 10.0 };
    let fog_rgb = [186.0f32, 214.0, 245.0];
    let gamma_boost = 0.72 + cfg.gamma.clamp(0.0, 1.0) * 0.52; // Moody (0.72x) .. Bright (1.24x)

    for py in 0..h {
        let ndc_y = 1.0 - 2.0 * ((py as f32 + 0.5) / h as f32);
        let up_term = up * (ndc_y * tan_half_fov);
        for px in 0..w {
            let ndc_x = 2.0 * ((px as f32 + 0.5) / w as f32) - 1.0;
            let dir = (forward + right * (ndc_x * aspect * tan_half_fov) + up_term).normalize();

            let rgb = trace_ray(grid, origin, dir, max_dist, fog_start, fog_rgb, gamma_boost, assets);
            let idx = ((py * w + px) * 4) as usize;
            rgba[idx] = rgb[0];
            rgba[idx + 1] = rgb[1];
            rgba[idx + 2] = rgb[2];
            rgba[idx + 3] = 255;
        }
    }

    PreviewImage { width: w, height: h, rgba }
}

#[inline]
fn sky_color(dir_y: f32) -> [f32; 3] {
    let t = dir_y.clamp(0.0, 1.0).powf(0.55);
    let horizon = [196.0, 222.0, 248.0];
    let zenith = [110.0, 158.0, 236.0];
    [
        horizon[0] + (zenith[0] - horizon[0]) * t,
        horizon[1] + (zenith[1] - horizon[1]) * t,
        horizon[2] + (zenith[2] - horizon[2]) * t,
    ]
}

fn trace_ray(
    grid: &ChunkGrid,
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    fog_start: f32,
    fog_rgb: [f32; 3],
    gamma_boost: f32,
    assets: &AssetPack,
) -> [u8; 3] {
    let mut vx = origin.x.floor() as i32;
    let mut vy = origin.y.floor() as i32;
    let mut vz = origin.z.floor() as i32;

    let step_x = if dir.x >= 0.0 { 1 } else { -1 };
    let step_y = if dir.y >= 0.0 { 1 } else { -1 };
    let step_z = if dir.z >= 0.0 { 1 } else { -1 };

    let t_delta_x = if dir.x.abs() > 1e-6 { (1.0 / dir.x).abs() } else { f32::INFINITY };
    let t_delta_y = if dir.y.abs() > 1e-6 { (1.0 / dir.y).abs() } else { f32::INFINITY };
    let t_delta_z = if dir.z.abs() > 1e-6 { (1.0 / dir.z).abs() } else { f32::INFINITY };

    let mut t_max_x = if dir.x >= 0.0 {
        ((vx + 1) as f32 - origin.x) * t_delta_x
    } else {
        (origin.x - vx as f32) * t_delta_x
    };
    let mut t_max_y = if dir.y >= 0.0 {
        ((vy + 1) as f32 - origin.y) * t_delta_y
    } else {
        (origin.y - vy as f32) * t_delta_y
    };
    let mut t_max_z = if dir.z >= 0.0 {
        ((vz + 1) as f32 - origin.z) * t_delta_z
    } else {
        (origin.z - vz as f32) * t_delta_z
    };

    let mut dist = 0.0f32;
    let mut last_face = Face::Top;
    let mut water_tint_accum: Option<[f32; 3]> = None;

    // Cache current chunk index & air mask across adjacent DDA steps.
    let mut cached_cx = i32::MIN;
    let mut cached_cz = i32::MIN;
    let mut cached_idx: Option<usize> = None;
    let mut cached_mask = 0u16;

    let inv_fog_span = 1.0 / (max_dist - fog_start).max(1.0);

    for _ in 0..160 {
        if dist > max_dist || !(0..256).contains(&vy) {
            break;
        }
        let cx = vx >> 4;
        let cz = vz >> 4;
        if cx != cached_cx || cz != cached_cz {
            cached_cx = cx;
            cached_cz = cz;
            cached_idx = grid.idx(cx, cz);
            cached_mask = cached_idx.map(|i| grid.air_masks[i]).unwrap_or(u16::MAX);
        }

        let b = if let Some(i) = cached_idx {
            let sy = (vy >> 4) as usize;
            if (cached_mask >> sy) & 1 != 0 {
                BlockId::Air
            } else {
                grid.chunks[i].get_block((vx & 15) as usize, vy as usize, (vz & 15) as usize)
            }
        } else {
            BlockId::Air
        };

        if b != BlockId::Air {
            let hit = origin + dir * dist;
            let fx = (hit.x - vx as f32).clamp(0.0, 1.0);
            let fy = (hit.y - vy as f32).clamp(0.0, 1.0);
            let fz = (hit.z - vz as f32).clamp(0.0, 1.0);

            let (u, v) = match last_face {
                Face::Top | Face::Bottom => (fx, fz),
                Face::North | Face::South => (fx, 1.0 - fy),
                Face::East | Face::West => (fz, 1.0 - fy),
            };

            let layer = assets.layer_for(b, last_face);
            let tex = assets.sample_texel(layer, u, v);
            let tint = match b {
                // Exact vanilla 1.16.1 constant foliage tints for spruce/birch leaves.
                BlockId::SpruceLeaves => [97, 153, 97],
                BlockId::BirchLeaves => [128, 167, 85],
                _ => match b.tint(last_face) {
                    TintKind::None => [255, 255, 255],
                    TintKind::Water => [63, 118, 228],
                    kind => {
                        let biome = grid.get_biome(vx, vz);
                        let (t, d) = biome_climate(biome);
                        assets.sample_tint(kind, t, d)
                    }
                },
            };

            let shade: f32 = match last_face {
                Face::Top => 1.00,
                Face::Bottom => 0.52,
                Face::North | Face::South => 0.80,
                Face::East | Face::West => 0.65,
            };

            let emit = b.light_emission() as f32 / 15.0;
            let light = (shade * gamma_boost).max(0.5 + emit * 0.65).min(1.35);

            let mut cr = tex[0] as f32 * (tint[0] as f32 / 255.0) * light;
            let mut cg = tex[1] as f32 * (tint[1] as f32 / 255.0) * light;
            let mut cb = tex[2] as f32 * (tint[2] as f32 / 255.0) * light;

            if b == BlockId::Water {
                if water_tint_accum.is_none() {
                    let fog_t = ((dist - fog_start) * inv_fog_span).clamp(0.0, 1.0);
                    let ff = fog_t * fog_t;
                    cr += (fog_rgb[0] - cr) * ff;
                    cg += (fog_rgb[1] - cg) * ff;
                    cb += (fog_rgb[2] - cb) * ff;
                    water_tint_accum = Some([cr, cg, cb]);
                }
            } else if tex[3] >= 40 {
                let fog_t = ((dist - fog_start) * inv_fog_span).clamp(0.0, 1.0);
                let ff = fog_t * fog_t;
                cr += (fog_rgb[0] - cr) * ff;
                cg += (fog_rgb[1] - cg) * ff;
                cb += (fog_rgb[2] - cb) * ff;

                if let Some([wr, wg, wb]) = water_tint_accum {
                    cr = wr * 0.62 + cr * 0.38;
                    cg = wg * 0.62 + cg * 0.38;
                    cb = wb * 0.62 + cb * 0.38;
                }
                return [
                    cr.clamp(0.0, 255.0) as u8,
                    cg.clamp(0.0, 255.0) as u8,
                    cb.clamp(0.0, 255.0) as u8,
                ];
            }
        }

        // Advance Amanatides-Woo DDA.
        if t_max_x < t_max_y {
            if t_max_x < t_max_z {
                dist = t_max_x;
                t_max_x += t_delta_x;
                vx += step_x;
                last_face = if step_x > 0 { Face::West } else { Face::East };
            } else {
                dist = t_max_z;
                t_max_z += t_delta_z;
                vz += step_z;
                last_face = if step_z > 0 { Face::North } else { Face::South };
            }
        } else if t_max_y < t_max_z {
            dist = t_max_y;
            t_max_y += t_delta_y;
            vy += step_y;
            last_face = if step_y > 0 { Face::Bottom } else { Face::Top };
        } else {
            dist = t_max_z;
            t_max_z += t_delta_z;
            vz += step_z;
            last_face = if step_z > 0 { Face::North } else { Face::South };
        }
    }

    if let Some([wr, wg, wb]) = water_tint_accum {
        return [
            wr.clamp(0.0, 255.0) as u8,
            wg.clamp(0.0, 255.0) as u8,
            wb.clamp(0.0, 255.0) as u8,
        ];
    }
    let sky = sky_color(dir.y);
    [sky[0] as u8, sky[1] as u8, sky[2] as u8]
}

/// Find a guaranteed unobstructed camera position above actual generated terrain/trees/structures.
fn find_clear_camera_pos(
    grid: &ChunkGrid,
    spawn_x: i32,
    spawn_z: i32,
    ground_hint: i32,
    eye_height: f32,
) -> Vec3 {
    let is_clear = |x: i32, y: i32, z: i32| -> bool {
        let b = grid.get_block(x, y, z);
        b == BlockId::Air || b == BlockId::Water
    };
    let is_clear_halo = |x: i32, y: i32, z: i32| -> bool {
        is_clear(x, y, z)
            && is_clear(x + 1, y, z)
            && is_clear(x - 1, y, z)
            && is_clear(x, y, z + 1)
            && is_clear(x, y, z - 1)
            && is_clear(x, y + 1, z)
    };
    let column_top_y = |x: i32, z: i32| -> i32 {
        for y in (1..250).rev() {
            let b = grid.get_block(x, y, z);
            if b != BlockId::Air && b != BlockId::Grass && b != BlockId::Snow && b != BlockId::DeadBush {
                return y;
            }
        }
        ground_hint.max(62)
    };

    let offsets = [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2), (3, 3), (-3, -3)];
    let base_extra = eye_height.max(3.0).ceil() as i32;
    let mut best_pos = Vec3::new(
        spawn_x as f32 + 0.5,
        (column_top_y(spawn_x, spawn_z) + 1) as f32 + eye_height.max(3.0),
        spawn_z as f32 + 0.5,
    );

    for &(ox, oz) in &offsets {
        let x = spawn_x + ox;
        let z = spawn_z + oz;
        let top_y = column_top_y(x, z);
        for extra in [base_extra, base_extra + 2, base_extra + 5, base_extra + 9] {
            let cy = (top_y + extra).min(245);
            if is_clear_halo(x, cy, z) {
                return Vec3::new(x as f32 + 0.5, cy as f32 + 0.5, z as f32 + 0.5);
            }
        }
        if ox == 0 && oz == 0 {
            best_pos.y = (top_y + base_extra + 6).min(245) as f32 + 0.5;
        }
    }
    best_pos
}
