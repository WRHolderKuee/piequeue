# Handoff: `app-ui` (`crates/app`)

- **Owned Scope:** `crates/app/` ONLY (`Cargo.toml`, `src/*.rs`)
- **Commits:** `cd2b03b` (initial implementation), `79ba6f5` (QA polish + perf tweaks)
- **Status:** Green, **0 warnings**, `target/release/piequeue.exe` (**19,352,064 B**), live DX12 tested across all 4 tabs (~386–398 MB WorkingSet, zero stderr, ~1,007–1,634 seeds/sec in live runs).

## What Was Built

| File | Summary |
|---|---|
| `src/main.rs` | `eframe 0.38.1` / `egui 0.38.1` / `wgpu 30.0.2` app shell. Top nav (`1 MATRIX`, `2 PREVIEW WALL`, `3 SEED BANK`, `4 SETTINGS`), live telemetry pills (`SPS`, `SCAN`, `MATCH`, `RAM/cap MB`), `Start/Pause`, `Reset`, `JAR: OK (N)` / `Missing (Fallback)`. Auto-loads `settings.json`/`seed_bank.json`, pre-seeds 16 real 1.16.1 seeds on startup, supports `--tab matrix|wall|bank|settings` and `--preset <index>`, `1`–`4` tab shortcuts & `Space` pause. `79ba6f5` raised `drain_results(64 → 512)`, raised preview workers to `effective_threads().clamp(2, 8)`, made `build_wgpu_options(prefer_dx12)` honor `settings.json` at startup, and derived repaint interval from `wall_fps` (16–200 ms). |
| `src/theme.rs` | Pure `#000000` black + dark charcoal MC stone palette, emerald/gold/cyan/red accents, 20-column mini box strip (brightened empty border `#2E2E36` in `79ba6f5`), circular `egui::Painter` F3 Pie Chart renderer, glowing emerald Cold Play button. |
| `src/launcher.rs` | Discovers `piequeue-client.exe` beside `current_exe()` (fallback `target/{release,debug}/`), spawns detached with `--seed --rd --fov --stretched [--jar] --dx12|--vulkan`, loads `AssetPack` from JAR (or fallback), exact Java `String.hashCode()` text-seed parser. |
| `src/matrix.rs` | Screen 1 — pure `#000000` horizontal box matrix (`17×17` rounded-0 squares: green positive hits, white/cyan/amber biome/tags, `#090909` bordered absent), clickable headers cycling `Any → REQ → EXC`, ZRSG/ZSG presets, `Scan Specific Seed`, `Only Matches`, `Auto-Scroll`, `Queue Top 4/8`, virtualized rows w/ tooltips & double-click→Wall, Right Inspector w/ spawn/chunk/`±fuzz`/biome + live circular F3 Pie Chart (`tick BE (All)` / `render BE (FOV)` / `animateTick` / `entities`) + actions. `79ba6f5` added `4px` header gap, unified `Any` header colors, and auto-selected first seed with pie data on startup. |
| `src/wall.rs` | Screen 2 — SeedQueue-inspired Dual Front+Back 3D Preview Wall backed by async background threads calling `piequeue_client::render_dual_preview` (`NEAREST` `egui::TextureHandle`s). Grid presets `1×1`..`4×4`, `FOV 110° QP / 70°`, stretched aspect cycling, `Side-by-Side / Stacked`, `Swap F/B`, gold locked strip, preparing counter, chunkmap mode & pause overlay, mini box strip + actions, all **14 SeedQueue keybinds**. `79ba6f5` updated badges to `FRONT (yaw N°)` / `BACK (yaw N°)` and raised `PreviewCache::new` worker clamp to `1..=8`. |
| `src/bank.rs` | Screen 3 — Persistent Seed Bank with search/sort, Front+Back thumbnails, mini box strip, editable notes, glowing emerald `COLD PLAY — RUST 1.16.1`, `Copy Seed`, `Export .txt`/`.csv`, `Save/Load Bank JSON`, `Send Back to Wall`, `Remove`. |
| `src/settings_ui.rs` | Screen 4 — All **9 SeedQueue categories** + Advanced confirmation gate, quick profiles (`ZRSG Fast`, `2RD PieChart`, `Chunkmap 90×90`), click-to-rebind keybinds w/ conflict badge, per-check RDs, FOV/aspect/particle/spike sliders, MCSR toggles, RAM cap, DX12 ARM64 toggle, JAR/Java paths, `Save Settings`, `Apply to Scanner`, `Reset Defaults`. `79ba6f5` updated RAM copy to accurate `~386 MB — ~12× less than typical JVM SeedQueue 4,808 MiB!`. |

## Key Design Decisions & Thought Process

- **No `rfd` native dialogs:** Avoids platform/GTK/COM dialog headaches by using pure `egui` path inputs + `eframe`'s built-in `clipboard` (`arboard 3.7.0`).
- **Pure `#000000` Seed Matrix:** Maximizes visual pop for rare green positive hits and white/cyan biome tags during high-speed scanning.
- **Async `PreviewCache`:** Keeps UI frame times smooth while generating dual 3D previews on up to 8 background workers.
- **Exact `prefer_dx12` startup read:** Reads `settings.json` before creating the `eframe`/`wgpu` device so Vulkan-first users aren't overridden by hardcoded DX12.

## Known Gaps / Polish Items

- **No audio playback** for SeedQueue's 13 `SoundEvent`s (lock, play, reset, benchmark complete, etc.).
- **Missing `TALL 384×16384` preview aspect preset** in Wall toolbar cycle (popular MCSR eye-measuring / stretched preset).
- **No custom column reordering / user color themes**, **no drag-and-drop Seed Bank ordering**, and **no multi-monitor fullscreen Wall mode**.
- **No in-app diagnostic / diff log viewer** (currently logs rely on stderr/console).
- **Baseline WorkingSet is ~386–398 MB** (largely DX12 driver + `wgpu`/`egui` swapchain + font/asset caches; still >12× lower than JVM SeedQueue's ~4,808 MiB, but worth profiling if targeting <150 MB).
- **Populated Seed Bank screenshot QA** not yet captured (v1 `qa_bank.png` was empty state).

## Concrete Next Steps & Verification

1. Add `TALL` / custom aspect preset in `wall.rs` toolbar and optional audio cues when `scanner` wires sound playback.
2. Add drag-and-drop reordering in `bank.rs`, column toggle/reorder in `matrix.rs`, and a borderless fullscreen Wall toggle.
3. Surface a concise note in `matrix.rs` tooltips reminding users that village blacksmith counts use deterministic house-pool rolls (not full Jigsaw placement).
4. Profile DX12 / font / texture baseline allocations in `piequeue.exe` to trim ~386 MB RSS further if needed.

```powershell
cargo check -p piequeue-app
target\release\piequeue.exe --tab matrix
target\release\piequeue.exe --tab wall --preset 1
```
