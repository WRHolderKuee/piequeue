# Handoff: `toolchain` (Environment, Dependencies, Git & GitHub)

- **Owned Scope:** Toolchain setup, root `Cargo.toml` / `Cargo.lock`, `.gitignore`, `LICENSE`, `README.md`, `ARCHITECTURE.md`, `CHANGELOG.md`, `AGENTS.md`, `docs/handoffs/*`, Git repo & milestone commits/pushes.
- **GitHub Remote:** `https://github.com/WRHolderKuee/piequeue.git` (`origin/main`)
- **Status:** Fully green — **0 errors, 0 warnings**, **16/16 release tests passing**, clean working tree synced with `origin/main`.

## Installed Native Windows ARM64 Toolchain (Zero UAC)

- **Host:** Windows 11 ARM64 (`Snapdragon(R) X Plus - X1P42100`, 8 cores, ~798 GB free disk).
- **Rust:** `rustc 1.100.1 (20ddd0171 2026-11-25)` (LLVM 23.1.5), `cargo 1.100.1`, default host/target `aarch64-pc-windows-gnullvm` (`stable-aarch64-pc-windows-gnullvm`, at `C:\Users\X\.cargo\bin`).
- **Linker/CC:** Portable `MartinStorsjo.LLVM-MinGW.UCRT 23.1.8-20261215` (`clang 23.1.8`, `LLD 23.1.8`, target `aarch64-w64-windows-gnu`, at `%LOCALAPPDATA%\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\llvm-mingw-20261215-ucrt-aarch64\bin`).
- **Git:** `git version 2.56.1.windows.2` (`Git.MinGit` portable ARM64 via winget, at `C:\Users\X\AppData\Local\Microsoft\WinGet\Links\git.exe`).
- **GitHub CLI:** `gh version 2.108.0` (portable ARM64 zip at `%LOCALAPPDATA%\Programs\gh\bin\gh.exe`), logged in as `WRHolderKuee`, `gh auth setup-git` configured globally.
- **Local Java ref (outside repo):** JDK 21 at `C:\Users\X\Documents\Antigravity\minecraft-1.16.1\tools\jdk-21.0.13.1+2\bin\java.exe`; JARs (`client-obf`, `client-intermediary`, `client-yarn`) at `C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\`.

*(Note: Shells spawned before installation won't inherit updated User `PATH`; refresh with `$env:Path = [Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [Environment]::GetEnvironmentVariable("Path","User")`.)*

## Pinned `[workspace.dependencies]` (Single-Copy in `Cargo.lock`)

- `eframe = "0.38.1"`, `egui = "0.38.1"`, `egui-wgpu = "0.38.1"` (includes `clipboard` via `arboard 3.7.0`, no `rfd`)
- **`wgpu = "30.0.2"`** (pinned `"30.0"` to match `eframe 0.38.1` — **NOT** `31.x`!)
- **`winit = "0.30.13"`** (pinned to match `eframe 0.38.1` — **NOT** `0.31.0-beta.5`!)
- `pollster = "1.0.3"`, `bytemuck = "1.25.2"` (`derive`), `glam = "0.34.3"`
- `zip = "9.10.0"` (`default-features = false`, `["deflate"]`), `image = "0.25.10"` (`default-features = false`, `["png"]`)
- `rayon = "1.12.0"`, `crossbeam-channel = "0.5.17"`, `serde = "1.0.230"` (`derive`), `serde_json = "1.0.157"`

## Key Gotchas

- **ARM64 DX12-first:** Never flip default backend order to Vulkan-first without testing on Snapdragon X Plus (observed Vulkan device loss per Horizon's `docs/windows-arm64.md`).
- **Git hygiene:** `.gitignore` blocks `/target`, `*.jar`, `*.mcmeta`, `*.mca`, `*.exe`, `*.dll`, `*.pdb`, `*.class`, `settings.json`, `seed_bank.json`, `cache/`, `_ref_*/`. Double-check `git status` before committing.
- **LF/CRLF:** Git on Windows prints LF→CRLF working-copy warnings; optionally add `.gitattributes` (`* text=auto eol=lf`) in a future hygiene commit.

## Milestone Commit Log (`main`)

| Commit | Message |
|---|---|
| `391becc` | `chore: initialize piequeue workspace, specs, and toolchain docs` |
| `9e9e96a` | `test: add vanilla 1.16.1 Java differential oracle for 32 seeds` |
| `6e56cdf` | `docs: add MIT license and full project origin context for agents` |
| `db23a48` | `feat(mc116): implement exact 1.16.1 core, pie chart, and terrain` |
| `9336da0` | `feat(scanner): implement parallel SeedQueue engine, filters, and settings` |
| `6041ef3` | `feat(client): implement Horizon-style native Rust 1.16.1 client and dual previews` |
| `cd2b03b` | `feat(app): implement 4-screen PieQueue desktop GUI` |
| `79ba6f5` | `fix: resolve DX12 client crashes, preview camera, leaf tints, and perf` |

## Next Steps

1. Commit `docs/handoffs/qa-verifier.md` once v2 screenshot QA completes.
2. Add optional `.gitattributes` for consistent LF line endings.
3. Consider a lightweight GitHub Actions workflow (`cargo check`/`cargo test` on `windows-latest` / `ubuntu-latest`) — note `diff_oracle.rs` runs cleanly without Mojang JARs because `tests_diff/oracle_1_16_1.json` is committed!
