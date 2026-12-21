# Handoff: `perf-auditor` (Release Benchmarks & Optimization Roadmap)

- **Owned Scope:** Read-only performance & code-quality audit (no repo files modified).
- **Hardware:** Windows 11 ARM64, **Snapdragon X Plus X1P42100** (8 cores), `aarch64-pc-windows-gnullvm`, real `minecraft-1.16.1-client-obf.jar`.

## Measured Release Benchmarks

### Pre-`79ba6f5` Baseline (`cd2b03b`)
- **Struct sizes:** `SeedReport = 304 B`, `StructureHit = 104 B`, `PieSlice = 56 B`, `Chunk = 1,312 B`, `ChunkSection = 4,112 B`.
- **`mc116::evaluate_seed`:**
  - `default (rd_mon=8, rd_ent=8, skip_sh=true)`: 1T **226.8 seeds/s** (4.41 ms) | 8T **881.1 seeds/s** (**3.88×**)
  - `AppSettings default (rd_mon=8, rd_ent=5)`: 1T **278.6 seeds/s** (3.59 ms) | 8T **1,121.8 seeds/s** (**4.03×**)
  - `tight 2RD (all rd=2, skip_sh=true)`: 1T **280.3 seeds/s** (3.57 ms) | 8T **1,291.5 seeds/s** (**4.61×**)
  - `with stronghold (skip_sh=false)`: 1T **211.5 seeds/s** (4.73 ms) | 8T **619.5 seeds/s** (**2.93×**)
- **`evaluate_seed` cost breakdown (avg 200 seeds):**
  - `locate_spawn`: **3.419 ms (~96% of total!)**
  - `get_biomes_in_area(r=32)`: `0.101 ms` (2.8%)
  - `find_structures_near(r=8)`: `0.037 ms` (1.0%)
  - `find_structures_near(r=2)`: `0.001 ms` (0.03%)
- **`WorldGen::generate_chunk` (7×7 around spawn, seed 42):** `WorldGen::new` **2.89 ms** | **0.491 ms/chunk** | avg **105.86 KiB/chunk** (68.5% uniform sections) → **~29.9 MiB** @ 8 RD, **~64.6 MiB** @ 12 RD.
- **`AssetPack::load_from_jar`:** 694 textures in **124.94 ms**.
- **`render_dual_preview` (5 seeds, real JAR):** `160×90 (cr=2)` **32.31 ms** | `240×135 (cr=2)` **58.76 ms** | `320×180 (cr=3)` **117.12 ms** | 8T batch `240×135 cr=2` **19.67 ms/seed eff**.
- **Live GUI WorkingSet (`qa-verifier` #48):** `piequeue.exe` **385.8–398.1 MB** (1,007–1,634 sps) | `piequeue-client.exe` **368.1–369.3 MB** (`client-core` #55).

### Wins Landed in `79ba6f5`
- **`render_dual_preview` (`160×90`, seed 42, real JAR):** **53.3 ms → 22.4 ms (2.38× faster)** via flat `ChunkGrid`, `air_masks` uniform-Air fast-skip, clamped `sample_texel`, and `compute_block_light_reuse_sky`.
- **`mc116`:** `ThreadLayerCache` tuned 1024 → **512 slots** (800 → 400 KiB/thread, **256.8 sps** 1T in `diff_oracle` test), `[bool; 256]` target LUT, `OnceLock` stronghold biome set, zero-alloc biome area helpers, **36× fewer chunkgen biome lookups** (`2,304 → ~64`/chunk), skipped sky-light writes on uniform Air sections, BER-only `entity_spike_pct`.
- **`scanner` / `app`:** rayon batch size `64 → 512`, UI `drain_results(64 → 512)`, preview workers up to 8, `prefer_dx12` honored, repaint interval derived from `wall_fps`.

## Remaining Prioritized Optimization Roadmap

1. **[P0 — 10×+ scanner win]** Replace recursive `ThreadLayerCache` during `locate_spawn` with **cubiomes-style flat bottom-up area evaluation** (`<32 KiB`/thread, zero hashing/recursion) → target **10,000–20,000+ seeds/sec** on 8 cores.
2. **[P1 — Zero-alloc hot path]** Switch `PieSlice.{name, category}`, `StructureHit.portal_template`, and `SeedReport.spawn_biome_name` to `&'static str`, and add `evaluate_seed_fast` skipping `PieChartReport` Vec allocs for rejected seeds.
3. **[P1 — RAM reduction]** Profile the **~386 MB baseline WorkingSet** in `piequeue.exe` & `piequeue-client.exe` (likely DX12 driver heaps, `wgpu` staging/swapchain buffers, `egui` font atlas, and cached textures) to see how much can be trimmed toward `<150–200 MB` RSS.
4. **[P2 — GPU client profiling]** Add real DX12 timestamp queries / chunk mesh upload timings inside `piequeue-client.exe`, then adopt Horizon's highest-ROI GPU wins: reused staging belt (`upload.rs`), page-backed vertex arena + indirect multi-draw, 24-byte shader-expanded quads, and 6+1 facing buckets.
5. **[P2 — Alignment & transparency]** Align `AppSettings::default()` vs `mc116::ScanConfig::default()` (`rd_entities`, `particle_radius`, `skip_decorations`), and decide whether `crying_obsidian_nearby` should be strictly gated to `particle_radius` (16/32 blocks).

## How Future Agents Should Re-Benchmark

```powershell
# Quick built-in release benchmarks (mc116 throughput + dual preview timing)
cargo test -p mc116 --release -- --nocapture
cargo test -p piequeue-client --release -- --nocapture

# Live RSS + stderr check (example)
$p = Start-Process -FilePath "target\release\piequeue.exe" -ArgumentList "--tab","matrix" -PassThru
Start-Sleep -Seconds 5
[math]::Round((Get-Process -Id $p.Id).WorkingSet64 / 1MB, 1)
$p.CloseMainWindow() | Out-Null
```
