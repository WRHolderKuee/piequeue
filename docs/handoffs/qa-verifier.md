# Handoff: `qa-verifier` (Live DX12 QA & Visual Verification)

- **Owned Scope:** Read-only QA, test/oracle validation, runtime RAM profiling, and visual screenshot verification on Windows 11 ARM64 (`Snapdragon X Plus X1P42100`, `Qualcomm(R) Adreno(TM) X1-45 GPU`, DX12).
- **Status:** **PASS** on release commit `79ba6f5` (0 warnings, **16/16 tests**, **16,177/16,177** exact 1.16.1 oracle assertions, **608/608** direct JAR assertions, zero crashes, zero stderr, zero stray processes).

## v2 Final Live DX12 Results (`79ba6f5`)

| Binary / Args | Win s | Exit | WorkingSet / Peak / Private MB | Notes / stderr |
|---|---:|---:|---:|---|
| `piequeue-client.exe --seed 42 --rd 6 --fov 110 --dx12` | 3.69s | 0 | **391.00** / 398.11 / 371.60 MB | **60 fps (16.71 ms)**, `169 loaded \| 82 drawn \| 87 culled \| 248,602 tris`, `48.1 MiB` est buffers, `Qualcomm(R) Adreno(TM) X1-45 GPU`, `Live Emit: lava 100 crying_obs 0`, stderr: none |
| `piequeue.exe --tab wall` | 13.66s | 0 | **384.30** / 399.56 / 419.38 MB | Preview Workers 8, **1,094 sps**, all dual previews clear + green spruce leaves, stderr: none |
| `piequeue.exe --tab matrix` | 2.37s | 0 | **383.89** / 388.59 / 419.54 MB | **1,074 sps**, `5,648` scanned, unclipped top row, unified headers, stderr: none |

## v1 Bugs Caught (`cd2b03b`) & Verified Fixed in v2 (`79ba6f5`)

1. **[CRITICAL] `piequeue-client.exe` DX12 695-layer crash** (`Dimension Z value 695 exceeds the limit of 256`) → fixed via `required_limits.max_texture_array_layers`, verified live on Adreno X1-45.
2. **[CRITICAL] `piequeue-client.exe` frame-1 depth-attachment crash** (`RenderPass uses Depth32Float but piequeue_overlay_pipeline uses None`) → fixed via separate `piequeue_overlay_pass` (`LoadOp::Load`, `depth_stencil_attachment: None`).
3. **[HIGH] Preview camera buried in dirt (seed 42) / tree trunk (seed 2020)** → fixed via `find_clear_camera_pos` + landmark aiming; `#1 (42)` shows clear terrain + glowing lava and `#3 (2020)` is completely unobstructed.
4. **[MEDIUM] Untinted white spruce & birch leaves** → fixed with vanilla `#619961` / `#80A755` tints; `#4 (8888)` and `qa_client_v2.png` show dark pine-green spruce leaves.
5. **[LOW] Matrix top-row clip, outlier `CMP` header tint, RAM footer text** → all verified clean in `qa_matrix_v2.png` and `settings_ui.rs`.

*(v1 baseline test/oracle check also passed: `cargo test --workspace --release` 16/16, `python tests_diff/verify_rust.py` `[OK]`, 32 seeds / 608 JAR assertions, `spawns_found=31/32, valid_villages=56, valid_monuments=17, valid_buried_treasures=10`.)*

## Honest Wandering QC Visual Findings (For Next Session)

1. **Spruce tree geometry (`crates/mc116/src/terrain.rs`):** Spruce trees in `taiga_hills` render with flat umbrella canopies and thick `2×2`-looking trunks instead of tiered conical vanilla 1.16.1 spruce foliage.
2. **Player spawn camera Y on canopy (`crates/client/src/engine.rs` / `mc116/src/terrain.rs`):** On seed 42, the player spawn rests on top of a leaf canopy (`y=77.00`) instead of open ground — exclude leaves when picking spawn surface Y (or scan downward to ground).
3. **Matrix `selected_seed` ring eviction (`crates/app/src/matrix.rs` / `main.rs`):** Once scanned rows pass the 5,000-row cap (~4s in), the auto-selected seed can be evicted so the right inspector drops back to a 0-hit seed (`No Data`). Pin `selected_seed` against ring eviction so the live F3 pie chart stays populated.
4. **Populated Seed Bank screenshot:** `qa_bank.png` was captured in empty state in v1; capture a populated Seed Bank screenshot (with saved seeds + Front/Back thumbnails + Cold Play button) in the next visual pass.

## How to Re-Run QA Verification

```powershell
cargo test --workspace --release
python tests_diff/verify_rust.py
target\release\piequeue-client.exe --seed 42 --rd 6 --fov 110 --dx12
target\release\piequeue.exe --tab wall
target\release\piequeue.exe --tab matrix
```
