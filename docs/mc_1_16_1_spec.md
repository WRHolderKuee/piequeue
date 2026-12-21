# Minecraft 1.16.1 Technical Specification (Implementation-Ready)

All constants, formulas, RNG calls, biome pipelines, structure placement rules, NBT block inventories, and F3 pie-chart profiler paths below were extracted directly from the decompiled Yarn-mapped Minecraft **1.16.1** source at `C:\Users\X\Documents\Antigravity\minecraft-1.16.1\src\` and verified against the structure `.nbt` files inside `C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar`.

---

## 1. Java RNG & Math (`java.util.Random` & `ChunkRandom`)

Source: `src/net/minecraft/world/gen/ChunkRandom.java` (lines 1–66).

### 1.1 `java.util.Random` 48-bit LCG Contract

Standard Java LCG contract used throughout 1.16.1:

```text
MULTIPLIER = 0x5DEECE66D   (25214903917)
ADDEND     = 0xB           (11)
MASK       = (1 << 48) - 1 (0xFFFFFFFFFFFF)

setSeed(seed):
    state = (seed ^ MULTIPLIER) & MASK

next(bits):
    state = (state * MULTIPLIER + ADDEND) & MASK
    return (i32)((u64)state >> (48 - bits))

nextInt(bound): // bound > 0
    if (bound & (bound - 1)) == 0:
        return (i32)(((i64)bound * (i64)next(31)) >> 31)
    loop:
        bits = next(31)
        val  = bits % bound
        if bits - val + (bound - 1) >= 0 (wrapping i32):
            return val

nextLong():
    return ((i64)next(32) << 32) + (i64)next(32)   // wrapping i64

nextFloat():
    return (f32)next(24) / (f32)(1 << 24)

nextDouble():
    return (f64)(((i64)next(26) << 27) + (i64)next(27)) * (1.0 / (f64)(1u64 << 53))
```

### 1.2 `ChunkRandom` Seeding Methods

All arithmetic is 64-bit two's-complement wrapping (`wrapping_mul`, `wrapping_add`).

| Method | Source Line | Exact Formula |
|---|---|---|
| `setTerrainSeed(chunkX, chunkZ)` | `ChunkRandom.java:27-31` | `s = (i64)chunkX * 341873128712 + (i64)chunkZ * 132897987541; setSeed(s)` |
| `setPopulationSeed(worldSeed, blockX, blockZ)` | `ChunkRandom.java:33-40` | `setSeed(worldSeed); a = nextLong() \| 1; b = nextLong() \| 1; s = ((i64)blockX * a + (i64)blockZ * b) ^ worldSeed; setSeed(s)` |
| `setDecoratorSeed(popSeed, index, step)` | `ChunkRandom.java:42-46` | `s = popSeed + (i64)index + 10000 * (i64)step; setSeed(s)` |
| `setCarverSeed(worldSeed, chunkX, chunkZ)` | `ChunkRandom.java:48-55` | `setSeed(worldSeed); a = nextLong(); b = nextLong(); s = ((i64)chunkX * a) ^ ((i64)chunkZ * b) ^ worldSeed; setSeed(s)` |
| `setRegionSeed(worldSeed, regionX, regionZ, salt)` | `ChunkRandom.java:57-61` | `s = (i64)regionX * 341873128712 + (i64)regionZ * 132897987541 + worldSeed + (i64)salt; setSeed(s)` |
| `getSlimeRandom(chunkX, chunkZ, worldSeed, scrambler)` | `ChunkRandom.java:63-65` | `new Random((worldSeed + (i64)(chunkX*chunkX*4987142) + (i64)(chunkX*5947611) + (i64)(chunkZ*chunkZ)*4392871 + (i64)(chunkZ*389711)) ^ scrambler)` *(note Java `int` overflow on `chunkX*chunkX*4987142`, `chunkX*5947611`, `chunkZ*389711`, and `i64` for `chunkZ*chunkZ*4392871L`)* |

### 1.3 Biome Layer PRNG (`SeedMixer` & `CachingLayerContext`)

Sources:
- `src/net/minecraft/world/biome/source/SeedMixer.java:3-7`
- `src/net/minecraft/world/biome/layer/util/CachingLayerContext.java:15-66`
- `src/net/minecraft/world/biome/layer/util/LayerSampleContext.java:16-29`

```text
mixSeed(seed, salt):
    seed = seed * (seed * 6364136223846793005 + 1442695040888963407)
    return seed + salt   // wrapping i64

addSalt(worldSeed, layerSalt):
    n = layerSalt
    n = mixSeed(n, layerSalt)
    n = mixSeed(n, layerSalt)
    n = mixSeed(n, layerSalt)
    o = worldSeed
    o = mixSeed(o, n)
    o = mixSeed(o, n)
    return mixSeed(o, n)

initSeed(x, z):  // called before every layer sample(x, z)
    n = contextWorldSeed
    n = mixSeed(n, x)
    n = mixSeed(n, z)
    n = mixSeed(n, x)
    n = mixSeed(n, z)
    localSeed = n

nextInt(bound):
    r = floor_mod(localSeed >> 24, bound)   // arithmetic shift right, mathematical floorMod
    localSeed = mixSeed(localSeed, contextWorldSeed)
    return r

choose(a, b):       return nextInt(2) == 0 ? a : b
choose(a, b, c, d): match nextInt(4) { 0 => a, 1 => b, 2 => c, _ => d }
```

Note on `OceanTemperatureLayer`: `CachingLayerContext` constructs `PerlinNoiseSampler(new Random(seed))` directly from the un-salted world seed (`CachingLayerContext.java:17`).

---

## 2. Overworld Biome Generation Pipeline (1.16.1)

Sources:
- `src/net/minecraft/world/biome/layer/BiomeLayers.java:15-136`
- `src/net/minecraft/world/biome/source/VanillaLayeredBiomeSource.java:96-117`
- `src/net/minecraft/world/biome/Biomes.java:7-87`

Default Overworld invocation (`VanillaLayeredBiomeSource.java:101`):
```java
BiomeLayers.build(worldSeed, /*old=*/false, /*biomeSize=*/largeBiomes ? 6 : 4, /*riverSize=*/4);
```
`getBiomeForNoiseGen(biomeX, biomeY, biomeZ)` samples `(biomeX, biomeZ)` at **1:4 block scale** (`block >> 2`), ignoring `biomeY` (`VanillaLayeredBiomeSource.java:115-116`).

### 2.1 Coordinate Transformers (for `ParentedLayer` & `MergingLayer`)

- `IdentityCoordinateTransformer`: `transformX(x) = x`, `transformZ(z) = z`
- `NorthWestCoordinateTransformer` (`NorthWestCoordinateTransformer.java:5-11`): `transformX(x) = x - 1`, `transformZ(z) = z - 1`
- `CrossSamplingLayer` (`CrossSamplingLayer.java:12-21`, NW transform):
  - `n = parent(x, z-1)`, `e = parent(x+1, z)`, `s = parent(x, z+1)`, `w = parent(x-1, z)`, `center = parent(x, z)`
- `DiagonalCrossSamplingLayer` (`DiagonalCrossSamplingLayer.java:12-21`, NW transform):
  - `sw = parent(x-1, z+1)`, `se = parent(x+1, z+1)`, `ne = parent(x+1, z-1)`, `nw = parent(x-1, z-1)`, `center = parent(x, z)`
- `SouthEastSamplingLayer` (`SouthEastSamplingLayer.java:12-15`, NW transform):
  - `se = parent(x, z)` *(since `transformX(x+1) == x`)*
- `IdentitySamplingLayer` (`IdentitySamplingLayer.java:12-14`, Identity):
  - `value = parent(x, z)`
- `ScaleLayer` (`ScaleLayer.java:20-53`):
  - `transformX(x) = x >> 1`, `transformZ(z) = z >> 1`
  - Calls `context.initSeed(x >> 1 << 1, z >> 1 << 1)` (overrides the `initSeed(x, z)` done in `ParentedLayer.create`)
  - Returns `k = parent(x>>1, z>>1)` if `(x&1)==0 && (z&1)==0`
  - Returns `choose(k, n)` where `n = parent(x>>1, (z+1)>>1)` if `(x&1)==0 && (z&1)==1`
  - Returns `choose(k, p)` where `p = parent((x+1)>>1, z>>1)` if `(x&1)==1 && (z&1)==0`
  - Returns `mode(k, p, n, r)` (or `choose(k, p, n, r)` for `FUZZY`) where `r = parent((x+1)>>1, (z+1)>>1)` if `(x&1)==1 && (z&1)==1`
  - `NORMAL` mode priority (`ScaleLayer.java:55-77`): checks `(j==k==l)`, `(i==j==k)`, `(i==j==l)`, `(i==k==l)`, `(i==j && k!=l)`, `(i==k && j!=l)`, `(i==l && j!=k)`, `(j==k && i!=l)`, `(j==l && i!=k)`, `(k==l && i!=j)`, else `choose(i,j,k,l)`.

### 2.2 Exact Layer Stack & Salt Constants (`BiomeLayers.java:42-93`)

`stack(baseSalt, layer, parent, count)` applies `layer` `count` times with salts `baseSalt + 0, baseSalt + 1, ..., baseSalt + count - 1`.

**Main Branch (`lv` -> `lv4`):**
1. `ContinentLayer` — salt `1L` (`L42`)
2. `ScaleLayer.FUZZY` — salt `2000L` (`L43`)
3. `IncreaseEdgeCurvatureLayer` — salt `1L` (`L44`)
4. `ScaleLayer.NORMAL` — salt `2001L` (`L45`)
5. `IncreaseEdgeCurvatureLayer` — salt `2L` (`L46`)
6. `IncreaseEdgeCurvatureLayer` — salt `50L` (`L47`)
7. `IncreaseEdgeCurvatureLayer` — salt `70L` (`L48`)
8. `AddIslandLayer` — salt `2L` (`L49`)
9. `AddColdClimatesLayer` — salt `2L` (`L52`)
10. `IncreaseEdgeCurvatureLayer` — salt `3L` (`L53`)
11. `AddClimateLayers.AddTemperateBiomesLayer` — salt `2L` (`L54`)
12. `AddClimateLayers.AddCoolBiomesLayer` — salt `2L` (`L55`)
13. `AddClimateLayers.AddSpecialBiomesLayer` — salt `3L` (`L56`)
14. `ScaleLayer.NORMAL` — salt `2002L` (`L57`)
15. `ScaleLayer.NORMAL` — salt `2003L` (`L58`)
16. `IncreaseEdgeCurvatureLayer` — salt `4L` (`L59`)
17. `AddMushroomIslandLayer` — salt `5L` (`L60`)
18. `AddDeepOceanLayer` — salt `4L` (`L61`) — *fork point: `lv` feeds both `lv3` (river) and `lv4` (biome)*

**Ocean Temperature Branch (`lv2`, lines 50–51):**
1. `OceanTemperatureLayer` — salt `2L` (`d = perlin.sample(x/8.0, y/8.0, 0, 0, 0)`; `>0.4` → 44, `>0.2` → 45, `<-0.4` → 10, `<-0.2` → 46, else 0)
2. `stack(2001L, ScaleLayer.NORMAL, lv2, 6)` — salts `2001..2006`

**River Branch (`lv3`, lines 63–65, 74–77):**
1. `SimpleLandNoiseLayer` — salt `100L` (`isShallowOcean(v) ? v : nextInt(299999) + 2`) — *fork point: `lv3` feeds `lv5` (hills noise) and continues to rivers*
2. `stack(1000L, ScaleLayer.NORMAL, lv3, 2)` — salts `1000, 1001` (`L74`)
3. `stack(1000L, ScaleLayer.NORMAL, lv3, riverSize)` — for default `riverSize=4`: salts `1000, 1001, 1002, 1003` (`L75`)
4. `NoiseToRiverLayer` — salt `1L` (`L76`; `isValidForRiver(v) = v >= 2 ? 2 + (v & 1) : v`; emits `7` if any cardinal differs, else `-1`)
5. `SmoothenShorelineLayer` — salt `1000L` (`L77`)

**Biome Branch (`lv4`, lines 66–73, 78–93):**
1. `SetBaseBiomesLayer(old)` — salt `200L` (`L67`)
   - `special = (v & 0xF00) >> 8`, `base = v & ~0xF00`
   - `DRY = [2, 2, 2, 35, 35, 1]`, `TEMPERATE = [4, 29, 3, 1, 27, 6]`, `COOL = [4, 3, 5, 1]`, `SNOWY = [12, 12, 12, 30]`
   - `OLD_GROUP_1 = [2, 4, 3, 6, 1, 5]` (only when `old == true`)
   - `base == 1 && special > 0` → `nextInt(3) == 0 ? 39 : 38`
   - `base == 2 && special > 0` → `21`
   - `base == 3 && special > 0` → `32`
2. `AddBambooJungleLayer` — salt `1001L` (`L68`; if `nextInt(10)==0 && se==21` → `168`)
3. `stack(1000L, ScaleLayer.NORMAL, lv4, 2)` — salts `1000, 1001` (`L69`)
4. `EaseBiomeEdgeLayer` — salt `1000L` (`L70`)
5. `lv5 = stack(1000L, ScaleLayer.NORMAL, lv3_after_SimpleLandNoise, 2)` — salts `1000, 1001` (`L72`)
6. `AddHillsLayer(lv4, lv5)` — salt `1000L` (`L73`)
   - Uses `NW` transform on `(x+1, z+1)` -> `(x, z)` for both `sampler1` (`k`) and `sampler2` (`l`)
   - `m = (l - 2) % 29` (note: Java signed remainder `%`)
   - If `!isShallowOcean(k) && l >= 2 && m == 1` and `k` has no parent → `getModifiedBiome(k)` (if non-null)
   - Else if `nextInt(3) == 0 || m == 0`: maps hills (including `PLAINS(1)` → `nextInt(3)==0 ? 18 : 4`; `DARK_FOREST(29)` → `1`; `DEEP_*_OCEAN` → `nextInt(3)==0 ? (nextInt(2)==0 ? 1 : 4) : k`; etc.), applies `getModifiedBiome` if `m == 0 && n != k`, and commits only if `>= 3` of 4 cardinal neighbors `areSimilar(neighbor, k)`!
7. `AddSunflowerPlainsLayer` — salt `1001L` (`L78`; if `nextInt(57)==0 && se==1` → `129`)
8. Loop `k = 0 .. biomeSize - 1` (`biomeSize = 4` default, `L80-89`):
   - `ScaleLayer.NORMAL` — salt `1000 + k`
   - If `k == 0`: `IncreaseEdgeCurvatureLayer` — salt `3L`
   - If `k == 1 || biomeSize == 1`: `AddEdgeBiomesLayer` — salt `1000L`
9. `SmoothenShorelineLayer` — salt `1000L` (`L91`)
10. `AddRiversLayer(lv4, lv3)` — salt `100L` (`L92`; `SNOWY_TUNDRA(12)` + `RIVER(7)` → `FROZEN_RIVER(11)`; `MUSHROOM_FIELDS(14)/SHORE(15)` + `RIVER(7)` → `MUSHROOM_FIELD_SHORE(15)`)
11. `ApplyOceanTemperatureLayer(lv4, lv2)` — salt `100L` (`L93`; if `k` is ocean, scans `(-8..=8 step 4) x (-8..=8 step 4)` for any non-ocean tile to convert `WARM(44)->LUKEWARM(45)` and `FROZEN(10)->COLD(46)`; converts `DEEP_OCEAN(24)` + `l` into matching deep variant except `WARM` stays `WARM`!)

### 2.3 Key Overworld Biome IDs & Properties

Verified from `src/net/minecraft/world/biome/Biomes.java` and each `*Biome.java`.
`TemperatureGroup` (`Biome.java`): `OCEAN` if category `OCEAN`; `COLD` if `temp < 0.2`; `MEDIUM` if `temp < 1.0`; else `WARM`.

| ID | Name | Category | Precip. | Temp | Parent | Notes |
|---:|---|---|---|---|---|---|
| 0 | `ocean` | OCEAN | RAIN | 0.5 | — | shallow ocean |
| 1 | `plains` | PLAINS | RAIN | 0.8 | — | spawn biome, village, outpost |
| 2 | `desert` | DESERT | NONE | 2.0 | — | village, outpost, pyramid |
| 3 | `mountains` | EXTREME_HILLS | RAIN | 0.2 | — | stone shore edge |
| 4 | `forest` | FOREST | RAIN | 0.7 | — | spawn biome |
| 5 | `taiga` | TAIGA | RAIN | 0.25 | — | spawn biome, village, outpost |
| 6 | `swamp` | SWAMP | RAIN | 0.8 | — | swamp hut |
| 7 | `river` | RIVER | RAIN | 0.5 | — | no beach edge |
| 10 | `frozen_ocean` | OCEAN | SNOW | 0.0 | — | shallow ocean |
| 11 | `frozen_river` | RIVER | SNOW | 0.0 | — | river in snowy tundra |
| 12 | `snowy_tundra` | ICY | SNOW | 0.0 | — | snowy village, igloo, outpost |
| 13 | `snowy_mountains` | ICY | SNOW | 0.0 | — | hill of 12 |
| 14 | `mushroom_fields` | MUSHROOM | RAIN | 0.9 | — | shore = 15 |
| 15 | `mushroom_field_shore` | MUSHROOM | RAIN | 0.9 | — | — |
| 16 | `beach` | BEACH | RAIN | 0.8 | — | buried treasure, beached shipwreck |
| 17 | `desert_hills` | DESERT | NONE | 2.0 | — | desert pyramid |
| 18 | `wooded_hills` | FOREST | RAIN | 0.7 | — | spawn biome |
| 19 | `taiga_hills` | TAIGA | RAIN | 0.25 | — | spawn biome |
| 20 | `mountain_edge` | EXTREME_HILLS | RAIN | 0.2 | — | stone shore edge |
| 21 | `jungle` | JUNGLE | RAIN | 0.95 | — | spawn biome, jungle pyramid |
| 22 | `jungle_hills` | JUNGLE | RAIN | 0.95 | — | spawn biome, jungle pyramid |
| 23 | `jungle_edge` | JUNGLE | RAIN | 0.95 | — | — |
| 24 | `deep_ocean` | OCEAN | RAIN | 0.5 | — | monument |
| 26 | `snowy_beach` | BEACH | SNOW | 0.05 | — | buried treasure, beached shipwreck |
| 27 | `birch_forest` | FOREST | RAIN | 0.6 | — | — |
| 28 | `birch_forest_hills` | FOREST | RAIN | 0.6 | — | — |
| 29 | `dark_forest` | FOREST | RAIN | 0.7 | — | mansion |
| 30 | `snowy_taiga` | TAIGA | SNOW | -0.5 | — | igloo |
| 31 | `snowy_taiga_hills` | TAIGA | SNOW | -0.5 | — | — |
| 32 | `giant_tree_taiga` | TAIGA | RAIN | 0.3 | — | — |
| 33 | `giant_tree_taiga_hills` | TAIGA | RAIN | 0.3 | — | — |
| 34 | `wooded_mountains` | EXTREME_HILLS | RAIN | 0.2 | — | stone shore edge |
| 35 | `savanna` | SAVANNA | NONE | 1.2 | — | village, outpost |
| 36 | `savanna_plateau` | SAVANNA | NONE | 1.0 | — | — |
| 37 | `badlands` | MESA | NONE | 2.0 | — | mesa mineshaft |
| 38 | `wooded_badlands_plateau` | MESA | NONE | 2.0 | — | mesa mineshaft |
| 39 | `badlands_plateau` | MESA | NONE | 2.0 | — | mesa mineshaft |
| 44 | `warm_ocean` | OCEAN | RAIN | 0.5 | — | shallow ocean, warm ruin |
| 45 | `lukewarm_ocean` | OCEAN | RAIN | 0.5 | — | shallow ocean, warm ruin |
| 46 | `cold_ocean` | OCEAN | RAIN | 0.5 | — | shallow ocean, cold ruin |
| 47 | `deep_warm_ocean` | OCEAN | RAIN | 0.5 | — | monument, warm ruin |
| 48 | `deep_lukewarm_ocean` | OCEAN | RAIN | 0.5 | — | monument, warm ruin |
| 49 | `deep_cold_ocean` | OCEAN | RAIN | 0.5 | — | monument, cold ruin |
| 50 | `deep_frozen_ocean` | OCEAN | RAIN | 0.5 | — | monument, cold ruin |
| 129 | `sunflower_plains` | PLAINS | RAIN | 0.8 | `plains` (1) | — |
| 130 | `desert_lakes` | DESERT | NONE | 2.0 | `desert` (2) | — |
| 131 | `gravelly_mountains` | EXTREME_HILLS | RAIN | 0.2 | `mountains` (3) | — |
| 132 | `flower_forest` | FOREST | RAIN | 0.7 | `forest` (4) | — |
| 133 | `taiga_mountains` | TAIGA | RAIN | 0.25 | `taiga` (5) | — |
| 134 | `swamp_hills` | SWAMP | RAIN | 0.8 | `swamp` (6) | — |
| 140 | `ice_spikes` | ICY | SNOW | 0.0 | `snowy_tundra` (12) | no village/igloo |
| 149 | `modified_jungle` | JUNGLE | RAIN | 0.95 | `jungle` (21) | — |
| 151 | `modified_jungle_edge` | JUNGLE | RAIN | 0.95 | `jungle_edge` (23) | — |
| 155 | `tall_birch_forest` | FOREST | RAIN | 0.6 | `birch_forest` (27) | — |
| 156 | `tall_birch_hills` | FOREST | RAIN | 0.6 | `birch_forest_hills` (28) | — |
| 157 | `dark_forest_hills` | FOREST | RAIN | 0.7 | `dark_forest` (29) | mansion |
| 158 | `snowy_taiga_mountains` | TAIGA | SNOW | -0.5 | `snowy_taiga` (30) | — |
| 160 | `giant_spruce_taiga` | TAIGA | RAIN | 0.25 | `giant_tree_taiga` (32) | — |
| 161 | `giant_spruce_taiga_hills` | TAIGA | RAIN | 0.25 | `giant_tree_taiga_hills` (33) | — |
| 162 | `modified_gravelly_mountains` | EXTREME_HILLS | RAIN | 0.2 | `wooded_mountains` (34) | — |
| 163 | `shattered_savanna` | SAVANNA | NONE | 1.1 | `savanna` (35) | — |
| 164 | `shattered_savanna_plateau` | SAVANNA | NONE | 1.0 | `savanna_plateau` (36) | — |
| 165 | `eroded_badlands` | MESA | NONE | 2.0 | `badlands` (37) | mesa mineshaft |
| 166 | `modified_wooded_badlands_plateau` | MESA | NONE | 2.0 | `wooded_badlands_plateau` (38) | mesa mineshaft |
| 167 | `modified_badlands_plateau` | MESA | NONE | 2.0 | `badlands_plateau` (39) | mesa mineshaft |
| 168 | `bamboo_jungle` | JUNGLE | RAIN | 0.95 | — | jungle pyramid |
| 169 | `bamboo_jungle_hills` | JUNGLE | RAIN | 0.95 | — | jungle pyramid |

`BiomeLayers.areSimilar(id1, id2)` (`BiomeLayers.java:102-118`): returns `true` if `id1 == id2`, OR both are in `{38, 39}`, OR both have the same non-`NONE` `Biome.Category`.

---

## 3. Exact Spawn Location Algorithm (1.16.1)

Sources:
- `src/net/minecraft/server/MinecraftServer.java:391-447, 1255-1257`
- `src/net/minecraft/world/biome/source/BiomeSource.java:22-24, 71-118`
- `src/net/minecraft/server/network/SpawnLocating.java:13-63`
- `src/net/minecraft/server/network/ServerPlayerEntity.java:179-221`
- `src/net/minecraft/util/math/ChunkPos.java:107-109`

### 3.1 World Spawn Chunk Selection (`MinecraftServer.setupSpawn`)

1. **Allowed spawn biomes** (`BiomeSource.java:22-24`):
   `SPAWN_BIOMES = [FOREST (4), PLAINS (1), TAIGA (5), TAIGA_HILLS (19), WOODED_HILLS (18), JUNGLE (21), JUNGLE_HILLS (22)]`
2. **Locate spawn biome** (`MinecraftServer.java:400-401`):
   - `random = new Random(worldSeed)`
   - `pos = biomeSource.locateBiome(0, seaLevel, 0, 256, SPAWN_BIOMES, random)`
   - Internally calls `locateBiome(0, 63, 0, 256, step=1, SPAWN_BIOMES, random, bl=false)` (`BiomeSource.java:77-118`):
     - `n = 0 >> 2 = 0`, `o = 0 >> 2 = 0`, `p = 256 >> 2 = 64`, `q = 63 >> 2 = 15`.
     - Because `bl == false`, `s = p = 64`, so it runs **one full square pass**:
       ```java
       int r = 0;
       BlockPos lv = null;
       for (int u = -64; u <= 64; u++) {       // Z loop outer!
           for (int v = -64; v <= 64; v++) {   // X loop inner!
               if (SPAWN_BIOMES.contains(getBiomeForNoiseGen(v, q, u))) {
                   if (lv == null || random.nextInt(r + 1) == 0) {
                       lv = new BlockPos(v << 2, y, u << 2);
                   }
                   r++;
               }
           }
       }
       ```
     - **Important**: Note the exact loop order (`u` = Z outer, `v` = X inner) and reservoir sampling (`random.nextInt(r + 1) == 0`, which is NOT skipped when `lv == null`! When `r == 0`, `lv == null` short-circuits so `random.nextInt(1)` is NOT called).
   - `spawnChunk = (pos == null) ? ChunkPos(0, 0) : ChunkPos(pos.x >> 4, pos.z >> 4)` (`L402`).
3. **Default fallback** (`L416`):
   - Note in Yarn 1.16.1, `ChunkPos.getCenterBlockPos()` returns `(chunkX << 4, 0, chunkZ << 4)` (`ChunkPos.java:107-109`).
   - So fallback is `(spawnChunk.x * 16 + 8, chunkGenerator.getSpawnHeight(), spawnChunk.z * 16 + 8)`.
4. **Valid spawn spiral search** (`L417-440`):
   - `validSpawnNeeded = true` in standard Overworld (top materials contain `BlockTags.VALID_SPAWN` such as grass block / podzol).
   - Spirals `(i, j)` starting at `(0, 0)` with direction `(k=0, l=-1)` for `n = 0..1023`.
   - For each `(i, j)` with `i > -16 && i <= 16 && j > -16 && j <= 16`, calls `SpawnLocating.findServerSpawnPoint(world, (spawnChunk.x + i, spawnChunk.z + j), validSpawnNeeded)`.
   - `findServerSpawnPoint` scans `(x, z)` inside the chunk (`x = startX..endX` outer, `z = startZ..endZ` inner) and returns the first non-null `findOverworldSpawn`.
   - `findOverworldSpawn` checks:
     - Biome top material is in `BlockTags.VALID_SPAWN` (if `validSpawnNeeded`).
     - `MOTION_BLOCKING` heightmap `k >= 0`.
     - Rejects if `WORLD_SURFACE <= k && WORLD_SURFACE > OCEAN_FLOOR` (underwater check).
     - Scans downward from `m = k + 1` to `0`; breaks on fluid; returns `(x, m + 1, z)` on first block matching biome's top material.
   - **Fast biome-only approximation**: Using `spawnChunk` center `(spawnChunk.x * 16 + 8, spawnChunk.z * 16 + 8)` matches the real spawn within a few chunks on most seeds; full terrain height check is only needed when validating exact `spawnPos` or rendering previews.

### 3.2 Player Spawn Fuzz Radius (`ServerPlayerEntity.moveToSpawn`)

- Default gamerule `GameRules.SPAWN_RADIUS = 10` (`MinecraftServer.java:1256`).
- Horizontal area side: `side = 2 * radius + 1 = 21`, total positions `k = side * side = 441` (**21×21 block area** centered on `(spawnX, spawnZ)`).
- Offset multiplier (`ServerPlayerEntity.java:219-221`): `n = (k <= 16) ? (k - 1) : 17` (for default `k = 441`, `n = 17`, coprime to `441`).
- Picks random starting index `o = new Random().nextInt(k)` (uses wall-clock Java `Random`, **not** world seed!).
- Iterates `p = 0..k-1`: `q = (o + n * p) % k`, `r = q % 21`, `s = q / 21`, tests `findOverworldSpawn(world, spawnX + r - 10, spawnZ + s - 10, validSpawnNeeded=false)`.
- Note: for pie-chart scanning, the player can spawn anywhere inside `[spawnX - 10, spawnX + 10] × [spawnZ - 10, spawnZ + 10]` (plus worst-case shift from spiral search if not checking terrain).

---

## 4. Structure Placement Formulas & Block Contents (1.16.1)

Sources:
- `src/net/minecraft/world/gen/chunk/StructuresConfig.java:23-42, 78`
- `src/net/minecraft/world/gen/feature/StructureFeature.java:217-259`
- `src/net/minecraft/world/gen/feature/DefaultBiomeFeatures.java:139-200, 583-633, 1428-1441`

### 4.1 General Grid Placement Formula (`StructureFeature.method_27218`, lines 221–238)

```java
int spacing    = config.getSpacing();
int separation = config.getSeparation();
int regionX    = Math.floorDiv(chunkX, spacing);
int regionZ    = Math.floorDiv(chunkZ, spacing);
rng.setRegionSeed(worldSeed, regionX, regionZ, config.getSalt());
int range = spacing - separation;
int offsetX, offsetZ;
if (uniformDistribution) { // method_27219() == true (default)
    offsetX = rng.nextInt(range);
    offsetZ = rng.nextInt(range);
} else { // triangular: MONUMENT, MANSION, END_CITY
    offsetX = (rng.nextInt(range) + rng.nextInt(range)) / 2;
    offsetZ = (rng.nextInt(range) + rng.nextInt(range)) / 2;
}
return new ChunkPos(regionX * spacing + offsetX, regionZ * spacing + offsetZ);
```

### 4.2 Default Structure Parameters (`StructuresConfig.DEFAULT_STRUCTURES`)

| Structure | Spacing | Separation | Salt | Dist. | Valid Overworld Biomes & Extra `shouldStartAt` |
|---|---:|---:|---:|---|---|
| **Village** | 32 | 8 | `10387312` | Uniform | `plains(1)`, `desert(2)`, `savanna(35)`, `snowy_tundra(12)`, `taiga(5)`. No extra `shouldStartAt`. |
| **Desert Pyramid** | 32 | 8 | `14357617` | Uniform | `desert(2)`, `desert_hills(17)`. |
| **Igloo** | 32 | 8 | `14357618` | Uniform | `snowy_tundra(12)`, `snowy_taiga(30)`. |
| **Jungle Pyramid** | 32 | 8 | `14357619` | Uniform | `jungle(21)`, `jungle_hills(22)`, `bamboo_jungle(168)`, `bamboo_jungle_hills(169)`. |
| **Swamp Hut** | 32 | 8 | `14357620` | Uniform | `swamp(6)`. |
| **Pillager Outpost** | 32 | 8 | `165745296` | Uniform | `plains(1)`, `desert(2)`, `savanna(35)`, `snowy_tundra(12)`, `taiga(5)`. **Extra** (`PillagerOutpostFeature.java:30-51`): `rng.setSeed((chunkX>>4) ^ ((chunkZ>>4)<<4) ^ worldSeed); rng.nextInt(); if (rng.nextInt(5) != 0) return false;` AND no `VILLAGE` start chunk within `[-10, +10] × [-10, +10]` chunks! |
| **Ocean Monument** | 32 | 5 | `10387313` | **Triangular** | `deep_ocean(24)`, `deep_warm_ocean(47)`, `deep_lukewarm_ocean(48)`, `deep_cold_ocean(49)`, `deep_frozen_ocean(50)`. **Extra** (`OceanMonumentFeature.java:33-49`): (1) All biomes in `getBiomesInArea(cx*16+9, 63, cz*16+9, 16)` must have `MONUMENT`; (2) All biomes in `getBiomesInArea(cx*16+9, 63, cz*16+9, 29)` must be category `OCEAN` or `RIVER`. |
| **Woodland Mansion** | 80 | 20 | `10387319` | **Triangular** | `dark_forest(29)`, `dark_forest_hills(157)`. **Extra** (`WoodlandMansionFeature.java:34-44`): All biomes in `getBiomesInArea(cx*16+9, 63, cz*16+9, 32)` must have `MANSION`. Also `init()` requires min corner height `>= 60`. |
| **Ruined Portal** | 40 | 15 | `34222645` | Uniform | **ALL** Overworld biomes (variant depends on biome: `STANDARD`, `DESERT`, `JUNGLE`, `SWAMP`, `MOUNTAIN`, `OCEAN`). |
| **Shipwreck** | 24 | 4 | `165745295` | Uniform | Beached (`isBeached=true`): `beach(16)`, `snowy_beach(26)`. Sunken (`isBeached=false`): all 10 ocean biomes (`0,10,24,44-50`). |
| **Ocean Ruin** | 20 | 8 | `14357621` | Uniform | Cold (`0.3, 0.9`): `ocean(0)`, `frozen_ocean(10)`, `deep_ocean(24)`, `cold_ocean(46)`, `deep_cold_ocean(49)`, `deep_frozen_ocean(50)`. Warm (`0.3, 0.9`): `warm_ocean(44)`, `lukewarm_ocean(45)`, `deep_warm_ocean(47)`, `deep_lukewarm_ocean(48)`. |
| **Buried Treasure** | 1 | 0 | `0` *(uses `10387320`)* | Per-chunk | `beach(16)`, `snowy_beach(26)`. **Extra** (`BuriedTreasureFeature.java:20-25`): `rng.setRegionSeed(worldSeed, cx, cz, 10387320); return rng.nextFloat() < 0.01F;` |
| **Mineshaft** | 1 | 0 | `0` | Per-chunk | All Overworld biomes (`MESA` type in badlands 37–39, 165–167; `NORMAL` elsewhere). **Extra** (`MineshaftFeature.java:24-30`): `rng.setCarverSeed(worldSeed, cx, cz); return rng.nextDouble() < 0.004;` |
| **Stronghold** | Ring | Ring | — | Ring | `DEFAULT_STRONGHOLD = StrongholdConfig(distance=32, spread=3, count=128)` (`StructuresConfig.java:78`). See §4.3. |
| **Dungeon** (`MONSTER_ROOM`) | Decorator | — | — | Per-chunk | `DefaultBiomeFeatures.addDungeons` (`L628-633`): 8 attempts per chunk inside `UNDERGROUND_STRUCTURES` step. |

*(Nether/End entries in `DEFAULT_STRUCTURES` for completeness: `END_CITY(20,11,10387313,tri)`, `BASTION_REMNANT(27,4,30084232)`, `FORTRESS(27,4,30084232)`, `NETHER_FOSSIL(2,1,14357921)`.)*

### 4.3 Stronghold Ring Placement (`ChunkGenerator.java:60-103`)

```java
// distance=32, count=128, spread=3
Random rng = new Random();
rng.setSeed(worldSeed);
double angle = rng.nextDouble() * Math.PI * 2.0;
int inRing = 0, ring = 0;
for (int n = 0; n < count; n++) {
    double dist = 4 * distance + distance * ring * 6 + (rng.nextDouble() - 0.5) * (distance * 2.5);
    int cx = (int) Math.round(Math.cos(angle) * dist);
    int cz = (int) Math.round(Math.sin(angle) * dist);
    BlockPos snapped = biomeSource.locateBiome((cx << 4) + 8, 0, (cz << 4) + 8, 112, strongholdBiomes, rng);
    if (snapped != null) { cx = snapped.x >> 4; cz = snapped.z >> 4; }
    strongholds.add(new ChunkPos(cx, cz));
    angle += (Math.PI * 2.0) / spread;
    if (++inRing == spread) {
        ring++;
        inRing = 0;
        spread += 2 * spread / (ring + 1);
        spread = Math.min(spread, count - n);
        angle += rng.nextDouble() * Math.PI * 2.0;
    }
}
```
Note: `strongholdBiomes` is the list of biomes in `biomeSource.method_28443()` that have `StructureFeature.STRONGHOLD` (which excludes ocean, river, beach, swamp, mushroom biomes in 1.16.1!).

### 4.4 Village Houses — Exact Pie-Chart Block Inventory (Verified from 1.16.1 JAR NBT)

Every village starts from `village/<type>/town_centers` with jigsaw depth `6` (`DefaultBiomeFeatures.java:177-186`). Below are ALL non-zombie houses/decorations containing **furnace**, **blast_furnace**, **smoker**, **campfire**, **chest**, **lava**, or **brewing_stand** (plus their pool weights from `*VillageData.java`):

| Village Type | Template | Contains | Key Speedrun Note |
|---|---|---|---|
| **Plains** | `plains_weaponsmith_1` (w=2,2) | `furnace=2, chest=1, lava=2` | Classic blacksmith |
| | `plains_armorer_house_1` (w=2,2) | `blast_furnace=1` | — |
| | `plains_butcher_shop_1` (w=2,2), `_2` (w=2) | `smoker=1` | — |
| | `plains_big_house_1`, `cartographer_1`, `fisher_cottage_1`, `medium_house_2`, `small_house_7`, `tannery_1` | `chest=1` | Note: `tool_smith_1` has NO chest/furnace |
| | `plains_temple_3`, `plains_temple_4` | `brewing_stand=1` | — |
| **Desert** | `desert_weaponsmith_1` (w=2,2) | `furnace=2, chest=1, lava=2` | Classic blacksmith |
| | `desert_armorer_1` (w=1,1) | `blast_furnace=1` | — |
| | `desert_butcher_shop_1` (w=2,2) | `smoker=1` | — |
| | `desert_tool_smith_1`, `medium_house_1/2`, `small_house_4/6` | `chest=1` | — |
| | `desert_temple_1` / `desert_temple_2` | `brewing_stand=1` (+`chest=1` in `_1`) | — |
| **Savanna** | `savanna_weaponsmith_2` (w=2) | `chest=1, lava=1` | **NO furnace!** (`weaponsmith_1` has none) |
| | `savanna_armorer_1` (w=1,1) | `blast_furnace=1` | — |
| | `savanna_butchers_shop_1/2` | `smoker=1` (`_2` also `chest=1`) | — |
| | `savanna_cartographer_1`, `mason_1`, `medium_house_1/2`, `small_house_2/4/7`, `tannery_1` | `chest=1` | — |
| | `savanna_temple_1/2` | `brewing_stand=1` | — |
| **Snowy (Tundra)** | **`snowy_masons_house_1`** (w=2,2) | **`furnace=3`** | **Regular snowy houses spawn furnaces!** |
| | **`snowy_small_house_3`** (w=2) | **`furnace=2`** | False-positive vs smith in pie chart |
| | `snowy_masons_house_2`, `medium_house_2/3`, `small_house_2/4/6`, `tannery_1` | `furnace=1` (`small_house_6` & `tannery_1` also `chest=1`) | Many snowy villages have furnaces without a smith |
| | `snowy_weapon_smith_1` (w=2,2) | `chest=1, lava=2` | **NO furnace!** |
| | `snowy_armorer_house_1/2` (w=1,1 each) | `blast_furnace=1` (`_1` also `chest=1`) | — |
| | `snowy_butchers_shop_1/2` | `smoker=1` | — |
| | `snowy_cartographer_house_1`, `shepherds_house_1`, `small_house_5` | `chest=1` | — |
| | `snowy_temple_1` | `brewing_stand=1` | — |
| **Taiga** | **`taiga_medium_house_4`** (w=2) | **`campfire=1, furnace=1`** | Furnace + campfire |
| | **`taiga_armorer_2`** (w=1) | **`blast_furnace=1, campfire=1`** | Campfire + blast furnace |
| | **`taiga_butcher_shop_1`** (w=2,2) | **`smoker=1, campfire=1`** | Campfire + smoker |
| | **`taiga_decoration_6`** (w=1) | **`campfire=1`** | Outdoor campfire |
| | `taiga_armorer_house_1` (w=1,1) | `blast_furnace=2` | — |
| | `taiga_weaponsmith_1` (w=2,2) | `chest=1` | **NO furnace!** (`weaponsmith_2` has none) |
| | `taiga_tool_smith_1`, `cartographer_house_1`, `fletcher_house_1`, `medium_house_1/2/3`, `small_house_3/5`, `tannery_1` | `chest=1` | — |
| | `taiga_temple_1` | `brewing_stand=1` | — |

*(Note: All village **bells** are `BellBlockEntity` in `meeting_point` pieces and have both a `Tickable` and a `BlockEntityRenderer`.)*

### 4.5 Igloo (`IglooGenerator.java:26-48`)

- Spawned at `BlockPos(chunkX * 16, 90, chunkZ * 16)` adjusted to `WORLD_SURFACE_WG` (`IglooFeature.java:29-34`, `IglooGenerator.java:115`).
- **`igloo/top.nbt`**: **ALWAYS** contains `furnace=1` (100% of igloos!).
- **Basement**: Generated with **`random.nextDouble() < 0.5`** (50% chance, `IglooGenerator.java:38`).
  - Depth: `i = random.nextInt(8) + 4` ladder segments (`middle.nbt` × `i - 1`, vertical step `-3` per segment).
  - **`igloo/bottom.nbt`**: contains `brewing_stand=1`, `chest=1`.
- Biomes: `snowy_tundra(12)`, `snowy_taiga(30)`.

### 4.6 Ocean Monument (`OceanMonumentGenerator.java:26-101, 1352-1414, 1893-2006`)

- Base bounding box: `BlockBox(chunkX*16 - 29, 39, chunkZ*16 - 29, chunkX*16 + 28, 61, chunkZ*16 + 28)` (`OceanMonumentFeature.java:73-74`, `OceanMonumentGenerator.java:36`).
- **Always spawns exactly 3 Elder Guardians** (`EntityType.ELDER_GUARDIAN`, `method_14772` at `L1538-1552`):
  1. `Penthouse` (`L100`, box `(22,13,22)–(35,17,35)` relative to Base) → local `(6, 1, 6)` (`L1411`).
  2. `WingRoom` A (`L98`, box `(1,1,1)–(23,8,23)`) → local `(11, 2, 16)` if `(n & 1) == 0` (`L1961`) or `(11, 5, 13)` if `(n & 1) == 1` (`L2000`).
  3. `WingRoom` B (`L99`, box `(34,1,1)–(56,8,23)`) → local `(11, 2, 16)` or `(11, 5, 13)` depending on `(n+1) & 1`.
- Mining fatigue check distance (`ElderGuardianEntity.java:68`): `squaredDistanceTo < 2500.0` (**50 blocks**).
- No chests, furnaces, campfires, spawners, lava, or crying obsidian.

### 4.7 Buried Treasure (`BuriedTreasureFeature.java` & `BuriedTreasureGenerator.java`)

- Per-chunk check: `rng.setRegionSeed(worldSeed, chunkX, chunkZ, 10387320); rng.nextFloat() < 0.01F` (1% per beach chunk).
- Biomes: `beach(16)`, `snowy_beach(26)`.
- Exact chest X/Z: **`(chunkX * 16 + 9, chunkZ * 16 + 9)`** (`BuriedTreasureFeature.java:40, 47`).
- Y: scans down from `WORLD_SURFACE_WG` (starting height `90` in feature start) until solid non-sandstone/stone/andesite/granite/diorite support; places 1 `CHEST` block entity (`LootTables.BURIED_TREASURE_CHEST`).

### 4.8 Ruined Portal (`RuinedPortalFeature.java`, `RuinedPortalStructurePiece.java`, `BlockAgeStructureProcessor.java`)

- Grid: spacing `40`, separation `15`, salt `34222645` (uniform).
- Template selection (`RuinedPortalFeature.java:164-170`):
  - **5%** (`nextFloat() < 0.05F`): `giant_portal_1..3`
  - **95%**: `portal_1..10`
- Vertical placement by `RuinedPortalFeature.Type` (`RuinedPortalFeature.java:129-161`):
  - `DESERT`: `PARTLY_BURIED`, `airPocket=false`, `mossiness=0.0`
  - `JUNGLE`: `ON_LAND_SURFACE`, `airPocket=(nextFloat<0.5)`, `mossiness=0.8`, `overgrown=true`, `vines=true`
  - `SWAMP`: `ON_OCEAN_FLOOR`, `airPocket=false`, `mossiness=0.5`, `vines=true`
  - `MOUNTAIN`: 50% `IN_MOUNTAIN` / 50% `ON_LAND_SURFACE`, `airPocket = inMtn || (nextFloat<0.5)`
  - `OCEAN`: `ON_OCEAN_FLOOR`, `airPocket=false`, `mossiness=0.8`
  - `STANDARD`: **50% `UNDERGROUND`** / **50% `ON_LAND_SURFACE`**, `airPocket = underground || (nextFloat<0.5)`
- **`cold` flag** (`RuinedPortalFeature.java:55-57, 184-188`): for `MOUNTAIN`, `OCEAN`, `STANDARD`, `cold = biome.getTemperature(pos) < 0.15F`.
- **Lava & Crying Obsidian processing** (`RuinedPortalStructurePiece.java:104-131`, `BlockAgeStructureProcessor.java:46-47, 91-92`):
  - **Crying Obsidian**: **EVERY** `minecraft:obsidian` block has a **15% chance** (`random.nextFloat() < 0.15F`) to become `minecraft:crying_obsidian`.
  - **Lava**:
    - If `ON_OCEAN_FLOOR` (`OCEAN` / `SWAMP`): `LAVA` → `MAGMA_BLOCK` (100% — no lava remains!).
    - Else if `cold` (`temp < 0.15F`): `LAVA` → `NETHERRACK` (100% — no lava remains!).
    - Else: `LAVA` → `MAGMA_BLOCK` with **20% chance** (`0.2F`); **80% remains `LAVA`**.
  - **Gold Block**: `GOLD_BLOCK` → `AIR` with 30% chance (`0.3F`).
  - **Netherrack**: if `!cold`, `NETHERRACK` → `MAGMA_BLOCK` with 7% chance (`0.07F`).
- **Exact NBT counts (from `minecraft-1.16.1-client-obf.jar`, every template also has `chest=1`):**

| Template | Obsidian | Lava | Magma |
|---|---:|---:|---:|
| `portal_1` | 11 | 0 | 0 |
| `portal_2` | 11 | 26 | 0 |
| `portal_3` | 11 | 2 | 0 |
| `portal_4` | 11 | 3 | 0 |
| `portal_5` | 15 | 1 | 0 |
| `portal_6` | 16 | 0 | 0 |
| `portal_7` | 12 | 21 | 0 |
| `portal_8` | 17 | 26 | 0 |
| `portal_9` | 12 | 0 | 1 |
| `portal_10` | 13 | 19 | 0 |
| `giant_portal_1` | 31 | 11 | 0 |
| `giant_portal_2` | 29 | 19 | 0 |
| `giant_portal_3` | 25 | 33 | 0 |

### 4.9 Other Overworld Structures with Pie-Chart Blocks/Entities

Verified from generators in `src/net/minecraft/structure/` and JAR NBT:

| Structure | Blocks / Block Entities | Source Reference |
|---|---|---|
| **Desert Pyramid** | `chest=4` (treasure room) | `DesertTempleGenerator.java:18, 275-278` |
| **Jungle Temple** | `chest=2` (main + hidden), `dispenser=2` | `JungleTempleGenerator.java:235, 315, 321, 365` |
| **Swamp Hut** | `cauldron=1` (NO chest/furnace/spawner) | `SwampHutGenerator.java:75` |
| **Pillager Outpost** | `chest=1` (in `watchtower` & `watchtower_overgrown`) | JAR NBT |
| **Woodland Mansion** | `spawner=1` (`1x1_as2`, spider), `chest` (up to `42` in `1x2_a9`, `26` in `2x2_a2`, others `1`), `trapped_chest=1` (`1x2_s2`), `lava` (`1x2_a3`=2, `2x2_s1`=25) | JAR NBT |
| **Shipwreck** | 1–3 chests via `structure_block` metadata (`supply_chest`, `map_chest`, `treasure_chest`); full/`with_mast` have 3, backhalf 2, fronthalf 1 (`upsidedown_fronthalf` has 2) | `ShipwreckGenerator.java:110-115` + JAR NBT |
| **Ocean Ruin** | `chest=1` in 47/48 templates (via `structure_block` metadata `"chest"`); `magma_block=1..5` in many variants | `OceanRuinGenerator.java:244-249` + JAR NBT |
| **Stronghold** | `spawner=1` (silverfish in portal room) + `lava` (3 pools around portal room); `chest` in `ChestCorridor` (1), `Library` (2), `Crossing` (1) | `StrongholdGenerator.java:242, 665, 668, 977-980, 1046-1049, 1467` |
| **Mineshaft** | `spawner=1` (cave spider in cobwebbed corridors) + `ChestMinecartEntity` (regular **entity**, not block entity!) | `MineshaftGenerator.java:302, 349-367` |
| **Dungeon** | `spawner=1` (skeleton 25%, zombie 50%, spider 25%) + up to `2` `chest`s | `DungeonFeature.java:25, 88-115` |
| **Natural Lakes & Springs** | `WATER_LAKE` (chance `1/4`), `LAVA_LAKE` (chance `1/80`, **underground & surface**), `LAVA_SPRING` (`count=20`, Y `8..256` very biased range) | `DefaultBiomeFeatures.java:610-626, 1428-1441` |

---

## 5. F3 Pie Chart Profiler Sections & Speedrun Mechanics (1.16.1)

Sources:
- `src/net/minecraft/client/MinecraftClient.java:915-972, 1413-1475`
- `src/net/minecraft/client/render/GameRenderer.java:242, 456-492, 605-645`
- `src/net/minecraft/client/render/WorldRenderer.java:665, 734-872, 978-1174`
- `src/net/minecraft/client/render/block/entity/BlockEntityRenderDispatcher.java:34-54, 76-85`
- `src/net/minecraft/world/World.java:506-555`
- `src/net/minecraft/client/world/ClientWorld.java:151-195, 335-380`
- `src/net/minecraft/client/options/Option.java` (`FOV`: `30.0` to `110.0`, default `70.0`, Quake Pro = `110.0`)

### 5.1 Profiler Tree Structure

**Tick branch (`root.tick`):**
```text
root.tick.level.entities
  ├─ tick / remove        (ClientWorld.java:153-174; regular entities, e.g. Elder Guardian, ChestMinecart)
  │    └─ <entity_id>     (e.g. minecraft:elder_guardian) — only if chunk loaded (shouldTickEntity)
  └─ blockEntities        (World.java:506-551; ALL Tickable block entities in loaded chunks!)
       └─ <block_entity_id>  (e.g. minecraft:furnace, minecraft:blast_furnace, minecraft:smoker,
                              minecraft:campfire, minecraft:chest, minecraft:mob_spawner,
                              minecraft:brewing_stand, minecraft:bell)
root.tick.animateTick     (MinecraftClient.java:1460 -> ClientWorld.doRandomBlockDisplayTicks)
root.tick.particles       (MinecraftClient.java:1466 -> particleManager.tick())
```

**Render branch (`root.gameRenderer.level`):**
```text
root.gameRenderer.level
  ├─ entities
  │    ├─ prepare / entities     (WorldRenderer.java:978-1033; regular entities passing frustum/range)
  │    └─ blockentities          (WorldRenderer.java:1040-1083; visible chunks ONLY + BER required!)
  ├─ destroyProgress             (WorldRenderer.java:1099)
  ├─ translucent / string
  └─ particles                   (WorldRenderer.java:1164/1172; active rendered particles)
```

### 5.2 Which Block Entities Show Up Where?

From `BlockEntityRenderDispatcher.java:34-54` and `implements Tickable` across `src/net/minecraft/block/entity/`:

| Block Entity | `Tickable` (in `tick.level.entities.blockEntities`) | Has `BlockEntityRenderer` (in `gameRenderer.level.entities.blockentities`) |
|---|---|---|
| `furnace` / `blast_furnace` / `smoker` | **YES** (`AbstractFurnaceBlockEntity`) | **NO** |
| `brewing_stand` | **YES** | **NO** |
| `chest` / `trapped_chest` / `ender_chest` | **YES** | **YES** |
| `mob_spawner` | **YES** | **YES** |
| `campfire` | **YES** | **YES** |
| `bell` | **YES** | **YES** |
| `beehive`, `beacon`, `conduit`, `enchanting_table`, `skull`, `shulker_box`, `hopper`, `piston`, `end_gateway`, `daylight_detector` | **YES** | YES *(except `hopper`, `daylight_detector`)* |
| `sign`, `banner`, `bed`, `lectern`, `structure_block`, `end_portal` | NO | **YES** |

**Crucial distinction:**
- **`tick.level.entities.blockEntities`** (`furnace`, `blast_furnace`, `smoker`, `campfire`, `chest`, `mob_spawner`, `bell`, etc.) is **FOV-independent** — it includes **every** ticking block entity in loaded client chunks (bounded by `renderDistance` via `ClientChunkManager.shouldTickBlock`).
- **`gameRenderer.level.entities.blockentities`** (`chest`, `mob_spawner`, `campfire`, `bell`, etc., NOT furnaces!) is **frustum-culled** (`visibleChunks`), bounded by `renderDistance * 16` (`WorldRenderer.java:866-871`) AND `BlockEntity.getSquaredRenderDistance()` (`Vec3d.isInRange` compares `dist^2 < r^2` with default `r = 64.0` blocks; `beacon`/`end_gateway` = `256.0`, `structure_block` = `96.0`).
- **Regular Entities** (e.g., `ElderGuardianEntity`, `ChestMinecartEntity`): entity render distance multiplier is `clamp(viewDistance / 8.0, 1.0, 2.5) * entityDistanceScaling` (`WorldRenderer.java:781`).

### 5.3 Particle Checks (`animateTick` & `particles`)

From `ClientWorld.java:335-380`:
- Every client tick, `doRandomBlockDisplayTicks(px, py, pz)` runs **667 iterations**, sampling **two** cubes per iteration:
  - **Radius 16**: `x = px + nextInt(16) - nextInt(16)` (triangular on `[-15, +15]` per axis; max Chebyshev distance `15` blocks).
  - **Radius 32**: `x = px + nextInt(32) - nextInt(32)` (triangular on `[-31, +31]` per axis; max Chebyshev distance `31` blocks).
- Block/fluid particle emitters inside those cubes:
  - **`CryingObsidianBlock`** (`CryingObsidianBlock.java:15-29`): `nextInt(5) == 0`, random direction `!= UP`, if neighbor face not full opaque square → spawns `DRIPPING_OBSIDIAN_TEAR`.
  - **`LavaFluid`** (`LavaFluid.java:42-68, 125`):
    - If block above is air and not opaque full cube: `nextInt(100) == 0` → spawns `LAVA` particle (+ sound).
    - Also in `ClientWorld.randomBlockDisplayTick` (`L366-371`): `nextInt(10) == 0` → spawns `DRIPPING_LAVA` particle below if solid/non-empty.
  - **`CampfireBlock`** (`CampfireBlock.java:145-168`): when `LIT`, `nextInt(5) == 0` → spawns `LAVA` spark particle. Plus `CampfireBlockEntity.tick()` (`CampfireBlockEntity.java:77-88`): `nextFloat() < 0.11F` → spawns 2–3 `CAMPFIRE_COSY_SMOKE` / `CAMPFIRE_SIGNAL_SMOKE` particles every tick regardless of random display ticks!
  - **`FurnaceBlock` / `BlastFurnaceBlock` / `SmokerBlock`**: emit particles **only when `LIT`** (naturally generated structures place them unlit).

### 5.4 Render Distance & Quake Pro + F5 Front/Back Bounds

- Chunk grid scanned by `WorldRenderer` (`WorldRenderer.java:796-797`): `(2 * RD + 1) × (2 * RD + 1)` chunks centered on camera chunk:
  - **2 RD**: `5 × 5 = 25` chunks (`±32` blocks from chunk edge / ~`40` blocks radius).
  - **8 RD**: `17 × 17 = 289` chunks (`±128` blocks).
  - **12 RD**: `25 × 25 = 625` chunks (`±192` blocks).
  - **16 RD**: `33 × 33 = 1089` chunks (`±256` blocks).
- Note that `tick.level.entities.blockEntities` sees everything loaded in the client's RD square; increasing RD from e.g. 2 → 8 → 16 expands the scanned area quadratically.
- **Quake Pro FOV (`110°` vertical)** combined with **front + back views** (mirroring F5 / 180° flip) covers nearly the full 360° horizon for frustum-based checks (`gameRenderer.level.entities.blockentities`, visible terrain previews, and particle rendering), while **narrow/tall aspect ratios** (stretched view) widen horizontal FOV proportionally via `hFov = 2 * atan(tan(vFov / 2) * aspect)`.

---

## 6. Verification Checklist for Wave 2 & Differential Java Harness

1. **RNG parity**: test `ChunkRandom.setRegionSeed`, `setCarverSeed`, `setPopulationSeed`, `setDecoratorSeed`, and `SeedMixer.mixSeed` / `CachingLayerContext.nextInt` against JDK 21 running the 1.16.1 classes.
2. **Biome parity**: test `VanillaLayeredBiomeSource(seed, false, false).getBiomeForNoiseGen(x, 0, z)` on a grid (e.g. `[-128..128]` step 1 at 1:4 scale) across 50+ seeds.
3. **Spawn parity**: test `locateBiome(0, 63, 0, 256, SPAWN_BIOMES, new Random(seed))` chunk coordinate across 100+ seeds (100% exact match before terrain spiral).
4. **Structure chunk parity**: test `method_27218` for all spacing/separation/salt values (especially triangular `MONUMENT` & `MANSION`), `PillagerOutpost` village exclusion, `BuriedTreasure` 1% chunks, `OceanMonument` `getBiomesInArea(..., 16)` + `(..., 29)`, and `Stronghold` first ring (3 strongholds) against 1.16.1 Java.
5. **Structure content flags**: verify village type tags (blacksmith vs snowy furnace vs taiga campfire), igloo furnace + 50% basement, ruined portal `cold` / `ON_OCEAN_FLOOR` lava suppression + 15% crying obsidian per obsidian block.
