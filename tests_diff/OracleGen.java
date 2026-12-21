import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.function.LongFunction;

/**
 * Differential Oracle Generator for Minecraft 1.16.1 (Overworld).
 *
 * Provenance:
 * - Directly executes compiled 1.16.1 bytecode from minecraft-1.16.1-client-yarn.jar
 *   (when present on the classpath) to assert 1:1 bit-exact parity for:
 *     * net.minecraft.world.gen.ChunkRandom
 *     * net.minecraft.world.biome.source.SeedMixer
 *     * net.minecraft.util.math.noise.PerlinNoiseSampler
 * - Verbatim pure-JDK port of the remaining Minecraft 1.16.1 classes from
 *   C:\Users\X\Documents\Antigravity\minecraft-1.16.1\src\ (replacing only
 *   Registry.BIOME raw ID lookups with the exact Biomes.java table and fastutil's
 *   Long2IntLinkedOpenHashMap with a JDK LRU cache — zero external runtime libs needed):
 *     * BiomeLayers, ContinentLayer, ScaleLayer, IncreaseEdgeCurvatureLayer,
 *       AddIslandLayer, OceanTemperatureLayer, AddColdClimatesLayer, AddClimateLayers,
 *       AddMushroomIslandLayer, AddDeepOceanLayer, SimpleLandNoiseLayer,
 *       SetBaseBiomesLayer, AddBambooJungleLayer, EaseBiomeEdgeLayer, AddHillsLayer,
 *       NoiseToRiverLayer, SmoothenShorelineLayer, AddSunflowerPlainsLayer,
 *       AddEdgeBiomesLayer, AddRiversLayer, ApplyOceanTemperatureLayer
 *     * BiomeSource.locateBiome (spawn search) & getBiomesInArea (monument check)
 *     * StructureFeature.method_27218, OceanMonumentFeature.shouldStartAt,
 *       PillagerOutpostFeature.shouldStartAt, BuriedTreasureFeature.shouldStartAt
 */
public final class OracleGen {

    // 32 deterministic test seeds spanning 0, small +/-, classic, date, edge 64-bit, and famous 1.16.1 patterns.
    static final long[] TEST_SEEDS = new long[] {
        0L,
        1L,
        -1L,
        42L,
        12345L,
        -987654321L,
        1337L,
        20200623L,
        88888888L,
        2L,
        -42L,
        255L,
        -1234567890123456789L,
        1234567890123456789L,
        2483313382402348964L,  // classic 1.16.1 RSG/SSG style 64-bit seed
        -4172144997902289642L, // classic MC seed
        8675309L,
        -165745296L,
        341873128712L,
        132897987541L,
        6364136223846793005L,
        -6364136223846793005L,
        Long.MAX_VALUE,
        Long.MIN_VALUE,
        (1L << 48) - 1L,      // Java LCG mask boundary
        1L << 48,              // wraps to seed 0 inside java.util.Random!
        3141592653589793L,
        -2718281828459045L,
        1000000007L,
        -999999937L,
        7777777777777L,
        -8080808080808L
    };

    // Biome coordinates (1:4 block scale) sampled around (0, 0).
    // Includes odd & negative coords to catch off-by-one/shift/floorMod bugs.
    static final int[] ORIGIN_BIOME_COORDS = new int[] {
        -64, -32, -8, -1, 0, 1, 8, 32, 64
    };

    // Offsets in biome coords (1:4 block scale) around (spawnBiomeX, spawnBiomeZ).
    static final int[] SPAWN_BIOME_OFFSETS = new int[] {
        -8, -4, 0, 4, 8
    };

    // =========================================================================
    // Biome Metadata Table (exact copy of Biomes.java + *Biome.java in 1.16.1)
    // =========================================================================

    enum Category {
        NONE, TAIGA, EXTREME_HILLS, JUNGLE, MESA, PLAINS, SAVANNA, ICY,
        THEEND, BEACH, FOREST, OCEAN, DESERT, RIVER, SWAMP, MUSHROOM, NETHER
    }

    enum Precipitation {
        NONE, RAIN, SNOW
    }

    enum TemperatureGroup {
        OCEAN, COLD, MEDIUM, WARM
    }

    static final class BiomeInfo {
        final int id;
        final String name;
        final Category category;
        final Precipitation precipitation;
        final float temperature;
        final int parentId; // -1 if none

        BiomeInfo(int id, String name, Category category, Precipitation precipitation, float temperature, int parentId) {
            this.id = id;
            this.name = name;
            this.category = category;
            this.precipitation = precipitation;
            this.temperature = temperature;
            this.parentId = parentId;
        }

        boolean hasParent() {
            return parentId >= 0;
        }

        TemperatureGroup getTemperatureGroup() {
            if (category == Category.OCEAN) {
                return TemperatureGroup.OCEAN;
            } else if (temperature < 0.2F) {
                return TemperatureGroup.COLD;
            } else {
                return temperature < 1.0F ? TemperatureGroup.MEDIUM : TemperatureGroup.WARM;
            }
        }
    }

    static final BiomeInfo[] BIOMES = new BiomeInfo[256];
    static final int[] MODIFIED_BIOME_ID = new int[256];

    static {
        Arrays.fill(MODIFIED_BIOME_ID, -1);
        reg(0, "ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(1, "plains", Category.PLAINS, Precipitation.RAIN, 0.8F, -1);
        reg(2, "desert", Category.DESERT, Precipitation.NONE, 2.0F, -1);
        reg(3, "mountains", Category.EXTREME_HILLS, Precipitation.RAIN, 0.2F, -1);
        reg(4, "forest", Category.FOREST, Precipitation.RAIN, 0.7F, -1);
        reg(5, "taiga", Category.TAIGA, Precipitation.RAIN, 0.25F, -1);
        reg(6, "swamp", Category.SWAMP, Precipitation.RAIN, 0.8F, -1);
        reg(7, "river", Category.RIVER, Precipitation.RAIN, 0.5F, -1);
        reg(10, "frozen_ocean", Category.OCEAN, Precipitation.SNOW, 0.0F, -1);
        reg(11, "frozen_river", Category.RIVER, Precipitation.SNOW, 0.0F, -1);
        reg(12, "snowy_tundra", Category.ICY, Precipitation.SNOW, 0.0F, -1);
        reg(13, "snowy_mountains", Category.ICY, Precipitation.SNOW, 0.0F, -1);
        reg(14, "mushroom_fields", Category.MUSHROOM, Precipitation.RAIN, 0.9F, -1);
        reg(15, "mushroom_field_shore", Category.MUSHROOM, Precipitation.RAIN, 0.9F, -1);
        reg(16, "beach", Category.BEACH, Precipitation.RAIN, 0.8F, -1);
        reg(17, "desert_hills", Category.DESERT, Precipitation.NONE, 2.0F, -1);
        reg(18, "wooded_hills", Category.FOREST, Precipitation.RAIN, 0.7F, -1);
        reg(19, "taiga_hills", Category.TAIGA, Precipitation.RAIN, 0.25F, -1);
        reg(20, "mountain_edge", Category.EXTREME_HILLS, Precipitation.RAIN, 0.2F, -1);
        reg(21, "jungle", Category.JUNGLE, Precipitation.RAIN, 0.95F, -1);
        reg(22, "jungle_hills", Category.JUNGLE, Precipitation.RAIN, 0.95F, -1);
        reg(23, "jungle_edge", Category.JUNGLE, Precipitation.RAIN, 0.95F, -1);
        reg(24, "deep_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(25, "stone_shore", Category.NONE, Precipitation.RAIN, 0.2F, -1);
        reg(26, "snowy_beach", Category.BEACH, Precipitation.SNOW, 0.05F, -1);
        reg(27, "birch_forest", Category.FOREST, Precipitation.RAIN, 0.6F, -1);
        reg(28, "birch_forest_hills", Category.FOREST, Precipitation.RAIN, 0.6F, -1);
        reg(29, "dark_forest", Category.FOREST, Precipitation.RAIN, 0.7F, -1);
        reg(30, "snowy_taiga", Category.TAIGA, Precipitation.SNOW, -0.5F, -1);
        reg(31, "snowy_taiga_hills", Category.TAIGA, Precipitation.SNOW, -0.5F, -1);
        reg(32, "giant_tree_taiga", Category.TAIGA, Precipitation.RAIN, 0.3F, -1);
        reg(33, "giant_tree_taiga_hills", Category.TAIGA, Precipitation.RAIN, 0.3F, -1);
        reg(34, "wooded_mountains", Category.EXTREME_HILLS, Precipitation.RAIN, 0.2F, -1);
        reg(35, "savanna", Category.SAVANNA, Precipitation.NONE, 1.2F, -1);
        reg(36, "savanna_plateau", Category.SAVANNA, Precipitation.NONE, 1.0F, -1);
        reg(37, "badlands", Category.MESA, Precipitation.NONE, 2.0F, -1);
        reg(38, "wooded_badlands_plateau", Category.MESA, Precipitation.NONE, 2.0F, -1);
        reg(39, "badlands_plateau", Category.MESA, Precipitation.NONE, 2.0F, -1);
        reg(44, "warm_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(45, "lukewarm_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(46, "cold_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(47, "deep_warm_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(48, "deep_lukewarm_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(49, "deep_cold_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(50, "deep_frozen_ocean", Category.OCEAN, Precipitation.RAIN, 0.5F, -1);
        reg(129, "sunflower_plains", Category.PLAINS, Precipitation.RAIN, 0.8F, 1);
        reg(130, "desert_lakes", Category.DESERT, Precipitation.NONE, 2.0F, 2);
        reg(131, "gravelly_mountains", Category.EXTREME_HILLS, Precipitation.RAIN, 0.2F, 3);
        reg(132, "flower_forest", Category.FOREST, Precipitation.RAIN, 0.7F, 4);
        reg(133, "taiga_mountains", Category.TAIGA, Precipitation.RAIN, 0.25F, 5);
        reg(134, "swamp_hills", Category.SWAMP, Precipitation.RAIN, 0.8F, 6);
        reg(140, "ice_spikes", Category.ICY, Precipitation.SNOW, 0.0F, 12);
        reg(149, "modified_jungle", Category.JUNGLE, Precipitation.RAIN, 0.95F, 21);
        reg(151, "modified_jungle_edge", Category.JUNGLE, Precipitation.RAIN, 0.95F, 23);
        reg(155, "tall_birch_forest", Category.FOREST, Precipitation.RAIN, 0.6F, 27);
        reg(156, "tall_birch_hills", Category.FOREST, Precipitation.RAIN, 0.6F, 28);
        reg(157, "dark_forest_hills", Category.FOREST, Precipitation.RAIN, 0.7F, 29);
        reg(158, "snowy_taiga_mountains", Category.TAIGA, Precipitation.SNOW, -0.5F, 30);
        reg(160, "giant_spruce_taiga", Category.TAIGA, Precipitation.RAIN, 0.25F, 32);
        reg(161, "giant_spruce_taiga_hills", Category.TAIGA, Precipitation.RAIN, 0.25F, 33);
        reg(162, "modified_gravelly_mountains", Category.EXTREME_HILLS, Precipitation.RAIN, 0.2F, 34);
        reg(163, "shattered_savanna", Category.SAVANNA, Precipitation.NONE, 1.1F, 35);
        reg(164, "shattered_savanna_plateau", Category.SAVANNA, Precipitation.NONE, 1.0F, 36);
        reg(165, "eroded_badlands", Category.MESA, Precipitation.NONE, 2.0F, 37);
        reg(166, "modified_wooded_badlands_plateau", Category.MESA, Precipitation.NONE, 2.0F, 38);
        reg(167, "modified_badlands_plateau", Category.MESA, Precipitation.NONE, 2.0F, 39);
        reg(168, "bamboo_jungle", Category.JUNGLE, Precipitation.RAIN, 0.95F, -1);
        reg(169, "bamboo_jungle_hills", Category.JUNGLE, Precipitation.RAIN, 0.95F, -1);
    }

    static void reg(int id, String name, Category cat, Precipitation prec, float temp, int parentId) {
        BIOMES[id] = new BiomeInfo(id, name, cat, prec, temp, parentId);
        if (parentId >= 0) {
            MODIFIED_BIOME_ID[parentId] = id;
        }
    }

    static BiomeInfo getBiome(int id) {
        return (id >= 0 && id < BIOMES.length) ? BIOMES[id] : null;
    }

    // Constants matching Biomes.java raw IDs
    static final int OCEAN_ID = 0;
    static final int PLAINS_ID = 1;
    static final int DESERT_ID = 2;
    static final int MOUNTAINS_ID = 3;
    static final int FOREST_ID = 4;
    static final int TAIGA_ID = 5;
    static final int SWAMP_ID = 6;
    static final int RIVER_ID = 7;
    static final int FROZEN_OCEAN_ID = 10;
    static final int FROZEN_RIVER_ID = 11;
    static final int SNOWY_TUNDRA_ID = 12;
    static final int SNOWY_MOUNTAINS_ID = 13;
    static final int MUSHROOM_FIELDS_ID = 14;
    static final int MUSHROOM_FIELD_SHORE_ID = 15;
    static final int BEACH_ID = 16;
    static final int DESERT_HILLS_ID = 17;
    static final int WOODED_HILLS_ID = 18;
    static final int TAIGA_HILLS_ID = 19;
    static final int MOUNTAIN_EDGE_ID = 20;
    static final int JUNGLE_ID = 21;
    static final int JUNGLE_HILLS_ID = 22;
    static final int JUNGLE_EDGE_ID = 23;
    static final int DEEP_OCEAN_ID = 24;
    static final int STONE_SHORE_ID = 25;
    static final int SNOWY_BEACH_ID = 26;
    static final int BIRCH_FOREST_ID = 27;
    static final int BIRCH_FOREST_HILLS_ID = 28;
    static final int DARK_FOREST_ID = 29;
    static final int SNOWY_TAIGA_ID = 30;
    static final int SNOWY_TAIGA_HILLS_ID = 31;
    static final int GIANT_TREE_TAIGA_ID = 32;
    static final int GIANT_TREE_TAIGA_HILLS_ID = 33;
    static final int WOODED_MOUNTAINS_ID = 34;
    static final int SAVANNA_ID = 35;
    static final int SAVANNA_PLATEAU_ID = 36;
    static final int BADLANDS_ID = 37;
    static final int WOODED_BADLANDS_PLATEAU_ID = 38;
    static final int BADLANDS_PLATEAU_ID = 39;
    static final int WARM_OCEAN_ID = 44;
    static final int LUKEWARM_OCEAN_ID = 45;
    static final int COLD_OCEAN_ID = 46;
    static final int DEEP_WARM_OCEAN_ID = 47;
    static final int DEEP_LUKEWARM_OCEAN_ID = 48;
    static final int DEEP_COLD_OCEAN_ID = 49;
    static final int DEEP_FROZEN_OCEAN_ID = 50;
    static final int SUNFLOWER_PLAINS_ID = 129;
    static final int ERODED_BADLANDS_ID = 165;
    static final int MODIFIED_WOODED_BADLANDS_PLATEAU_ID = 166;
    static final int MODIFIED_BADLANDS_PLATEAU_ID = 167;
    static final int BAMBOO_JUNGLE_ID = 168;
    static final int BAMBOO_JUNGLE_HILLS_ID = 169;

    static final Set<Integer> SPAWN_BIOMES = new HashSet<>(Arrays.asList(
        FOREST_ID, PLAINS_ID, TAIGA_ID, TAIGA_HILLS_ID, WOODED_HILLS_ID, JUNGLE_ID, JUNGLE_HILLS_ID
    ));
    static final Set<Integer> VILLAGE_BIOMES = new HashSet<>(Arrays.asList(
        PLAINS_ID, DESERT_ID, SAVANNA_ID, SNOWY_TUNDRA_ID, TAIGA_ID
    ));
    static final Set<Integer> OUTPOST_BIOMES = VILLAGE_BIOMES;
    static final Set<Integer> MONUMENT_BIOMES = new HashSet<>(Arrays.asList(
        DEEP_OCEAN_ID, DEEP_WARM_OCEAN_ID, DEEP_LUKEWARM_OCEAN_ID, DEEP_COLD_OCEAN_ID, DEEP_FROZEN_OCEAN_ID
    ));
    static final Set<Integer> IGLOO_BIOMES = new HashSet<>(Arrays.asList(
        SNOWY_TUNDRA_ID, SNOWY_TAIGA_ID
    ));
    static final Set<Integer> DESERT_PYRAMID_BIOMES = new HashSet<>(Arrays.asList(
        DESERT_ID, DESERT_HILLS_ID
    ));
    static final Set<Integer> BEACH_BIOMES = new HashSet<>(Arrays.asList(
        BEACH_ID, SNOWY_BEACH_ID
    ));
    static final Set<Integer> OCEAN_BIOMES = new HashSet<>(Arrays.asList(
        OCEAN_ID, FROZEN_OCEAN_ID, DEEP_OCEAN_ID, WARM_OCEAN_ID, LUKEWARM_OCEAN_ID,
        COLD_OCEAN_ID, DEEP_WARM_OCEAN_ID, DEEP_LUKEWARM_OCEAN_ID, DEEP_COLD_OCEAN_ID, DEEP_FROZEN_OCEAN_ID
    ));

    // =========================================================================
    // Exact 1.16.1 ChunkRandom, SeedMixer, MathHelper, PerlinNoiseSampler
    // =========================================================================

    static final class McChunkRandom extends Random {
        McChunkRandom() { super(); }
        McChunkRandom(long seed) { super(seed); }

        long setTerrainSeed(int chunkX, int chunkZ) {
            long l = chunkX * 341873128712L + chunkZ * 132897987541L;
            this.setSeed(l);
            return l;
        }

        long setPopulationSeed(long worldSeed, int blockX, int blockZ) {
            this.setSeed(worldSeed);
            long m = this.nextLong() | 1L;
            long n = this.nextLong() | 1L;
            long o = blockX * m + blockZ * n ^ worldSeed;
            this.setSeed(o);
            return o;
        }

        long setDecoratorSeed(long populationSeed, int index, int step) {
            long m = populationSeed + index + 10000 * step;
            this.setSeed(m);
            return m;
        }

        long setCarverSeed(long worldSeed, int chunkX, int chunkZ) {
            this.setSeed(worldSeed);
            long m = this.nextLong();
            long n = this.nextLong();
            long o = chunkX * m ^ chunkZ * n ^ worldSeed;
            this.setSeed(o);
            return o;
        }

        long setRegionSeed(long worldSeed, int regionX, int regionZ, int salt) {
            long m = regionX * 341873128712L + regionZ * 132897987541L + worldSeed + salt;
            this.setSeed(m);
            return m;
        }

        static Random getSlimeRandom(int chunkX, int chunkZ, long worldSeed, long scrambler) {
            return new Random(
                worldSeed
                    + chunkX * chunkX * 4987142
                    + chunkX * 5947611
                    + chunkZ * chunkZ * 4392871L
                    + chunkZ * 389711
                    ^ scrambler
            );
        }
    }

    static long mixSeed(long seed, long salt) {
        seed *= seed * 6364136223846793005L + 1442695040888963407L;
        return seed + salt;
    }

    static long addSalt(long seed, long salt) {
        long n = salt;
        n = mixSeed(n, salt);
        n = mixSeed(n, salt);
        n = mixSeed(n, salt);
        long o = seed;
        o = mixSeed(o, n);
        o = mixSeed(o, n);
        return mixSeed(o, n);
    }

    static int floor(double d) {
        int i = (int) d;
        return d < i ? i - 1 : i;
    }

    static double perlinFade(double d) {
        return d * d * d * (d * (d * 6.0 - 15.0) + 10.0);
    }

    static double lerp(double delta, double start, double end) {
        return start + delta * (end - start);
    }

    static double lerp2(double dx, double dy, double v00, double v10, double v01, double v11) {
        return lerp(dy, lerp(dx, v00, v10), lerp(dx, v01, v11));
    }

    static double lerp3(double dx, double dy, double dz,
                        double v000, double v100, double v010, double v110,
                        double v001, double v101, double v011, double v111) {
        return lerp(dz, lerp2(dx, dy, v000, v100, v010, v110), lerp2(dx, dy, v001, v101, v011, v111));
    }

    static final int[][] SIMPLEX_GRADIENTS = new int[][] {
        {1, 1, 0}, {-1, 1, 0}, {1, -1, 0}, {-1, -1, 0},
        {1, 0, 1}, {-1, 0, 1}, {1, 0, -1}, {-1, 0, -1},
        {0, 1, 1}, {0, -1, 1}, {0, 1, -1}, {0, -1, -1},
        {1, 1, 0}, {0, -1, 1}, {-1, 1, 0}, {0, -1, -1}
    };

    static final class McPerlinNoiseSampler {
        final byte[] permutations;
        final double originX, originY, originZ;

        McPerlinNoiseSampler(Random random) {
            this.originX = random.nextDouble() * 256.0;
            this.originY = random.nextDouble() * 256.0;
            this.originZ = random.nextDouble() * 256.0;
            this.permutations = new byte[256];
            for (int i = 0; i < 256; i++) {
                this.permutations[i] = (byte) i;
            }
            for (int j = 0; j < 256; j++) {
                int k = random.nextInt(256 - j);
                byte b = this.permutations[j];
                this.permutations[j] = this.permutations[j + k];
                this.permutations[j + k] = b;
            }
        }

        private static double grad(int hash, double x, double y, double z) {
            int[] g = SIMPLEX_GRADIENTS[hash & 15];
            return g[0] * x + g[1] * y + g[2] * z;
        }

        private int getGradient(int hash) {
            return this.permutations[hash & 0xFF] & 0xFF;
        }

        double sample(double x, double y, double z, double g, double h) {
            double i = x + this.originX;
            double j = y + this.originY;
            double k = z + this.originZ;
            int l = floor(i);
            int m = floor(j);
            int n = floor(k);
            double o = i - l;
            double p = j - m;
            double q = k - n;
            double r = perlinFade(o);
            double s = perlinFade(p);
            double t = perlinFade(q);
            double v;
            if (g != 0.0) {
                double u = Math.min(h, p);
                v = floor(u / g) * g;
            } else {
                v = 0.0;
            }
            return sample(l, m, n, o, p - v, q, r, s, t);
        }

        double sample(int sx, int sy, int sz, double lx, double ly, double lz, double fx, double fy, double fz) {
            int m = getGradient(sx) + sy;
            int n = getGradient(m) + sz;
            int o = getGradient(m + 1) + sz;
            int p = getGradient(sx + 1) + sy;
            int q = getGradient(p) + sz;
            int r = getGradient(p + 1) + sz;
            double s = grad(getGradient(n), lx, ly, lz);
            double t = grad(getGradient(q), lx - 1.0, ly, lz);
            double u = grad(getGradient(o), lx, ly - 1.0, lz);
            double v = grad(getGradient(r), lx - 1.0, ly - 1.0, lz);
            double w = grad(getGradient(n + 1), lx, ly, lz - 1.0);
            double x = grad(getGradient(q + 1), lx - 1.0, ly, lz - 1.0);
            double y = grad(getGradient(o + 1), lx, ly - 1.0, lz - 1.0);
            double z = grad(getGradient(r + 1), lx - 1.0, ly - 1.0, lz - 1.0);
            return lerp3(fx, fy, fz, s, t, u, v, w, x, y, z);
        }
    }

    // =========================================================================
    // Exact 1.16.1 BiomeLayers Stack (verbatim port from minecraft-1.16.1/src)
    // =========================================================================

    @FunctionalInterface
    interface LayerOperator {
        int apply(int x, int z);
    }

    @FunctionalInterface
    interface LayerSampler {
        int sample(int x, int z);
    }

    @FunctionalInterface
    interface LayerFactory {
        LayerSampler make();
    }

    static final class CachingLayerSampler implements LayerSampler {
        private final LayerOperator op;
        private final Map<Long, Integer> cache;
        private final int capacity;

        CachingLayerSampler(Map<Long, Integer> cache, int capacity, LayerOperator op) {
            this.cache = cache;
            this.capacity = capacity;
            this.op = op;
        }

        @Override
        public int sample(int x, int z) {
            long key = ((long) x & 0xFFFFFFFFL) | (((long) z & 0xFFFFFFFFL) << 32);
            Integer hit = cache.get(key);
            if (hit != null) {
                return hit;
            }
            int val = op.apply(x, z);
            cache.put(key, val);
            if (cache.size() > capacity) {
                var it = cache.keySet().iterator();
                int removeCount = capacity / 16;
                for (int i = 0; i < removeCount && it.hasNext(); i++) {
                    it.next();
                    it.remove();
                }
            }
            return val;
        }

        int getCapacity() { return capacity; }
    }

    static final class CachingLayerContext {
        private final Map<Long, Integer> cache = new LinkedHashMap<>(32, 0.5F, false);
        private final int cacheCapacity;
        private final McPerlinNoiseSampler noiseSampler;
        private final long worldSeed;
        private long localSeed;

        CachingLayerContext(int cacheCapacity, long seed, long salt) {
            this.worldSeed = addSalt(seed, salt);
            this.noiseSampler = new McPerlinNoiseSampler(new Random(seed));
            this.cacheCapacity = cacheCapacity;
        }

        CachingLayerSampler createSampler(LayerOperator op) {
            return new CachingLayerSampler(cache, cacheCapacity, op);
        }

        CachingLayerSampler createSampler(LayerOperator op, CachingLayerSampler p1) {
            return new CachingLayerSampler(cache, Math.min(1024, p1.getCapacity() * 4), op);
        }

        CachingLayerSampler createSampler(LayerOperator op, CachingLayerSampler p1, CachingLayerSampler p2) {
            return new CachingLayerSampler(cache, Math.min(1024, Math.max(p1.getCapacity(), p2.getCapacity()) * 4), op);
        }

        void initSeed(long x, long y) {
            long n = this.worldSeed;
            n = mixSeed(n, x);
            n = mixSeed(n, y);
            n = mixSeed(n, x);
            n = mixSeed(n, y);
            this.localSeed = n;
        }

        int nextInt(int bound) {
            int j = (int) Math.floorMod(this.localSeed >> 24, (long) bound);
            this.localSeed = mixSeed(this.localSeed, this.worldSeed);
            return j;
        }

        int choose(int a, int b) {
            return nextInt(2) == 0 ? a : b;
        }

        int choose(int a, int b, int c, int d) {
            int j = nextInt(4);
            if (j == 0) return a;
            if (j == 1) return b;
            if (j == 2) return c;
            return d;
        }

        McPerlinNoiseSampler getNoiseSampler() {
            return noiseSampler;
        }
    }

    interface InitLayer {
        int sample(CachingLayerContext ctx, int x, int z);
        default LayerFactory create(CachingLayerContext ctx) {
            return () -> ctx.createSampler((x, z) -> {
                ctx.initSeed(x, z);
                return sample(ctx, x, z);
            });
        }
    }

    interface ParentedLayer {
        int transformX(int x);
        int transformZ(int z);
        int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z);
        default LayerFactory create(CachingLayerContext ctx, LayerFactory parent) {
            return () -> {
                CachingLayerSampler p = (CachingLayerSampler) parent.make();
                return ctx.createSampler((x, z) -> {
                    ctx.initSeed(x, z);
                    return sample(ctx, p, x, z);
                }, p);
            };
        }
    }

    interface MergingLayer {
        int transformX(int x);
        int transformZ(int z);
        int sample(CachingLayerContext ctx, LayerSampler s1, LayerSampler s2, int x, int z);
        default LayerFactory create(CachingLayerContext ctx, LayerFactory l1, LayerFactory l2) {
            return () -> {
                CachingLayerSampler p1 = (CachingLayerSampler) l1.make();
                CachingLayerSampler p2 = (CachingLayerSampler) l2.make();
                return ctx.createSampler((x, z) -> {
                    ctx.initSeed(x, z);
                    return sample(ctx, p1, p2, x, z);
                }, p1, p2);
            };
        }
    }

    interface IdentitySamplingLayer extends ParentedLayer {
        @Override default int transformX(int x) { return x; }
        @Override default int transformZ(int z) { return z; }
        int sample(CachingLayerContext ctx, int value);
        @Override default int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            return sample(ctx, parent.sample(transformX(x), transformZ(z)));
        }
    }

    interface SouthEastSamplingLayer extends ParentedLayer {
        @Override default int transformX(int x) { return x - 1; }
        @Override default int transformZ(int z) { return z - 1; }
        int sample(CachingLayerContext ctx, int se);
        @Override default int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            return sample(ctx, parent.sample(transformX(x + 1), transformZ(z + 1)));
        }
    }

    interface CrossSamplingLayer extends ParentedLayer {
        @Override default int transformX(int x) { return x - 1; }
        @Override default int transformZ(int z) { return z - 1; }
        int sample(CachingLayerContext ctx, int n, int e, int s, int w, int center);
        @Override default int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            return sample(
                ctx,
                parent.sample(transformX(x + 1), transformZ(z + 0)),
                parent.sample(transformX(x + 2), transformZ(z + 1)),
                parent.sample(transformX(x + 1), transformZ(z + 2)),
                parent.sample(transformX(x + 0), transformZ(z + 1)),
                parent.sample(transformX(x + 1), transformZ(z + 1))
            );
        }
    }

    interface DiagonalCrossSamplingLayer extends ParentedLayer {
        @Override default int transformX(int x) { return x - 1; }
        @Override default int transformZ(int z) { return z - 1; }
        int sample(CachingLayerContext ctx, int sw, int se, int ne, int nw, int center);
        @Override default int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            return sample(
                ctx,
                parent.sample(transformX(x + 0), transformZ(z + 2)),
                parent.sample(transformX(x + 2), transformZ(z + 2)),
                parent.sample(transformX(x + 2), transformZ(z + 0)),
                parent.sample(transformX(x + 0), transformZ(z + 0)),
                parent.sample(transformX(x + 1), transformZ(z + 1))
            );
        }
    }

    static boolean isOcean(int id) {
        return id == WARM_OCEAN_ID || id == LUKEWARM_OCEAN_ID || id == OCEAN_ID || id == COLD_OCEAN_ID
            || id == FROZEN_OCEAN_ID || id == DEEP_WARM_OCEAN_ID || id == DEEP_LUKEWARM_OCEAN_ID
            || id == DEEP_OCEAN_ID || id == DEEP_COLD_OCEAN_ID || id == DEEP_FROZEN_OCEAN_ID;
    }

    static boolean isShallowOcean(int id) {
        return id == WARM_OCEAN_ID || id == LUKEWARM_OCEAN_ID || id == OCEAN_ID || id == COLD_OCEAN_ID || id == FROZEN_OCEAN_ID;
    }

    static boolean areSimilar(int id1, int id2) {
        if (id1 == id2) {
            return true;
        }
        BiomeInfo b1 = getBiome(id1);
        BiomeInfo b2 = getBiome(id2);
        if (b1 == null || b2 == null) {
            return false;
        }
        if (id1 != WOODED_BADLANDS_PLATEAU_ID && id1 != BADLANDS_PLATEAU_ID) {
            return b1.category != Category.NONE && b2.category != Category.NONE && b1.category == b2.category
                ? true
                : id1 == id2;
        }
        return id2 == WOODED_BADLANDS_PLATEAU_ID || id2 == BADLANDS_PLATEAU_ID;
    }

    static final InitLayer CONTINENT = (ctx, x, y) ->
        (x == 0 && y == 0) ? 1 : (ctx.nextInt(10) == 0 ? 1 : OCEAN_ID);

    static final ParentedLayer SCALE_NORMAL = new ParentedLayer() {
        @Override public int transformX(int x) { return x >> 1; }
        @Override public int transformZ(int z) { return z >> 1; }
        @Override public int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            int k = parent.sample(transformX(x), transformZ(z));
            ctx.initSeed(x >> 1 << 1, z >> 1 << 1);
            int l = x & 1;
            int m = z & 1;
            if (l == 0 && m == 0) return k;
            int n = parent.sample(transformX(x), transformZ(z + 1));
            int o = ctx.choose(k, n);
            if (l == 0 && m == 1) return o;
            int p = parent.sample(transformX(x + 1), transformZ(z));
            int q = ctx.choose(k, p);
            if (l == 1 && m == 0) return q;
            int r = parent.sample(transformX(x + 1), transformZ(z + 1));
            return modeOrRandom(ctx, k, p, n, r);
        }
    };

    static final ParentedLayer SCALE_FUZZY = new ParentedLayer() {
        @Override public int transformX(int x) { return x >> 1; }
        @Override public int transformZ(int z) { return z >> 1; }
        @Override public int sample(CachingLayerContext ctx, LayerSampler parent, int x, int z) {
            int k = parent.sample(transformX(x), transformZ(z));
            ctx.initSeed(x >> 1 << 1, z >> 1 << 1);
            int l = x & 1;
            int m = z & 1;
            if (l == 0 && m == 0) return k;
            int n = parent.sample(transformX(x), transformZ(z + 1));
            int o = ctx.choose(k, n);
            if (l == 0 && m == 1) return o;
            int p = parent.sample(transformX(x + 1), transformZ(z));
            int q = ctx.choose(k, p);
            if (l == 1 && m == 0) return q;
            int r = parent.sample(transformX(x + 1), transformZ(z + 1));
            return ctx.choose(k, p, n, r);
        }
    };

    static int modeOrRandom(CachingLayerContext ctx, int i, int j, int k, int l) {
        if (j == k && k == l) return j;
        if (i == j && i == k) return i;
        if (i == j && i == l) return i;
        if (i == k && i == l) return i;
        if (i == j && k != l) return i;
        if (i == k && j != l) return i;
        if (i == l && j != k) return i;
        if (j == k && i != l) return j;
        if (j == l && i != k) return j;
        return (k == l && i != j) ? k : ctx.choose(i, j, k, l);
    }

    static final DiagonalCrossSamplingLayer INCREASE_EDGE_CURVATURE = (ctx, sw, se, ne, nw, center) -> {
        if (!isShallowOcean(center) || (isShallowOcean(nw) && isShallowOcean(ne) && isShallowOcean(sw) && isShallowOcean(se))) {
            if (!isShallowOcean(center)
                && (isShallowOcean(nw) || isShallowOcean(sw) || isShallowOcean(ne) || isShallowOcean(se))
                && ctx.nextInt(5) == 0) {
                if (isShallowOcean(nw)) return center == 4 ? 4 : nw;
                if (isShallowOcean(sw)) return center == 4 ? 4 : sw;
                if (isShallowOcean(ne)) return center == 4 ? 4 : ne;
                if (isShallowOcean(se)) return center == 4 ? 4 : se;
            }
            return center;
        } else {
            int n = 1;
            int o = 1;
            if (!isShallowOcean(nw) && ctx.nextInt(n++) == 0) o = nw;
            if (!isShallowOcean(ne) && ctx.nextInt(n++) == 0) o = ne;
            if (!isShallowOcean(sw) && ctx.nextInt(n++) == 0) o = sw;
            if (!isShallowOcean(se) && ctx.nextInt(n++) == 0) o = se;
            if (ctx.nextInt(3) == 0) return o;
            return o == 4 ? 4 : center;
        }
    };

    static final CrossSamplingLayer ADD_ISLAND = (ctx, n, e, s, w, center) ->
        (isShallowOcean(center) && isShallowOcean(n) && isShallowOcean(e) && isShallowOcean(w) && isShallowOcean(s) && ctx.nextInt(2) == 0)
            ? 1 : center;

    static final InitLayer OCEAN_TEMPERATURE = (ctx, x, y) -> {
        double d = ctx.getNoiseSampler().sample(x / 8.0, y / 8.0, 0.0, 0.0, 0.0);
        if (d > 0.4) return WARM_OCEAN_ID;
        if (d > 0.2) return LUKEWARM_OCEAN_ID;
        if (d < -0.4) return FROZEN_OCEAN_ID;
        return d < -0.2 ? COLD_OCEAN_ID : OCEAN_ID;
    };

    static final SouthEastSamplingLayer ADD_COLD_CLIMATES = (ctx, se) -> {
        if (isShallowOcean(se)) return se;
        int j = ctx.nextInt(6);
        if (j == 0) return 4;
        return j == 1 ? 3 : 1;
    };

    static final CrossSamplingLayer ADD_TEMPERATE_BIOMES = (ctx, n, e, s, w, center) ->
        (center != 1 || (n != 3 && e != 3 && w != 3 && s != 3 && n != 4 && e != 4 && w != 4 && s != 4)) ? center : 2;

    static final CrossSamplingLayer ADD_COOL_BIOMES = (ctx, n, e, s, w, center) ->
        (center != 4 || (n != 1 && e != 1 && w != 1 && s != 1 && n != 2 && e != 2 && w != 2 && s != 2)) ? center : 3;

    static final IdentitySamplingLayer ADD_SPECIAL_BIOMES = (ctx, value) -> {
        if (!isShallowOcean(value) && ctx.nextInt(13) == 0) {
            value |= (1 + ctx.nextInt(15)) << 8 & 3840;
        }
        return value;
    };

    static final DiagonalCrossSamplingLayer ADD_MUSHROOM_ISLAND = (ctx, sw, se, ne, nw, center) ->
        (isShallowOcean(center) && isShallowOcean(nw) && isShallowOcean(sw) && isShallowOcean(ne) && isShallowOcean(se) && ctx.nextInt(100) == 0)
            ? MUSHROOM_FIELDS_ID : center;

    static final CrossSamplingLayer ADD_DEEP_OCEAN = (ctx, n, e, s, w, center) -> {
        if (isShallowOcean(center)) {
            int nx = 0;
            if (isShallowOcean(n)) nx++;
            if (isShallowOcean(e)) nx++;
            if (isShallowOcean(w)) nx++;
            if (isShallowOcean(s)) nx++;
            if (nx > 3) {
                if (center == WARM_OCEAN_ID) return DEEP_WARM_OCEAN_ID;
                if (center == LUKEWARM_OCEAN_ID) return DEEP_LUKEWARM_OCEAN_ID;
                if (center == OCEAN_ID) return DEEP_OCEAN_ID;
                if (center == COLD_OCEAN_ID) return DEEP_COLD_OCEAN_ID;
                if (center == FROZEN_OCEAN_ID) return DEEP_FROZEN_OCEAN_ID;
                return DEEP_OCEAN_ID;
            }
        }
        return center;
    };

    static final IdentitySamplingLayer SIMPLE_LAND_NOISE = (ctx, value) ->
        isShallowOcean(value) ? value : ctx.nextInt(299999) + 2;

    static final int[] DRY_BIOMES = {DESERT_ID, DESERT_ID, DESERT_ID, SAVANNA_ID, SAVANNA_ID, PLAINS_ID};
    static final int[] TEMPERATE_BIOMES = {FOREST_ID, DARK_FOREST_ID, MOUNTAINS_ID, PLAINS_ID, BIRCH_FOREST_ID, SWAMP_ID};
    static final int[] COOL_BIOMES = {FOREST_ID, MOUNTAINS_ID, TAIGA_ID, PLAINS_ID};
    static final int[] SNOWY_BIOMES = {SNOWY_TUNDRA_ID, SNOWY_TUNDRA_ID, SNOWY_TUNDRA_ID, SNOWY_TAIGA_ID};

    static final IdentitySamplingLayer SET_BASE_BIOMES_NEW = (ctx, value) -> {
        int j = (value & 3840) >> 8;
        value &= -3841;
        if (!isOcean(value) && value != MUSHROOM_FIELDS_ID) {
            switch (value) {
                case 1:
                    if (j > 0) return ctx.nextInt(3) == 0 ? BADLANDS_PLATEAU_ID : WOODED_BADLANDS_PLATEAU_ID;
                    return DRY_BIOMES[ctx.nextInt(DRY_BIOMES.length)];
                case 2:
                    if (j > 0) return JUNGLE_ID;
                    return TEMPERATE_BIOMES[ctx.nextInt(TEMPERATE_BIOMES.length)];
                case 3:
                    if (j > 0) return GIANT_TREE_TAIGA_ID;
                    return COOL_BIOMES[ctx.nextInt(COOL_BIOMES.length)];
                case 4:
                    return SNOWY_BIOMES[ctx.nextInt(SNOWY_BIOMES.length)];
                default:
                    return MUSHROOM_FIELDS_ID;
            }
        }
        return value;
    };

    static final SouthEastSamplingLayer ADD_BAMBOO_JUNGLE = (ctx, se) ->
        (ctx.nextInt(10) == 0 && se == JUNGLE_ID) ? BAMBOO_JUNGLE_ID : se;

    static boolean easeHelperTempCompat(int i, int j) {
        if (areSimilar(i, j)) return true;
        BiomeInfo b1 = getBiome(i);
        BiomeInfo b2 = getBiome(j);
        if (b1 != null && b2 != null) {
            TemperatureGroup t1 = b1.getTemperatureGroup();
            TemperatureGroup t2 = b2.getTemperatureGroup();
            return t1 == t2 || t1 == TemperatureGroup.MEDIUM || t2 == TemperatureGroup.MEDIUM;
        }
        return false;
    }

    static boolean easeMethod15841(int[] out, int i, int j, int k, int l, int m, int n, int o) {
        if (!areSimilar(m, n)) return false;
        if (easeHelperTempCompat(i, n) && easeHelperTempCompat(j, n) && easeHelperTempCompat(l, n) && easeHelperTempCompat(k, n)) {
            out[0] = m;
        } else {
            out[0] = o;
        }
        return true;
    }

    static boolean easeMethod15840(int[] out, int i, int j, int k, int l, int m, int n, int o) {
        if (m != n) return false;
        if (areSimilar(i, n) && areSimilar(j, n) && areSimilar(l, n) && areSimilar(k, n)) {
            out[0] = m;
        } else {
            out[0] = o;
        }
        return true;
    }

    static final CrossSamplingLayer EASE_BIOME_EDGE = (ctx, n, e, s, w, center) -> {
        int[] out = new int[1];
        if (easeMethod15841(out, n, e, s, w, center, MOUNTAINS_ID, MOUNTAIN_EDGE_ID)
            || easeMethod15840(out, n, e, s, w, center, WOODED_BADLANDS_PLATEAU_ID, BADLANDS_ID)
            || easeMethod15840(out, n, e, s, w, center, BADLANDS_PLATEAU_ID, BADLANDS_ID)
            || easeMethod15840(out, n, e, s, w, center, GIANT_TREE_TAIGA_ID, TAIGA_ID)) {
            return out[0];
        }
        if (center == DESERT_ID && (n == SNOWY_TUNDRA_ID || e == SNOWY_TUNDRA_ID || w == SNOWY_TUNDRA_ID || s == SNOWY_TUNDRA_ID)) {
            return WOODED_MOUNTAINS_ID;
        }
        if (center == SWAMP_ID) {
            if (n == DESERT_ID || e == DESERT_ID || w == DESERT_ID || s == DESERT_ID
                || n == SNOWY_TAIGA_ID || e == SNOWY_TAIGA_ID || w == SNOWY_TAIGA_ID || s == SNOWY_TAIGA_ID
                || n == SNOWY_TUNDRA_ID || e == SNOWY_TUNDRA_ID || w == SNOWY_TUNDRA_ID || s == SNOWY_TUNDRA_ID) {
                return PLAINS_ID;
            }
            if (n == JUNGLE_ID || s == JUNGLE_ID || e == JUNGLE_ID || w == JUNGLE_ID
                || n == BAMBOO_JUNGLE_ID || s == BAMBOO_JUNGLE_ID || e == BAMBOO_JUNGLE_ID || w == BAMBOO_JUNGLE_ID) {
                return JUNGLE_EDGE_ID;
            }
        }
        return center;
    };

    static final MergingLayer ADD_HILLS = new MergingLayer() {
        @Override public int transformX(int x) { return x - 1; }
        @Override public int transformZ(int z) { return z - 1; }
        @Override public int sample(CachingLayerContext ctx, LayerSampler s1, LayerSampler s2, int x, int z) {
            int k = s1.sample(transformX(x + 1), transformZ(z + 1));
            int l = s2.sample(transformX(x + 1), transformZ(z + 1));
            int m = (l - 2) % 29;
            if (!isShallowOcean(k) && l >= 2 && m == 1) {
                BiomeInfo b = getBiome(k);
                if (b == null || !b.hasParent()) {
                    int mod = (k >= 0 && k < MODIFIED_BIOME_ID.length) ? MODIFIED_BIOME_ID[k] : -1;
                    return mod < 0 ? k : mod;
                }
            }
            if (ctx.nextInt(3) == 0 || m == 0) {
                int n = k;
                if (k == DESERT_ID) n = DESERT_HILLS_ID;
                else if (k == FOREST_ID) n = WOODED_HILLS_ID;
                else if (k == BIRCH_FOREST_ID) n = BIRCH_FOREST_HILLS_ID;
                else if (k == DARK_FOREST_ID) n = PLAINS_ID;
                else if (k == TAIGA_ID) n = TAIGA_HILLS_ID;
                else if (k == GIANT_TREE_TAIGA_ID) n = GIANT_TREE_TAIGA_HILLS_ID;
                else if (k == SNOWY_TAIGA_ID) n = SNOWY_TAIGA_HILLS_ID;
                else if (k == PLAINS_ID) n = ctx.nextInt(3) == 0 ? WOODED_HILLS_ID : FOREST_ID;
                else if (k == SNOWY_TUNDRA_ID) n = SNOWY_MOUNTAINS_ID;
                else if (k == JUNGLE_ID) n = JUNGLE_HILLS_ID;
                else if (k == BAMBOO_JUNGLE_ID) n = BAMBOO_JUNGLE_HILLS_ID;
                else if (k == OCEAN_ID) n = DEEP_OCEAN_ID;
                else if (k == LUKEWARM_OCEAN_ID) n = DEEP_LUKEWARM_OCEAN_ID;
                else if (k == COLD_OCEAN_ID) n = DEEP_COLD_OCEAN_ID;
                else if (k == FROZEN_OCEAN_ID) n = DEEP_FROZEN_OCEAN_ID;
                else if (k == MOUNTAINS_ID) n = WOODED_MOUNTAINS_ID;
                else if (k == SAVANNA_ID) n = SAVANNA_PLATEAU_ID;
                else if (areSimilar(k, WOODED_BADLANDS_PLATEAU_ID)) n = BADLANDS_ID;
                else if ((k == DEEP_OCEAN_ID || k == DEEP_LUKEWARM_OCEAN_ID || k == DEEP_COLD_OCEAN_ID || k == DEEP_FROZEN_OCEAN_ID)
                    && ctx.nextInt(3) == 0) {
                    n = ctx.nextInt(2) == 0 ? PLAINS_ID : FOREST_ID;
                }

                if (m == 0 && n != k) {
                    int mod = (n >= 0 && n < MODIFIED_BIOME_ID.length) ? MODIFIED_BIOME_ID[n] : -1;
                    n = mod < 0 ? k : mod;
                }

                if (n != k) {
                    int o = 0;
                    if (areSimilar(s1.sample(transformX(x + 1), transformZ(z + 0)), k)) o++;
                    if (areSimilar(s1.sample(transformX(x + 2), transformZ(z + 1)), k)) o++;
                    if (areSimilar(s1.sample(transformX(x + 0), transformZ(z + 1)), k)) o++;
                    if (areSimilar(s1.sample(transformX(x + 1), transformZ(z + 2)), k)) o++;
                    if (o >= 3) return n;
                }
            }
            return k;
        }
    };

    static int isValidForRiver(int v) {
        return v >= 2 ? 2 + (v & 1) : v;
    }

    static final CrossSamplingLayer NOISE_TO_RIVER = (ctx, n, e, s, w, center) -> {
        int nx = isValidForRiver(center);
        return (nx == isValidForRiver(w) && nx == isValidForRiver(n) && nx == isValidForRiver(e) && nx == isValidForRiver(s))
            ? -1 : RIVER_ID;
    };

    static final CrossSamplingLayer SMOOTHEN_SHORELINE = (ctx, n, e, s, w, center) -> {
        boolean bl = e == w;
        boolean bl2 = n == s;
        if (bl == bl2) {
            return bl ? (ctx.nextInt(2) == 0 ? w : n) : center;
        }
        return bl ? w : n;
    };

    static final SouthEastSamplingLayer ADD_SUNFLOWER_PLAINS = (ctx, se) ->
        (ctx.nextInt(57) == 0 && se == PLAINS_ID) ? SUNFLOWER_PLAINS_ID : se;

    static boolean isWooded(int id) {
        BiomeInfo b = getBiome(id);
        if (b != null && b.category == Category.JUNGLE) return true;
        return id == JUNGLE_EDGE_ID || id == JUNGLE_ID || id == JUNGLE_HILLS_ID
            || id == FOREST_ID || id == TAIGA_ID || isOcean(id);
    }

    static boolean isBadlands(int id) {
        return id == BADLANDS_ID || id == WOODED_BADLANDS_PLATEAU_ID || id == BADLANDS_PLATEAU_ID
            || id == ERODED_BADLANDS_ID || id == MODIFIED_WOODED_BADLANDS_PLATEAU_ID || id == MODIFIED_BADLANDS_PLATEAU_ID;
    }

    static final CrossSamplingLayer ADD_EDGE_BIOMES = (ctx, n, e, s, w, center) -> {
        BiomeInfo lv = getBiome(center);
        if (center == MUSHROOM_FIELDS_ID) {
            if (isShallowOcean(n) || isShallowOcean(e) || isShallowOcean(s) || isShallowOcean(w)) {
                return MUSHROOM_FIELD_SHORE_ID;
            }
        } else if (lv != null && lv.category == Category.JUNGLE) {
            if (!isWooded(n) || !isWooded(e) || !isWooded(s) || !isWooded(w)) {
                return JUNGLE_EDGE_ID;
            }
            if (isOcean(n) || isOcean(e) || isOcean(s) || isOcean(w)) {
                return BEACH_ID;
            }
        } else if (center != MOUNTAINS_ID && center != WOODED_MOUNTAINS_ID && center != MOUNTAIN_EDGE_ID) {
            if (lv != null && lv.precipitation == Precipitation.SNOW) {
                if (!isOcean(center) && (isOcean(n) || isOcean(e) || isOcean(s) || isOcean(w))) {
                    return SNOWY_BEACH_ID;
                }
            } else if (center != BADLANDS_ID && center != WOODED_BADLANDS_PLATEAU_ID) {
                if (!isOcean(center) && center != RIVER_ID && center != SWAMP_ID
                    && (isOcean(n) || isOcean(e) || isOcean(s) || isOcean(w))) {
                    return BEACH_ID;
                }
            } else if (!isOcean(n) && !isOcean(e) && !isOcean(s) && !isOcean(w)
                && (!isBadlands(n) || !isBadlands(e) || !isBadlands(s) || !isBadlands(w))) {
                return DESERT_ID;
            }
        } else if (!isOcean(center) && (isOcean(n) || isOcean(e) || isOcean(s) || isOcean(w))) {
            return STONE_SHORE_ID;
        }
        return center;
    };

    static final MergingLayer ADD_RIVERS = new MergingLayer() {
        @Override public int transformX(int x) { return x; }
        @Override public int transformZ(int z) { return z; }
        @Override public int sample(CachingLayerContext ctx, LayerSampler s1, LayerSampler s2, int x, int z) {
            int k = s1.sample(transformX(x), transformZ(z));
            int l = s2.sample(transformX(x), transformZ(z));
            if (isOcean(k)) return k;
            if (l == RIVER_ID) {
                if (k == SNOWY_TUNDRA_ID) return FROZEN_RIVER_ID;
                return (k != MUSHROOM_FIELDS_ID && k != MUSHROOM_FIELD_SHORE_ID) ? (l & 0xFF) : MUSHROOM_FIELD_SHORE_ID;
            }
            return k;
        }
    };

    static final MergingLayer APPLY_OCEAN_TEMP = new MergingLayer() {
        @Override public int transformX(int x) { return x; }
        @Override public int transformZ(int z) { return z; }
        @Override public int sample(CachingLayerContext ctx, LayerSampler s1, LayerSampler s2, int x, int z) {
            int k = s1.sample(transformX(x), transformZ(z));
            int l = s2.sample(transformX(x), transformZ(z));
            if (!isOcean(k)) return k;
            for (int o = -8; o <= 8; o += 4) {
                for (int p = -8; p <= 8; p += 4) {
                    int q = s1.sample(transformX(x + o), transformZ(z + p));
                    if (!isOcean(q)) {
                        if (l == WARM_OCEAN_ID) return LUKEWARM_OCEAN_ID;
                        if (l == FROZEN_OCEAN_ID) return COLD_OCEAN_ID;
                    }
                }
            }
            if (k == DEEP_OCEAN_ID) {
                if (l == LUKEWARM_OCEAN_ID) return DEEP_LUKEWARM_OCEAN_ID;
                if (l == OCEAN_ID) return DEEP_OCEAN_ID;
                if (l == COLD_OCEAN_ID) return DEEP_COLD_OCEAN_ID;
                if (l == FROZEN_OCEAN_ID) return DEEP_FROZEN_OCEAN_ID;
            }
            return l;
        }
    };

    static LayerFactory stack(long baseSalt, ParentedLayer layer, LayerFactory parent, int count,
                              LongFunction<CachingLayerContext> ctxProvider) {
        LayerFactory lv = parent;
        for (int j = 0; j < count; j++) {
            lv = layer.create(ctxProvider.apply(baseSalt + j), lv);
        }
        return lv;
    }

    static LayerSampler buildBiomeSampler(long seed) {
        final int biomeSize = 4;
        final int riverSize = 4;
        LongFunction<CachingLayerContext> ctx = salt -> new CachingLayerContext(25, seed, salt);

        LayerFactory lv = CONTINENT.create(ctx.apply(1L));
        lv = SCALE_FUZZY.create(ctx.apply(2000L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(1L), lv);
        lv = SCALE_NORMAL.create(ctx.apply(2001L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(2L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(50L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(70L), lv);
        lv = ADD_ISLAND.create(ctx.apply(2L), lv);

        LayerFactory lv2 = OCEAN_TEMPERATURE.create(ctx.apply(2L));
        lv2 = stack(2001L, SCALE_NORMAL, lv2, 6, ctx);

        lv = ADD_COLD_CLIMATES.create(ctx.apply(2L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(3L), lv);
        lv = ADD_TEMPERATE_BIOMES.create(ctx.apply(2L), lv);
        lv = ADD_COOL_BIOMES.create(ctx.apply(2L), lv);
        lv = ADD_SPECIAL_BIOMES.create(ctx.apply(3L), lv);
        lv = SCALE_NORMAL.create(ctx.apply(2002L), lv);
        lv = SCALE_NORMAL.create(ctx.apply(2003L), lv);
        lv = INCREASE_EDGE_CURVATURE.create(ctx.apply(4L), lv);
        lv = ADD_MUSHROOM_ISLAND.create(ctx.apply(5L), lv);
        lv = ADD_DEEP_OCEAN.create(ctx.apply(4L), lv);
        lv = stack(1000L, SCALE_NORMAL, lv, 0, ctx);

        LayerFactory lv3 = lv;
        lv3 = stack(1000L, SCALE_NORMAL, lv3, 0, ctx);
        lv3 = SIMPLE_LAND_NOISE.create(ctx.apply(100L), lv3);

        LayerFactory lv4 = lv;
        lv4 = SET_BASE_BIOMES_NEW.create(ctx.apply(200L), lv4);
        lv4 = ADD_BAMBOO_JUNGLE.create(ctx.apply(1001L), lv4);
        lv4 = stack(1000L, SCALE_NORMAL, lv4, 2, ctx);
        lv4 = EASE_BIOME_EDGE.create(ctx.apply(1000L), lv4);

        LayerFactory lv5 = lv3;
        lv5 = stack(1000L, SCALE_NORMAL, lv5, 2, ctx);
        lv4 = ADD_HILLS.create(ctx.apply(1000L), lv4, lv5);

        lv3 = stack(1000L, SCALE_NORMAL, lv3, 2, ctx);
        lv3 = stack(1000L, SCALE_NORMAL, lv3, riverSize, ctx);
        lv3 = NOISE_TO_RIVER.create(ctx.apply(1L), lv3);
        lv3 = SMOOTHEN_SHORELINE.create(ctx.apply(1000L), lv3);

        lv4 = ADD_SUNFLOWER_PLAINS.create(ctx.apply(1001L), lv4);
        for (int k = 0; k < biomeSize; k++) {
            lv4 = SCALE_NORMAL.create(ctx.apply(1000 + k), lv4);
            if (k == 0) {
                lv4 = INCREASE_EDGE_CURVATURE.create(ctx.apply(3L), lv4);
            }
            if (k == 1 || biomeSize == 1) {
                lv4 = ADD_EDGE_BIOMES.create(ctx.apply(1000L), lv4);
            }
        }
        lv4 = SMOOTHEN_SHORELINE.create(ctx.apply(1000L), lv4);
        lv4 = ADD_RIVERS.create(ctx.apply(100L), lv4, lv3);
        LayerFactory finalLayer = APPLY_OCEAN_TEMP.create(ctx.apply(100L), lv4, lv2);
        return finalLayer.make();
    }

    // =========================================================================
    // Spawn & Structure Placement (exact 1.16.1 formulas)
    // =========================================================================

    static final class SpawnResult {
        boolean found;
        int x, z;
        int chunkX, chunkZ;
        int biomeId;
        int validCount;
    }

    static SpawnResult locateSpawn(LayerSampler biomes, long seed) {
        Random random = new Random(seed);
        int n = 0 >> 2;
        int o = 0 >> 2;
        int p = 256 >> 2; // 64
        int r = 0;
        boolean found = false;
        int bestX = 0, bestZ = 0, bestBiome = -1;

        for (int u = -p; u <= p; u++) {       // Z outer
            for (int v = -p; v <= p; v++) {   // X inner
                int bx = n + v;
                int bz = o + u;
                int id = biomes.sample(bx, bz);
                if (SPAWN_BIOMES.contains(id)) {
                    if (!found || random.nextInt(r + 1) == 0) {
                        found = true;
                        bestX = bx << 2;
                        bestZ = bz << 2;
                        bestBiome = id;
                    }
                    r++;
                }
            }
        }

        SpawnResult res = new SpawnResult();
        res.found = found;
        res.x = found ? bestX : 0;
        res.z = found ? bestZ : 0;
        res.chunkX = res.x >> 4;
        res.chunkZ = res.z >> 4;
        res.biomeId = found ? bestBiome : biomes.sample(0, 0);
        res.validCount = r;
        return res;
    }

    static int[] structureStartChunk(long worldSeed, int regionX, int regionZ,
                                     int spacing, int separation, int salt, boolean uniform) {
        McChunkRandom rng = new McChunkRandom();
        rng.setRegionSeed(worldSeed, regionX, regionZ, salt);
        int range = spacing - separation;
        int ox, oz;
        if (uniform) {
            ox = rng.nextInt(range);
            oz = rng.nextInt(range);
        } else {
            ox = (rng.nextInt(range) + rng.nextInt(range)) / 2;
            oz = (rng.nextInt(range) + rng.nextInt(range)) / 2;
        }
        return new int[] {regionX * spacing + ox, regionZ * spacing + oz};
    }

    static Set<Integer> getBiomesInArea2D(LayerSampler biomes, int x, int z, int radius) {
        int m = (x - radius) >> 2;
        int o = (z - radius) >> 2;
        int p = (x + radius) >> 2;
        int r = (z + radius) >> 2;
        Set<Integer> set = new HashSet<>();
        for (int bz = o; bz <= r; bz++) {
            for (int bx = m; bx <= p; bx++) {
                set.add(biomes.sample(bx, bz));
            }
        }
        return set;
    }

    static boolean monumentShouldStartAt(LayerSampler biomes, int cx, int cz) {
        for (int id : getBiomesInArea2D(biomes, cx * 16 + 9, cz * 16 + 9, 16)) {
            if (!MONUMENT_BIOMES.contains(id)) return false;
        }
        for (int id : getBiomesInArea2D(biomes, cx * 16 + 9, cz * 16 + 9, 29)) {
            BiomeInfo b = getBiome(id);
            if (b == null || (b.category != Category.OCEAN && b.category != Category.RIVER)) {
                return false;
            }
        }
        return true;
    }

    static boolean outpostShouldStartAt(long worldSeed, int cx, int cz) {
        int k = cx >> 4;
        int m = cz >> 4;
        McChunkRandom rng = new McChunkRandom();
        rng.setSeed(k ^ m << 4 ^ worldSeed);
        rng.nextInt();
        if (rng.nextInt(5) != 0) return false;
        for (int n = cx - 10; n <= cx + 10; n++) {
            for (int o = cz - 10; o <= cz + 10; o++) {
                int rx = Math.floorDiv(n, 32);
                int rz = Math.floorDiv(o, 32);
                int[] v = structureStartChunk(worldSeed, rx, rz, 32, 8, 10387312, true);
                if (n == v[0] && o == v[1]) return false;
            }
        }
        return true;
    }

    // =========================================================================
    // Direct JAR Cross-Verification (minecraft-1.16.1-client-yarn.jar)
    // =========================================================================

    static final class JarVerifier {
        final boolean available;
        final String status;
        int assertionsPassed = 0;

        private final Class<?> chunkRandomCls;
        private final Method setTerrainSeedM, setPopulationSeedM, setDecoratorSeedM, setCarverSeedM, setRegionSeedM, getSlimeRandomM;
        private final Method mixSeedM;
        private final Constructor<?> perlinCtor;
        private final java.lang.reflect.Field perlinOriginXF, perlinOriginYF, perlinOriginZF, perlinPermF;

        JarVerifier() {
            Class<?> cr = null, sm = null, pn = null;
            Method mT = null, mP = null, mD = null, mC = null, mR = null, mSl = null, mMix = null;
            Constructor<?> cPN = null;
            java.lang.reflect.Field fOX = null, fOY = null, fOZ = null, fPerm = null;
            boolean ok = false;
            String st;
            try {
                cr = Class.forName("net.minecraft.world.gen.ChunkRandom");
                sm = Class.forName("net.minecraft.world.biome.source.SeedMixer");
                pn = Class.forName("net.minecraft.util.math.noise.PerlinNoiseSampler");
                mT = cr.getMethod("setTerrainSeed", int.class, int.class);
                mP = cr.getMethod("setPopulationSeed", long.class, int.class, int.class);
                mD = cr.getMethod("setDecoratorSeed", long.class, int.class, int.class);
                mC = cr.getMethod("setCarverSeed", long.class, int.class, int.class);
                mR = cr.getMethod("setRegionSeed", long.class, int.class, int.class, int.class);
                mSl = cr.getMethod("getSlimeRandom", int.class, int.class, long.class, long.class);
                mMix = sm.getMethod("mixSeed", long.class, long.class);
                cPN = pn.getConstructor(Random.class);
                fOX = pn.getField("originX");
                fOY = pn.getField("originY");
                fOZ = pn.getField("originZ");
                fPerm = pn.getDeclaredField("permutations");
                fPerm.setAccessible(true);
                ok = true;
                st = "direct_jar_verified";
            } catch (Throwable t) {
                st = "jar_not_on_classpath: " + t.getClass().getSimpleName();
            }
            this.available = ok;
            this.status = st;
            this.chunkRandomCls = cr;
            this.setTerrainSeedM = mT;
            this.setPopulationSeedM = mP;
            this.setDecoratorSeedM = mD;
            this.setCarverSeedM = mC;
            this.setRegionSeedM = mR;
            this.getSlimeRandomM = mSl;
            this.mixSeedM = mMix;
            this.perlinCtor = cPN;
            this.perlinOriginXF = fOX;
            this.perlinOriginYF = fOY;
            this.perlinOriginZF = fOZ;
            this.perlinPermF = fPerm;
        }

        void verifyMixSeed(long seed, long salt, long expected) {
            if (!available) return;
            try {
                long actual = (Long) mixSeedM.invoke(null, seed, salt);
                if (actual != expected) {
                    throw new AssertionError("SeedMixer mismatch for (" + seed + "," + salt + "): jar=" + actual + " port=" + expected);
                }
                assertionsPassed++;
            } catch (ReflectiveOperationException e) {
                throw new RuntimeException(e);
            }
        }

        void verifyPerlinState(long seed, McPerlinNoiseSampler port) {
            if (!available) return;
            try {
                Object jp = perlinCtor.newInstance(new Random(seed));
                double jx = (Double) perlinOriginXF.get(jp);
                double jy = (Double) perlinOriginYF.get(jp);
                double jz = (Double) perlinOriginZF.get(jp);
                byte[] jperm = (byte[]) perlinPermF.get(jp);
                assertEq("Perlin.originX", Double.doubleToRawLongBits(jx), Double.doubleToRawLongBits(port.originX));
                assertEq("Perlin.originY", Double.doubleToRawLongBits(jy), Double.doubleToRawLongBits(port.originY));
                assertEq("Perlin.originZ", Double.doubleToRawLongBits(jz), Double.doubleToRawLongBits(port.originZ));
                if (!Arrays.equals(jperm, port.permutations)) {
                    throw new AssertionError("Perlin.permutations mismatch for seed=" + seed);
                }
                assertionsPassed++;
            } catch (ReflectiveOperationException e) {
                throw new RuntimeException(e);
            }
        }

        void verifyChunkRandom(long worldSeed) {
            if (!available) return;
            try {
                Random jr = (Random) chunkRandomCls.getDeclaredConstructor().newInstance();
                McChunkRandom pr = new McChunkRandom();

                long js = (Long) setTerrainSeedM.invoke(jr, 1, -1);
                long ps = pr.setTerrainSeed(1, -1);
                assertEq("setTerrainSeed", js, ps);
                assertEq("setTerrainSeed.nextInt", jr.nextInt(100), pr.nextInt(100));
                assertEq("setTerrainSeed.nextLong", jr.nextLong(), pr.nextLong());

                js = (Long) setRegionSeedM.invoke(jr, worldSeed, -1, 2, 10387313);
                ps = pr.setRegionSeed(worldSeed, -1, 2, 10387313);
                assertEq("setRegionSeed", js, ps);
                assertEq("setRegionSeed.nextInt", jr.nextInt(24), pr.nextInt(24));
                assertEq("setRegionSeed.nextFloat", Float.floatToRawIntBits(jr.nextFloat()), Float.floatToRawIntBits(pr.nextFloat()));

                js = (Long) setPopulationSeedM.invoke(jr, worldSeed, 16, -32);
                ps = pr.setPopulationSeed(worldSeed, 16, -32);
                assertEq("setPopulationSeed", js, ps);
                assertEq("setPopulationSeed.nextLong", jr.nextLong(), pr.nextLong());

                js = (Long) setCarverSeedM.invoke(jr, worldSeed, -3, 5);
                ps = pr.setCarverSeed(worldSeed, -3, 5);
                assertEq("setCarverSeed", js, ps);
                assertEq("setCarverSeed.nextDouble", Double.doubleToRawLongBits(jr.nextDouble()), Double.doubleToRawLongBits(pr.nextDouble()));

                long pop = pr.setPopulationSeed(worldSeed, 16, -32);
                js = (Long) setDecoratorSeedM.invoke(jr, pop, 5, 4);
                ps = pr.setDecoratorSeed(pop, 5, 4);
                assertEq("setDecoratorSeed", js, ps);
                assertEq("setDecoratorSeed.nextInt", jr.nextInt(16), pr.nextInt(16));

                Random jsl = (Random) getSlimeRandomM.invoke(null, 3, -7, worldSeed, 987234911L);
                Random psl = McChunkRandom.getSlimeRandom(3, -7, worldSeed, 987234911L);
                assertEq("getSlimeRandom.nextInt", jsl.nextInt(10), psl.nextInt(10));
            } catch (ReflectiveOperationException e) {
                throw new RuntimeException(e);
            }
        }

        private void assertEq(String label, long jar, long port) {
            if (jar != port) {
                throw new AssertionError(label + " mismatch: jar=" + jar + " port=" + port);
            }
            assertionsPassed++;
        }
    }

    // =========================================================================
    // JSON Writer (zero deps)
    // =========================================================================

    static String q(String s) {
        return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\"";
    }

    static void appendStructureRegion(StringBuilder sb, String indent, String name,
                                      long seed, LayerSampler biomes,
                                      int spawnCx, int spawnCz,
                                      int spacing, int separation, int salt, boolean uniform,
                                      Set<Integer> validBiomes, boolean checkMonument, boolean checkOutpost) {
        int baseRx = Math.floorDiv(spawnCx, spacing);
        int baseRz = Math.floorDiv(spawnCz, spacing);
        sb.append(indent).append(q(name)).append(": {\n");
        sb.append(indent).append("  \"spacing\": ").append(spacing)
          .append(", \"separation\": ").append(separation)
          .append(", \"salt\": ").append(salt)
          .append(", \"uniform\": ").append(uniform).append(",\n");
        sb.append(indent).append("  \"regions\": [\n");
        boolean first = true;
        for (int drz = -1; drz <= 1; drz++) {
            for (int drx = -1; drx <= 1; drx++) {
                int rx = baseRx + drx;
                int rz = baseRz + drz;
                int[] c = structureStartChunk(seed, rx, rz, spacing, separation, salt, uniform);
                int cx = c[0], cz = c[1];
                // ChunkGenerator.java:221 samples (cx << 2) + 2, 0, (cz << 2) + 2
                int biomeId = biomes.sample((cx << 2) + 2, (cz << 2) + 2);
                boolean validBiome = (validBiomes == null) || validBiomes.contains(biomeId);
                boolean canStart = validBiome;
                if (canStart && checkMonument) canStart = monumentShouldStartAt(biomes, cx, cz);
                if (canStart && checkOutpost) canStart = outpostShouldStartAt(seed, cx, cz);
                if (!first) sb.append(",\n");
                first = false;
                sb.append(indent).append("    { \"rx\": ").append(rx)
                  .append(", \"rz\": ").append(rz)
                  .append(", \"cx\": ").append(cx)
                  .append(", \"cz\": ").append(cz)
                  .append(", \"biome_id\": ").append(biomeId)
                  .append(", \"valid_biome\": ").append(validBiome)
                  .append(", \"can_start\": ").append(canStart)
                  .append(" }");
            }
        }
        sb.append("\n").append(indent).append("  ]\n").append(indent).append("}");
    }

    public static void main(String[] args) throws IOException {
        Path outPath = Path.of(args.length > 0 ? args[0] : "oracle_1_16_1.json");
        JarVerifier jar = new JarVerifier();

        // Warm-verify JAR assertions across every seed
        StringBuilder sb = new StringBuilder(1 << 19);
        sb.append("{\n");
        sb.append("  \"mc_version\": \"1.16.1\",\n");
        sb.append("  \"seed_count\": ").append(TEST_SEEDS.length).append(",\n");
        sb.append("  \"provenance\": {\n");
        sb.append("    \"jar_verification_status\": ").append(q(jar.status)).append(",\n");
        sb.append("    \"direct_jar_classes\": [\"net.minecraft.world.gen.ChunkRandom\", \"net.minecraft.world.biome.source.SeedMixer\", \"net.minecraft.util.math.noise.PerlinNoiseSampler (init state: originX/Y/Z + permutations)\"],\n");
        sb.append("    \"verbatim_src_port\": [\"PerlinNoiseSampler.sample + MathHelper (MathHelper.<clinit> needs fastutil)\", \"BiomeLayers stack (build old=false biomeSize=4 riverSize=4)\", \"BiomeSource.locateBiome\", \"BiomeSource.getBiomesInArea\", \"StructureFeature.method_27218\", \"OceanMonumentFeature.shouldStartAt\", \"PillagerOutpostFeature.shouldStartAt\", \"BuriedTreasureFeature.shouldStartAt\"],\n");
        sb.append("    \"source_root\": \"C:\\\\Users\\\\X\\\\Documents\\\\Antigravity\\\\minecraft-1.16.1\\\\src\",\n");
        sb.append("    \"note\": \"BiomeLayers/Registry.BIOME/MathHelper.<clinit> cannot initialize standalone from the obf/yarn JAR without fastutil/guava/DFU/log4j. Every layer class, constant, salt, coordinate transform, and biome table entry was ported line-by-line from minecraft-1.16.1/src; ChunkRandom, SeedMixer, and PerlinNoiseSampler init state are bit-exact cross-checked against minecraft-1.16.1-client-yarn.jar bytecode at generation time.\"\n");
        sb.append("  },\n");
        sb.append("  \"origin_biome_coords\": ").append(Arrays.toString(ORIGIN_BIOME_COORDS)).append(",\n");
        sb.append("  \"spawn_biome_offsets\": ").append(Arrays.toString(SPAWN_BIOME_OFFSETS)).append(",\n");
        sb.append("  \"seeds\": [\n");

        long t0 = System.nanoTime();
        for (int si = 0; si < TEST_SEEDS.length; si++) {
            long seed = TEST_SEEDS[si];
            jar.verifyChunkRandom(seed);

            sb.append("    {\n");
            sb.append("      \"seed\": ").append(seed).append(",\n");

            // 1. java.util.Random sequence
            Random r = new Random(seed);
            int rInt100 = r.nextInt(100);
            int rInt100k = r.nextInt(100000);
            int rInt32 = r.nextInt(32);
            long rLong = r.nextLong();
            float rFloat = r.nextFloat();
            double rDouble = r.nextDouble();
            sb.append("      \"java_random\": {\n");
            sb.append("        \"next_int_100\": ").append(rInt100).append(",\n");
            sb.append("        \"next_int_100000\": ").append(rInt100k).append(",\n");
            sb.append("        \"next_int_32\": ").append(rInt32).append(",\n");
            sb.append("        \"next_long\": ").append(rLong).append(",\n");
            sb.append("        \"next_float\": ").append(Float.toString(rFloat)).append(",\n");
            sb.append("        \"next_float_bits\": ").append(Float.floatToRawIntBits(rFloat)).append(",\n");
            sb.append("        \"next_double\": ").append(Double.toString(rDouble)).append(",\n");
            sb.append("        \"next_double_bits\": ").append(Double.doubleToRawLongBits(rDouble)).append("\n");
            sb.append("      },\n");

            // 2. ChunkRandom checks
            McChunkRandom cr = new McChunkRandom();
            long t0s = cr.setTerrainSeed(0, 0); int t0i = cr.nextInt(100); long t0l = cr.nextLong();
            long t1s = cr.setTerrainSeed(1, -1); int t1i = cr.nextInt(100); long t1l = cr.nextLong();
            long t2s = cr.setTerrainSeed(-5, 7); int t2i = cr.nextInt(100); long t2l = cr.nextLong();

            long reg0s = cr.setRegionSeed(seed, 0, 0, 10387312); int reg0i = cr.nextInt(24); float reg0f = cr.nextFloat();
            long reg1s = cr.setRegionSeed(seed, -1, 2, 10387313); int reg1i = cr.nextInt(27); float reg1f = cr.nextFloat();
            long reg2s = cr.setRegionSeed(seed, 3, -4, 34222645); int reg2i = cr.nextInt(25); float reg2f = cr.nextFloat();
            long reg3s = cr.setRegionSeed(seed, 10, -10, 10387320); int reg3i = cr.nextInt(100); float reg3f = cr.nextFloat();

            long pop0s = cr.setPopulationSeed(seed, 0, 0); long pop0l = cr.nextLong();
            long pop1s = cr.setPopulationSeed(seed, 16, -32); long pop1l = cr.nextLong();
            long pop2s = cr.setPopulationSeed(seed, -128, 256); long pop2l = cr.nextLong();

            long car0s = cr.setCarverSeed(seed, 0, 0); double car0d = cr.nextDouble();
            long car1s = cr.setCarverSeed(seed, -3, 5); double car1d = cr.nextDouble();

            long dec0s = cr.setDecoratorSeed(pop1s, 0, 1); int dec0i = cr.nextInt(16);
            long dec1s = cr.setDecoratorSeed(pop1s, 5, 4); int dec1i = cr.nextInt(16);

            int slime0 = McChunkRandom.getSlimeRandom(0, 0, seed, 987234911L).nextInt(10);
            int slime1 = McChunkRandom.getSlimeRandom(3, -7, seed, 987234911L).nextInt(10);

            sb.append("      \"chunk_random\": {\n");
            sb.append("        \"terrain\": [\n");
            sb.append("          { \"cx\": 0, \"cz\": 0, \"seed\": ").append(t0s).append(", \"next_int_100\": ").append(t0i).append(", \"next_long\": ").append(t0l).append(" },\n");
            sb.append("          { \"cx\": 1, \"cz\": -1, \"seed\": ").append(t1s).append(", \"next_int_100\": ").append(t1i).append(", \"next_long\": ").append(t1l).append(" },\n");
            sb.append("          { \"cx\": -5, \"cz\": 7, \"seed\": ").append(t2s).append(", \"next_int_100\": ").append(t2i).append(", \"next_long\": ").append(t2l).append(" }\n");
            sb.append("        ],\n");
            sb.append("        \"region\": [\n");
            sb.append("          { \"rx\": 0, \"rz\": 0, \"salt\": 10387312, \"seed\": ").append(reg0s).append(", \"bound\": 24, \"next_int\": ").append(reg0i).append(", \"next_float_bits\": ").append(Float.floatToRawIntBits(reg0f)).append(" },\n");
            sb.append("          { \"rx\": -1, \"rz\": 2, \"salt\": 10387313, \"seed\": ").append(reg1s).append(", \"bound\": 27, \"next_int\": ").append(reg1i).append(", \"next_float_bits\": ").append(Float.floatToRawIntBits(reg1f)).append(" },\n");
            sb.append("          { \"rx\": 3, \"rz\": -4, \"salt\": 34222645, \"seed\": ").append(reg2s).append(", \"bound\": 25, \"next_int\": ").append(reg2i).append(", \"next_float_bits\": ").append(Float.floatToRawIntBits(reg2f)).append(" },\n");
            sb.append("          { \"rx\": 10, \"rz\": -10, \"salt\": 10387320, \"seed\": ").append(reg3s).append(", \"bound\": 100, \"next_int\": ").append(reg3i).append(", \"next_float_bits\": ").append(Float.floatToRawIntBits(reg3f)).append(" }\n");
            sb.append("        ],\n");
            sb.append("        \"population\": [\n");
            sb.append("          { \"bx\": 0, \"bz\": 0, \"seed\": ").append(pop0s).append(", \"next_long\": ").append(pop0l).append(" },\n");
            sb.append("          { \"bx\": 16, \"bz\": -32, \"seed\": ").append(pop1s).append(", \"next_long\": ").append(pop1l).append(" },\n");
            sb.append("          { \"bx\": -128, \"bz\": 256, \"seed\": ").append(pop2s).append(", \"next_long\": ").append(pop2l).append(" }\n");
            sb.append("        ],\n");
            sb.append("        \"carver\": [\n");
            sb.append("          { \"cx\": 0, \"cz\": 0, \"seed\": ").append(car0s).append(", \"next_double_bits\": ").append(Double.doubleToRawLongBits(car0d)).append(" },\n");
            sb.append("          { \"cx\": -3, \"cz\": 5, \"seed\": ").append(car1s).append(", \"next_double_bits\": ").append(Double.doubleToRawLongBits(car1d)).append(" }\n");
            sb.append("        ],\n");
            sb.append("        \"decorator\": [\n");
            sb.append("          { \"pop_seed\": ").append(pop1s).append(", \"index\": 0, \"step\": 1, \"seed\": ").append(dec0s).append(", \"next_int_16\": ").append(dec0i).append(" },\n");
            sb.append("          { \"pop_seed\": ").append(pop1s).append(", \"index\": 5, \"step\": 4, \"seed\": ").append(dec1s).append(", \"next_int_16\": ").append(dec1i).append(" }\n");
            sb.append("        ],\n");
            sb.append("        \"slime\": [\n");
            sb.append("          { \"cx\": 0, \"cz\": 0, \"next_int_10\": ").append(slime0).append(" },\n");
            sb.append("          { \"cx\": 3, \"cz\": -7, \"next_int_10\": ").append(slime1).append(" }\n");
            sb.append("        ]\n");
            sb.append("      },\n");

            // 3. SeedMixer & LayerContext checks (cross-verified against JAR bytecode!)
            long mixed = mixSeed(seed, 12345L);
            long salted1 = addSalt(seed, 1L);
            jar.verifyMixSeed(seed, 12345L, mixed);
            jar.verifyMixSeed(seed, salted1, mixSeed(seed, salted1));

            CachingLayerContext lctx = new CachingLayerContext(25, seed, 1L);
            lctx.initSeed(0, 0);
            int lc0_2 = lctx.nextInt(2), lc0_6 = lctx.nextInt(6), lc0_13 = lctx.nextInt(13), lc0_299999 = lctx.nextInt(299999);
            lctx.initSeed(-3, 5);
            int lc1_2 = lctx.nextInt(2), lc1_6 = lctx.nextInt(6), lc1_13 = lctx.nextInt(13), lc1_299999 = lctx.nextInt(299999);

            McPerlinNoiseSampler perlin = new McPerlinNoiseSampler(new Random(seed));
            double p0 = perlin.sample(0.0, 0.0, 0.0, 0.0, 0.0);
            double p1 = perlin.sample(5.0 / 8.0, -7.0 / 8.0, 0.0, 0.0, 0.0);
            double p2 = perlin.sample(-12.0 / 8.0, 19.0 / 8.0, 0.0, 0.0, 0.0);
            jar.verifyPerlinState(seed, perlin);

            sb.append("      \"seed_mixer\": {\n");
            sb.append("        \"mix_12345\": ").append(mixed).append(",\n");
            sb.append("        \"add_salt_1\": ").append(salted1).append(",\n");
            sb.append("        \"layer_ctx_0_0\": [").append(lc0_2).append(", ").append(lc0_6).append(", ").append(lc0_13).append(", ").append(lc0_299999).append("],\n");
            sb.append("        \"layer_ctx_m3_5\": [").append(lc1_2).append(", ").append(lc1_6).append(", ").append(lc1_13).append(", ").append(lc1_299999).append("]\n");
            sb.append("      },\n");

            sb.append("      \"ocean_temp_perlin\": [\n");
            sb.append("        { \"x\": 0, \"z\": 0, \"bits\": ").append(Double.doubleToRawLongBits(p0)).append(" },\n");
            sb.append("        { \"x\": 5, \"z\": -7, \"bits\": ").append(Double.doubleToRawLongBits(p1)).append(" },\n");
            sb.append("        { \"x\": -12, \"z\": 19, \"bits\": ").append(Double.doubleToRawLongBits(p2)).append(" }\n");
            sb.append("      ],\n");

            // 4. Build exact 1.16.1 Overworld BiomeSampler & sample grids
            LayerSampler biomes = buildBiomeSampler(seed);

            sb.append("      \"biomes_origin\": [");
            boolean firstB = true;
            for (int bz : ORIGIN_BIOME_COORDS) {
                for (int bx : ORIGIN_BIOME_COORDS) {
                    if (!firstB) sb.append(", ");
                    firstB = false;
                    sb.append(biomes.sample(bx, bz));
                }
            }
            sb.append("],\n");

            // 5. Exact spawn biome search
            SpawnResult sp = locateSpawn(biomes, seed);
            sb.append("      \"spawn\": {\n");
            sb.append("        \"found\": ").append(sp.found)
              .append(", \"x\": ").append(sp.x)
              .append(", \"z\": ").append(sp.z)
              .append(", \"chunk_x\": ").append(sp.chunkX)
              .append(", \"chunk_z\": ").append(sp.chunkZ)
              .append(", \"center_x\": ").append(sp.chunkX * 16 + 8)
              .append(", \"center_z\": ").append(sp.chunkZ * 16 + 8)
              .append(", \"biome_id\": ").append(sp.biomeId)
              .append(", \"valid_biome_count\": ").append(sp.validCount)
              .append("\n      },\n");

            int spBx = sp.x >> 2;
            int spBz = sp.z >> 2;
            sb.append("      \"biomes_around_spawn\": [");
            firstB = true;
            for (int dz : SPAWN_BIOME_OFFSETS) {
                for (int dx : SPAWN_BIOME_OFFSETS) {
                    if (!firstB) sb.append(", ");
                    firstB = false;
                    sb.append(biomes.sample(spBx + dx, spBz + dz));
                }
            }
            sb.append("],\n");

            // 6. Structure region chunk positions around spawn
            sb.append("      \"structures\": {\n");
            appendStructureRegion(sb, "        ", "village", seed, biomes, sp.chunkX, sp.chunkZ, 32, 8, 10387312, true, VILLAGE_BIOMES, false, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "monument", seed, biomes, sp.chunkX, sp.chunkZ, 32, 5, 10387313, false, MONUMENT_BIOMES, true, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "ruined_portal", seed, biomes, sp.chunkX, sp.chunkZ, 40, 15, 34222645, true, null, false, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "igloo", seed, biomes, sp.chunkX, sp.chunkZ, 32, 8, 14357618, true, IGLOO_BIOMES, false, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "desert_pyramid", seed, biomes, sp.chunkX, sp.chunkZ, 32, 8, 14357617, true, DESERT_PYRAMID_BIOMES, false, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "shipwreck", seed, biomes, sp.chunkX, sp.chunkZ, 24, 4, 165745295, true, combineSets(BEACH_BIOMES, OCEAN_BIOMES), false, false);
            sb.append(",\n");
            appendStructureRegion(sb, "        ", "pillager_outpost", seed, biomes, sp.chunkX, sp.chunkZ, 32, 8, 165745296, true, OUTPOST_BIOMES, false, true);
            sb.append(",\n");

            // Buried Treasure: per-chunk check within [-16..+16] chunks around spawnChunk
            McChunkRandom btRng = new McChunkRandom();
            btRng.setRegionSeed(seed, sp.chunkX, sp.chunkZ, 10387320);
            float spawnBtFloat = btRng.nextFloat();
            sb.append("        \"buried_treasure\": {\n");
            sb.append("          \"salt\": 10387320, \"probability\": 0.01, \"scan_radius_chunks\": 16,\n");
            sb.append("          \"spawn_chunk_float_bits\": ").append(Float.floatToRawIntBits(spawnBtFloat)).append(",\n");
            sb.append("          \"candidates\": [\n");
            boolean firstBt = true;
            for (int dz = -16; dz <= 16; dz++) {
                for (int dx = -16; dx <= 16; dx++) {
                    int cx = sp.chunkX + dx;
                    int cz = sp.chunkZ + dz;
                    btRng.setRegionSeed(seed, cx, cz, 10387320);
                    if (btRng.nextFloat() < 0.01F) {
                        int biomeId = biomes.sample((cx << 2) + 2, (cz << 2) + 2);
                        boolean valid = BEACH_BIOMES.contains(biomeId);
                        if (!firstBt) sb.append(",\n");
                        firstBt = false;
                        sb.append("            { \"cx\": ").append(cx)
                          .append(", \"cz\": ").append(cz)
                          .append(", \"chest_x\": ").append(cx * 16 + 9)
                          .append(", \"chest_z\": ").append(cz * 16 + 9)
                          .append(", \"biome_id\": ").append(biomeId)
                          .append(", \"valid_biome\": ").append(valid)
                          .append(" }");
                    }
                }
            }
            sb.append("\n          ]\n        }\n");
            sb.append("      }\n");
            sb.append("    }").append(si + 1 < TEST_SEEDS.length ? "," : "").append("\n");
        }

        sb.append("  ],\n");
        sb.append("  \"jar_assertions_passed\": ").append(jar.assertionsPassed).append("\n");
        sb.append("}\n");

        Files.createDirectories(outPath.toAbsolutePath().getParent());
        Files.writeString(outPath, sb.toString(), StandardCharsets.UTF_8);

        double ms = (System.nanoTime() - t0) / 1e6;
        System.out.printf("Wrote %s (%d seeds, %.1f ms, jar=%s, jar_assertions_passed=%d)%n",
            outPath.toAbsolutePath(), TEST_SEEDS.length, ms, jar.status, jar.assertionsPassed);
    }

    static Set<Integer> combineSets(Set<Integer> a, Set<Integer> b) {
        Set<Integer> out = new HashSet<>(a);
        out.addAll(b);
        return out;
    }
}
