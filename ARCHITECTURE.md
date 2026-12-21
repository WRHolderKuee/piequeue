# Architecture

PieQueue is structured as a 4-crate Cargo workspace (`edition = "2021"`, `resolver = "2"`) designed around strict layering, zero JVM runtime dependency, and zero Mojang asset redistribution.

## Crate Dependency DAG

```text
          ┌──────────────┐
          │    mc116     │  Exact 1.16.1 RNG, biomes, spawn, structures, pie chart, terrain
          └──────┬───────┘
        ┌────────┴────────┐
        ▼                 ▼
┌───────────────┐  ┌─────────────────┐
│    scanner    │  │ piequeue-client │  Native wgpu client + server + JAR atlas + previews
└───────┬───────┘  └────────┬────────┘
        └────────┬──────────┘
                 ▼
         ┌──────────────┐
         │ piequeue-app │  eframe/egui + wgpu 4-screen desktop UI
         └──────────────┘
```

- **`crates/mc116` (`mc116`)** — Pure, headless 1.16.1 math and worldgen (`serde`, `serde_json` only). Shared identically by both the scanner and the native client so previewed and playable terrain never diverge from scanned results.
- **`crates/scanner` (`scanner`)** — Background `rayon` + `crossbeam-channel` scanner engine, ZSG/ZRSG filter descriptors and presets, SeedQueue queue/wall/lock/bank state, and JSON settings persistence.
- **`crates/client` (`piequeue-client`)** — Library + standalone `piequeue-client` binary. Keeps rendering/meshing/lighting decoupled from UI, exposes a CPU dual-view (Front + Back) preview renderer for parallel preview generation, and runs an integrated server thread streaming immutable `Arc<Chunk>` snapshots over channels.
- **`crates/app` (`piequeue-app`)** — Thin `eframe`/`egui` (`0.38.1`) + `wgpu` (`30.0.2`) shell driving the 4 screens (Seed Matrix, Dual Preview Wall, Seed Bank & Cold Button, Settings).

### Pinned Dependency Alignment

Root `Cargo.toml` centralizes `[workspace.dependencies]` so `eframe`, `egui`, `egui-wgpu`, `wgpu` (`30.0.2`), and `winit` (`0.30.13`) resolve to **single unified versions** in `Cargo.lock` with no duplicate graphics or windowing stacks.

## Data Flow

1. **Scan Loop** — `scanner` evaluates candidate 64-bit seeds on `rayon` workers via `mc116::evaluate_seed`, filters against active ZSG/ZRSG rules, and sends matching `SeedReport` rows to `piequeue-app` over a bounded `crossbeam-channel` while enforcing a configurable RAM cap (never evicting locked or banked seeds).
2. **Dual Front+Back Previews** — Selected or queued seeds are rendered off-thread by `piequeue-client`'s preview renderer using `mc116::WorldGen` and textures loaded from the user's `client.jar`, supporting Quake Pro FOV and stretched aspect ratio without GPU context switching.
3. **Cold Button Instant Launch** — Clicking Cold Launch in Screen 3 (or `play` in Screen 2) launches `piequeue-client` (in-process or standalone binary) directly at the exact spawn coordinates with in-memory chunk generation — no JVM, no DataFixerUpper, and no disk world writes unless explicitly saved. Resetting to the next seed bumps the streaming generation counter and drops stale chunks with zero texture reload or device recreation.

## Differential Verification

`tests_diff/` houses a lightweight JDK 21 oracle harness that produces `tests_diff/oracle_1_16_1.json` (32 seeds including 64-bit edge cases and a spawn-fallback seed):

- Direct bytecode verification against `minecraft-1.16.1-client-yarn.jar` for `ChunkRandom`, `SeedMixer`, and `PerlinNoiseSampler` initialization state.
- Verbatim pure-JDK port of `BiomeLayers`, `BiomeSource.locateBiome`, and structure placement checks from the decompiled 1.16.1 sources.
- `crates/mc116` parity tests compare Rust outputs directly against `oracle_1_16_1.json`; `tests_diff/verify_rust.py` supports standalone diff checks.

## Zero-Asset-Redistribution Policy

- No Mojang JARs, PNG textures, JSON blockstates/models, fonts, or `.mcmeta` files are committed to Git or embedded in compiled binaries.
- `.gitignore` explicitly excludes `*.jar`, `*.mcmeta`, `*.mca`, build outputs, and local user state (`settings.json`, `seed_bank.json`, `cache/`).
- At runtime, `piequeue-client` reads block textures (`assets/minecraft/textures/block/*.png`), colormaps, and font glyphs straight from the user's configured Minecraft `1.16.1` `client.jar` (falling back to solid `BlockId::avg_rgb()` colors if absent).

## Platform Notes (Windows ARM64)

- Native target: `aarch64-pc-windows-gnullvm` with `MartinStorsjo.LLVM-MinGW.UCRT` (`clang` + `ld.lld`).
- Default graphics backend order: **DX12 → Vulkan** (`Auto`) to avoid observed Vulkan driver device-loss issues on Windows ARM64 (see `docs/horizon_arch_spec.md`).
- Pure-Rust crates are preferred across the entire stack (`naga`/WGSL, `zip` deflate, `image` png, `rayon`, `crossbeam-channel`).
