//! Native Rust Minecraft 1.16.1 wgpu client + integrated server (Horizon-inspired).
//!
//! On Windows ARM64 (`aarch64-pc-windows-gnullvm`), `prefer_dx12: true` tries
//! `wgpu::Backends::DX12` before Vulkan (per Horizon's `docs/windows-arm64.md`).

pub mod assets;
pub mod engine;
pub mod light;
pub mod mesh;
pub mod overlay;
pub mod player;
pub mod preview;
pub mod server;

use std::path::PathBuf;

pub use assets::AssetPack;
pub use engine::run_native_client;
pub use light::{compute_chunk_light, ChunkLight};
pub use mesh::{mesh_chunk, ChunkMesh, ChunkVertex, ColumnHeader, Frustum, NeighborChunks};
pub use preview::{
    render_dual_preview, render_dual_preview_batch, DualPreview, PreviewConfig, PreviewImage,
};

/// Configuration passed when launching the native Rust 1.16.1 client.
#[derive(Clone, Debug)]
pub struct ClientConfig {
    pub seed: i64,
    pub jar_path: PathBuf,
    pub render_distance: i32,
    pub fov_deg: f32,
    pub stretched_aspect: f32,
    pub prefer_dx12: bool,
    pub seed_bank: Vec<i64>,
    /// Starting perspective (`0` = 1P, `1` = F5 Back, `2` = F5 Front).
    pub initial_f5: u8,
    /// Show the Survival hotbar (`F1` toggles in-game).
    pub show_hotbar: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            jar_path: PathBuf::from(
                r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar",
            ),
            render_distance: 8,
            fov_deg: 110.0,
            stretched_aspect: 1.0,
            prefer_dx12: true,
            seed_bank: Vec::new(),
            initial_f5: 0,
            show_hotbar: true,
        }
    }
}

/// Action returned when the native client window exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientExitAction {
    ReturnToMenu,
    NextSeed(i64),
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use mc116::blocks::BlockId;
    use mc116::terrain::{Chunk, WorldGen};

    use crate::light::{block_emission, compute_chunk_light};
    use crate::mesh::{mesh_chunk, ColumnHeader, Frustum, NeighborChunks};
    use crate::player::{raycast_block, MoveInput, Player};
    use crate::preview::{render_dual_preview, PreviewConfig};

    #[test]
    fn test_light_sky_and_emitters() {
        let mut chunk = Chunk::empty(0, 0);
        // Flat stone floor at y = 60, lava & torch above it, roof overhang at y = 70.
        for z in 0..16 {
            for x in 0..16 {
                chunk.set_block(x, 60, z, BlockId::Stone);
                chunk.set_block(x, 70, z, BlockId::Stone);
            }
        }
        chunk.set_block(8, 61, 8, BlockId::Lava);
        chunk.set_block(4, 61, 4, BlockId::Torch);
        chunk.set_block(12, 61, 12, BlockId::CryingObsidian);

        let light = compute_chunk_light(&chunk);
        assert_eq!(light.get_sky(8, 80, 8), 15, "open sky above roof must be 15");
        assert_eq!(light.get_sky(8, 65, 8), 0, "beneath solid roof must have 0 skylight");
        assert_eq!(light.get_block(8, 61, 8), block_emission(BlockId::Lava));
        assert_eq!(light.get_block(8, 61, 9), 14, "lava light must spread to neighbor");
        assert_eq!(light.get_block(4, 61, 4), 14, "torch emission must be 14");
        assert_eq!(light.get_block(12, 61, 12), 10, "crying obsidian emission must be 10");
    }

    #[test]
    fn test_mesh_culling_and_frustum() {
        let assets = AssetPack::fallback_only();
        let mut chunk = Chunk::empty(0, 0);
        // Solid 2x2x2 cube of stone should emit only 24 exterior faces (48 tris), NOT 48 faces.
        for y in 60..62 {
            for z in 4..6 {
                for x in 4..6 {
                    chunk.set_block(x, y, z, BlockId::Stone);
                }
            }
        }
        // Add water block (goes to translucent buffer).
        chunk.set_block(10, 62, 10, BlockId::Water);

        let light = compute_chunk_light(&chunk);
        let m = mesh_chunk(&chunk, &light, &NeighborChunks::none(), &assets);
        assert_eq!(m.opaque_indices.len(), 24 * 6, "interior faces must be culled");
        assert_eq!(m.translucent_indices.len(), 6 * 6, "single water cube has 6 translucent faces");
        assert_eq!(std::mem::size_of::<ChunkVertex>(), 24, "ChunkVertex must stay 24 bytes");

        // Frustum check: column directly in front of camera passes, behind camera fails.
        let view = crate::player::look_to_rh(Vec3::new(8.0, 65.0, -20.0), Vec3::Z, Vec3::Y);
        let proj = crate::player::perspective_rh(90.0_f32.to_radians(), 16.0 / 9.0, 0.1, 128.0);
        let frustum = Frustum::from_view_proj(proj * view);
        assert!(frustum.intersects_column(&ColumnHeader { cx: 0, cz: 0, min_y: 50.0, max_y: 80.0 }));
        assert!(!frustum.intersects_column(&ColumnHeader { cx: 0, cz: -5, min_y: 50.0, max_y: 80.0 }));
    }

    #[test]
    fn test_player_collision_and_raycast() {
        let mut player = Player::new(5, 65, 5);
        // Ground at y = 64, wall at x = 7.
        let is_solid = |x: i32, y: i32, _z: i32| y <= 64 || x >= 7;

        for _ in 0..40 {
            player.tick(
                0.02,
                MoveInput {
                    forward: true,
                    ..Default::default()
                },
                is_solid,
            );
        }
        assert!(player.on_ground, "player should land on ground at y = 65");
        assert!((player.pos.y - 65.0).abs() < 0.05);

        // Move toward wall at x = 7 (+X direction -> yaw = 270 deg).
        player.yaw_deg = 270.0;
        for _ in 0..60 {
            player.tick(
                0.02,
                MoveInput {
                    forward: true,
                    ..Default::default()
                },
                is_solid,
            );
        }
        assert!(player.pos.x < 6.75, "player must not pass through solid wall at x=7");

        // Raycast downward hits ground block at y=64 with prev_pos at y=65.
        let hit = raycast_block(
            Vec3::new(5.5, 67.0, 5.5),
            Vec3::new(0.0, -1.0, 0.0),
            6.0,
            |x, y, z| if is_solid(x, y, z) { BlockId::Stone } else { BlockId::Air },
        )
        .expect("downward ray must hit ground");
        assert_eq!(hit.pos, [5, 64, 5]);
        assert_eq!(hit.prev_pos, [5, 65, 5]);
        assert_eq!(hit.block, BlockId::Stone);
    }

    #[test]
    fn test_dual_preview_renderer() {
        let assets = AssetPack::fallback_only();
        let cfg = PreviewConfig {
            width: 64,
            height: 36,
            chunk_radius: 2,
            ..Default::default()
        };
        let dual = render_dual_preview(42, &assets, &cfg);
        assert_eq!(dual.seed, 42);
        assert_eq!(dual.front.rgba.len(), 64 * 36 * 4);
        assert_eq!(dual.back.rgba.len(), 64 * 36 * 4);
        // Ensure we actually rendered terrain/sky (not all zeros or single flat dirt wall).
        assert!(dual.front.rgba.iter().any(|&v| v > 0));
        assert!(dual.back.rgba.iter().any(|&v| v > 0));
        let unique_front: std::collections::HashSet<[u8; 3]> = dual
            .front
            .rgba
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        let unique_back: std::collections::HashSet<[u8; 3]> = dual
            .back
            .rgba
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        assert!(unique_front.len() > 8, "seed 42 front preview looks occluded ({} colors)", unique_front.len());
        assert!(unique_back.len() > 8, "seed 42 back preview looks occluded ({} colors)", unique_back.len());
    }

    #[test]
    fn test_worldgen_spawn_sanity() {
        let wg = WorldGen::new(12345);
        let sp = wg.spawn();
        let ch = wg.generate_chunk(sp.chunk_x, sp.chunk_z);
        assert!(ch.memory_bytes() > 0);
    }

    #[test]
    fn test_load_real_jar_assets_if_present() {
        let jar = std::path::Path::new(
            r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar",
        );
        if !jar.exists() {
            return;
        }
        let pack = AssetPack::load_from_jar(jar);
        assert!(pack.loaded_from_jar, "should detect and open real 1.16.1 JAR");
        assert!(
            pack.jar_block_textures >= 650,
            "expected ~694 block textures from 1.16.1 JAR, got {}",
            pack.jar_block_textures
        );
        assert_eq!(pack.font_width, 128);
        assert_eq!(pack.font_height, 128);
        assert_eq!(
            pack.atlas_rgba.len(),
            (pack.layer_count as usize) * 16 * 16 * 4
        );

        // Verify textured DualPreview works smoothly with real client.jar textures.
        let cfg = PreviewConfig {
            width: 160,
            height: 90,
            chunk_radius: 2,
            ..Default::default()
        };
        let dual = render_dual_preview(42, &pack, &cfg);
        assert_eq!(dual.front.rgba.len(), 160 * 90 * 4);
        assert_eq!(dual.back.rgba.len(), 160 * 90 * 4);
        println!(
            "Loaded {} block PNGs ({} array layers, {:.1} KiB) | 160x90 dual preview in {:.1} ms",
            pack.jar_block_textures,
            pack.layer_count,
            pack.atlas_rgba.len() as f32 / 1024.0,
            dual.render_ms
        );
    }
}
