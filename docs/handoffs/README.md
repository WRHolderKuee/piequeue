# Agent Handoffs

Concise, honest handoff notes from every worker that built PieQueue (`2026-12-21`), written so future agents or human contributors can pick up any crate immediately with zero guesswork.

## Index

| Area | Doc | Key Commits | Current Status |
|---|---|---|---|
| **Exact 1.16.1 Core** (`crates/mc116`) | [`mc116-core.md`](mc116-core.md) | `db23a48`, `79ba6f5` | 4/4 tests, **16,177/16,177** oracle assertions, 101/101 PNG stems, 0 warnings |
| **Scanner & SeedQueue State** (`crates/scanner`) | [`scanner-core.md`](scanner-core.md) | `9336da0`, `79ba6f5` | 6/6 tests, 9 categories, 14 keybinds, batch=512, 0 warnings |
| **Native 1.16.1 Client** (`crates/client`) | [`client-core.md`](client-core.md) | `6041ef3`, `79ba6f5` | 6/6 tests, 694/694 PNGs, DX12 crashes fixed, 2.38× faster previews, 0 warnings |
| **4-Screen Desktop UI** (`crates/app`) | [`app-ui.md`](app-ui.md) | `cd2b03b`, `79ba6f5` | Release built (`piequeue.exe`), 4 screens polished, DX12-first toggle wired, 0 warnings |
| **Java Differential Oracle** (`tests_diff/`) | [`diff-verifier.md`](diff-verifier.md) | `9e9e96a` | 32 seeds, **608/608** direct JAR bytecode assertions, `verify_rust.py` |
| **Performance Audit** (read-only) | [`perf-auditor.md`](perf-auditor.md) | — | Release benchmarks on Snapdragon X Plus + P0/P1/P2 roadmap |
| **Research Specs** (`docs/*.md`) | [`research-specs.md`](research-specs.md) | `391becc` | Exact 1.16.1, SeedQueue, and Horizon architecture specs |
| **Toolchain, Git & CI/Hygiene** | [`toolchain.md`](toolchain.md) | `391becc`–`79ba6f5` | ARM64 Rust 1.100.1 + LLVM-MinGW 23.1.8 + MinGit + `gh` + GitHub remote |
| **QA & Visual Verification** | [`qa-verifier.md`](qa-verifier.md) | `79ba6f5` | **PASS** — 60 fps DX12 Adreno X1-45, 0 stderr, all v1 bugs verified fixed + 4 QC polish items logged |

## Release Handoff Rule

Every major milestone or release MUST:
1. Pass `cargo test --workspace --release` and `cargo build --release --workspace` with **0 errors, 0 warnings**.
2. Update the relevant handoff file in `docs/handoffs/` (built items, design choices, honest gaps, next steps).
3. Update [`CHANGELOG.md`](../../CHANGELOG.md).
4. Commit cleanly (never commit `*.jar`, `*.exe`, `*.class`, `*.mcmeta`, or local JSON state) and `git push origin main`.

## Horizon-Style Vanilla 1.16.1 QC ("Wandering QC") Loop

Inspired by Horizon's vanilla-parity testing workflow, future agents working on PieQueue should periodically run a **Wandering QC** pass:
1. **Launch real seeds** in `target\release\piequeue-client.exe` (and `piequeue.exe --tab wall`) spanning plains/desert blacksmith, snowy tundra/igloo, taiga, ocean monument, beach buried treasure, and ruined portal.
2. **Roam & inspect visually + mechanically** (capture screenshots under your own artifact folder, never inside the repo):
   - Compare block textures, UV orientation, foliage/grass/water tints, slabs/stairs/doors/flora models, lighting/AO, sky/fog/clouds, and underwater rendering against vanilla 1.16.1.
   - Test collision, jumping, sprinting, sneaking, flight, block breaking/placing, F3 coordinates/biome/pie chart, and instant `R` seed resets.
   - Check RAM (`WorkingSet`), frame times, and stderr for any DX12/Vulkan validation warnings or device loss.
3. **Fix & lock in parity:** Fix defects at the source crate, extend `crates/mc116/tests/diff_oracle.rs` or `tests_diff/OracleGen.java` whenever worldgen/placement math changes, re-screenshot to confirm, update the owning `docs/handoffs/*.md` + `CHANGELOG.md`, and push to `origin/main`.
