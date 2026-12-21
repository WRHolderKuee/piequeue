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
