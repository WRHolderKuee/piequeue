# AGENTS.md — Guide for AI Agents Working on PieQueue

Welcome! Read this file first before modifying anything in this repository.

## Quick Orientation

- **What PieQueue is:** Native Rust **Minecraft 1.16.1** ZSG/ZRSG seed scanner, SeedQueue-compatible Dual Front+Back 3D Preview Wall, persistent Seed Bank, and Horizon-inspired native playable `wgpu` 1.16.1 client + integrated server (zero JVM runtime, zero redistributed Mojang assets).
- **Read first:**
  - [`README.md`](README.md) — project overview, build/run commands, and full bootstrap history
  - [`ARCHITECTURE.md`](ARCHITECTURE.md) — 4-crate DAG (`mc116` → `scanner` / `piequeue-client` → `piequeue-app`), data flow, asset policy
  - [`CHANGELOG.md`](CHANGELOG.md) — commit-by-commit milestone history
  - [`docs/handoffs/README.md`](docs/handoffs/README.md) — index of per-agent handoffs, honest gaps, and next steps
- **Core specs:**
  - [`docs/mc_1_16_1_spec.md`](docs/mc_1_16_1_spec.md) — exact 1.16.1 RNG, `BiomeLayers`, spawn, NBT-verified structures, F3 pie chart
  - [`docs/seedqueue_spec.md`](docs/seedqueue_spec.md) — SeedQueue architecture, 9 settings categories, 14 keybinds, MCSR optimizations, 4-screen UX
  - [`docs/horizon_arch_spec.md`](docs/horizon_arch_spec.md) — Horizon crate layout, perf techniques, 1.16.1 `client.jar` asset inventory, ARM64 notes

## Workspace Build & Verification Commands

```powershell
# Type-check / test / release build
cargo check --workspace
cargo test --workspace --release
cargo build --release --workspace

# Validate JDK 21 differential oracle (32 seeds, 608 JAR bytecode assertions)
python tests_diff/verify_rust.py

# Launch desktop UI (tabs: matrix | wall | bank | settings)
target\release\piequeue.exe --tab matrix
target\release\piequeue.exe --tab wall

# Launch standalone native 1.16.1 client (needs user's own 1.16.1 client.jar)
target\release\piequeue-client.exe --seed 42 --rd 8 --fov 110 --dx12 --jar path\to\1.16.1.jar
```

On Windows 11 ARM64 (`aarch64-pc-windows-gnullvm`), ensure `C:\Users\X\.cargo\bin`, LLVM-MinGW `bin`, MinGit, and `gh` are on `PATH` (details in [`docs/handoffs/toolchain.md`](docs/handoffs/toolchain.md)).

## Non-Negotiable Rules

1. **Zero Mojang Asset Redistribution:** NEVER commit or embed `*.jar`, `*.png`, `*.mcmeta`, `*.mca`, Mojang JSONs, or decompiled Java source. Read assets at runtime from the user's own `1.16.1` `client.jar` and keep `.gitignore` intact.
2. **Windows ARM64 DX12-First:** When graphics API is `Auto` / `prefer_dx12 = true`, prefer **`wgpu::Backends::DX12` before Vulkan** (observed Vulkan device-loss on Windows ARM64). Keep Vulkan selectable.
3. **Single Unified Dependency Pins:** Keep `wgpu = "30.0"`, `winit = "0.30.13"`, `eframe = "0.38.1"`, and `egui = "0.38.1"` pinned in root `[workspace.dependencies]` so `Cargo.lock` never pulls duplicate graphics/windowing stacks.
4. **Release Handoff Rule & Per-Prompt Versioning (`v1.0`, `v1.01`, `v1.02`, …):** After **every user prompt** that changes UI or features, create a versioned Git tag & GitHub Release incrementing by `0.01` (`v1.0` → `v1.01` → `v1.02` → …) so anyone can inspect, compare, or fork any exact UI iteration:
   - Run `cargo test --workspace --release` and `cargo build --release --workspace` (target **0 warnings**).
   - Update [`CHANGELOG.md`](CHANGELOG.md) (and the relevant [`docs/handoffs/*.md`](docs/handoffs/README.md) on major milestones).
   - Commit with a clean conventional commit message and `git push origin main`.
   - Tag the commit (`git tag -a v1.XX -m "..." && git push origin v1.XX`) and publish a GitHub Release (`gh release create v1.XX --title "PieQueue v1.XX — ..." --notes "..."`) that **always includes a `## Prompt / Thinking` section quoting the user's exact prompt verbatim** so future contributors see the reasoning behind every UI & design iteration.
5. **Differential Parity:** Any change to `crates/mc116` RNG, `BiomeLayers`, spawn, or structure start formulas MUST keep all **16,177/16,177** assertions in `crates/mc116/tests/diff_oracle.rs` passing.

## Horizon-Style Vanilla 1.16.1 QC ("Wandering QC") Loop

Whenever improving playable client fidelity or worldgen:
1. Build release (`cargo build --release -p piequeue-client`) and launch `piequeue-client.exe` on multiple real seeds (plains/desert blacksmith, snowy tundra/igloo, taiga, ocean monument, beach buried treasure, ruined portal).
2. Capture screenshots & inspect visually and mechanically against vanilla 1.16.1 and [`docs/horizon_arch_spec.md`](docs/horizon_arch_spec.md) — look for non-vanilla textures, block models/rotations, leaf/grass/water tints, lighting seams, physics/collision glitches, camera clipping, missing audio/sky/clouds, or wrong structure layouts.
3. Fix the root cause in the owning crate (`mc116`, `client`, `scanner`, or `app`), add a unit test or extend `tests_diff/OracleGen.java` when parity-relevant, re-verify visually, and log updated status + remaining gaps in `docs/handoffs/`.
