# PieQueue

A native Rust **Minecraft 1.16.1** ZSG/ZRSG seed scanner, **Dual Front+Back 3D Preview Wall**, **SeedQueue-compatible** queue & controls manager, and **Horizon-inspired native playable 1.16.1 client** — built with zero JVM overhead and zero redistributed Mojang assets.

## Highlights

- **Exact 1.16.1 Worldgen & Pie-Chart Parity (`crates/mc116`)** — 48-bit `java.util.Random` / `ChunkRandom` / `SeedMixer`, default Overworld `BiomeLayers`, exact `MinecraftServer.setupSpawn` locator, NBT-accurate structure detectors (blacksmith furnaces, snowy tundra houses, taiga campfires, igloos, ocean monuments, buried treasure, ruined portals, etc.), and F3 pie-chart emulation verified against a JDK 21 oracle (`tests_diff/oracle_1_16_1.json`).
- **Multi-Threaded SeedQueue Scanner (`crates/scanner`)** — `rayon` background scanning with ZSG/ZRSG filter presets, SeedQueue queue/wall/lock/bank state, full 9-category settings persistence, and 14 customizable keybinds.
- **Horizon-Style Playable 1.16.1 Client (`crates/client`)** — Pure-Rust `wgpu` renderer + integrated server thread, runtime texture-array loader reading directly from the user's own `1.16.1` `client.jar`, fast CPU dual-view preview renderer, skylight/blocklight propagation, culled voxel meshing, first-person movement/collision, and F3 + interactive pie chart overlay.
- **Desktop UI (`crates/app`)** — `eframe`/`egui` + `wgpu` interface featuring:
  1. Pure-black horizontal **Seed Matrix** (green positive features, white/cyan biome tags, black absent)
  2. **Dual Preview Wall** (Front + Back views, Quake Pro FOV, stretched aspect, SeedQueue controls)
  3. **Seed Bank & Cold Button** instant launch
  4. Full Minecraft/SeedQueue-themed **Settings** screen

## Prerequisites

- **Rust** (`stable`, tested with `1.100.1` on `aarch64-pc-windows-gnullvm`)
- On Windows ARM64: **LLVM-MinGW (UCRT)** (`clang` + `ld.lld` in `PATH`) — zero Visual Studio installer required
- **User-supplied Minecraft 1.16.1 `client.jar`** (configured in Settings or via `--jar <path>`). No Mojang assets are bundled in this repository.
- *(Optional, for differential oracle checks)* JDK 21 + Python 3.12

## Build & Run

```powershell
# Type-check the whole workspace
cargo check --workspace

# Run unit tests (per crate or workspace)
cargo test --workspace

# Launch the PieQueue desktop app (release recommended for scanning/3D speed)
cargo run --release --bin piequeue

# Launch the standalone native 1.16.1 client directly
cargo run --release --bin piequeue-client -- --seed 42 --rd 8 --fov 110 --jar path\to\1.16.1.jar
```

> **Windows ARM64 Graphics Note:** When graphics API is set to `Auto`, `piequeue-client` and `piequeue` prefer **DirectX 12 (`wgpu::Backends::DX12`) before Vulkan** to avoid observed Vulkan device-loss issues on Windows ARM64 hardware (Vulkan remains selectable).

## Workspace Crates

| Crate | Package | Purpose |
|---|---|---|
| `crates/mc116` | `mc116` | Exact 1.16.1 RNG, biome layers, spawn locator, structure/pie-chart detectors, minimal terrain generator |
| `crates/scanner` | `scanner` | `rayon` seed scanner, ZSG/ZRSG filters, SeedQueue queue/bank state, settings persistence |
| `crates/client` | `piequeue-client` | Horizon-inspired native `wgpu` 1.16.1 client, integrated server, runtime JAR asset loader, dual preview renderer |
| `crates/app` | `piequeue-app` | `eframe`/`egui` + `wgpu` 4-screen desktop application |

## Specifications & References

- [`docs/mc_1_16_1_spec.md`](docs/mc_1_16_1_spec.md) — Exact Minecraft 1.16.1 RNG, biome layers, spawn, structure NBT, and F3 pie-chart specification
- [`docs/seedqueue_spec.md`](docs/seedqueue_spec.md) — SeedQueue architecture, all 9 settings categories, 14 keybinds, MCSR optimization targets, and UI/UX spec
- [`docs/horizon_arch_spec.md`](docs/horizon_arch_spec.md) — Horizon-inspired crate layout, performance techniques, 1.16.1 `client.jar` asset inventory, and ARM64 notes
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — Dependency DAG, data flow, differential verification, and asset policy
- [`CHANGELOG.md`](CHANGELOG.md) — Project milestones and release notes
- [`AGENTS.md`](AGENTS.md) & [`docs/handoffs/README.md`](docs/handoffs/README.md) — Agent entry guide, per-crate handoffs, honest gaps, and vanilla 1.16.1 QC loop

## Project Origin & Agent Context (How This Started)

This section captures the full design intent, constraints, and bootstrap history so future Antigravity sessions or other AI agents can resume work with immediate context.

### Goal
Build **PieQueue**: an ultra-fast, low-RAM **Rust** Minecraft **1.16.1** seed scanner, queue manager, dual-view preview wall, and native playable client + integrated server — inspired by **Horizon** (`horizon-rust/horizon`), **SeedQueue** (`contariaa/seedqueue`), **ZRSG/ZSG** overworld-filtered speedrunning, and **MCSR 1.16.1** performance mods (Sodium, Lithium, Starlight/Phosphor, LazyStronghold, FastReset, LazyDFU, FerriteCore, WorldPreview, StandardSettings, Atum).

### Why Rust & Why 1.16.1
- **Speed & low RAM**: no JVM heap, no DataFixerUpper, zero-disk preview/reset loops, culled `wgpu` rendering, and compact chunk storage.
- **Exact spawn & worldgen parity**: matches vanilla 1.16.1 worldgen and `MinecraftServer.setupSpawn` (with player spawn inside the vanilla `spawnRadius = 10` / 21×21 block fuzz area).
- **Overworld-filtered, Nether-vanilla**: focuses on discovering high-value 1.16.1 Overworld seeds without relying on pre-filtered seed lists or modifying the Nether.

### Core Pie-Chart Filter Logic
- **Furnace check** (`tick.level.entities.blockEntities`, FOV-independent — includes tickable furnaces/blast furnaces/smokers/brewing stands) to spot **plains/desert blacksmiths** (`weaponsmith_1`: 2 furnaces, 1 chest, 2 lava), disambiguated from:
  - **Snowy/tundra villages** (regular houses spawn furnaces — e.g. `snowy_masons_house_1` = 3, `snowy_small_house_3` = 2)
  - **Taiga villages** (campfires, e.g. 8 RD check)
  - **Igloos** (always 1 furnace, snow biome check, 50% basement with brewing stand + chest)
- **Monument / Elder Guardian check** (`gameRenderer.level.entities` entity pie chart — 3 Elder Guardians per ocean monument).
- **Buried Treasure check** (`beach` / `snowy_beach` biome + high block-entity/entity spike for chests and spawners; `setRegionSeed(..., 10387320)`, `nextFloat() < 0.01`).
- **Client View / Particle Light check** (`animateTick` radius 16 & 32: lava, crying obsidian, fire, campfire; evaluated with **Quake Pro FOV 110°**, stretched aspect ratio option, and **F5 front + back** views).
- Note the 1.16.1 profiler distinction: `gameRenderer.level.entities.blockentities` is **frustum-culled and BER-only** (includes chest, spawner, campfire, bell; **excludes** furnaces), whereas `tick.level.entities.blockEntities` includes **all** tickable block entities regardless of FOV.

### 4-Screen UI Flow
1. **Seed Matrix**: pure `#000000` black background, horizontal rows of colored boxes — **green** = positive feature (furnace, elder guardian, buried treasure, particles), **white/cyan** = biome/filter tag (tundra/campfire, snow, beach), **black** = absent — plus column headers, presets, and live scan telemetry.
2. **Dual Preview Wall**: SeedQueue-inspired grid displaying **both Front and Back 3D views** per seed (Quake Pro FOV + stretched aspect option) with all **14 SeedQueue controls** (`play`, `lock`, `reset`, `resetAll`, `focusReset`, `resetRow`, `resetColumn`, `playNextLock`, `resetLastLock`, `scheduleJoin`, `scheduleAll`, `startBenchmark`, `cancelBenchmark`, `quitWall`).
3. **Seed Bank & Cold Button**: saved/selected seeds list + single **Cold Button** that instantly launches the native Rust 1.16.1 playable client & integrated server with **zero JVM startup** and in-memory chunk generation.
4. **Settings**: Minecraft/SeedQueue-themed screen covering all **9 SeedQueue categories**, **14 keybinds**, per-check render distance and pie-chart thresholds, MCSR optimization toggles, JAR path, and DX12-first GPU selection.

### Bootstrap History
1. Decompiled Minecraft **1.16.1** locally using Yarn (`1.16.1+build.21`) alongside Mojang official mappings to inspect exact RNG, `BiomeLayers`, spawn, structure NBT, and profiler sources.
2. Checked **`horizon-rust/horizon`** and **`sunrise-org/sunrise`**, confirming neither targets native playable 1.16.1 gameplay, and captured Horizon's architecture/performance patterns in [`docs/horizon_arch_spec.md`](docs/horizon_arch_spec.md).
3. Detected host environment: **Windows 11 ARM64 (Snapdragon X Plus X1P42100, 8 cores)** with no preinstalled compiler/git. Installed native ARM64 portable toolchain (zero UAC): Rust `1.100.1` (`stable-aarch64-pc-windows-gnullvm`), `MartinStorsjo.LLVM-MinGW.UCRT 23.1.8` (`clang` + `ld.lld`), `Git.MinGit 2.56.1.2`, and `gh 2.108.0`. Configured **DX12-first** before Vulkan in `wgpu`.
4. Built and verified the JDK 21 differential oracle (`tests_diff/OracleGen.java` → `tests_diff/oracle_1_16_1.json`) for 32 seeds (including 64-bit edge cases and a spawn-fallback seed) with **608/608 direct JAR bytecode assertions** passing against `minecraft-1.16.1-client-yarn.jar`.
5. Initialized the 4-crate Cargo workspace (`crates/mc116`, `crates/scanner`, `crates/client`, `crates/app`) with unified `[workspace.dependencies]` (single-copy `wgpu 30.0.2`, `winit 0.30.13`, `eframe`/`egui 0.38.1`) and clean `cargo check --workspace`.
6. Wired GitHub remote `origin` (`https://github.com/WRHolderKuee/piequeue.git`), added MIT `LICENSE`, and documented full specs under `docs/`.

### Current Status & Picking Up Development
- **Completed foundation**: `docs/*.md`, `ARCHITECTURE.md`, `CHANGELOG.md`, `LICENSE`, `tests_diff/` oracle + `verify_rust.py`, root `Cargo.toml`/`Cargo.lock`.
- **Active implementation (Wave 2)**: `crates/mc116`, `crates/scanner`, `crates/client`, and `crates/app`.
- **Quick verification commands**:
  - `cargo check --workspace` — verify compilation across all 4 crates.
  - `cargo test --workspace` — run unit & parity tests.
  - `python tests_diff/verify_rust.py` — validate `tests_diff/oracle_1_16_1.json` (and diff Rust JSON output).
  - Read [`docs/mc_1_16_1_spec.md`](docs/mc_1_16_1_spec.md), [`docs/seedqueue_spec.md`](docs/seedqueue_spec.md), and [`docs/horizon_arch_spec.md`](docs/horizon_arch_spec.md) before modifying worldgen, queue/UI, or renderer internals.

## License

PieQueue is licensed under the **[MIT License](LICENSE)** (Copyright © 2026 WRHolderKuee / PieQueue contributors).

> **Disclaimer:** Mojang / Minecraft game assets, JARs, textures, models, fonts, and decompiled source code are **NOT** included in this repository and remain the sole property of Mojang Studios / Microsoft. Users must supply their own legitimately obtained Minecraft 1.16.1 `client.jar` at runtime.
