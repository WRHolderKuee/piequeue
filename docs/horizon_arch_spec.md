# Horizon Architecture Spec for PieQueue (`crates/client`)

Actionable architectural notes sourced directly from **`horizon-rust/horizon`** (GitHub `main`, inspected 2026-12-21; 15.4k stars, Minecraft 26.3 rewritten in Rust + `wgpu`) and direct inspection of the local Minecraft **1.16.1** `client.jar` (`C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar`).

> [!IMPORTANT]
> **Windows ARM64 target note (Snapdragon X Plus, `aarch64-pc-windows-gnullvm`):**
> Per Horizon's `docs/windows-arm64.md`, on Windows ARM64 `Graphics API: Auto` **prefers DirectX 12 before Vulkan** due to an observed Vulkan device-loss in testing (keep Vulkan selectable as an option). Avoid x86-only intrinsics and heavy C/C++ build dependencies (`shaderc`, `ring`, etc.) — stick to pure-Rust crates (`wgpu` with WGSL/`naga`, `miniz_oxide`/`flate2`, `lz4_flex`, `zip`, `image`, `ab_glyph`, `cpal`).

---

## 1. Horizon Crate & Module Layout

Horizon enforces a strict **3-layer dependency DAG** (`docs/layers.md`): `engine` → `platform` → `horizon` (product/extras). Tools never ship as dependencies. For PieQueue we only care about how Horizon splits its **engine** and **client** crates (~80+ crates in the full repo; core runtime subset below):

| Responsibility | Horizon Crate(s) | Key Modules (`src/`) | Notes for PieQueue |
|---|---|---|---|
| **Core primitives & math** | `horizon-core` | `paletted.rs` (+ `paletted/warm.rs`), `biome.rs`, `bounding_box.rs`, `dimension.rs`, `fast_hash.rs`, `geometry/`, `jmath.rs`, `nbt.rs`, `noise/`, `position.rs`, `random.rs`, `storage.rs`, `ticks/` | Mirrors PieQueue's `crates/mc116`. Keep `BlockStateId`, `PalettedContainer`, RNG, and math pure & headless. |
| **Portable SIMD** | `horizon-simd` | `lib.rs`, `x86.rs`, `neon.rs`, `wasm.rs`, `scalar.rs`, `unpack.rs` | Zero-dep capability-token API (Google Highway-inspired). Safe wrapper isolating `unsafe` intrinsics (incl. NEON for ARM64). |
| **Thread pool & alloc** | `horizon-threads` | `jobs.rs`, `capped.rs`, `work.rs`, `server_core.rs`, `alloc_count.rs`, `heap_census.rs`, `sizing.rs` | Dynamic ceiling pool: wakes **last-sleeping worker** (LIFO) for warm cache/heap pages, retires idle threads after `IDLE_RETIRE` / releases buffers after `IDLE_RELEASE` (5 s). |
| **World core & worldgen** | `horizon-world` | `worldgen/`, `registry.rs`, `region.rs`, `heightmap.rs`, `fluid*.rs`, `entity_collision.rs`, `entity_move.rs`, `world_ray.rs`, `loot.rs`, `level/` | Headless world state, collision shapes, biome/terrain/structure generation. Reused identically by server & client. |
| **Chunk persistence** | `horizon-chunk-store`, `horizon-chunk-codec`, `horizon-chunk-native` | `sector.rs`, `vfs.rs` | Opaque region-record store behind a `Vfs` trait (real FS or simulated). Serialization/compression live above it. **PieQueue skips disk entirely** on cold seed previews / resets. |
| **Asset parsing (vanilla JAR)** | `horizon-assets`, `horizon-prepare` | `zip.rs`, `blockstate.rs`, `model.rs`, `resolve.rs`, `bake.rs`, `animation.rs`, `palette.rs`, `resource_source.rs` | `horizon-prepare` extracts tables (`facts.json`, `model-states.json`, etc.) + player files from the user's own `client.jar` with zero redistributed Mojang assets (`docs/prepare-without-java.md`). |
| **Client data, lighting, meshing, streaming, wgpu renderer** | `horizon-client-render` | `chunk.rs`, `chunk/light_rows.rs`, `chunk_map.rs`, `light.rs`, `mesher.rs` (`packed.rs`, `sides.rs`, `fluid.rs`, `lighting.rs`, `leaf_culling.rs`, `meshlet.rs`), `streaming.rs`, `block_sprites.rs`, `atlas_sources.rs`, `font.rs`, `hud.rs`, `audio.rs`, `camera.rs`, `gfx.rs`, `gfx/*` | **No gameplay dependency** — edits to gameplay do not recompile render/probe crates. Note: `gfx.rs` is the core orchestrator; `gfx/*` holds specialized passes (`arena.rs`, `cull.rs`, `gpu_culling.rs`, `occlusion.rs`, `resident.rs`, `upload.rs`, `translucency.rs`, `visbuffer.rs`, `mesh_shader.rs`, `pack_atlas.rs`). |
| **Input & windowing** | `horizon-client-input` | `window.rs`, `input.rs`, `input_queue.rs`, `keybinds.rs`, `keymapping.rs`, `mouse.rs`, `actions.rs`, `held.rs`, `gamepad.rs` | Cleanly separates `winit` event handling, raw mouse look, keybinds, and action buffering from gameplay and rendering. |
| **Shared client/server core** | `horizon-client-core`, `horizon-command`, `horizon-items`, `horizon-protocol` | `block_entity_nbt.rs`, command parsing, item definitions, packets | Separates wire/data types so integrated & dedicated servers share them cleanly. |
| **Gameplay & Integrated Server** | `horizon-client` (+ splitting into `horizon-gameplay`, `horizon-client-gameplay`, `horizon-server`) | `game.rs`, `game/runtime/window_handler.rs`, `game/host/` (`mod.rs`, `draw.rs`, `services.rs`), `game/world/`, `game/mobs/`, `game/entities/`, `game/network/`, `vanillagen.rs`, `lan/` | `horizon-client-lib` exposes reusable modules without gameplay; `main.rs` is a thin shim calling `entry::main`. Integrated server runs on a dedicated thread using immutable `Arc` chunk snapshots + channels. |

### Key Structural Split Horizon Uses (Worth Copying)
1. **No gameplay in the renderer crate:** `render` takes chunks, light, block registry, and camera state — never mob AI, crafting, or commands. That keeps compile times fast and lets PieQueue's **Screen 2 Dual Preview Wall** reuse the exact same `render` crate with zero integrated-server overhead.
2. **Thin executable shell:** `main.rs` delegates immediately; tools/probes/previews link the library directly.
3. **Immutable `Arc<Chunk>` snapshots across threads:** Server/world thread owns mutation; workers and renderer receive cheap `Arc` snapshots tagged with a sequence number so stale results are silently dropped.

---

## 2. Key Performance Techniques (Beating Java + Sodium + Lithium + Starlight + FerriteCore)

Verified from Horizon's source headers, `docs/performance/terrain-storage.md`, `docs/graphics.md`, and `docs/memory.md`:

| Technique | Horizon Module | How It Works | Why It Beats Modded Java |
|---|---|---|---|
| **Paletted blocks + warm LZ4 tier** | `horizon-core/src/paletted.rs`, `paletted/warm.rs` | 4-bit palette covers ~85% of sections; out-of-simulation chunks (>10 s idle, no other `Arc` owner) are LZ4-packed (saving **65.3%** vs raw: 225.5 → 78.2 MiB across 109,265 sections; decode **1.3–1.8 µs**, pack **3.4–3.8 µs** in Rust release). Reads go through a lock-free 8-entry thread-local `Rc` cache. | Beats FerriteCore with zero GC pressure and ~1.5 µs decode vs Zstd's 12.2 µs. |
| **Row-paletted light (`NibbleRows`)** | `horizon-client-render/src/chunk/light_rows.rs` | Each `y,z` line of 16 nibbles = one `u64`. Distinct rows are stored in a canonical palette with 0/1/2/4/8-bit indices (or `RAW` 256 rows). Only ~5% of sections have varying light; average 33/256 distinct rows. | Cuts light memory **77.4%** (2 KiB → **464 bytes/section** avg; 131.3 → 29.7 MiB) with **zero decompression** (2 loads/read) and `==` compares values directly. |
| **24-byte packed solid quads** | `horizon-client-render/src/mesher/packed.rs` | Whole cube faces (and 1/16-grid axis-aligned rectangles) pack into a **single 24-byte record** (6 `u32` words: tint/alpha, 4×grey AO, packed 6-bit UV rect, sprite layer + 4×light + corner/winding/axis) instead of `4 × 24 = 96` bytes of vertices. Expanded in vertex shader (`section_corner`). Non-fitting quads store a `FULL` bit (`1 << 31`) pointing to 4 full vertices. | **4× smaller VRAM & bandwidth** than classic vertex buffers (even better than Sodium's 20-byte vertex format, 80 B/quad → 24 B/quad). Bit-exact parity verified against CPU expansion. |
| **Single GPU vertex arena + indirect multi-draw** | `horizon-client-render/src/gfx/arena.rs` | One page-backed GPU buffer (`GRAIN = 64` vertices, `PAGE_BYTES = 256 MiB`, `LARGE_PAGE_BYTES = ~2 GiB` for non-storage translucent buffers). First-fit `FreeList` with O(1) `total` + `max_bound` skip. Bound **once per frame**, all sections drawn via indirect multi-draw. | Eliminates per-chunk buffer binds and driver draw overhead. |
| **Facing-bucket + Morton quad ordering** | `horizon-client-render/src/mesher/sides.rs` | Solid quads are sorted into 6 axis-facing buckets + 1 "other" bucket, ordered front-to-back by plane and **2D Morton order** (3D Morton for "other"). Each frame submits only the **1–2 contiguous runs** of buckets facing the eye (with `1/16` margin). Opaque and cutout parts are separated into `Part` runs. | Drops ~50% of back-facing terrain quads before vertex fetch with **no per-quad branching** and better GPU cache coherence. |
| **Dense column-grouped culling (`Resident<T>`)** | `horizon-client-render/src/gfx/resident.rs` | `ColumnHeader { x, z, low, high }` packed **4 per 64-byte cache line**. A single frustum/RD test rejects an entire column of 16+ sections without hashing or chasing pointers. Tight per-section local AABBs (`[Vec3; 2]`). | Zero hash lookups during per-frame culling walk. |
| **Async cave-occlusion BFS (`Occlusion`)** | `horizon-client-render/src/gfx/occlusion.rs` | Vanilla `SectionOcclusionGraph` BFS through section `VisGraph` connectivity runs **off the render thread** on dense arrays around the camera. Frames use the last finished graph (never block). Generation counter + bitset synced to GPU culling. | Keeps frame times flat during camera snaps/fast movement. |
| **GPU frustum/cave cull & 2-phase Hi-Z occlusion** | `horizon-client-render/src/gfx/gpu_culling.rs`, `gfx/cull.rs` | Optional compute pass filters sections against integer frustum + cave-reach bitset; `cull.rs` does 2-phase reversed-Z Hi-Z occlusion (phase 1 draws last-seen sections, downsamples depth, tests hidden AABBs in compute, phase 2 draws newly visible sections via GPU-written indirect counts). | Halves overdraw/vertices on integrated GPUs (great for Snapdragon Adreno). |
| **Leaf culling modes** | `horizon-client-render/src/mesher/leaf_culling.rs` | Built on the worker's padded snapshot: `Solid`, `Solid Aggressive`, `Hollow`, `Hidden` (drops interior leaf faces without losing canopy look). | Big win in forests/taigas/jungles. |
| **Compact 2-byte-per-cell light flood fill** | `horizon-client-render/src/light.rs` | Precomputes `info[state] = emission<<16 | type<<4 | dampening` + `block_masks` direction occlusion table. Workers flood-fill a **48×48** (3×3 chunk) neighborhood using only 2 bytes/cell (`u16`) to fixed point; block edits use incremental `relight_block`. | Beats Phosphor/Starlight via flat table lookup, zero JVM boxing, and parallel worker execution. |
| **Reused staging belt (`upload.rs`)** | `crates/horizon-client-render/src/gfx/upload.rs` | Keeps mapped staging chunks (`CHUNK = 1 MiB`) warm across frames; writes animated sprites and mesh uploads into the frame's command encoder instead of calling `Queue::write_buffer`/`write_texture` per upload. Bands large texture uploads to avoid doubling RAM. | Eliminates per-upload kernel/driver spikes. |
| **LIFO dynamic worker pool + `streaming.rs`** | `horizon-threads/src/jobs.rs`, `streaming.rs` | Coarse jobs (generate, decorate, light, mesh) run closest-first on a ceiling pool. Immutable `Arc` snapshots + sequence numbers discard stale work cleanly. | Sub-millisecond startup and zero wasted work on rapid resets. |
| **Texture arrays (no bleeding/stitch cost)** | `horizon-client-render/src/block_sprites.rs`, `gfx/pack_atlas.rs` | Native renderer stores block sprites as **layers of square `Texture2DArray`s** (UVs always `0..1`, clean hardware mipmaps, trivial single-layer animation updates). Stitched 2D atlas is only built when needed (e.g. external shader packs). | Zero UV bleeding across tile edges, instant sprite load, trivial animation. |
| **Optional advanced paths (skip for MVP)** | `gfx/mesh_shader.rs`, `gfx/visbuffer.rs` | Hardware mesh shaders (16-quad slices, `EXPERIMENTAL_MESH_SHADER`) and visibility buffer (`R32Uint` quad-ID resolve). Both are **opt-in** in Horizon behind env vars. | Documented here for completeness; **do not build in MVP Wave 2**. |
| **Zero-copy cold reset & RAM discipline** | `horizon-threads` (mimalloc / census) | No JVM heap, no DFU (LazyDFU equivalent is automatic), no disk round-trip for preview worlds. Horizon reports ~1.4 GB steady RSS for full 26.3 gameplay with all systems; PieQueue's stripped 1.16.1 client can target **< 150–250 MiB RSS**. | Instant Cold Button launch & resets in milliseconds. |

---

## 3. Minecraft 1.16.1 `client.jar` Asset Paths & Runtime Atlas Plan

**Inspected JAR:** `C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar`  
**`version.json`:** `id="1.16.1"`, `world_version=2567`, `protocol_version=736`, `pack_version=5`, `stable=true`.  
**Totals:** 14,656 ZIP entries total, **5,505** under `assets/minecraft/`.

### Exact Asset Inventory Inside `1.16.1` `client.jar`

| Category | Exact JAR Path Prefix | Count | Details / Notes |
|---|---|---|---|
| **Block textures** | `assets/minecraft/textures/block/*.png` | **694** PNGs | **653** are exact `16×16`. **41** are vertical animated strips (`W=16` or `32`, `H = k·W`). **0** other square sizes! |
| **Animation metadata** | `assets/minecraft/textures/block/*.png.mcmeta` | **41** `.mcmeta` | JSON `{ "animation": { "frametime": 2, "frames": [...], "interpolate": ... } }`. Example strips: `water_still.png` (`16×512`), `water_flow.png` (`32×1024`), `lava_still.png` (`16×320`), `lava_flow.png` (`32×512`), `campfire_fire.png` (`16×128`), `sea_lantern.png` (`16×80`), `nether_portal.png` (`16×512`). |
| **Block tex total size** | `assets/minecraft/textures/block/*` | 735 files | **287,341 bytes uncompressed** (~281 KiB!) / 287,804 compressed. Entire block texture set decodes in a few ms! |
| **Blockstate JSONs** | `assets/minecraft/blockstates/*.json` | **764** files | Maps state property strings (`facing=north,lit=true`, `snowy=false`, `""`) to model variants (and rotations `x`/`y`, `uvlock`, random arrays) or `multipart` rules. |
| **Block models** | `assets/minecraft/models/block/*.json` | **1,395** files | Inheritance via `"parent"` (`cube_all` → `cube` → `block`), `"textures"` map (`#all`, `#side`, `#top`, `#overlay`), `"elements"` (`from`/`to` in `0..16`, `faces` with `uv`, `texture`, `cullface`, `tintindex`). |
| **Item models / textures** | `assets/minecraft/models/item/*.json`, `textures/item/*.png` | 1,090 / 408 | Only needed later if adding hotbar/inventory icons. |
| **Fonts** | `assets/minecraft/font/default.json` (18 KB), `uniform.json`, `alt.json`, `glyph_sizes.bin` (64 KB) + `assets/minecraft/textures/font/` | 4 + 226 | Core bitmap sheets (non-unicode): `ascii.png` (1,494 B), `accented.png` (10,202 B), `nonlatin_european.png` (7,334 B), `ascii_sga.png` (500 B), plus `unicode_page_XX.png`. Load only `ascii.png` + `accented.png` + `nonlatin_european.png` for crisp MC font rendering. |
| **Biome colormaps** | `assets/minecraft/textures/colormap/grass.png`, `foliage.png` | 2 PNGs | `256×256` triangular lookup indexed by `(temperature, downfall * temperature)` for `tintindex: 0` (grass, leaves, vines). |
| **Environment** | `assets/minecraft/textures/environment/{sun,moon_phases,clouds,rain,snow,end_sky}.png` | 6 PNGs | Skybox sun/moon/clouds/weather. |
| **HUD / GUI** | `assets/minecraft/textures/gui/*.png` (+ `container/*.png`) | 61 PNGs | Crosshair, hotbar/hearts (`icons.png`, `widgets.png`), etc. |
| **Entities / Particles / Lang** | `textures/entity/` (415), `textures/particle/` (139), `lang/en_us.json` (1) | — | Sounds are **NOT** in `client.jar`; they live in the user's launcher `.minecraft/assets/objects/` indexed by `assets/indexes/1.16.json` (optional for MVP). |

> [!TIP]
> **Legal / redistribution rule:** Never commit or embed Mojang PNGs/JSONs into PieQueue. At runtime, discover the user's `1.16.1` `client.jar` (configurable path in Settings, defaulting to `.minecraft/versions/1.16.1/1.16.1.jar` or the local dev path) and read directly from the ZIP in memory.

### Fast Runtime Texture Atlas / Array Plan (Recommended)

Because **every** 1.16.1 block PNG is either `16×16` (653) or a vertical strip of `16×16` / `32×32` frames (41), we have an ultra-clean, zero-bleed path inspired directly by Horizon's `block_sprites.rs`:

1. **Primary recommendation — `wgpu::TextureDimension::D2` with `depth_or_array_layers = 694` (`16×16` `Texture2DArray`):**
   - For the 2 `32×H` animated fluid strips (`water_flow.png`, `lava_flow.png`), either downsample the top `32×32` frame to `16×16` (box filter) for a single uniform `16×16×694` array (total RGBA8 VRAM = **~711 KiB** uncompressed, ~950 KiB with 5 mip levels!), OR keep a separate 2-layer `32×32` array if crisp flowing water matters.
   - **Zero UV stitching, zero atlas packing, zero neighbor bleeding** with `Nearest` filtering (and clean mipmaps via hardware/box downsample).
   - **Load time:** Open `client.jar` with `zip`, iterate `assets/minecraft/textures/block/*.png` (**287 KB total**), decode PNG bytes in parallel with `rayon` or sequentially (~3–10 ms total!), take frame 0 (store strip frames only for the 41 animated `.mcmeta` sprites), upload once via `queue.write_texture` (or staging belt).
   - **Animations:** Every game tick (20 TPS), advance `frametime` for the 41 animated sprites and overwrite only their changed layer(s) (`16×16×4 = 1 KiB` per layer).
   - **Cache:** Optionally write a flat binary cache (e.g. `cache/sprites_1_16_1.bin` keyed by JAR size+hash) so cold restarts map in < 2 ms without PNG decoding.
2. **Blockstate → Model → Face Sprite Resolver (MVP Fast Path):**
   - Parse all 764 `blockstates/*.json` and 1,395 `models/block/*.json` once (~15–30 ms).
   - Flatten `"parent"` chains into resolved `Vec<ModelElement>` (most blocks are `cube_all`, `cube_column`, `orientable`, `grass_block`, `cross`, `slab`, `stairs`).
   - Resolve `#texture` references to `sprite_layer: u16` indices in the `Texture2DArray` and precompute per-`BlockStateId` `BakedBlockModel` (opaque/cutout/translucent render layer, `cullface` flags, `tintindex`, face UVs).
   - Support **hardcoded fallback** color cube only for missing/special block-entity models (`chest`, `bed`, `sign`, `banner`, `shulker_box`, `bell`, `conduit`, `skull` — in 1.16.1 `chest.json` has only a particle texture because chests render as block entities!).
3. **Biome tinting:** Read `colormap/grass.png` and `colormap/foliage.png` once (`256×256` RGBA = 256 KiB each), sample `(temp, downfall * temp)` during meshing (or upload to a GPU texture) and multiply quads with `tintindex == 0`.
4. **Font rendering:** Load `assets/minecraft/textures/font/ascii.png` (`128×128`, 16×16 grid of 8×8 glyphs matching `default.json`'s `chars` table) directly into a small UI texture for authentic Minecraft crisp bitmap text (F3 pie chart / HUD / debug overlay).

---

## 4. Recommended Minimal Crate Architecture for `crates/client`

PieQueue's current workspace (`C:\Users\X\Documents\Antigravity\piequeue\Cargo.toml`, edition `2021`) has:
- `crates/mc116` — 1.16.1 Java RNG, biome layers, spawn locator, structures (headless core).
- `crates/scanner` — high-throughput seed scanning & pie-chart filtering.
- `crates/app` — PieQueue UI (4 screens: Seed Matrix, Dual Preview Wall, Seed Bank + Cold Button, Settings).

### Adding `crates/client` (Single Focused Crate, Clean Internal Modules)

Rather than exploding into 20+ Horizon crates in Wave 2, add **one focused crate `crates/client`** with both a **library target** (embeddable by `crates/app` for Screen 2's live Front+Back previews AND instant Cold Button launch) and a **standalone binary** (`piequeue-client`, launched directly for zero-overhead speedrunning):

```
crates/client/
├── Cargo.toml
└── src/
    ├── lib.rs            # Public API: ClientConfig, LaunchParams, PreviewRenderer, run_client()
    ├── main.rs           # Thin binary shim: parse --seed / --jar / --rd / --fov / --pos / --yaw -> run_client()
    ├── assets/
    │   ├── mod.rs        # Vanilla JAR discovery + Zip reader + sprite cache
    │   ├── atlas.rs      # 16×16 Texture2DArray builder + .mcmeta animation stepper + grass/foliage colormaps
    │   ├── models.rs     # blockstates/*.json + models/block/*.json flattener -> BakedBlockModel table
    │   └── font.rs       # ascii.png bitmap glyph UV table + width scanner
    ├── world/
    │   ├── mod.rs        # Chunk / Section (16×16×16 paletted blocks + NibbleRows light) + World map
    │   ├── light.rs      # Compact 2-byte/cell 3×3 flood-fill sky/block light + incremental relight
    │   ├── gen.rs        # Adapter bridging crates/mc116 (terrain, biomes, spawn, structures) -> Chunk
    │   └── server.rs     # Integrated server thread: 20 TPS tick loop, block edits, Arc<Chunk> streaming channel
    ├── mesh/
    │   ├── mod.rs        # Padded snapshot builder, AO + smooth lighting, culled face emission
    │   ├── packed.rs     # 24-byte packed solid quad format (+ FULL fallback) matching Horizon's layout
    │   └── sides.rs      # 6+1 facing buckets (opaque/cutout/translucent split)
    ├── render/
    │   ├── mod.rs        # wgpu device init (DX12-first on Windows ARM64, Vulkan fallback), swapchain, render loop
    │   ├── arena.rs      # Page-backed GPU vertex arena + FreeList + single-bind indirect/multi-draw
    │   ├── culling.rs    # ColumnHeader frustum + RD culling (CPU first; GPU cull optional later)
    │   ├── pipelines.rs  # WGSL shaders: terrain.wgsl (unpacks 24-byte quads), water/translucent, sky, hud/text
    │   ├── upload.rs     # Reused staging belt for meshes + animated sprite updates
    │   └── f3_overlay.rs # Optional F3 / pie-chart debug overlay (FPS, pos, biome, entity/BE counts)
    ├── game/
    │   ├── mod.rs        # Player state, fixed 20 TPS physics (AABB vs voxel collision, sprint/jump/creative fly)
    │   ├── input.rs      # winit event loop, mouse look, WASD/Space/Shift/F5 front+back/Quake Pro FOV/break/place
    │   └── audio.rs      # Optional stub (feature-gated `cpal`, off by default on MVP to keep build lean)
    └── preview.rs        # Offscreen wgpu dual-view (Front + Back, Quake Pro FOV, stretched aspect) helper for Screen 2
```

### Minimal Dependency Set (Pure Rust, ARM64 `gnullvm`-Friendly)

| Crate | Purpose | Notes |
|---|---|---|
| `mc116` (path) | Exact 1.16.1 RNG, biomes, spawn, structures | Zero duplication with scanner! |
| `wgpu` | Cross-platform GPU rendering (DX12/Vulkan/Metal) | WGSL compiled by pure-Rust `naga` (no `shaderc`/C++!) |
| `winit` | Window + raw mouse + keyboard input | Shared desktop windowing |
| `glam` | Vectors, matrices, frustum math | Fast, zero-dep |
| `bytemuck` | Zero-copy GPU struct casts (`Pod`, `Zeroable`) | For 24-byte quad records & uniforms |
| `zip` (with `deflate` via `flate2`/`miniz_oxide`) | Reading `client.jar` directly | Disable unneeded compression codecs (bzip2/zstd) |
| `image` (default-features = false, `png`) | Decoding 1.16.1 block/colormap/font PNGs | Tiny & pure Rust |
| `serde` + `serde_json` | Parsing blockstates, models, `.mcmeta`, `default.json` | Already likely in workspace |
| `crossbeam-channel` (or `std::sync::mpsc`) | Lock-free server ↔ client chunk snapshots & commands | Zero shared mutable locks |
| `rustc-hash` (`FxHashMap`) | Fast chunk-key `(cx, cz)` maps | Matches Horizon's `fast_hash.rs` |
| `lz4_flex` (optional, phase 2) | Warm-tier section compression | Pure Rust, safe encode/decode |
| `cpal` (optional feature `audio`) | Sound playback | Defer until post-MVP |

### Cold Button Instant-Launch Flow (`crates/app` → `crates/client`)

1. User clicks **Cold Button** on a selected seed in Screen 3 (or presses `play [R]` in Screen 2).
2. `crates/app` invokes `client::run_client(LaunchParams { seed, jar_path, render_distance, fov, spawn_pos, mode, .. })` either in-process (hiding/switching the launcher window for **0 ms process spawn** and reusing the already-loaded `Texture2DArray` + `BakedBlockModel` table!) OR spawning `piequeue-client.exe --seed <S> --jar <path>` for process isolation.
3. Because assets are already cached in memory (or binary-cached on disk), chunk generation runs on parallel workers using `crates/mc116` with **no JVM, no DFU, and no disk world writes** (in-memory only until user explicitly saves), the first playable frame at spawn renders in **tens to a few hundred milliseconds**.
4. **Reset (`R`/`E`)** inside the client simply bumps the streaming `generation` sequence number, clears the chunk map + arena free-list (`FreeList::give_all`), resets player state, and starts streaming the next seed — **zero texture reload, zero device recreation, zero disk I/O**.

### Recommended Wave 2 Build Order (MVP → Horizon Parity)

1. **MVP 1 — Assets + Offscreen Preview:** `assets/{mod,atlas,models,font}.rs` + `world/mod.rs` + `mesh/mod.rs` + `render/{mod,pipelines,culling}.rs` → verify 1.16.1 chunks render with real textures, grass tint, and correct block orientations.
2. **MVP 2 — Playable Loop + Integrated Server:** `world/{gen,light,server}.rs` + `game/{mod,input}.rs` + `main.rs` → WASD, mouse look, collision, creative/survival toggle, F5 front/back, Quake Pro FOV, block break/place, instant seed reset.
3. **Perf Pass (Horizon parity):** Swap full vertices → `mesh/packed.rs` (24 B/quad), add `render/arena.rs` + `render/upload.rs` staging belt + `mesh/sides.rs` facing buckets + `world/light.rs` `NibbleRows` + `ColumnHeader` frustum walk.
4. **Stretch:** Async cave-occlusion BFS (`occlusion.rs`), 2-phase Hi-Z GPU occlusion (`cull.rs`), `preview.rs` Dual Front+Back Wall integration, animated water/lava ticks, `audio.rs`, and region save export to real vanilla 1.16.1 `.mca`.
