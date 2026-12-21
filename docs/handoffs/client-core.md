# Handoff: `client-core` (`crates/client`)

- **Owned Scope:** `crates/client/` ONLY (`Cargo.toml`, `src/*`)
- **Commits:** `6041ef3` (initial implementation), `79ba6f5` (DX12 limit + overlay pass + preview camera/aim + leaf tints + perf pass)
- **Status:** Green, **0 warnings**, **6/6 release tests passing** (`0.16s`), `piequeue-client.exe` **10,499,584 B**, live DX12 smoke-tested on Snapdragon X Plus with both real `client.jar` (`369.3 MB WS`, zero stderr) and missing-JAR fallback (`368.1 MB WS`, zero stderr).

## What Was Built

| File | Summary |
|---|---|
| `src/assets.rs` | Runtime `minecraft-1.16.1-client-obf.jar` loader (`zip 9.10` + `image 0.25`, zero redistributed Mojang files). Decodes **694/694 block PNGs** into a `16×16×695` `Texture2DArray` (**695 KiB** RGBA8; frame 0 for 41 animated strips, 2×2 box downsample for `32×32` fluid strips), `grass.png`/`foliage.png` colormaps, `ascii.png` (128×128 + proportional glyph widths), and `avg_rgb()` solid fallback if JAR missing. `79ba6f5` replaced `rem_euclid(1.0)` with clamped multiply in `sample_texel`. |
| `src/light.rs` | Starlight-inspired `[u8; 2048]` nibble skylight + blocklight propagator (vertical pass + bounded BFS flood fill for emitters: lava/sea_lantern/campfire=15, torch=14, furnace/blast_furnace=13, crying_obsidian=10, magma=3). `79ba6f5` added `compute_block_light_reuse_sky` to reuse `mc116` sky nibbles during initial chunkgen. |
| `src/mesh.rs` | Horizon-style culled voxel mesher with compact **24-byte `ChunkVertex`**, smooth 4-corner AO + diagonal flip, cross flora/torches, slabs/snow/fluid heights, separate opaque & translucent buffers, live pie-chart block-entity/emitter counts, and `ColumnHeader` 6-plane `Frustum` culling. `79ba6f5` added exact vanilla tints for `SpruceLeaves` (`#619961`) and `BirchLeaves` (`#80A755`). |
| `src/shader.wgsl` | WGSL terrain shader (`vs_terrain`, `fs_terrain_opaque`, `fs_terrain_translucent`, `vs_line`, `fs_line`) sampling `texture_2d_array<f32>`, directional MC face shading, AO curve, warm blocklight vs cool skylight, distance fog, cutout alpha discard, translucent blending. (2D `OVERLAY_WGSL` lives separately in `engine.rs` to avoid `@group(0) @binding(0)` collisions.) |
| `src/preview.rs` | Thread-safe pure-Rust CPU Amanatides-Woo DDA **Dual Front+Back Preview Renderer** (`render_dual_preview`, parallel `rayon` `render_dual_preview_batch`) sampling real `client.jar` textures + biome tints, supporting Quake Pro FOV (`110°`) & stretched aspect ratio. `79ba6f5` replaced `HashMap` with contiguous `ChunkGrid` + `air_masks` uniform-Air fast-skip (**`160×90` dual preview: `53.3 ms → 22.4 ms`, 2.38× faster**), added `find_clear_camera_pos` (fixing seed 42 dirt / seed 2020 trunk occlusion), and aimed `pick_best_front_yaw` at the nearest speedrun structure within ~96 m. |
| `src/server.rs` | Integrated Rust 1.16.1 server thread with `Arc<mc116::WorldGen>`, radial LIFO `rayon` worker queue, immutable `Arc<Chunk>`/`Arc<ChunkLight>` snapshots over `crossbeam-channel`, in-memory block-edit deltas, and instant zero-cost `reset_to_seed(new_seed)` via atomic generation counter. Reuses `mc116` sky light on initial chunkgen (full `compute_chunk_light` on edits). |
| `src/player.rs` | First-person controller (separate-axis AABB collision + slide, gravity/jump/sneak/sprint, `F` flight toggle, `1–9`/scroll hotbar, Amanatides-Woo DDA `raycast_block` for LMB break / RMB place, `look_to_rh`/`perspective_rh`). |
| `src/overlay.rs` | Crosshair, 9-slot hotbar, **F3 Debug Screen** (FPS/ms, chunks loaded/drawn/culled, tris, est RAM, XYZ/chunk/facing/biome/light/seed/backend/GPU/target), and interactive **F3+Shift Pie Chart** (`0–9` drilldown blending live chunk counts with `mc116::piechart`). |
| `src/engine.rs`, `src/lib.rs`, `src/main.rs` | `ClientConfig`, `ClientExitAction`, `run_native_client` (**DX12-first before Vulkan** when `prefer_dx12: true`), `wgpu 30.0.2` + `winit 0.30.13`, pointer-lock mouse look, `R` instant reset/next seed, `Esc` cursor/exit, CLI `--seed --rd --fov --stretched --jar --dx12|--vulkan`. `79ba6f5` fixed `max_texture_array_layers` limit (`min(adapter_max, 2048)`), split `piequeue_overlay_pass` (`depth_stencil_attachment: None`, `LoadOp::Load`) from `piequeue_main_pass`, and added spawn-unstick on first spawn-chunk load. |

## Key Design Decisions & Thought Process

- **Separate `piequeue-client.exe` process:** `winit` allows only one event loop per thread on Windows, so `piequeue.exe` launches `piequeue-client.exe` detached from Cold Play / Wall `Play [R]`.
- **Two critical DX12 fixes caught by QA (`79ba6f5`):** `wgpu` default limits cap `max_texture_array_layers = 256` (crashing on 695 layers), and `piequeue_overlay_pipeline` (`depth_stencil: None`) crashed inside `piequeue_main_pass` (`Depth32Float`). Both are fixed and smoke-tested live.
- **CPU `ChunkGrid` previewer:** Zero GPU context contention across `rayon` threads, fast enough for live SeedQueue walls (22.4 ms dual `160×90`).
- **Horizon-aligned `Texture2DArray`:** Zero UV bleeding or atlas-stitch overhead for 694 block PNGs (287 KiB total in `client.jar`).

## Known Gaps vs Vanilla 1.16.1 & Horizon

**Honest inventory — this is an MVP playable vertical slice, NOT yet full vanilla 1.16.1 parity:**

- **Block models & rotations:** Currently renders full cubes, cross flora/torches, slabs/snow/fluids using hardcoded face mappings — does **NOT** yet parse the 764 `assets/minecraft/blockstates/*.json` and 1,395 `assets/minecraft/models/block/*.json` files (stairs, fences, beds, doors, chests, campfires, lanterns, UV rotations, multipart rules).
- **Texture animations:** All 41 `.mcmeta` animated vertical strips (water, lava, campfire fire, portal, sea lantern) are locked to **frame 0** (no tick-driven layer uploads yet).
- **Missing world visuals:** No sky dome, sun, moon phases, stars, clouds, rain/snow weather, underwater tint/fog, smooth biome color blending across chunk borders (3×3/5×5), mipmaps, or particle rendering (smoke/lava/crying obsidian).
- **Missing entities & UI:** No mob/entity rendering (players, Elder Guardians, dropped items, boats, minecarts, chest/bed/sign BERs), no held-item/hand viewmodel, no pause menu/inventory/crafting/chat screens, and no audio (`cpal` not added yet).
- **No persistence or other dimensions:** Singleplayer edits stay in memory only (no `.mca` Anvil world save/load) and only the Overworld exists (no Nether/End).
- **GPU architecture vs Horizon:** Uses per-chunk vertex buffers rather than Horizon's 24-byte shader-expanded packed quads, single page-backed GPU vertex arena + indirect multi-draw, 6+1 facing buckets + Morton order, async cave-occlusion BFS, 2-phase Hi-Z occlusion, or reused `upload.rs` staging belt.
- **F3/client pie chart polish:** Blends live chunk counts with `mc116::piechart` estimates rather than full live per-frame profiler instrumentation.

## Concrete Prioritized Roadmap (Vanilla 1.16.1 QC)

1. **P0 (Visual verification):** Confirm `qa-verifier`'s v2 screenshots of `piequeue-client.exe` (real `client.jar` textures, lighting, horizon, foliage tint, F3+Shift pie chart) and `qa_wall_v2.png`.
2. **P1 (Model fidelity):** Parse `blockstates/*.json` + `models/block/*.json` into `BakedBlockModel` (starting with chests, furnaces facing, logs, stairs, doors, campfires, torches, beds) + tick-driven `.mcmeta` animation updates for water/lava/fire/portal.
3. **P1 (Atmosphere & polish):** Add sun/moon/clouds/sky gradient, underwater fog, smooth biome color blending across chunk borders, mipmaps, and basic particle emitter visuals (lava/crying obsidian/campfire smoke) matching `animateTick`.
4. **P2 (Gameplay & persistence):** Add basic mob/entity rendering (especially Elder Guardian in monuments & dropped items), held hand/tool viewmodel, sound playback (`.minecraft/assets/objects/`), pause/options screen, and optional vanilla 1.16.1 `.mca` save export.
5. **P3 (Horizon GPU perf):** Move to single page-backed GPU vertex arena + indirect multi-draw, shader-expanded 24-byte packed quads, facing buckets, async cave-occlusion BFS, and warm LZ4 chunk compression.

```powershell
cargo test -p piequeue-client --release -- --nocapture
target\release\piequeue-client.exe --seed 42 --rd 6 --fov 110 --dx12
```
