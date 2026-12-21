# Handoff: `diff-verifier` (`tests_diff/`)

- **Owned Scope:** `tests_diff/` ONLY (zero edits to `Cargo.toml` or `crates/`)
- **Commit:** `9e9e96a` (`test: add vanilla 1.16.1 Java differential oracle for 32 seeds`)
- **Status:** Verified `[OK]` — **32 seeds**, **608/608 direct JAR bytecode assertions** (0 mismatches), `oracle_1_16_1.json` = 407,213 bytes.

## What Was Built

| File | Summary |
|---|---|
| `tests_diff/OracleGen.java` | Compiled with JDK 21 and run with `minecraft-1.16.1-client-yarn.jar` on classpath. Generates ground truth for 32 diverse seeds (`0, 1, -1, 42, 12345, -987654321, 1337, 20200623, 88888888`, 64-bit extremes incl. `Long.MIN/MAX_VALUE`, `(1L<<48)-1`, `1L<<48`, and `6364136223846793005` which triggers `spawn.found=false` fallback). |
| `tests_diff/oracle_1_16_1.json` | Output JSON (`spawns_found=31/32`, `valid_villages=56`, `valid_monuments=17`, `valid_buried_treasures=10`) consumed directly by `crates/mc116/tests/diff_oracle.rs`. Covers `java_random`, `chunk_random` (all 6 seeding methods), `seed_mixer` + `layer_ctx`, raw IEEE-754 `ocean_temp_perlin` bits, 9×9 `biomes_origin` (`[-64..64]` at 1:4 scale), exact `spawn`, 5×5 `biomes_around_spawn`, 3×3 region grids for 7 structures (`village`, `monument`, `ruined_portal`, `igloo`, `desert_pyramid`, `shipwreck`, `pillager_outpost`), and `buried_treasure` within `[-16..16]` chunks. |
| `tests_diff/verify_rust.py` | Validates `oracle_1_16_1.json` integrity (`[OK]`) and supports diffing any Rust JSON dump against the Java oracle. |

## Provenance (Direct JAR vs Verbatim JDK Port)

- **Direct JAR bytecode execution (`jar_assertions_passed = 608`, 0 mismatches):** `net.minecraft.world.gen.ChunkRandom` (all 6 seeding methods + RNG outputs), `net.minecraft.world.biome.source.SeedMixer.mixSeed`, and `net.minecraft.util.math.noise.PerlinNoiseSampler` initialization (`originX/Y/Z` + 256-byte `permutations`).
- **Verbatim pure-JDK port of `minecraft-1.16.1/src/`:** Required because `BiomeLayers`, `Registry.BIOME`, and `MathHelper.<clinit>` pull in `fastutil`, `guava`, `DFU`, and `log4j` not present in the bare client JAR. Covers `PerlinNoiseSampler.sample`, `MathHelper`, full `BiomeLayers` stack (`old=false`, `biomeSize=4`, `riverSize=4`), `BiomeSource.locateBiome` / `getBiomesInArea`, `StructureFeature.method_27218`, `OceanMonumentFeature.shouldStartAt`, `PillagerOutpostFeature.shouldStartAt`, and `BuriedTreasureFeature.shouldStartAt`.

## How to Re-Run on Any Machine / OS

```powershell
# Validate existing oracle (Python 3 only — no JDK/JAR needed!)
python tests_diff/verify_rust.py

# Run Rust parity tests against oracle_1_16_1.json
cargo test -p mc116 --release --test diff_oracle -- --test-threads=1 --nocapture

# Regenerate oracle from JDK 21 + user's own Yarn-mapped 1.16.1 JAR
javac tests_diff\OracleGen.java
java -cp "tests_diff;path\to\minecraft-1.16.1-client-yarn.jar" OracleGen tests_diff\oracle_1_16_1.json
```

*(Compiled `tests_diff/*.class` files are properly ignored by `.gitignore`.)*

## Oracle Gaps / Next Checks to Add

1. **Full Jigsaw village piece layout** (actual placed houses, weaponsmith coordinates, exact furnace/chest/lava counts per generated village).
2. **`NoiseChunkGenerator` terrain heights & surface blocks** at sample chunks (once `mc116::terrain` upgrades from approximation to exact density noise).
3. **Nether dimension:** Nether biomes (`MultiNoiseBiomeSource`), Fortress, Bastion Remnant, Ruined Portal (Nether), and exact Nether terrain height checks.
4. **Stronghold exact ring + starter room coordinates** (including biome-snapped `locateBiome` center).
5. **Exact `SpawnLocating` surface Y & player `moveToSpawn` fuzz candidates**, plus mob spawn positions (e.g., 3 Elder Guardian world coords inside monuments).
