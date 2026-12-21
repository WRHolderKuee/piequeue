//! Fast Dual Front+Back CPU Voxel Preview Renderer for Screen 2 (SeedQueue Wall).
//!
//! Pure-Rust thread-safe Amanatides-Woo DDA voxel raycaster:
//! - Uses `mc116::WorldGen` for real 1.16.1 terrain around spawn.
//! - Samples real `client.jar` block textures + biome colormaps when provided (with `avg_rgb()` fallback).
//! - Renders BOTH Front view (yaw) and Back view (yaw + 180°) with zero GPU context switching.
//! - Safe across parallel `rayon` threads; supports Quake Pro FOV (110°) & stretched aspect ratio!

use std::collections::HashMap;
use std::time::Instant;

use glam::Vec3;
use mc116::blocks::{BlockId, Face, TintKind};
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
    /// Override front camera yaw in degrees (`None` = auto-face open/interesting direction).
    pub front_yaw_deg: Option<f32>,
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

/// Render BOTH a Front view and a Back view (`yaw + 180°`) for `seed`.
pub fn render_dual_preview(seed: i64, assets: &AssetPack, cfg: &PreviewConfig) -> DualPreview {
    let t0 = Instant::now();
    let world = WorldGen::new(seed);
    let sp = world.spawn();
    let spawn = [sp.spawn_x, sp.spawn_y, sp.spawn_z];
    let scx = sp.spawn_x.div_euclid(16);
    let scz = sp.spawn_z.div_euclid(16);

    // Generate compact local chunk grid around spawn (only what rays can hit!).
    let r = cfg.chunk_radius.clamp(1, 5);
    let mut chunks: HashMap<(i32, i32), Chunk> = HashMap::with_capacity(((2 * r + 1) * (2 * r + 1)) as usize);
    for dz in -r..=r {
        for dx in -r..=r {
            let cx = scx + dx;
            let cz = scz + dz;
            chunks.insert((cx, cz), world.generate_chunk(cx, cz));
        }
    }

    let ground_y = world.surface_height_at(sp.spawn_x, sp.spawn_z) as f32;
    let cam_pos = Vec3::new(
        sp.spawn_x as f32 + 0.5,
        ground_y.max(sp.spawn_y as f32) + cfg.eye_height,
        sp.spawn_z as f32 + 0.5,
    );

    // Pick a crisp front yaw (or respect explicit override).
    let front_yaw = cfg.front_yaw_deg.unwrap_or_else(|| pick_best_front_yaw(&chunks, cam_pos));
    let back_yaw = (front_yaw + 180.0).rem_euclid(360.0);

    let front = raycast_view(&chunks, cam_pos, front_yaw, cfg.pitch_deg, assets, cfg);
    let back = raycast_view(&chunks, cam_pos, back_yaw, cfg.pitch_deg, assets, cfg);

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

/// Sample 4 cardinal directions and favor the sightline that shows nearby non-terrain landmarks
/// or open horizon rather than immediately staring into a cliff wall.
fn pick_best_front_yaw(chunks: &HashMap<(i32, i32), Chunk>, origin: Vec3) -> f32 {
    let candidates = [0.0f32, 90.0, 180.0, 270.0];
    let mut best_yaw = 0.0f32;
    let mut best_score = -1.0f32;

    for &yaw in &candidates {
        let rad = yaw.to_radians();
        let dir = Vec3::new(-rad.sin(), -0.08, rad.cos()).normalize();
        let mut score = 0.0f32;
        for step in 2..=32 {
            let p = origin + dir * step as f32;
            let b = get_block_map(chunks, p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            if b == BlockId::Air {
                score += 1.0;
            } else {
                // Big bonus for seeing structures / lava / portal / water!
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
    chunks: &HashMap<(i32, i32), Chunk>,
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
    let world_up = Vec3::Y;
    let right = forward.cross(world_up).normalize();
    let up = right.cross(forward).normalize();

    let tan_half_fov = (cfg.fov_deg.clamp(45.0, 130.0).to_radians() * 0.5).tan();
    let aspect = (w as f32 / h as f32) * cfg.stretched_aspect.clamp(0.5, 2.5);
    let max_dist = cfg.max_dist.max(16.0);
    let fog_start = max_dist * 0.52;
    let fog_rgb = [186.0f32, 214.0, 245.0];

    for py in 0..h {
        let ndc_y = 1.0 - 2.0 * ((py as f32 + 0.5) / h as f32);
        for px in 0..w {
            let ndc_x = 2.0 * ((px as f32 + 0.5) / w as f32) - 1.0;
            let dir = (forward + right * (ndc_x * aspect * tan_half_fov) + up * (ndc_y * tan_half_fov))
                .normalize();

            let rgb = trace_ray(chunks, origin, dir, max_dist, fog_start, fog_rgb, assets);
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
    chunks: &HashMap<(i32, i32), Chunk>,
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    fog_start: f32,
    fog_rgb: [f32; 3],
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

    let mut water_tint_accum: Option<([f32; 3], f32)> = None;

    for _ in 0..160 {
        if dist > max_dist || vy < 0 || vy >= 256 {
            break;
        }
        let b = get_block_map(chunks, vx, vy, vz);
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
            let tint = match b.tint(last_face) {
                TintKind::None => [255, 255, 255],
                TintKind::Water => [63, 118, 228],
                kind => {
                    let biome = get_biome_map(chunks, vx, vz);
                    let (t, d) = biome_climate(biome);
                    assets.sample_tint(kind, t, d)
                }
            };

            let shade: f32 = match last_face {
                Face::Top => 1.00,
                Face::Bottom => 0.52,
                Face::North | Face::South => 0.80,
                Face::East | Face::West => 0.65,
            };

            // Warm emissive boost for lava/torch/sea lantern/campfire.
            let emit = b.light_emission() as f32 / 15.0;
            let light = shade.max(0.5 + emit * 0.65);

            let mut cr = tex[0] as f32 * (tint[0] as f32 / 255.0) * light;
            let mut cg = tex[1] as f32 * (tint[1] as f32 / 255.0) * light;
            let mut cb = tex[2] as f32 * (tint[2] as f32 / 255.0) * light;

            if b == BlockId::Water {
                if water_tint_accum.is_none() {
                    let fog_t = ((dist - fog_start) / (max_dist - fog_start)).clamp(0.0, 1.0);
                    cr = cr + (fog_rgb[0] - cr) * fog_t * fog_t;
                    cg = cg + (fog_rgb[1] - cg) * fog_t * fog_t;
                    cb = cb + (fog_rgb[2] - cb) * fog_t * fog_t;
                    water_tint_accum = Some(([cr, cg, cb], dist));
                }
                // Keep stepping slightly to blend shallow seabed below water.
            } else if tex[3] < 40 {
                // Transparent cutout texel (leaves/grass) — continue ray.
            } else {
                let fog_t = ((dist - fog_start) / (max_dist - fog_start)).clamp(0.0, 1.0);
                let ff = fog_t * fog_t;
                cr = cr + (fog_rgb[0] - cr) * ff;
                cg = cg + (fog_rgb[1] - cg) * ff;
                cb = cb + (fog_rgb[2] - cb) * ff;

                if let Some(([wr, wg, wb], _)) = water_tint_accum {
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

    if let Some(([wr, wg, wb], _)) = water_tint_accum {
        return [
            wr.clamp(0.0, 255.0) as u8,
            wg.clamp(0.0, 255.0) as u8,
            wb.clamp(0.0, 255.0) as u8,
        ];
    }
    let sky = sky_color(dir.y);
    [sky[0] as u8, sky[1] as u8, sky[2] as u8]
}

#[inline]
fn get_block_map(chunks: &HashMap<(i32, i32), Chunk>, wx: i32, wy: i32, wz: i32) -> BlockId {
    if !(0..256).contains(&wy) {
        return BlockId::Air;
    }
    let cx = wx.div_euclid(16);
    let cz = wz.div_euclid(16);
    if let Some(chunk) = chunks.get(&(cx, cz)) {
        chunk.get_block(wx.rem_euclid(16) as usize, wy as usize, wz.rem_euclid(16) as usize)
    } else {
        BlockId::Air
    }
}

#[inline]
fn get_biome_map(chunks: &HashMap<(i32, i32), Chunk>, wx: i32, wz: i32) -> mc116::biomes::BiomeId {
    let cx = wx.div_euclid(16);
    let cz = wz.div_euclid(16);
    chunks
        .get(&(cx, cz))
        .map(|c| c.biome_at(wx.rem_euclid(16) as usize, wz.rem_euclid(16) as usize))
        .unwrap_or(mc116::biomes::BiomeId(1))
}
