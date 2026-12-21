# Handoff: `mc116-core` (`crates/mc116`)

- **Owned Scope:** `crates/mc116/` ONLY (`Cargo.toml`, `src/*.rs`, `tests/diff_oracle.rs`)
- **Commits:** `db23a48` (initial implementation), `79ba6f5` (QA/perf/parity pass)
- **Status:** Green, **0 warnings**, **4/4 tests passing**, **16,177/16,177 exact 1.16.1 oracle assertions passing**, **101/101 block texture stems verified** against `minecraft-1.16.1-client-obf.jar`.

## What Was Built

| File | Summary |
|---|---|
| `src/rng.rs` | Exact `JavaRandom` (48-bit LCG), `SeedMixer` (`mix_seed`, `add_salt`), `ChunkRandom` (all 6 seeding methods incl. Java int overflow on `get_slime_random`), `PerlinNoiseSampler` (bit-exact IEEE-754 match). |
| `src/blocks.rs` | `Face`, `TintKind`, `#[repr(u16)] BlockId` (`BLOCK_COUNT = 82`, `ALL_BLOCKS`), properties (`is_solid`, `is_opaque`, `is_liquid`, `light_emission`, `is_transparent`, `is_breakable`, `name`, `texture_name`, `tint`, `avg_rgb`). `SpruceLeaves` & `BirchLeaves` mapped to `TintKind::Foliage` in `79ba6f5`. |
| `src/biomes.rs` | Exact 1.16.1 Overworld `BiomeLayers` (`biomeSize=4`, `riverSize=4`, `old=false`), thread-local epoch-tagged direct-mapped cache (`CACHE_BITS = 9`, 512 slots), `[bool; 256]` target LUT, zero-alloc `all_biomes_in_area` / `any_biome_in_area` / `visit_biomes_in_area`. |
| `src/spawn.rs` | Exact `MinecraftServer.setupSpawn` (`locate_biome(0, 63, 0, 256, [4,1,5,19,18,21,22], ...)` + 1024-step `SpawnLocating` spiral helper, `DEFAULT_SPAWN_RADIUS = 10`). |
| `src/structures.rs` | Exact spacing/sep/salt formulas (triangular for Monument/Mansion/EndCity), Monument `r=16/29`, Outpost `1/5` + village exclusion, Buried Treasure (`10387320`, `next_float() < 0.01`, chest `+9/+9` in beach/snowy_beach), Stronghold first ring (`OnceLock` biome cache), all 13 Ruined Portal templates (+15% crying obsidian, cold/ocean-floor lava rules), JAR-NBT-verified house/feature counts. |
| `src/piechart.rs` | `ScanConfig`, `FeatureFlags`, `PieSlice`, `PieChartReport`, `SeedReport`, `evaluate_seed(seed, cfg)`. Splits `tick.level.entities.blockEntities` (all tickable incl. furnaces, FOV-independent) vs `gameRenderer.level.entities.blockentities` (frustum-culled BER-only, excludes furnaces) vs `gameRenderer.level.entities` vs `animateTick` particles (`r=16/32`). `79ba6f5` clamped `tundra_village`/`taiga_village` to RD, OR'd `lava_nearby` into `particles_lava_or_crying`, and based `entity_spike_pct` on BER-only `render_be_count_fov + elder_guardian_count`. |
| `src/terrain.rs` | Horizon-inspired compact `ChunkSection` (uniform single-block fast path OR `Box<[u16; 4096]>` + nibble `sky_light`/`block_light`), `Chunk`, `WorldGen` with smooth biome-blended Overworld terrain, ores, flora, and visible structure builds (blacksmith/house, ruined portal, ocean monument, igloo, buried treasure chest, desert pyramid, shipwreck) at real structure coordinates. `79ba6f5` pre-samples 1:4 quart biome halo once per chunk (~36× fewer lookups) and skips sky-light writes on uniform Air sections. |
| `tests/diff_oracle.rs` | Differential parity test loading `tests_diff/oracle_1_16_1.json` + unit tests for blocks, pie chart, and terrain. |
| `Cargo.toml` | `serde` in `[dependencies]`; `serde_json` moved to `[dev-dependencies]` in `79ba6f5`. |

## Key Design Decisions & Thought Process

- **Thread-local 512-slot epoch cache:** `CACHE_BITS = 9` (400 KiB/thread vs 800 KiB at 1024 slots; 256 slots thrashed on the `3×129` `locate_spawn` window down to 191.3 sps, while 512 jumped to **256.8 sps** 1T). Epoch-tagged slots allow O(1) seed resets with zero clearing.
- **`[bool; 256]` target LUT & zero-alloc area helpers:** Eliminated linear `targets.contains(&id)` and per-seed `Vec<BiomeId>` allocations for monument/mansion/snow/beach checks.
- **BER-only `entity_spike_pct`:** Matches vanilla 1.16.1 profiler reality (furnaces are NOT block-entity-rendered in `gameRenderer.level.entities.blockentities`).
- **Uniform `ChunkSection` fast path:** Keeps ~68.5% of generated sections uniform (`<114 KiB`/chunk average; ~30 MiB for 8 RD).
- **Non-ocean fast path in `locate_biome_with_count`:** Skips Perlin/ocean-neighbor evaluation when targeting `SPAWN_BIOMES` (~10× speedup on spawn search).

## Known Gaps vs True Vanilla 1.16.1

- **`populate_village_estimates` is a pool-probability roll** (`carver_seed`), NOT full 1.16.1 Jigsaw piece placement (roads, intersections, exact house coordinates/rotations, terrain adaptation).
- **Terrain generation (`terrain.rs`) is a fast biome-blended approximation**, NOT the full 1.16.1 3D Perlin density `NoiseChunkGenerator`, surface builders, carvers (caves/ravines), or full feature decorator pipeline (accurate ores, lakes, trees, tall grass).
- **Stronghold / Ruined Portal / Monument / Igloo builds** are simplified recognizable silhouettes placed at exact start coordinates rather than full NBT template pasting.
- **Missing dimensions & gameplay systems:** No Nether (Fortress, Bastion, biomes, piglin bartering) or End dimension yet; no mob spawning/AI, redstone, fluid flow simulation, crafting/inventories, or block entity NBT ticks.
- **Per-seed heap churn:** `PieSlice.{name, category}`, `StructureHit.portal_template`, and `SeedReport.spawn_biome_name` still use `String` rather than `&'static str`.
- **`locate_spawn` bottleneck:** Accounts for ~96% of `evaluate_seed` time (~3.42 ms of ~3.59 ms); recursive cache misses limit 8-core scaling to ~4×.
- **`particles_lava_or_crying`:** Check whether `crying_obsidian_nearby` (checked at `rd_particles`) should be gated strictly to `particle_radius` (16 vs 32 blocks) for strict `animateTick` parity.

## Concrete Next Steps & Verification

1. **P0:** Replace recursive `ThreadLayerCache` during `locate_spawn` with bottom-up flat cubiomes-style area evaluation (`<32 KiB`/thread) → target **10k–20k+ seeds/sec** on 8 cores.
2. **P1:** Switch `PieSlice`/`StructureHit.portal_template`/`SeedReport.spawn_biome_name` to `&'static str` and add `evaluate_seed_fast` skipping `PieChartReport` Vec allocations on rejected seeds.
3. **P2:** Port real 1.16.1 `NoiseChunkGenerator` density/surface builders + Jigsaw village piece placement (and verify against expanded `tests_diff/OracleGen.java`).
4. **P3:** Add Nether biome/structure generators (Fortress, Bastion Remnant, Nether Fossil) and full End ring/stronghold staircase checks.

```powershell
cargo test -p mc116 --release --test diff_oracle -- --test-threads=1 --nocapture
```
