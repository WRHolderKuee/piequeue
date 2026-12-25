# Vanilla Minecraft 1.16.1 Pie Chart Parity Benchmark

Like Horizon, **PieQueue uses Vanilla Minecraft 1.16.1 (`1.16.1+build.21` Yarn mappings)** as the ground-truth benchmark for every pie chart route, distance cap, frustum check, and particle rule.

All citations below were verified directly against decompiled Vanilla 1.16.1 Java source (`net.minecraft.*`).

## 1. Exact F3+Shift Profiler Tree

| Pie Chart Route | Source Citation | Frustum / FOV? | F5 Camera Shift? | Notes |
|---|---|---|---|---|
| `root.tick.level.entities.blockEntities` | `MinecraftClient.java:1424-1430`, `ClientWorld.java:151-176`, `World.java:506-550` | **NO** | **NO** | Iterates `tickingBlockEntities` (**17 `Tickable` classes** only). Includes `furnace`, `blast_furnace`, `smoker`, `brewing_stand`, `campfire`, `chest`, `mob_spawner`, `bell`, etc. |
| `root.tick.animateTick` | `MinecraftClient.java:1460-1463`, `ClientWorld.java:335-397` | **NO** | **NO** (uses `player.getX/Y/Z`) | Runs **667 iterations/tick** at radius `16` (`[-15..15]`) **and** **667** at radius `32` (`[-31..31]`) via `nextInt(r) - nextInt(r)` (**Chebyshev** bounds). Calls block/fluid `randomDisplayTick` + barrier (creative) + biome ambient particles. |
| `root.tick.particles` | `MinecraftClient.java:1466-1469`, `ParticleManager.java:275-300` | **NO** | **NO** | Ticks all alive particles per `ParticleTextureSheet`. |
| `root.gameRenderer.level.entities` (`entities`) | `WorldRenderer.java:978-1039`, `EntityRenderDispatcher.java:229`, `EntityRenderer.java:40-52` | **YES** | **YES** (`clipToSpace(4.0)`) | Checks `entity.shouldRender(x, y, z)` + `frustum.isVisible(visibilityBox.expand(0.5))` unless `ignoreCameraFrustum`. `ElderGuardianEntity` has `maxTrackingRange(10)` chunks (`EntityType.java:200`) and spawns at deterministic monument positions (`OceanMonumentGenerator.java:1543`). |
| `root.gameRenderer.level.entities` (`blockentities`) | `WorldRenderer.java:1040-1084`, `BlockEntityRenderDispatcher.java:34-85`, `Vec3d.java:78` | **YES** (`visibleChunks`) | **YES** (`clipToSpace(4.0)`) | Checks **BER registration** (19 classes only; **NO furnaces/brewing stands/hoppers/beehives/daylight detectors**) + `Vec3d.isInRange(camera, be.getSquaredRenderDistance())` (`squaredDistance < r²`, so **64.0 blocks** default, `96.0` for `StructureBlock`, `256.0` for `Beacon`/`EndGateway`). |
| `root.gameRenderer.level.particles` | `WorldRenderer.java:1164-1173`, `ParticleManager.java:328-368` | **NO CPU cull** (GPU fill-rate only) | **GPU fill-rate only** | Loops over every alive particle in `this.particles` and calls `buildGeometry(buffer, camera, tickDelta)`. |

## 2. Complete `Tickable` vs `BlockEntityRenderer` Matrix (1.16.1)

| Block Entity | `Tickable` (`tick.blockEntities`) | Has BER (`gameRenderer.blockentities`) | Render Distance |
|---|---|---|---|
| `furnace`, `blast_furnace`, `smoker` | YES | **NO** | — |
| `brewing_stand`, `hopper`, `daylight_detector`, `beehive` | YES | **NO** | — |
| `chest`, `trapped_chest`, `ender_chest` | YES | YES | `64.0m` |
| `mob_spawner`, `campfire`, `bell`, `conduit`, `enchanting_table`, `piston`, `shulker_box`, `skull` | YES | YES | `64.0m` |
| `beacon`, `end_gateway` | YES | YES | `256.0m` |
| `sign`, `banner`, `bed`, `lectern`, `end_portal` | **NO** | YES | `64.0m` |
| `structure_block` | **NO** | YES | `96.0m` |

## 3. F5 Camera Behavior (`Camera.java:34-55`)

- **First Person (`0`):** camera at player eye height.
- **Third Person Back (`1`):** `moveBy(-clipToSpace(4.0), 0, 0)` (up to 4m behind player).
- **Third Person Front (`2`):** `setRotation(yaw + 180, -pitch)`, then `moveBy(-clipToSpace(4.0), 0, 0)` (up to 4m ahead looking back).
- **Important:** F5 moves `camera.getPos()` and the view frustum (affecting `gameRenderer.level.entities` & `blockentities`), **NOT** `doRandomBlockDisplayTicks` (`animateTick` always centers on `player.getX/Y/Z`).

## 4. Parity Fixes Shipped in `v1.09`

1. **`particle_radius: 16 → 32`** in `AppSettings::to_scan_config()` (`crates/scanner/src/settings.rs`): Vanilla `ClientWorld.java:351-352` ALWAYS runs BOTH radius `16` and radius `32` every tick.
2. **Euclidean → exact Chebyshev bounds** (`[-31..31] + fuzz`) in `crates/mc116/src/piechart.rs`: matches `nextInt(32) - nextInt(32)` in `ClientWorld.java:357-359`.
3. **Included `campfire` in `particles_lava_or_crying`** in `crates/mc116/src/piechart.rs`: matches `CampfireBlock.randomDisplayTick` and `CampfireBlockEntity` emitting smoke/lava particles inside the 16/32m window.
4. **Honest `ParticleManager` note** in `Mod Configs → PieQueue` (`crates/app/src/settings_ui.rs`): reflects that `renderParticles` performs NO CPU frustum culling in Vanilla 1.16.1.

## 5. Honest Remaining Gaps vs Live Vanilla 1.16.1

- Exact **block-by-block** ambient `randomDisplayTick` scanning (leaves in rain, sand/gravel falling dust, torches, biome ambient particles) and exact **mob entity spawning** inside the preview frustum are not yet simulated from live ticking worlds in the fast CPU scanner.
- In `crates/mc116/src/piechart.rs`, `entity_spike_pct` uses calibrated weights approximating `blockentities / (entities + blockentities)` rather than wall-clock CPU profiling nanoseconds (which vary per GPU/CPU and JVM GC state).
- Next benchmark milestone: add a headless Vanilla-matched frustum check in `piequeue-client`'s preview renderer comparing rendered BER & regular entity counts directly against `WorldRenderer.java:1001-1083`.
