# Changelog

All notable changes to PieQueue will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
