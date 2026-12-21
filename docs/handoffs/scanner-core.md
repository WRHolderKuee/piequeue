# Handoff: `scanner-core` (`crates/scanner`)

- **Owned Scope:** `crates/scanner/` ONLY (`Cargo.toml`, `src/*.rs`)
- **Commits:** `9336da0` (initial implementation), `79ba6f5` (rayon batch=512 tweak)
- **Status:** Green, **0 warnings**, **6/6 release unit tests passing** (`0.03s`).

## What Was Built

| File | Summary |
|---|---|
| `src/settings.rs` | Complete `AppSettings` (JSON load/save/clamp) covering all **9 SeedQueue categories** (`queue`, `wall`, `performance` incl. MCSR toggles, `misc`, `troubleshooting`, `advanced`, `threading` w/ Auto formulas, `experimental`, `debug`), all **14 `MultiKeyBinding`s** (Primary/Secondary/Blocking + conflict detection), pie-chart/scanner settings (`rd_*`, `fov_deg = 110.0`, `stretched_aspect`, `particle_radius`, `entity_spike_threshold: f32 = 10.0`, `skip_strongholds`, `skip_decorations`, `ram_cap_mb`, `prefer_dx12 = true`, default JAR/JDK paths, `threads`), presets, and `to_scan_config(&self) -> mc116::ScanConfig`. |
| `src/filters.rs` | `FilterMode`, `ColumnId` (all 20 columns), `ColumnDef`/`COLUMNS` (green positive hits / white-cyan-amber biome tags), `FilterPreset` (all 7 built-in ZRSG/ZSG presets), `SeedFilter` (`matches`, `matches_bits`, `masks`, `cycle`, `detect_preset`), `row_bits`, `column_value`, `count_positive_hits`. |
| `src/engine.rs` | Non-blocking parallel `rayon` + bounded `crossbeam_channel` `ScannerEngine` (batch size raised to `512` in `79ba6f5`), random SplitMix64 or sequential mode, `start`/`pause`/`resume`/`toggle_pause`/`stop`/`reset`/`update_config`/`scan_specific_seed`/`evaluate_specific_seed`/`drain_results`/`telemetry`, real Windows `WorkingSetSize` (`measure_process_ram_mb()`), and `enforce_ram_cap()` evicting oldest unprotected rows while preserving locked/banked seeds. |
| `src/queue.rs` | `SeedQueueState` (`main`, `locked`, `preparing`, `seed_bank`, `active_index`, `focused_index`, `swap_front_back`, 13 `SoundEvent`s, `BenchmarkState` RPS tracker) + `push_to_wall`, `promote_preparing`, `reset_slot`/`reset_row`/`reset_col`/`reset_all`, `focus_reset`, `play_instance`, `toggle_lock`, `play_next_lock`, `reset_last_lock`, `schedule_join`/`schedule_all`/`poll_scheduled`, `start_benchmark`/`cancel_benchmark`, `move_to_bank`/`remove_from_bank`/`export_bank_txt`/`export_bank_csv`/`save_bank_json`/`load_bank_json`, `SeedSummary::from_report`. |
| `src/lib.rs` | Clean public re-exports + 6 unit tests covering filters, presets, keybind conflicts, benchmark/swap flags, settings roundtrip, queue lifecycle, and background scanning + RAM cap. |

## Key Design Decisions & Thought Process

- **Full SeedQueue parity in state layer:** Separating all 9 categories, 14 multi-key bindings, lock/preparing/main groups, and benchmark state inside `crates/scanner` keeps `crates/app` thin and testable headlessly.
- **`batch = 512` streaming:** Bumped from `8 * threads = 64` to `512` in `79ba6f5` to reduce rayon barrier stalls across 8 cores (and prepare for 10k–20k+ sps once `mc116` flattens `locate_spawn`).
- **Real OS RAM telemetry:** Uses Windows `WorkingSetSize` so `ram_cap_mb` reflects actual RSS and never silently evicts locked or banked seeds.
- **Bitmask filtering (`matches_bits`):** Encodes all 20 columns in a compact mask for zero-branch row filtering in Matrix UI.

## Known Gaps / Rough Edges

- **Default alignment mismatch:** `AppSettings::default()` sets `rd_entities = 5`, `particle_radius = 16`, `skip_decorations = true`, while `mc116::ScanConfig::default()` uses `8`, `32`, `false`. Align explicitly or document clearly in UI presets.
- **Audio playback not wired:** All 13 `SoundEvent` variants exist in `queue.rs`, but no audio sink (`cpal`/`rodio`) plays them yet.
- **Java instance launch helper:** `java_exe_path` is stored in `AppSettings`, but there is no automated vanilla/MultiMC/Prism Java instance launcher yet (Cold Play launches native `piequeue-client.exe`).
- **Benchmark automation export:** `BenchmarkState` tracks RPS internally, but doesn't yet export JSON/CSV benchmark reports for regression comparisons.
- **Pre-filter fast path:** Calls full `mc116::evaluate_seed` for every candidate seed; once `mc116` adds `evaluate_seed_fast`, `engine.rs` can skip `PieChartReport` Vec building for rejected rows.

## Concrete Next Steps & Verification

1. Align `AppSettings::default()` vs `mc116::ScanConfig::default()` defaults and add a `BenchmarkState` CSV/JSON export helper.
2. Wire optional `SoundEvent` playback (feature-gated `rodio`/`cpal` so builds stay lean).
3. Switch background worker loop to `mc116::evaluate_seed_fast` once available, evaluating full `PieChartReport` only for matching seeds.
4. Optionally add a Prism/MultiMC/vanilla Java launcher helper alongside Cold Play.

```powershell
cargo test -p scanner --release
```
