# Changelog

All notable changes to PieQueue will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [v1.10] - 2026-12-25
### Fixed & Improved — Horizon Parity Wave 2 (Lighting/sRGB, Cross-Chunk Light, Fluids/Models, Jigsaw/Perf, Server Zero-Copy/Eviction, Player Hand/Bob/FOV)
- **Vanilla 1.16.1 Lightmap, sRGB & Cross-Chunk Lighting** ([`shader.wgsl`](crates/client/src/shader.wgsl), [`light.rs`](crates/client/src/light.rs), [`server.rs`](crates/client/src/server.rs)):
  - Exact 1.16.1 lightmap curve (`g / (4 - 3*g)`), warm blocklight / cool skylight tints, additive blend, gamma `0.5`, IEC 61966-2-1 `srgb_to_linear`, Vanilla AO `(0.40, 0.60, 0.80, 1.00)`, radial fog distance, alpha independent of face shade, and NaN-safe `pow()` (`#15136 [xhigh]`, `#491`, `#25464`).
  - Thread-local 14-bucket Dial's queue (`<= ~56 KiB`/thread, trimmed at `2048`), uniform section skips, `copy_from_slice` apply, exact downward skylight attenuation, `Lava`/`Cobweb`/`MobSpawner` opacity `1`, and `BrownMushroom` emission `1` synced to `blocks.rs` (`#4385`, `#13548`, `#15715`, `#10555`, `#24152`, `#24161`, `#24545`).
  - Wired `compute_chunk_light_with_neighbors` + 1-hop cardinal border relighting in `server.rs` on chunk load & block edit, removing the old `y < 120` overhang cutoff (`#2786 [xhigh]`, `#4294 [xhigh]`).
- **Blocks, Fluids, Cutouts, Tints & Sub-Box Models** ([`blocks.rs`](crates/mc116/src/blocks.rs), [`mesh.rs`](crates/client/src/mesh.rs)):
  - Interior face culling for both `Water` and `Lava` columns, `8/9 - 0.001` fluid top height, fluid AO disabled, `max(neighbor, neighbor.up)` fluid lighting (`#617`).
  - Fixed `Vine` (Foliage), `LilyPad` (`0x208030`), and mature melon/pumpkin stem (`0xE0C71C`) tints (`#10620`); clear `Glass`/`GlassPane` cutout + single-alpha translucent layering (`#2487`, `#7033`); Fancy non-culling `Leaves` (`#273`, `#5924`, `#16305`, `#23140`).
  - Disabled smooth AO on emissive full blocks (`light_emission() > 0`, `#16684`), fixed `Cactus` full `[0,1]` top/bottom culling (`#110`), added `is_connector_neighbor` guard (`#23192`), and aligned `Chain`, crops on `Farmland`, `LilyPad`, `Lantern`, `Torch`, `Campfire`, and `Bell` proportions to 1.16.1 JAR models.
- **Jigsaw Worldgen Parity & `WorldGen::new(1294)` Startup Speedup (`~2.2s → 88.95ms warm / 536.38ms cold`)** ([`jigsaw.rs`](crates/mc116/src/jigsaw.rs), [`structure_template.rs`](crates/mc116/src/structure_template.rs), [`vanilla_world.rs`](crates/mc116/src/vanilla_world.rs), [`gen_village.rs`](crates/mc116/src/gen_village.rs), [`gen_portal.rs`](crates/mc116/src/gen_portal.rs), [`gen_small_structs.rs`](crates/mc116/src/gen_small_structs.rs)):
  - Fixed absent/empty jigsaw `joint` defaulting from facing instead of always `rollable` (`JigsawBlockInfo.joint: Option<String>`, `#13654 [xhigh]`); verified `MAX_JIGSAW_RANGE = 80` (`#22645 [xhigh]`); clamped pool weights at `150` (`#22372`); applied `RuleStructureProcessor` + legacy ignore-air ordering + `final_state` in `place_jigsaw_piece` (`#16682 [xhigh]`).
  - Zero-clone `get_or_load` template borrows across villages/portals/igloos/shipwrecks, `CachedTemplates`, `OnceLock` 61-pool registry, and stack-scoped `BuildScratch` providing real neighbor read-after-write queries for portals/igloos/buried treasure (`#24254`).
- **Server Zero-Copy Snapshots, Eviction, Backpressure & Atomic Bank IO** ([`server.rs`](crates/client/src/server.rs), [`engine.rs`](crates/client/src/engine.rs), [`scanner/src/engine.rs`](crates/scanner/src/engine.rs), [`scanner/src/queue.rs`](crates/scanner/src/queue.rs)):
  - Stored `Arc<Chunk>` / `Arc<ChunkLight>` with `Arc::make_mut` CoW on edits (`#19081 [xhigh]`, `#19733`, `#15558`) and coalesced `edit_deltas` `HashMap` + `shrink_to_fit` (`#13583`).
  - Added Chebyshev `<= rd + 2` `evict_far_chunks` on both server and client (freeing GPU buffers & RAM, `#25831`, `#9949`).
  - Added non-blocking `try_send_chunk_responsive` + FIFO deduplicated `DirtyResendQueue` (`#25267 [xhigh]`), `gen_counter` guards (`#25012`), `recv_timeout` wakeup (`#25339`), accurate pause-duration & `Release`/`Acquire` telemetry in `scanner/engine.rs` (`#21932`), and atomic temp+`sync_all`+`rename` writes + dedup in `scanner/queue.rs` (`#23119`, `#23698`, `#23886`).
- **Player Hand Swing, Inertia Sway, View Bobbing, FOV Lerp & F5 Camera** ([`player.rs`](crates/client/src/player.rs), [`overlay.rs`](crates/client/src/overlay.rs), [`engine.rs`](crates/client/src/engine.rs)):
  - Yaw/pitch inertia hand sway with `0°/360°` shortest-angle wrap (`#66`, `#6708`), `bob_view` toggle & Vanilla walk-bob curve (`#11884`, `#25559`), 6-tick 1P & 3P attack/place hand swing (`#6425`), smoothed `fov_multiplier` sprint/fly lerp (`#16178`), 8-corner `±0.1m` `clipToSpace` raycast (`#5978`), and verified `1.62`/`1.27` eye height (`#13019`).
- **Horizon Checklist Sync** ([`docs/horizon_issues/INDEX.md`](docs/horizon_issues/INDEX.md)): **`10 → 55` (`+45` newly verified `[x]`, `4` existing enriched)**; deferred follow-ups `#13902` (`TemplateBlock::nbt` compaction), `#14700` (single-pass NBT decode), and `#7303` (mod event API) remain open.
- **Verification**: `cargo test --workspace --release` **`89/89` passed (0 failed, 0 warnings)** (`mc116`: 43 lib + 4 `diff_oracle` + 1 default oracle; `piequeue-client`: 30; `scanner`: 11); `--ignored` real Vanilla 1.16.1 bytecode oracle **`3/3` passed** (`1,480/1,480` exact heightmaps `max_err=0`, `5/5` monuments, `10/10` ruined portals); live DX12 `PrintWindow` QA verified on `seed=607` (F5 0/1/2, hidden hotbar) and `seed=1294` (F5 0/1 Plains Village) at **60 fps / 68.4–85.0 MiB**.

## [v1.09] - 2026-12-25
### Added — Real Vanilla 1.16.1 Worldgen, Runtime `.nbt` Structures, Steve Player Rendering, Empty Hotbar & Horizon Issue Tracker
- **Pure-Rust Java NBT & Runtime `.nbt` Template Engine** ([`nbt.rs`](crates/mc116/src/nbt.rs), [`structure_template.rs`](crates/mc116/src/structure_template.rs)): full big-endian `TAG_End`..`TAG_LongArray` + modified UTF-8 + gzip loader; `TemplateManager` loads all `data/minecraft/structures/*.nbt` at runtime from the user's `1.16.1` `client.jar` (zero redistributed Mojang assets!), supporting both `palette` and plural 8-wood `palettes` (shipwrecks), Jigsaw socket NBT, loot tables, data markers, rotations/mirrors, and 1.16.1 processors (incl. exact 23-entry blackstone replacement).
- **Vanilla 1.16.1 Player Rendering, F5 Camera, 1P Right Hand & Toggleable Empty Hotbar** ([`player.rs`](crates/client/src/player.rs), [`assets.rs`](crates/client/src/assets.rs), [`overlay.rs`](crates/client/src/overlay.rs), [`engine.rs`](crates/client/src/engine.rs), [`settings_ui.rs`](crates/app/src/settings_ui.rs)):
  - Empty Survival Easy hotbar (`[BlockId::Air; 9]`), hidden until entering the seed, toggleable via **`F1`** in-game or **`Mod Configs → WorldPreview → Show Hotbar [F1]`** (CLI `--show-hotbar` / `--hide-hotbar`).
  - **`F5`** perspective cycling (`FirstPerson` → `ThirdPersonBack` → `ThirdPersonFront`, exact `Camera.java:34-55` `clipToSpace(4.0)` collision raycast, CLI `--f5 <0|1|2>`).
  - Pixel-exact Vanilla **Steve** player model sampled at runtime from `assets/minecraft/textures/entity/steve.png` in the user's `client.jar` with dilated outer skin layers (hat/jacket/sleeves/pants — Horizon `#8087`), head pitch, walking limb swing, sneak crouch pose (Horizon `#11418`), anti-z-fighting contact shadow (+0.015m — Horizon `#1440`), and corrected outward triangle winding so F5 back/front and legs render solidly.
  - First-person right forearm sampled from `entity/steve.png` angled bottom-right with subtle idle sway (Horizon `#66`), plus `WindowEvent::Focused(false)` clearing stuck input keys (Horizon `#5206`).
  - Fixed `seed=1294` floating spawn void by gating `UpdatePlayer` on `self.seed_ready` — live DX12 now spawns right inside the real 104-piece Plains Village at **60 fps / 68.5 MB RAM**.
- **Master Horizon Closed-Issues Tracker** ([`docs/horizon_issues/INDEX.md`](docs/horizon_issues/INDEX.md)): pulled **all `10,058` closed issues** from `horizon-rust/horizon` into 9 categorized markdown checklists (`issues_closed_all.jsonl` + category `.md` files), with **10 verified 1.16.1 equivalents marked `[x]`** so far (`#66`, `#1440`, `#5206`, `#8087`, `#11418`, `#13654`, plus 4 prior lighting/structure entries).
- **Exact Vanilla 1.16.1 Overworld Terrain Noise & 10 Surface Builders** ([`noise.rs`](crates/mc116/src/noise.rs), [`chunk_gen.rs`](crates/mc116/src/chunk_gen.rs)): 1:1 port of `OctavePerlinNoiseSampler` (with `maintainPrecision`), `SimplexNoiseSampler`, `OctaveSimplexNoiseSampler`, `NoiseChunkGenerator` (`sea_level = 63`, 5×5 parabolic biome blend kernel), and all 10 Overworld `SurfaceBuilder`s (`Default`, `Mountain`, `GravellyMountain`, `GiantTreeTaiga`, `ShatteredSavanna`, `Swamp`, `Badlands`, `WoodedBadlands`, `ErodedBadlands`, `FrozenOcean`). Fixed `SHATTERED_SAVANNA` depth/scale (`0.3625` / `1.225`) in `biomes.rs` and wired colored terracotta + `RedSandstone`.
- **Real Jigsaw Village Assembler & 62 Pool Tables (All 5 Variants)** ([`jigsaw.rs`](crates/mc116/src/jigsaw.rs), [`gen_village.rs`](crates/mc116/src/gen_village.rs)): exact 1:1 port of `StructurePoolBasedGenerator` + all 5 `*VillageData.java` pool tables referencing all **482 real `village/**/*.nbt` templates** (verified live: Plains 94 pcs, Desert 85, Savanna 64, Snowy 125, Taiga 96). Fixed `Direction::random_horizontal` array order (`[NORTH, EAST, SOUTH, WEST]`) and `FreeSpaceShape` matching `VoxelShapes.cuboid`.
- **Exact Ruined Portals, Ocean Monuments & Small Structures** ([`gen_portal.rs`](crates/mc116/src/gen_portal.rs), [`gen_monument.rs`](crates/mc116/src/gen_monument.rs), [`gen_small_structs.rs`](crates/mc116/src/gen_small_structs.rs)): real 13 ruined portal `.nbt` + full `RuinedPortalStructurePiece` processors (incl. netherrack/lava/magma/obsidian→crying/blackstone/vines/overgrown leaves), exact 58×23×58 `OceanMonumentGenerator` (incl. 8 gold blocks & 3 exact `ElderGuardian` spawns), real 3 igloo `.nbt` (+50% basement), real 20 8-palette shipwreck `.nbt`, Desert Temple, Jungle Temple, Swamp Hut, and Buried Treasure.
- **Full NBT Block Palette, JAR Textures & 20 Sub-Box Block Shapes** ([`blocks.rs`](crates/mc116/src/blocks.rs), [`assets.rs`](crates/client/src/assets.rs), [`mesh.rs`](crates/client/src/mesh.rs)): expanded `BlockId` from 82 → **367 variants** (`421` Vanilla names via `from_mc_name`), **213/213 unique `.nbt` palette entries mapped (0 unmatched)** across 576 `.nbt` files, **333/333 texture stems verified in `client.jar`**, and 20 Vanilla-sized sub-box shapes (`Slab`, `Stairs`, `Fence`, `Wall`, `ThinPane`, `Path15`, `SnowLayer`, `Carpet`, `Torch`, `Lantern`, `Bed`, `Chest`, `Campfire`, `Door`, `Trapdoor`, `Bell`, `CrossPlant`).
- **Integrated into Live `WorldGen`** ([`vanilla_world.rs`](crates/mc116/src/vanilla_world.rs), [`terrain.rs`](crates/mc116/src/terrain.rs)): replaced toy `val_noise` hills and blocky placeholder `stamp_structure` with real `NoiseChunkGenerator` terrain and chunk-bucketed `.nbt`/procedural structure placement.
- **JDK 21 Real Vanilla 1.16.1 Bytecode Oracle** ([`tests_diff/OracleWorldGen.java`](tests_diff/OracleWorldGen.java), [`tests_diff/oracle_world_1_16_1.json`](tests_diff/oracle_world_1_16_1.json), [`crates/mc116/tests/vanilla_world_oracle.rs`](crates/mc116/tests/vanilla_world_oracle.rs)):
  - `NoiseChunkGenerator` heightmaps: **`1,480 / 1,480 exact (max_err = 0)`**
  - `OceanMonumentGenerator`: **`5 / 5 exact`** (BB + 3 `ElderGuardian` coords)
  - `RuinedPortalFeature`: **`10 / 10 exact`** (template, vertical placement, rotation, mirror, BB, all 6 properties incl. seed `8675309` overhang!)
  - `diff_oracle.rs`: **`16,177 / 16,177 exact`**
- **Horizon Fix Parity Catalog** ([`docs/horizon_fix_parity_checklist.md`](docs/horizon_fix_parity_checklist.md)): pulled **219 real closed bug-fix/parity entries** from `horizon-rust/horizon` mapped to 1.16.1 equivalents.
- **Vanilla 1.16.1 Pie Chart Benchmark & Fixes** ([`docs/vanilla_piechart_parity.md`](docs/vanilla_piechart_parity.md), [`piechart.rs`](crates/mc116/src/piechart.rs), [`light.rs`](crates/client/src/light.rs)): fixed `particle_radius: 16 → 32`, Euclidean → Chebyshev `[-31..31]`, campfire particle inclusion, `ParticleManager` zero-CPU-cull route note, and `Water`/`Ice` sky-light opacity (`2 → 1` matching `AbstractBlock.java:231-236`).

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
