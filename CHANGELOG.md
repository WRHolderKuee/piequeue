# Changelog

All notable changes to PieQueue will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [v1.08] - 2026-12-22
### Changed & Added
- Treated **`PRT` (Particles)** and **`ENT` (Entities / `blockentities` spike)** as **PREVIEW-ONLY Front+Back checks** because they depend on FOV and F5 perspective (`FUR`, `CMP`, and `EG` remain pre-gen checks). Unpreviewed `PRT`/`ENT` Matrix cells now display a dimmed **`?`** until evaluated on `2 PREVIEW WALL`.
- Added separate **Preview-Only Pie Chart Checks (`PRT` / `ENT`)** settings in `Mod Configs -> PieQueue`: `Front Check FOV`, `Front F5` (`1P` / `Third Person Back` / `Third Person Front`), `Mirror Front Settings` toggle, and independent `Back Check FOV` / `Back F5` when unmirrored.
- Made **`PRT`** strictly **binary** (`PARTICLES: YES / NO` or `PREVIEW REQUIRED`) across Matrix tooltips and the Right Inspector — removed `Lava` / `Cry` counts and slice breakdown so it never spoils which block or entity emitted particles.
- Added a collapsible **1.16.1 Particle Emitters Reference** inside `Mod Configs -> PieQueue` verified directly from decompiled 1.16.1 `client src/` (fluids, natural & conditional blocks, event blocks, block entities, hostile mobs & bosses, passive mobs, and projectiles/vehicles/misc entities).
- Updated `AGENTS.md` release rule so every GitHub Release includes a **`## Prompt / Thinking`** section quoting the user's exact prompt verbatim.

## [v1.07] - 2026-12-22
### Changed
- Reduced **`1 MATRIX`** strictly to the **5 F3+Shift pie-chart columns** only: **`FUR`** (Furnace isometric cube), **`CMP`** (Campfire), **`EG`** (Elder Guardian entity face), **`PRT`** (Particles), and **`ENT`** (Entities / `blockentities` spike).
- Removed `SEED`, `HIT`, and `SPAWN BIOME` columns from the Matrix grid (all seed details, spawn coordinates, biome, and live pie chart remain in the Right Inspector when selecting any row).
- Enlarged boxes to `34×34` with `28×28` icons and crisp continuous vertical dividers centered on pure `#000000` black.

## [v1.06] - 2026-12-22 (`2982de3`)
### Changed & Added
- Removed `Skip Strongholds` & `Skip Decorations` toggles from **`PieQueue`** settings (now always-on default performance behavior).
- Full **SpeedrunAPI `Mod Configs`** list matching the user's MCSR 1.16.1 modpack (real mod icons from `mods/*.jar`, versions, underlined `by Author`, 2-line descriptions) with separate tabs for **`PieQueue`**, **`Atum`**, **`FastReset`**, **`Force Port Mod`**, **`MCSR Fairplay`**, **`SeedQueue`**, **`SleepBackground`**, **`Sodium`**, **`SpeedRunIGT`**, **`StandardSettings`**, and **`WorldPreview`**.
- **`1 MATRIX`** redesign: stripped entire top `VARS`/seed bar, added **3D isometric hotbar Furnace cube** (`FUR`), **real Elder Guardian entity face/eye** (`EG`), and `client.jar` icons above every column, continuous vertical column divider lines, and **`SPAWN BIOME`** showing only the spawn biome (no closest-structure distances).

## [v1.05] - 2026-12-22 (`8530f94`)
### Fixed
- Aligned all pie-chart sliders flush right using explicit layout rects.
- Removed redundant 1–12 banner and switched to clean Minecraft dot-notation routes (`root.tick.level.entities.blockEntities → furnace/campfire`, `root.gameRenderer.level.entities → entities → Elder Guardian`, `root.gameRenderer.level.entities` measuring `blockentities` spike %).
- Cleaned up all 3 minor compiler warnings (`egui::Align2::CENTER_CENTER`).

## [v1.04] - 2026-12-22 (`0819ce9`)
### Changed & Added
- Verified vanilla 1.16.1 `ClientWorld.doRandomBlockDisplayTicks` (`667×2` samples at hardcoded radius `16` & `32`); removed/locked `Particles RD` and `Particle Radius` sliders.
- Added inline F3+Shift pie-chart route guides and renamed `Monument RD` → **`Elder Guardian RD`**.
- Raised **`WorldPreview`** max resolution to **`1920×1080`** (default `480×270`) and replaced the `Simulated Window` cycle button with SeedQueue's editable **`[W] x [H]`** numeric boxes.

## [v1.03] - 2026-12-22 (`6827982`)
### Fixed
- Pinned **`Options`** bottom `Done` / `Apply & Save` / `Reset Defaults` bar inside its own dedicated `egui::Panel::bottom` so it never clips at any DPI or window size.

## [v1.02] - 2026-12-22 (`4657b4b`)
### Added
- Rebuilt **`4 OPTIONS`** as an authentic **Minecraft 1.16.1 `Options` → SpeedrunAPI `Mod Configs`** UI using `options_background.png`, `widgets.png`, and `writable_book.png` loaded directly from the user's `1.16.1` JAR.
- Added **`StandardSettings`** (per-option ON/OFF world-join toggles, live preview FOV/gamma/RD wiring, Prism Launcher MCSR import) and **`WorldPreview`** (`Back Preview: ON/OFF` + `Mirror Front Settings: ON/OFF` with independent Back FOV/Brightness/Pitch/Eye Height/Fog when unmirrored).

## [v1.01] - 2026-12-21 (`b9eb7fe`)
### Changed
- Removed **`LikelyBlacksmith` (`BS`)** tag/column (`20 → 19` raw checks) so `Furnace (FUR)` is strictly binary pie-chart presence.
- Removed all filter presets and `QUICK PROFILES` in favor of individual variable toggles.

## [v1.0] - 2026-12-21 (`536f29f`)

### Verified & Documented
- **v2 live DX12 visual sign-off (`79ba6f5`)** on Windows 11 ARM64 (`Qualcomm(R) Adreno(TM) X1-45 GPU`): `piequeue-client.exe --seed 42 --rd 6 --fov 110 --dx12` runs at **60 fps (16.71 ms)** (`169 loaded | 82 drawn | 87 culled | 248,602 tris`, `391.00 MB WS`, exit 0, zero stderr); `piequeue.exe --tab wall` (`384.30 MB WS`, 1,094 sps, 8 workers) and `--tab matrix` (`383.89 MB WS`, 1,074 sps) verified clean in pixels. Full workspace: **0 warnings**, **16/16 tests**, **16,177/16,177** exact 1.16.1 oracle assertions.
- **Agent handoffs & QC guide**: added `AGENTS.md` and `docs/handoffs/` (`README.md`, `mc116-core.md`, `scanner-core.md`, `client-core.md`, `app-ui.md`, `diff-verifier.md`, `perf-auditor.md`, `research-specs.md`, `toolchain.md`, `qa-verifier.md`) including honest vanilla 1.16.1 gaps and the Horizon-style Wandering QC loop.

### Fixed & Improved
- **QA fixes & polish (`piequeue-client`, `mc116`, `piequeue-app`)**:
  - Requested DX12 `max_texture_array_layers` (up to `min(adapter_max, 2048)`) and `max_texture_dimension_2d` (up to 8192) so the 695-layer `Texture2DArray` uploads cleanly (`crates/client/src/engine.rs`).
  - Split `piequeue_overlay_pass` (`LoadOp::Load`, `depth_stencil_attachment: None`) from `piequeue_main_pass` to fix frame-1 depth-attachment crash (`crates/client/src/engine.rs`).
  - Computed preview camera ground height from generated chunks with clearance/spawn-unstick so views never spawn inside dirt or trunks, and aimed `pick_best_front_yaw` at the nearest speedrun structure (`crates/client/src/preview.rs`).
  - Applied vanilla 1.16.1 tints to `SpruceLeaves` (`#619961`) and `BirchLeaves` (`#80A755`) (`crates/mc116/src/blocks.rs`, `crates/client/src/mesh.rs`, `crates/client/src/preview.rs`).
  - Moved `serde_json` to `[dev-dependencies]` in `crates/mc116/Cargo.toml` (0 workspace warnings).
  - Aligned `tundra_village`/`taiga_village` RD clamping, `particles_lava_or_crying` (`lava_nearby || crying_obsidian_nearby`), and based `entity_spike_pct` on BER-only `render_be_count_fov + elder_guardian_count` (`crates/mc116/src/piechart.rs`).
  - Polished Matrix header spacing/unified styling/auto-selected seed with pie data, Wall `FRONT/BACK (yaw N°)` labels & subtle empty mini-box borders, and accurate ~386 MB RAM copy in Settings (`crates/app/`).
- **Performance optimizations**:
  - **2.38× faster dual previews** (`53.3 ms → 22.4 ms` at `160×90` on seed 42): contiguous `ChunkGrid` + `air_masks` uniform-Air fast-skip, clamped `sample_texel` multiply, and `compute_block_light_reuse_sky` skipping duplicate skylight pass (`crates/client/`).
  - **36× fewer chunkgen biome lookups**: pre-sampled 1:4 quart biome halo once per chunk and skipped sky-light nibble writes on uniform Air sections (`crates/mc116/src/terrain.rs`).
  - Tuned `ThreadLayerCache` to 512 slots (400 KiB/thread) + `[bool; 256]` target LUT, `OnceLock` stronghold biome set, and zero-allocation biome area helpers (`crates/mc116/`).
  - Bumped rayon scan batch size to `512` (`crates/scanner/src/engine.rs`), raised UI `drain_results(512)` & preview workers up to 8, honored `prefer_dx12` in GUI, and derived repaint interval from `wall_fps` (`crates/app/`).

### Added
- **Differential oracle** (`tests_diff/`): JDK 21 oracle (`OracleGen.java`, `oracle_1_16_1.json` for 32 seeds incl. 64-bit edge cases & spawn fallback, `verify_rust.py`) with 608 direct JAR bytecode assertions against `minecraft-1.16.1-client-yarn.jar`.
- **GitHub remote**: wired `origin` to `https://github.com/WRHolderKuee/piequeue.git`.
- **Open-source licensing & agent context**: added MIT `LICENSE` (explicitly excluding Mojang assets/source) and expanded `README.md` with full project origin, pie-chart logic, 4-screen UX, and bootstrap context.
- **`crates/mc116` (`mc116`)**: implemented exact 1.16.1 core (`rng.rs`, `blocks.rs`, `biomes.rs`, `spawn.rs`, `structures.rs`, `piechart.rs`, `terrain.rs`, `tests/diff_oracle.rs`). Verified **16,177/16,177 exact oracle assertions** across 32 seeds, **101/101 block texture stems** against `minecraft-1.16.1-client-obf.jar`, and compact Horizon-style chunk storage (`<200 KiB`/chunk, ~160 seeds/sec single-threaded).
- **`crates/scanner` (`scanner`)**: implemented parallel SeedQueue engine, filters, and settings (`settings.rs` w/ all 9 SeedQueue categories & 14 keybinds, `filters.rs` w/ 20 columns & 7 ZRSG/ZSG presets, `engine.rs` w/ `rayon` + bounded channel & RAM cap eviction, `queue.rs` w/ wall/locked/preparing/bank/benchmark state). `cargo test -p scanner` passing (6/6, 0 warnings).
- **`crates/client` (`piequeue-client`)**: implemented Horizon-style native Rust 1.16.1 client + integrated server (`assets.rs` reading 694/694 block PNGs into a `16×16×695` `Texture2DArray` directly from `client.jar`, `light.rs`, `mesh.rs` w/ 24-byte `ChunkVertex` & 6-plane frustum culling, `shader.wgsl`, CPU `rayon` `preview.rs` dual front+back renderer, `server.rs`, `player.rs`, `overlay.rs` w/ F3 + interactive pie chart, `engine.rs` DX12-first on Windows ARM64, `main.rs` CLI). `cargo test -p piequeue-client` passing (6/6, 0 warnings).
- **`crates/app` (`piequeue-app`)**: implemented 4-screen `eframe`/`egui 0.38.1` + `wgpu 30.0.2` (DX12-first on Windows ARM64) desktop GUI (`main.rs` w/ `--tab`/`--preset`, `theme.rs`, `launcher.rs`, `matrix.rs` pure-black box matrix + circular F3 pie chart inspector, `wall.rs` SeedQueue dual front+back 3D preview wall w/ all 14 controls, `bank.rs` persistent Seed Bank & Cold Play launcher, `settings_ui.rs` all 9 SeedQueue categories & click-to-rebind keybinds). Full release workspace builds cleanly (`piequeue.exe` 18.44 MB, `piequeue-client.exe` 9.99 MB, 0 warnings in `piequeue-app`).

## [0.1.0] - 2026-12-21

### Added
- **Research specifications** (`docs/`):
  - `docs/mc_1_16_1_spec.md`: exact 1.16.1 RNG, `BiomeLayers` pipeline, spawn locator, NBT-verified structure counts, and F3 pie-chart profiler behavior.
  - `docs/seedqueue_spec.md`: SeedQueue architecture, all 9 settings categories, all 14 keybinds, MCSR optimization mapping, and 4-screen UI/UX design spec.
  - `docs/horizon_arch_spec.md`: Horizon-inspired crate layout, performance techniques, verified 1.16.1 `client.jar` asset inventory, and Windows ARM64 DX12-first guidance.
- **Native Windows ARM64 toolchain & workspace**:
  - Rust `1.100.1` (`stable-aarch64-pc-windows-gnullvm`) + portable `MartinStorsjo.LLVM-MinGW.UCRT 23.1.8` (`clang` + `ld.lld`).
  - 4-crate Cargo workspace (`crates/mc116`, `crates/scanner`, `crates/client`, `crates/app`) with unified `[workspace.dependencies]` (`eframe`/`egui` `0.38.1`, `wgpu` `30.0.2`, `winit` `0.30.13`, `rayon` `1.12.0`, `glam` `0.34.3`, `zip` `9.10.0`, `image` `0.25.10`).
  - Verified clean `cargo check --workspace` across all 4 crates with zero duplicate `wgpu`/`winit`/`egui` versions.
- **Repository hygiene & docs**:
  - Added `.gitignore` (excluding build artifacts, Mojang JARs/assets, local runtime state, and `_ref_*/`).
  - Added `README.md`, `ARCHITECTURE.md`, and `CHANGELOG.md`.
