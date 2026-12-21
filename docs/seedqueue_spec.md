# SeedQueue, MCSR 1.16.1 Optimizations, ZSG/ZRSG, and PieQueue UI/UX Specification

> **Sources verified against upstream `contariaa/seedqueue` (`main` branch)** — exact field names, bounds, defaults, localization strings, keybindings, layout schema, threading model, and sound events were read directly from:
> - `SeedQueueConfig.java`, `SeedQueue.java`, `SeedQueueThread.java`, `SeedQueueEntry.java`
> - `SeedQueueKeyBindings.java`, `SeedQueueMultiKeyBinding.java`
> - `SeedQueueWallScreen.java`, `SeedQueuePreview.java`, `Layout.java`, `SeedQueueSounds.java`
> - `src/main/resources/assets/seedqueue/lang/en_us.json`

---

## 1. SeedQueue Architecture (`contariaa/seedqueue`)

SeedQueue replaces multi-instancing (running 4–16 separate Minecraft JVMs) with a single client that pre-generates multiple `SeedQueueEntry` integrated servers in the background, renders live spawn previews onto an interactive **Wall Screen**, and lets runners instantly reset, lock, schedule, or enter seeds.

### 1.1 Core Runtime Components

| Component | Upstream Responsibility | PieQueue (Rust) Analogue |
|---|---|---|
| `SeedQueue` | Static coordinator holding `SEED_QUEUE` (`LinkedBlockingQueue<SeedQueueEntry>`), `currentEntry`, `LOCK`, and lifecycle (`start`, `stop`, `clear`, `playEntry`, `discard`). | `QueueManager` in `crates/scanner` holding ring/deque of `QueueSlot`, locked set, scheduled joins, and atomic counters. |
| `SeedQueueThread` | Single background orchestrator thread (`WORLD_CREATION_LOCK`). Checks `shouldPauseGenerating()`, `shouldResumeAfterQueueFull()`, `shouldGenerate()`, pauses unlocked entries before locked entries, unpauses locked entries before unlocked entries, and spawns new entries. | Dedicated scanner/coordinator task spawning work on a `rayon` pool (lock-free work stealing; no global `WORLD_CREATION_LOCK` needed in Rust). |
| `SeedQueueEntry` | Owns one seed's `MinecraftServer`, `LevelStorage.Session`, `WorldGenerationProgressTracker`, `SeedQueuePreviewProperties`, `SeedQueuePreviewFrameBuffer`, `SeedQueueSettingsCache`, `perspective`, and flags: `locked`, `maxWorldGenerationReached`, `loaded`, `discarded`, `mainPosition`. | Lightweight `QueuedSeed` struct: `seed: i64`, `spawn: BlockPos`, `biome_tag`, feature bitmask/counts, `slot_state` (`Scanning`/`Preparing`/`Main`/`Locked`/`Scheduled`/`Discarded`), optional lazy `PreviewMesh` / front+back framebuffers. |
| `SeedQueueWallScreen` | Renders three layout groups (`main`, optional `locked`, and zero or more `preparing` groups), pools `WorldRenderer` instances (`WORLD_RENDERERS`), enforces per-preview `resetCooldown` and `previewFPS` throttling, handles keyboard/mouse hotkeys, audio feedback, and benchmark loop. | Screen 2 (Dual Preview Wall) in `crates/app` using `wgpu` offscreen render targets pooled and reused across seeds. |
| `SeedQueuePreview` | Renders a single entry inside a simulated window size/ortho projection, draws chunkmap + `%` + seed string while loading, updates framebuffer only when `wall.frame - lastPreviewFrame >= wallFPS / previewFPS`. | `DualPreviewTile` rendering **Front** (yaw `spawn_facing`) and **Back** (yaw `spawn_facing + 180°`) views side-by-side at configurable FOV and aspect ratio. |

### 1.2 Lifecycle & State Transitions

1. **Startup & Memory Guard**
   - Upstream formula: `recommendedMinRam = 1800 + (maxCapacity * 180)` MiB (warning threshold adds `+128 MiB` buffer for JVM `maxMemory()` inaccuracy).
   - Rust advantage: PieQueue does not spin up full JVM `MinecraftServer` worlds in RAM — each queued matrix entry is a few hundred bytes, and only visible/preparing preview tiles hold minimal terrain geometry (~few MB each). We still expose a configurable **Queue/Preview Memory Budget** check for parity.
2. **Background Generation & Pause/Resume Policy**
   - `getMaxGeneratingCount()` returns `maxConcurrently_onWall` when on the Wall Screen, else `maxConcurrently` when actively playing.
   - `shouldGenerate()` is true iff `getGeneratingCount() < getMaxGeneratingCount() && SEED_QUEUE.size() < maxCapacity`.
   - When an unlocked seed reaches `maxWorldGenerationPercentage`, it pauses so CPU goes to other slots (wait for preview setup first).
   - If `resumeOnFilledQueue == true` and queue is full **and** all unlocked entries reached `maxWorldGenerationPercentage`, SeedQueue resumes generating remaining chunks toward 100%.
   - **Priority order**: Pause unlocked entries first (keep locked seeds finishing); unpause locked entries first (so locked seeds reach `isReady()` ASAP).
3. **Preview Group Pipeline (`main`, `locked`, `preparing`)**
   - `preparing` builds chunks off-screen before slots become visible (if `waitForPreviewSetup == true`, a slot stays hidden on the main wall until `completedChunkCount > 0` or chunkmap mode is active).
   - Auto `preparingPreviews` (`-1`):
     ```text
     min(max(main.size(), total(preparing)), maxCapacity - main.size())
     ```
   - `mainFillOrder`: `FORWARD`, `BACKWARD`, or `RANDOM`.
   - Locking an entry:
     - Marks `locked = true` (immune to mass resets: `resetAll`, `focusReset`, `resetRow`, `resetColumn`).
     - If a `locked` group exists, moves the entry out of `main` into `locked`. If `replaceLockedInstances == false`, adds its old `main` index to `blockedMainPositions` until `resetAll` clears it.
     - If `freezeLockedPreviews == true`, frees its `WorldRenderer`/preview properties so locked tiles stop updating and don't consume extra renderer slots.
4. **Reset / Play / Schedule Transitions**
   - **Reset cooldown**: Starts only once a preview is *first rendered and interactive* (`allowInteractions == true`). Blocks accidental resets for `resetCooldown` ms (default `150ms`). Single/mass resets check `canReset(ignoreLock, ignoreResetCooldown)`; `resetLastLock` and benchmark ticks bypass both lock and cooldown.
   - **Play Instance**: If ready and interactive → removes from queue, plays `PLAY_INSTANCE` sound, enters world. If not ready yet → **locks** it instead. If `smartSwitch == true` and not ready → immediately jumps to `playNextLock()` (first locked & ready entry).
   - **Focus Reset**: Calls `playInstance(hovered)` followed immediately by `resetAllInstances()` (enters the good seed while wiping all unlocked wall seeds in one keystroke).
   - **Schedule Join / Schedule All**: Locks entry and adds it to `scheduledEntries`. When progress reaches **95%**, plays `SCHEDULED_JOIN_WARNING`. As soon as `isReady()`, auto-joins it.
   - **Chunkmap Resetting Mode**: Automatically enabled upstream when `!waitForPreviewSetup && simulatedWindowSize.width <= 90 && simulatedWindowSize.height <= 90` — skips 3D preview entirely and renders only fast chunkmaps.
   - **Bypass Wall**: When `bypassWall == true`, skips showing the Wall Screen between runs and enters the next ready locked seed immediately.
   - **World List Hygiene**: `reduceLevelList == true` hides discarded/reset worlds from the saved world list to prevent menu lag.
5. **Custom Layout JSON Schema (`assets/seedqueue/wall/custom_layout.json`)**
   - Top-level keys: `main` (required `Group`, cannot be `cosmetic`), `locked` (optional `Group`), `preparing` (optional `Group` or `Group[]`), `replaceLockedInstances` (`bool`, default `false` in JSON / `true` in default grid), `mainFillOrder` (`FORWARD` | `BACKWARD` | `RANDOM`).
   - `Group` supports either explicit `positions: [{ x, y, width, height }]` or grid `{ rows, columns, x, y, width, height, padding }`, plus flags `cosmetic` (ignore clicks/hover), `instance_background`, `instance_overlay`. Coordinates can be integer pixels or `0.0–1.0` fractional decimals of window size.
6. **Audio Events (`SeedQueueSounds.java`)**
   - 13 distinct sound events (all scaled by `soundVolume` 0–100%): `play_instance`, `lock_instance`, `reset_instance` (staggered +1 tick each when multiple fire simultaneously), `reset_all`, `reset_column`, `reset_row`, `schedule_join`, `schedule_all`, `scheduled_join_warning`, `start_benchmark`, `finish_benchmark`, `open_wall`, `bypass_wall`.
7. **Benchmark Mode**
   - `startBenchmark` clears queue synchronously, sets `benchmarkGoal = benchmarkResets` (default `1000`), records wall-clock start, plays `start_benchmark`, and auto-resets every rendered preview (ignoring lock & cooldown) until `benchmarkedSeeds == benchmarkGoal`, displaying toast: `%s resets in %ss (%s RPS)`. `cancelBenchmark` ends early.

---

## 2. Complete SeedQueue Settings Inventory

Every single category and option from `SeedQueueConfig.java` and `en_us.json` (categories `threading`, `experimental`, and `debug` are hidden until `showAdvancedSettings` is confirmed ON):

### 2.1 Queue Settings (`queue`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `maxCapacity` | Max Queued Seeds | `int` (`0..=30`) | `0` (Auto/Off; PieQueue default e.g. `16`–`30`, configurable higher for lightweight matrix) | Max seeds kept queued; stops generating new ones when full. |
| `maxConcurrently` | Max Generating Seeds | `int` (`0..=30`) | `0` (Auto) | Max seeds generating simultaneously while *not* on Wall Screen (in run / matrix). |
| `maxConcurrently_onWall` | Max Generating Seeds (Wall) | `int` (`1..=30`) | `4` | Max seeds generating simultaneously while viewing Wall Screen. |
| `maxWorldGenerationPercentage` | Max World Generation % | `int` (`0..=100`, `%`) | `100` | Pauses unlocked seed generation at this percentage (after preview setup). |
| `resumeOnFilledQueue` | Resume On Filled Queue | `bool` | `false` | Overrides `maxWorldGenerationPercentage` once queue reaches `maxCapacity` and all unlocked entries hit the cap. |

### 2.2 Wall Screen Settings (`wall`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `useWall` | Use Wall Screen | `bool` | `true` | Enables multi-instance preview wall between resets (upstream requires Sodium, StandardSettings, WorldPreview). |
| `rows` | Rows | `int` (`1..=10`) | `2` | Wall grid row count (e.g. 2×2, 3×3, 4×4; in PieQueue each cell holds Front+Back views). |
| `columns` | Columns | `int` (`1..=10`) | `2` | Wall grid column count. |
| `simulatedWindowSize` | Simulated Window Size | `{ width, height }` (`0..=16384`, `0` = window size) | `{ 0, 0 }` | Virtual resolution for preview rendering & aspect ratio (enables **stretched res** like 1600×900 or tall res; `<=90×90` triggers chunkmap mode). |
| `resetCooldown` | Reset Cooldown | `int` (`0..=1000` ms) | `150` | Minimum delay after a preview first renders before it can be reset. |
| `showPauseMenu` | Show Pause Menu | `bool` | `false` | Renders pause/menu overlay on previews (required ON upstream for "No F3" category runs). |
| `waitForPreviewSetup` | Wait for Preview Setup | `bool` | `true` | Delays displaying a slot on Wall until preview terrain is ready (`false` shows chunkmap immediately). |
| `bypassWall` | Bypass Wall Screen | `bool` | `false` | Skips Wall Screen and immediately jumps to next ready locked seed. |
| `smartSwitch` | Smart Switch | `bool` | `false` | Pressing Play on an unready seed jumps to a previously locked ready seed if available. |
| `soundVolume` | Sound Volume | `int` (`0..=100`, `%`) | `100` | Volume for all 13 SeedQueue audio cues. |
| `keyBindings` | Keybindings | Sub-screen (`14` multi-key bindings) | See §3 | Opens Wall Keybindings configuration screen (Primary / Secondary / Blocking keys). |

### 2.3 Performance Settings (`performance`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `wallFPS` | Wall FPS | `int` (`1..=255`, `255` = Unlimited) | `60` | Frame rate cap for the Wall Screen UI. |
| `previewFPS` | Preview FPS | `int` (`1..=255`, `255` = Unlimited) | `15` | Frame rate cap per preview tile (upstream throttles via `wallFPS / previewFPS`). |
| `preparingPreviews` | Background Previews | `int` (`-1..=30`, `-1` = Auto) | `-1` | Pre-built off-screen preview tiles for instant transitions after reset. |
| `freezeLockedPreviews` | Freeze Locked Previews | `bool` | `false` | Stops updating chunks/renderers for locked previews to save RAM & GPU/CPU. |
| `reduceLevelList` | Reduce World List | `bool` | `true` | Hides discarded/reset seeds from the saved worlds / history list to avoid lag. |

### 2.4 Misc. Settings (`misc`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `benchmarkResets` | Benchmark Resets | `int` (`1..=i32::MAX`, text field) | `1000` | Default reset count target when starting a Wall benchmark. |

### 2.5 Troubleshooting (`troubleshooting`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `checkMinMemory` | Check Allocated Memory | `bool` | `true` | Warns if allocated RAM < `1800 + maxCapacity * 180 (+128)` MiB. |

### 2.6 Advanced Settings Gate (`advanced`)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `showAdvancedSettings` | Show Advanced Settings | `bool` (with confirmation dialog) | `false` | Reveals `threading`, `experimental`, and `debug` categories. |

### 2.7 Threading Settings (`threading` — Advanced)
| Field Key | Display Name | Type / Bounds | Default | Auto Formula / Notes |
|---|---|---|---|---|
| `seedQueueThreadPriority` | SeedQueue Thread Priority | `int` (`1..=5`, Java `MIN..=NORM`) | `5` (`NORM`) | Priority of coordinator thread creating new seed jobs. |
| `serverThreadPriority` | Server Thread Priority | `int` (`1..=5`) | `4` | Priority of background worldgen threads. |
| `backgroundExecutorThreads` | Background Worker Threads | `int` (`0..=32`, `0` = Auto) | `0` | `max(1, min(maxConcurrently + 1, CPUs))` |
| `backgroundExecutorThreadPriority` | Background Worker Priority | `int` (`1..=5`) | `3` | Priority of background worker pool. |
| `wallExecutorThreads` | Wall Worker Threads | `int` (`0..=32`, `0` = Auto) | `0` | `max(1, CPUs)` |
| `wallExecutorThreadPriority` | Wall Worker Priority | `int` (`1..=5`) | `4` | Priority of wall generation worker pool. |
| `chunkUpdateThreads` | Sodium Update Threads | `int` (`0..=8`, `0` = Auto) | `0` | Per-preview mesh threads: `min(max(2, ceil(CPUs / maxConcurrently_onWall)), CPUs)` |
| `chunkUpdateThreadPriority` | Sodium Update Priority | `int` (`1..=5`) | `3` | Priority of mesh/chunk update threads. |

### 2.8 Experimental Settings (`experimental` — Advanced)
Upstream registers the category key `speedrunapi.config.seedqueue.category.experimental` (reserved for future/nightly toggles; currently empty on `main`). In PieQueue, we can place experimental fast-path toggles here (e.g., SIMD noise path, aggressive preview culling, speculative stronghold skip).

### 2.9 Debug Settings (`debug` — Advanced)
| Field Key | Display Name | Type / Bounds | Default | Behavior |
|---|---|---|---|---|
| `showDebugMenu` | Show Debug Menu | `bool` | `false` | Renders FPS graph & profiler overlay on Wall (invalidates runs upstream); enables `0-9` profiler drilldown and `F3` / `Shift+F3` seed debug dump. |
| `useWatchdog` | Watchdog | `bool` | `false` | Background thread logging main-thread stall trace every 10s. |
| `showChunkMaps` | Chunkmap Overlay | `bool` | `false` | Overlay displaying live chunkmaps of all generating seeds. |

---

## 3. Complete SeedQueue Controls & Keybindings

Every binding in `SeedQueueKeyBindings.java` uses `SeedQueueMultiKeyBinding`, supporting **both keyboard and mouse buttons** with a 3-part rule:
- **Primary Key**: Trigger key or mouse button.
- **Secondary Keys** (0+): *All* must be currently held for the binding to fire.
- **Blocking Keys** (0+): *None* may be held for the binding to fire (prevents accidental mass-resets when holding modifiers).

| # | Translation Key | Display Name | Default Key | Scope | Exact Behavior |
|---|---|---|---|---|---|
| 1 | `seedqueue.key.play` | Play Instance | `R` | Hovered tile | Enters tile if ready (or locks it if unready; `smartSwitch` falls back to next locked ready seed). |
| 2 | `seedqueue.key.lock` | Lock Instance | `L` | Hovered tile | Locks hovered tile (protects from mass resets, moves to `locked` group if configured, plays `LOCK_INSTANCE`). |
| 3 | `seedqueue.key.reset` | Reset Instance | `E` | Hovered tile | Discards hovered tile (ignores lock, obeys `resetCooldown`), plays `RESET_INSTANCE`. |
| 4 | `seedqueue.key.resetAll` | Reset All | `T` | Global (main wall) | Discards all **unlocked** tiles past cooldown and clears `blockedMainPositions`. |
| 5 | `seedqueue.key.focusReset` | Focus Reset | `F` | Hovered tile | `playInstance(hovered)` + `resetAllInstances()` in one action. |
| 6 | `seedqueue.key.resetRow` | Reset Row | Unbound | Cursor Y row | Discards all unlocked tiles in the hovered horizontal row. |
| 7 | `seedqueue.key.resetColumn` | Reset Column | Unbound | Cursor X column | Discards all unlocked tiles in the hovered vertical column. |
| 8 | `seedqueue.key.playNextLock` | Play Next Lock | Unbound | Global | Enters first locked & ready seed in queue order. |
| 9 | `seedqueue.key.resetLastLock` | Reset Last Lock | Unbound | Last locked tile | Discards `lastLockedPreview` (ignores both lock & cooldown). |
| 10 | `seedqueue.key.scheduleJoin` | Schedule Instance | Unbound | Hovered tile | Locks tile and auto-joins once ready (95% warning chime). |
| 11 | `seedqueue.key.scheduleAll` | Schedule All | Unbound | Global | Schedules all locked entries in queue order until one loads. |
| 12 | `seedqueue.key.startBenchmark` | Start Benchmark | Unbound | Global | Clears queue and benchmarks `benchmarkResets` resets/sec (RPS). |
| 13 | `seedqueue.key.cancelBenchmark` | Stop Benchmark | Unbound | Global | Stops active benchmark and shows results toast. |
| 14 | `seedqueue.key.quitWall` | Quit Wall Screen | `Esc` | Global | Leaves Wall Screen back to Matrix / Menu. |

**Debug Keys (active only when `showDebugMenu == true`)**:
- `F3` (hover): Print seed/chunk/state debug summary.
- `Shift+F3` (hover): Print full worker stacktrace.
- `0`–`9`: Navigate hierarchical frame profiler pie chart.

**PieQueue Additions (Screen 1 & 2 ergonomics)**:
- `Tab` / `1`–`4`: Switch between Matrix, Dual Preview Wall, Seed Bank, and Settings.
- `Space`: Toggle Pause/Resume scanning.
- `V`: Toggle Front/Back split layout or FOV (Normal ↔ Quake Pro 110°) on Preview Wall.
- `PgUp` / `PgDn` or Mouse Wheel: Page/scroll through Matrix rows and Wall pages.
- `Ctrl+C` (selected/hovered seed): Copy numeric seed to clipboard.
- *Implementation note*: Upstream `SeedQueueWallScreen#keyPressed` has a minor bug computing `mouseY` using `window.getScaledWidth() / window.getWidth()` instead of height — PieQueue must compute `mouseY` using window height properly.

---

## 4. MCSR 1.16.1 Performance & Utility Mods (Emulate & Beat in Rust)

| Mod | What It Optimizes / Does in 1.16.1 | How PieQueue Emulates or Beats It in Rust |
|---|---|---|
| **LazyStronghold** (`Gregor0410`) | Defers stronghold ring/start calculation via lazy evaluation and moves it to a background thread so initial worldgen doesn't stall. | **Skip stronghold placement completely** during matrix scanning (only compute lazily when user requests/exports stronghold coords in Seed Bank). |
| **FastReset** | Aborts graceful chunk/player disk serialization on reset, discarding worlds instantly instead of blocking 3–5s on "Saving world". | Zero disk writes for rejected seeds; discarding a seed is literally dropping a struct or recycling a pooled slot in **<1 µs**. |
| **LazyDFU** | Defers DataFixerUpper initialization until needed, cutting startup time significantly. | Native Rust binary with zero schema-migration runtime and **lazy initialization** of preview shaders/textures/biome LUTs (sub-100ms cold start). |
| **Lithium** | Optimizes server physics, mob AI, chunk ticking, and math lookups without changing vanilla parity. | No mob AI/ticking loop during scanning; pure deterministic math over exact 1.16.1 LCG, biome layers, and structure placement formulas. |
| **Sodium** | Rewrites chunk meshing & rendering (compact vertex formats, frustum culling, batched buffer uploads, low driver overhead). | `wgpu` renderer with greedy/culled voxel face meshing, compact packed vertex buffers, frustum culling, and pooled GPU buffers reused across previews. |
| **Starlight** *(replaces Phosphor)* | Rewrites light engine using regional propagation instead of vanilla's redundant BFS checks. | Skip lighting propagation during matrix scan; during Dual Preview, compute only cheap heightmap/sky-shade + analytical AO (toggleable Starlight-style blocklight preview for lava/furnace/campfire glow). |
| **Phosphor** | Lighter patch optimizing vanilla's existing lighting checks (incompatible with Starlight). | Superseded by Starlight-style fast analytical/regional lighting toggle (`lighting_mode`: `Off` / `Fast` / `Full`). |
| **FerriteCore** | Deduplicates blockstates, model maps, and internal registries to slash RAM usage. | Compact `u16`/`u8` block palette arrays, bitpacked feature flags (`u32`/`u64` per seed row), and zero heap allocations inside hot scan loops. |
| **WorldPreview** | Streams live chunks onto the loading screen so runners judge spawn before worldgen hits 100%. | Progressive preview generation: render surface heightmap + spawn structures immediately, then stream details lazily; support instant Front+Back views. |
| **StandardSettings** | Automatically enforces consistent FOV, RD, graphics, audio, and keybind presets on every reset. | Built-in **StandardSettings profile** applied automatically when entering Preview Wall or exporting launch configs (Quake Pro FOV, RD, stretched res, gamma, clouds off, entities/pie-chart defaults). |
| **Atum** | Automates continuous seed-reset loops and tracks attempt counts (required dependency for SeedQueue). | Continuous background scanner loop with attempt counter, seeds/sec (`SPS`), match rate (`1 in N`), and auto-queue feeding. |
| **SpeedRunIGT** | High-precision RTA/IGT timer hooking world load and run completion. | Built-in benchmark & session timers (RTA elapsed, scan SPS, matches/min, Wall RPS benchmark toast). |
| **Krypton** | Optimizes Netty networking stack packet compression & serialization. | No loopback TCP/Netty packet layer between server & preview renderer — direct zero-copy shared memory handoff (`Arc`/ring buffer). |
| **EntityCulling** | Async ray-trace/path-trace culling skips rendering mobs/block-entities hidden behind solid blocks. | Skip rendering occluded entities & block-entities in preview tiles; toggleable occlusion culling and pie-chart entity-visibility checks. |

### Highest-Impact Shortcuts for Ultra-Fast Seed Checking & Low RAM
1. **Exact-Math Filter Before Terrain**: Compute RNG → Biome layers (low scale) → Spawn estimate → Structure placement math (O(1) region hash!) → **Reject ~99.5%+ of seeds** without ever touching 3D noise, carvers, lighting, or blocks.
2. **Lazy Stronghold & Structure Internals**: Skip Stronghold, Mineshaft, Dungeon, and Mansion generation unless explicitly toggled in the active filter.
3. **Skip Full Carvers & Lighting on Scan**: Only run height/terrain noise when a feature actually depends on surface elevation or exposure (e.g., ruined portal surface vs buried, spawn chunk height, preview meshing).
4. **Zero-Copy Pooling & Compact SoA Storage**: Reuse per-thread scratch buffers for biome layer sampling and noise fields; store matrix hits in compact flat vectors so 100,000 scanned hits take only a few MB.
5. **Dual-View Preview Throttling**: Render Front+Back tiles to pooled offscreen textures only when dirty or within `previewFPS`; freeze locked previews when `freezeLockedPreviews` is ON.

---

## 5. ZSG / ZRSG (Filtered Overworld Speedrunning) Conventions

- **ZSG (ZigSeedGlitchless)** (popularized by DuncanRuns) & **ZRSG** (ZSG/FSG-style filtered overworld practice combined with RSG routing):
  - **Overworld is filtered** to eliminate unplayable dead resets (e.g., barren ocean spawns with no wood/structures/lava).
  - **Nether is left completely vanilla/random** so runners still practice authentic RSG bastion/fortress finding and routing.

### Popular 1.16.1 Overworld Seed Archetypes & Filter Criteria

| Archetype | Typical Distance From Spawn | Key Conditions / Loot | Pie-Chart / Visual Cues |
|---|---|---|---|
| **Blacksmith / Village** | `<= 7 chunks` (~112 blocks) | Weaponsmith / Toolsmith / Armorer house (furnaces, obsidian, iron/diamond gear, food/hay bales), golem iron, nearby river/water + lava pool. | Furnace (`furnace` block entity), chests, beds, village roofs on F5 back/front view. |
| **Snowy Tundra / Taiga Village** | Near spawn | Snowy village houses (furnaces, campfires, brewing stand in igloo nearby), food/hay, easy landmarking. | White/snow biome tag, `campfire` / `furnace` block entities, igloo basement check. |
| **Buried Treasure (BT / Mapless)** | `<= 10 chunks` (prefer beach close to 0,0) | Beach biome, nearby wood/tools, guaranteed chest (iron, diamonds, food, TNT/gold). Often paired with magma ravine. | Entities/Block Entities pie spike (`chest`) at **2–8 RD** during mapless search! |
| **Shipwreck** | `<= 4–6 chunks` | Prefer upright/full shipwrecks (instant wood + safe food chest + iron/diamond supply chest). | `chest` block entity spike, ocean/beach spawn. |
| **Desert Temple** | Near spawn | Accessible pyramid near village/portal/lava; TNT + high-value chests (iron/gold/diamonds/enchants). | `chest` block entities, desert biome tag. |
| **Ruined Portal** | Close to spawn / paired with starter structure | Surface / exposed (air pocket), crying obsidian count, lava blocks, chest loot (flint & steel, fire charge, iron nuggets, gold). | Block-light / particles / `lava` / `crying_obsidian` within local radius; portal frame glow in preview. |
| **Ocean Monument** | Visible / within RD from spawn | Valid deep ocean biome; 3 **Elder Guardians** (mining fatigue/gold blocks). Often scanned as a positive landmark or pie-chart test. | `entity` pie chart spike for **Elder Guardian** / squid / dolphin counts. |
| **Igloo** | Snowy tundra / snowy taiga | Furnace inside; 50% chance of **basement** (ladder, brewing stand, cauldron, golden apple, cured villager setup). | White biome tag, furnace block entity. |

---

## 6. PieQueue UI/UX Design Spec (4 Screens)

Theme: **High-contrast Pure Black (`#000000`) & Minecraft/SeedQueue dark stone aesthetic** (crisp pixel-aligned borders, monospace seed readout, subtle green/white/amber/red status indicators, zero visual clutter).

### Screen 1: Seed Matrix (Pure Black Horizontal Box Grid)
- **Background**: Pure `#000000`.
- **Layout**: Horizontal matrix of crisp colored square/rectangular boxes — **1 row per matching/recent seed**, **1 column per tracked feature/tag** — with sticky column headers at the top.
- **Box Color Coding**:
  - **Bright Green (`#22C55E` / `#00E676`)**: Positive feature **present** (e.g., Furnace, Blacksmith, Particles/Lava, Crying Obsidian, Elder Guardian, Buried Treasure, Shipwreck, Desert Temple, Ruined Portal, Igloo Basement). Hover/tooltip shows exact distance, count, and coordinates.
  - **White / Distinct Accent (`#FFFFFF` / `#7DD3FC` / `#FACC15`)**: Filter / biome tag (e.g., Snowy Tundra / Ice Spikes / Taiga = crisp white, Campfire tag = warm amber/white, Ocean/Beach = cyan) so runners visually distinguish *feature hits* from *biome/environment tags* at a glance.
  - **Pure Black (`#000000` with faint `#1E1E1E` hairline border)**: Feature **absent**.
  - **Optional dim green**: Present outside tight pie-chart RD threshold but within wide scan radius.
- **Header Controls & Filter Presets Bar**:
  - One-click presets: `ALL`, `ZSG BT`, `ZSG Village`, `ZSG Shipwreck`, `Ruined Portal`, `Snowy Tundra`, `Ocean Monument`, `Blacksmith+Lava`, `Custom`.
  - Quick toggles: `Auto-Scroll`, `Only Matches`, `Pause/Resume Scan`, `Send Selected to Wall`, `Clear`.
- **Bottom Seed Stats Bar**:
  - `Scanned: N` · `Matches: M (1 in K)` · `SPS: X/s` · `Queue: Q / maxCapacity` · `Active Threads: T` · `Est. RAM: R MB` · Active RD & FOV badge.
- **Row Interaction**:
  - Click row to select; double-click or press `L` to lock & push to Dual Preview Wall; right-click menu: *Copy Seed*, *Preview Front+Back*, *Save to Seed Bank*, *Open Launch*, *Discard*.

### Screen 2: Dual Preview Wall (SeedQueue-Inspired, Front + Back)
- **Grid**: Configurable `rows × columns` (default `2×2`, up to `10×10`), with optional `locked` sidebar strip and `preparing` indicator strip matching SeedQueue's `Layout` groups.
- **Per-Seed Tile — Dual View**:
  - Each tile is split **horizontally (or stacked toggle)** into **FRONT** (spawn look direction) and **BACK** (`+180°` behind spawn) cameras rendered simultaneously at configurable **FOV** (default **Quake Pro 110°**, toggleable `70°` Normal ↔ `110°` Quake Pro) and **Simulated Window Size / Stretched Aspect Ratio** (e.g., `16:9`, `16:10`, `4:3`, `tall 384×16384`, or custom `W×H`).
  - Thin label overlay per sub-view (`FRONT`, `BACK`, yaw/pitch), numeric seed ID, generation `%` / chunkmap when loading, mini green/white feature pips mirroring Screen 1, and animated/crisp **Lock icon** when locked.
  - Optional pause-menu overlay (`showPauseMenu`), chunkmap-only mode (`simulatedWindowSize <= 90×90` & `!waitForPreviewSetup`), and FPS/profiler debug overlay (`showDebugMenu`).
- **Full SeedQueue Controls**:
  - All 14 keybinds from §3 active on hover/global + clickable toolbar pills (`Reset All [T]`, `Focus Reset [F]`, `Lock [L]`, `Play Next Lock`, `Benchmark`, `Swap FOV`, `Stretched Toggle`).
  - Audio cues scaled by `soundVolume` (optional synthesized click/chime tones).
  - Bottom status bar showing `Wall FPS`, `Preview FPS`, `Preparing`, `Locked count`, `Scheduled join`, and active benchmark progress (`X / 1000 resets · Y RPS`).

### Screen 3: Seed Bank & Cold Button Launch
- **Seed Bank Table**: Persistent list (saved as JSON) of locked/starred seeds with columns: `Seed`, `Timestamp`, `Preset/Tag`, `Biome`, `Feature Matrix Mini-Pips`, `Spawn XYZ`, `Key Distances`, `Notes`.
- **Actions**: Search/filter bank, sort by match score/date/structure distance, **Copy Seed**, **Copy `/tp` or `/locate` notes**, **Export CSV / JSON / `.txt` seed list**, **Import seeds**, **Remove / Clear**.
- **Single "Cold Button" Launch Flow**:
  - One prominent, unmistakable **Launch Seed** ("Cold Button") CTA button:
    - Shows the selected seed + target MC version (`1.16.1`) + launcher/instance path (configurable in Settings: MultiMC/Prism CLI, direct JVM with portable JDK, or clipboard-ready `--quickPlay` / copy-seed fallback).
    - Clicking once copies the seed to clipboard, persists launch metadata, optionally launches the configured Minecraft 1.16.1 instance cleanly, and displays a concise status toast (`Ready` / `Copied` / `Launched` / actionable error if launcher path isn't set).
  - Zero clutter, zero multi-step wizards.

### Screen 4: Settings Page (Minecraft / SeedQueue-Themed)
Styled like Minecraft/SpeedrunAPI's dark stone button-and-slider menu with left/top category tabs and tooltip descriptions for every option:
1. **Queue Settings**: `maxCapacity`, `maxConcurrently`, `maxConcurrently_onWall`, `maxWorldGenerationPercentage`, `resumeOnFilledQueue`.
2. **Wall Screen Settings**: `useWall`, `rows`, `columns`, `simulatedWindowSize` (with **Stretched Aspect Presets**: Native, 16:9, 16:10, 4:3, Tall, Chunkmap 90×90), `resetCooldown`, `showPauseMenu`, `waitForPreviewSetup`, `bypassWall`, `smartSwitch`, `soundVolume`, **Dual-View Layout** (Side-by-Side / Stacked), **StandardSettings FOV** (`Normal 70`..`Quake Pro 110`).
3. **Keybindings Sub-Screen**: All 14 SeedQueue bindings with **Primary**, **Secondary**, and **Blocking** key pickers + conflict highlights + Reset to Defaults.
4. **Performance Settings**: `wallFPS`, `previewFPS`, `preparingPreviews`, `freezeLockedPreviews`, `reduceLevelList`.
5. **Pie-Chart & Filter Thresholds**:
   - Entity / Block-Entity Pie Render Distance (`2 RD` – `16 RD`, presets `2 RD`, `5 RD`, `8 RD`, `12 RD`).
   - Block-light / particle / lava / crying-obsidian check radius (default `16` blocks).
   - Feature detection toggles & max distances (Blacksmith/Furnace, Campfire, Igloo/Basement, Ocean Monument / Elder Guardian, Buried Treasure, Shipwreck, Desert Temple, Ruined Portal, Snowy Tundra/Biome tags).
   - Nether mode note (`Vanilla / Unfiltered — ZSG/ZRSG standard`).
6. **MCSR Optimization Toggles**:
   - `LazyStronghold` (skip stronghold during scan; compute lazily on demand).
   - `FastReset` (instant zero-disk discard).
   - `LazyDFU` (lazy asset/LUT init).
   - `Lithium` (fast math/skip entity AI).
   - `Sodium` (culled chunk meshing & pooled GPU buffers).
   - `Starlight` / `Phosphor` / `Off` lighting selector for previews.
   - `FerriteCore` (compact bitpacked matrix storage).
   - `WorldPreview` (progressive preview streaming).
   - `StandardSettings` (auto-apply FOV/RD/stretched res on wall & launch).
   - `Atum` (continuous auto-scan loop).
   - `SpeedRunIGT` (RTA/SPS/RPS timers & benchmark toast).
   - `EntityCulling` (occluded entity skip in previews).
7. **Misc & Troubleshooting**: `benchmarkResets`, `checkMinMemory`, Seed Bank storage path, Minecraft launcher / instance path for Cold Button Launch.
8. **Advanced Settings Gate** (`showAdvancedSettings` with confirmation prompt) unlocking:
   - **Threading**: `seedQueueThreadPriority`, `serverThreadPriority`, `backgroundExecutorThreads`, `backgroundExecutorThreadPriority`, `wallExecutorThreads`, `wallExecutorThreadPriority`, `chunkUpdateThreads`, `chunkUpdateThreadPriority`.
   - **Experimental**: Fast biome pre-filter, aggressive preview culling, experimental parallel noise.
   - **Debug**: `showDebugMenu`, `useWatchdog`, `showChunkMaps`.
