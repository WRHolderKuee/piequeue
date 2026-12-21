# Handoff: Research Specs (`research-mc`, `research-seedq`, `research-horizon`)

- **Owned Scope:** Read-only research producing the three authoritative specifications in `docs/` (`391becc`).
- **Status:** Complete and actively used as the single source of truth across all 4 crates and `tests_diff/`.

## Specification Index

| Doc | Author | Key Verified Findings |
|---|---|---|
| [`../mc_1_16_1_spec.md`](../mc_1_16_1_spec.md) | `research-mc` | Exact `java.util.Random`, `ChunkRandom`, `SeedMixer`; full default Overworld `BiomeLayers` stack (`biomeSize=4`, `riverSize=4`, `old=false`, unsalted `OceanTemperatureLayer` Perlin); `MinecraftServer.setupSpawn` (`locateBiome` + 1024-step spiral + `spawnRadius=10`); all structure spacing/sep/salt + **direct JAR NBT verification** (Plains/Desert `weaponsmith_1`: 2 furnaces/1 chest/2 lava vs Snowy regular houses & Taiga campfires; Igloo 1 furnace + 50% basement; Monument 3 Elder Guardians; Buried Treasure `10387320`/1%/beach/`+9/+9`; all 13 Ruined Portal templates + 15% crying obsidian + cold/ocean-floor lava rules); critical F3 pie-chart split (`tick.level.entities.blockEntities` vs BER-only frustum-culled `gameRenderer.level.entities.blockentities` vs `animateTick` r=16/32). |
| [`../seedqueue_spec.md`](../seedqueue_spec.md) | `research-seedq` | Sourced from `contariaa/seedqueue` `main`: `SeedQueue`/`Layout` (`main`/`locked`/`preparing`, `<=90×90` chunkmap, 13 sound events, benchmark RPS), all **9 settings categories** & bounds/Auto thread formulas, all **14 `SeedQueueMultiKeyBinding`s** (noting upstream `keyPressed` width/height bug to avoid), MCSR 1.16.1 mod optimizations (LazyStronghold, FastReset, LazyDFU, Lithium, Sodium, Starlight, FerriteCore, WorldPreview, StandardSettings, Atum, SpeedRunIGT, Krypton, EntityCulling), ZSG/ZRSG archetypes, and the 4-screen UI/UX design spec. |
| [`../horizon_arch_spec.md`](../horizon_arch_spec.md) | `research-horizon` | Sourced from `horizon-rust/horizon` `main` + local `minecraft-1.16.1-client-obf.jar`: 3-layer DAG (`engine → platform → horizon`), `NibbleRows` (−77.4% light RAM), warm LZ4 paletted blocks (−65.3%), 24-byte packed solid quads, GPU vertex arena + indirect multi-draw, 6+1 facing buckets + Morton order, 4-per-cache-line `ColumnHeader` frustum cull, async cave-occlusion BFS, 2-phase Hi-Z occlusion, reused staging belt. Verified 1.16.1 JAR inventory: **694 block PNGs** (**653** `16×16`, **41** animated strips, **287 KiB** total), 764 blockstates, 1,395 block models, `ascii.png`, colormaps. Flagged **Windows ARM64 DX12-first** recommendation (observed Vulkan device-loss). |

## Maintenance Notes

- Update `mc_1_16_1_spec.md` whenever extending `crates/mc116` into Nether/End/Jigsaw villages/`NoiseChunkGenerator`.
- Update `horizon_arch_spec.md` when adopting deeper Horizon GPU/storage passes (packed shader-expanded quads, arena, Hi-Z, LZ4 warm tier).
- Never embed Mojang PNGs/JSONs into `docs/` — reference exact JAR paths and counts only.
