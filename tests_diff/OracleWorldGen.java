import com.google.common.collect.ImmutableList;
import com.mojang.datafixers.util.Either;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.stream.Collectors;
import net.minecraft.Bootstrap;
import net.minecraft.SharedConstants;
import net.minecraft.datafixer.Schemas;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.resource.DefaultResourcePack;
import net.minecraft.resource.ReloadableResourceManagerImpl;
import net.minecraft.resource.ResourceType;
import net.minecraft.structure.OceanMonumentGenerator;
import net.minecraft.structure.PoolStructurePiece;
import net.minecraft.structure.RuinedPortalStructurePiece;
import net.minecraft.structure.Structure;
import net.minecraft.structure.StructureManager;
import net.minecraft.structure.StructurePiece;
import net.minecraft.structure.StructureStart;
import net.minecraft.structure.pool.SinglePoolElement;
import net.minecraft.structure.pool.StructurePool;
import net.minecraft.structure.pool.StructurePoolElement;
import net.minecraft.util.Identifier;
import net.minecraft.util.math.BlockBox;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.ChunkPos;
import net.minecraft.util.math.Direction;
import net.minecraft.util.registry.Registry;
import net.minecraft.world.Heightmap;
import net.minecraft.world.biome.Biome;
import net.minecraft.world.biome.Biomes;
import net.minecraft.world.biome.source.BiomeSource;
import net.minecraft.world.biome.source.VanillaLayeredBiomeSource;
import net.minecraft.world.gen.ChunkRandom;
import net.minecraft.world.gen.chunk.ChunkGenerator;
import net.minecraft.world.gen.chunk.ChunkGeneratorType;
import net.minecraft.world.gen.chunk.StructureConfig;
import net.minecraft.world.gen.chunk.StructuresConfig;
import net.minecraft.world.gen.chunk.SurfaceChunkGenerator;
import net.minecraft.world.gen.feature.ConfiguredStructureFeature;
import net.minecraft.world.gen.feature.RuinedPortalFeatureConfig;
import net.minecraft.world.gen.feature.StructureFeature;
import net.minecraft.world.level.storage.LevelStorage;

/**
 * Horizon-style REAL Vanilla 1.16.1 Bytecode Ground-Truth Oracle for Worldgen & Structures.
 *
 * Executes actual compiled net.minecraft.* classes from minecraft-1.16.1-client-yarn.jar
 * against real Vanilla data/minecraft/structures/*.nbt resources via DefaultResourcePack:
 *   - SurfaceChunkGenerator (NoiseChunkGenerator) heightmaps (WORLD_SURFACE_WG, OCEAN_FLOOR_WG)
 *   - RuinedPortalFeature + RuinedPortalStructurePiece
 *   - VillageFeature + StructurePoolBasedGenerator + PoolStructurePiece
 *   - OceanMonumentFeature + OceanMonumentGenerator.Base + exact 3 ElderGuardian spawn coords
 *   - IglooFeature, ShipwreckFeature, DesertPyramidFeature, BuriedTreasureFeature
 *
 * Also scans candidate seeds to export:
 *   - top_spawn_near_ruined_portals (top 5 closest to spawn)
 *   - top_spawn_near_villages (top 5 covering Plains, Desert, Taiga, Snowy)
 *
 * Zero Mojang JAR/NBT/class assets are committed; compile & run with JDK 21 against local JARs.
 */
public final class OracleWorldGen {

    // 10 representative seeds spanning classic, 1.16.1 RSG, negative, large 64-bit, and edge patterns.
    static final long[] BASE_SEEDS = new long[] {
        0L,
        1L,
        42L,
        12345L,
        -987654321L,
        1337L,
        20200623L,
        2483313382402348964L,
        -4172144997902289642L,
        8675309L
    };

    // Grid offsets relative to (0, 0) and relative to spawn block position for heightmap sampling.
    static final int[] ORIGIN_HEIGHT_COORDS = new int[] { -64, -32, -16, 0, 16, 32, 64 };
    static final int[] SPAWN_HEIGHT_OFFSETS = new int[] { -16, -8, 0, 8, 16 };

    static List<Biome> spawnBiomes;

    static final class SeedMatch {
        final long seed;
        final int spawnX, spawnZ, spawnCx, spawnCz;
        final String spawnBiome;
        final int cx, cz;
        final double distBlocks;
        final String variant;
        final String biomeName;

        SeedMatch(long seed, int spawnX, int spawnZ, int spawnCx, int spawnCz, String spawnBiome,
                  int cx, int cz, double distBlocks, String variant, String biomeName) {
            this.seed = seed;
            this.spawnX = spawnX;
            this.spawnZ = spawnZ;
            this.spawnCx = spawnCx;
            this.spawnCz = spawnCz;
            this.spawnBiome = spawnBiome;
            this.cx = cx;
            this.cz = cz;
            this.distBlocks = distBlocks;
            this.variant = variant;
            this.biomeName = biomeName;
        }
    }

    static ConfiguredStructureFeature<?, ?> findBiomeStructure(Biome biome, StructureFeature<?> target) {
        for (ConfiguredStructureFeature<?, ?> csf : biome.method_28413()) {
            if (csf.field_24835 == target) {
                return csf;
            }
        }
        return null;
    }

    static int[] locateVanillaSpawn(BiomeSource biomes, long seed) {
        // Matches MinecraftServer.setupSpawn / BiomeSource.locateBiome(0, 0, 0, 256, SPAWN_BIOMES, new Random(seed))
        Random rng = new Random(seed);
        BlockPos found = biomes.locateBiome(0, 0, 0, 256, spawnBiomes, rng);
        if (found != null) {
            int cx = found.getX() >> 4;
            int cz = found.getZ() >> 4;
            return new int[] { 1, found.getX(), found.getZ(), cx, cz };
        }
        return new int[] { 0, 0, 0, 0, 0 };
    }

    static String biomeIdStr(Biome b) {
        Identifier id = Registry.BIOME.getId(b);
        return id != null ? id.toString() : "unknown";
    }

    static int biomeRawId(Biome b) {
        return Registry.BIOME.getRawId(b);
    }

    static int[] findNearestStartChunk(
        StructureFeature<?> feature,
        StructureConfig cfg,
        BiomeSource biomes,
        ChunkGenerator chunkGen,
        StructureManager structMgr,
        long seed,
        int centerCx,
        int centerCz,
        int regionRadius,
        boolean requireValidStart
    ) {
        int baseRx = Math.floorDiv(centerCx, cfg.getSpacing());
        int baseRz = Math.floorDiv(centerCz, cfg.getSpacing());
        ChunkRandom rng = new ChunkRandom();
        int bestCx = 0, bestCz = 0;
        double bestDistSq = Double.POSITIVE_INFINITY;
        boolean found = false;

        for (int drz = -regionRadius; drz <= regionRadius; drz++) {
            for (int drx = -regionRadius; drx <= regionRadius; drx++) {
                int rx = baseRx + drx;
                int rz = baseRz + drz;
                ChunkPos cp = feature.method_27218(cfg, seed, rng, rx * cfg.getSpacing(), rz * cfg.getSpacing());
                Biome b = biomes.getBiomeForNoiseGen((cp.x << 2) + 2, 0, (cp.z << 2) + 2);
                ConfiguredStructureFeature<?, ?> csf = findBiomeStructure(b, feature);
                if (csf == null) continue;
                if (requireValidStart) {
                    StructureStart<?> st = csf.method_28622(chunkGen, biomes, structMgr, seed, cp, b, 0, cfg);
                    if (st == null || st == StructureStart.DEFAULT || !st.hasChildren()) continue;
                }
                double dx = (cp.x - centerCx) * 16.0;
                double dz = (cp.z - centerCz) * 16.0;
                double d2 = dx * dx + dz * dz;
                if (d2 < bestDistSq) {
                    bestDistSq = d2;
                    bestCx = cp.x;
                    bestCz = cp.z;
                    found = true;
                }
            }
        }
        return found ? new int[] { 1, bestCx, bestCz } : new int[] { 0, 0, 0 };
    }

    static StructureStart<?> startAt(
        StructureFeature<?> feature,
        StructureConfig cfg,
        BiomeSource biomes,
        ChunkGenerator chunkGen,
        StructureManager structMgr,
        long seed,
        int cx,
        int cz
    ) {
        Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);
        ConfiguredStructureFeature<?, ?> csf = findBiomeStructure(b, feature);
        if (csf == null) return null;
        StructureStart<?> st = csf.method_28622(chunkGen, biomes, structMgr, seed, new ChunkPos(cx, cz), b, 0, cfg);
        if (st == null || st == StructureStart.DEFAULT || !st.hasChildren()) return null;
        return st;
    }

    static int[] findNearestBuriedTreasure(
        StructureConfig cfg,
        BiomeSource biomes,
        long seed,
        int centerCx,
        int centerCz,
        int radiusChunks
    ) {
        ChunkRandom rng = new ChunkRandom();
        int bestCx = 0, bestCz = 0;
        double bestD2 = Double.POSITIVE_INFINITY;
        boolean found = false;
        for (int dz = -radiusChunks; dz <= radiusChunks; dz++) {
            for (int dx = -radiusChunks; dx <= radiusChunks; dx++) {
                int cx = centerCx + dx;
                int cz = centerCz + dz;
                rng.setRegionSeed(seed, cx, cz, 10387320);
                if (rng.nextFloat() < 0.01F) {
                    Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);
                    if (findBiomeStructure(b, StructureFeature.BURIED_TREASURE) != null) {
                        double d2 = (dx * 16.0) * (dx * 16.0) + (dz * 16.0) * (dz * 16.0);
                        if (d2 < bestD2) {
                            bestD2 = d2;
                            bestCx = cx;
                            bestCz = cz;
                            found = true;
                        }
                    }
                }
            }
        }
        return found ? new int[] { 1, bestCx, bestCz } : new int[] { 0, 0, 0 };
    }

    // Reflection helpers for private/protected fields in Vanilla 1.16.1 classes
    static Field getField(Class<?> cls, String name) throws NoSuchFieldException {
        Class<?> c = cls;
        while (c != null) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f;
            } catch (NoSuchFieldException ignored) {
                c = c.getSuperclass();
            }
        }
        throw new NoSuchFieldException(cls.getName() + "." + name);
    }

    static Method getMethod(Class<?> cls, String name, Class<?>... params) throws NoSuchMethodException {
        Class<?> c = cls;
        while (c != null) {
            try {
                Method m = c.getDeclaredMethod(name, params);
                m.setAccessible(true);
                return m;
            } catch (NoSuchMethodException ignored) {
                c = c.getSuperclass();
            }
        }
        throw new NoSuchMethodException(cls.getName() + "." + name);
    }

    static String jsonStr(String s) {
        if (s == null) return "null";
        StringBuilder out = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char ch = s.charAt(i);
            switch (ch) {
                case '\\': out.append("\\\\"); break;
                case '"': out.append("\\\""); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\t': out.append("\\t"); break;
                default: out.append(ch);
            }
        }
        return out.append('"').toString();
    }

    static String jsonBox(BlockBox bb) {
        if (bb == null) return "null";
        return String.format("[%d, %d, %d, %d, %d, %d]", bb.minX, bb.minY, bb.minZ, bb.maxX, bb.maxY, bb.maxZ);
    }

    static String jsonPos(BlockPos p) {
        if (p == null) return "null";
        return String.format("[%d, %d, %d]", p.getX(), p.getY(), p.getZ());
    }

    static String extractVillageVariant(Biome b) {
        ConfiguredStructureFeature<?, ?> csf = findBiomeStructure(b, StructureFeature.VILLAGE);
        if (csf == null) return "unknown";
        try {
            Field f = getField(csf.field_24836.getClass(), "startPool");
            Object id = f.get(csf.field_24836);
            String s = String.valueOf(id);
            if (s.contains("plains")) return "plains";
            if (s.contains("desert")) return "desert";
            if (s.contains("savanna")) return "savanna";
            if (s.contains("snowy")) return "snowy";
            if (s.contains("taiga")) return "taiga";
            return s;
        } catch (Throwable t) {
            return biomeIdStr(b);
        }
    }

    static String extractPoolTemplateId(StructurePoolElement elem) {
        if (elem instanceof SinglePoolElement) {
            try {
                Field f = getField(SinglePoolElement.class, "field_24015");
                @SuppressWarnings("unchecked")
                Either<Identifier, Structure> either = (Either<Identifier, Structure>) f.get(elem);
                return either.left().map(Identifier::toString).orElse("runtime_structure");
            } catch (Throwable t) {
                return elem.toString();
            }
        }
        return elem.getClass().getSimpleName();
    }

    static void appendRuinedPortalJson(
        StringBuilder sb, String indent, long seed,
        BiomeSource biomes, SurfaceChunkGenerator chunkGen, StructureManager structMgr,
        StructuresConfig sc, int spawnX, int spawnZ, int cx, int cz
    ) {
        Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);
        ConfiguredStructureFeature<?, ?> csf = findBiomeStructure(b, StructureFeature.RUINED_PORTAL);
        StructureConfig cfg = sc.method_28600(StructureFeature.RUINED_PORTAL);
        StructureStart<?> st = startAt(StructureFeature.RUINED_PORTAL, cfg, biomes, chunkGen, structMgr, seed, cx, cz);
        if (st == null || st.getChildren().isEmpty()) {
            sb.append(indent).append("null");
            return;
        }
        RuinedPortalStructurePiece piece = (RuinedPortalStructurePiece) st.getChildren().get(0);
        CompoundTag tag = st.toTag(cx, cz);
        CompoundTag childTag = tag.getList("Children", 10).getCompound(0);
        CompoundTag propsTag = childTag.getCompound("Properties");
        RuinedPortalFeatureConfig rpCfg = (RuinedPortalFeatureConfig) csf.field_24836;
        double dist = Math.hypot((cx * 16 + 8) - spawnX, (cz * 16 + 8) - spawnZ);

        BlockPos pos = new BlockPos(childTag.getInt("PosX"), childTag.getInt("PosY"), childTag.getInt("PosZ"));
        sb.append(indent).append("{\n");
        sb.append(indent).append("  \"cx\": ").append(cx).append(", \"cz\": ").append(cz).append(",\n");
        sb.append(indent).append("  \"dist_from_spawn\": ").append(String.format("%.2f", dist)).append(",\n");
        sb.append(indent).append("  \"biome\": ").append(jsonStr(biomeIdStr(b))).append(",\n");
        sb.append(indent).append("  \"biome_id\": ").append(biomeRawId(b)).append(",\n");
        sb.append(indent).append("  \"type\": ").append(jsonStr(rpCfg.portalType.name())).append(",\n");
        sb.append(indent).append("  \"template\": ").append(jsonStr(childTag.getString("Template"))).append(",\n");
        sb.append(indent).append("  \"vertical_placement\": ").append(jsonStr(childTag.getString("VerticalPlacement"))).append(",\n");
        sb.append(indent).append("  \"rotation\": ").append(jsonStr(childTag.getString("Rotation"))).append(",\n");
        sb.append(indent).append("  \"mirror\": ").append(jsonStr(childTag.getString("Mirror"))).append(",\n");
        sb.append(indent).append("  \"pos\": ").append(jsonPos(pos)).append(",\n");
        sb.append(indent).append("  \"bounding_box\": ").append(jsonBox(piece.getBoundingBox())).append(",\n");
        sb.append(indent).append("  \"properties\": {\n");
        sb.append(indent).append("    \"cold\": ").append(propsTag.getBoolean("cold")).append(",\n");
        sb.append(indent).append("    \"mossiness\": ").append(propsTag.getFloat("mossiness")).append(",\n");
        sb.append(indent).append("    \"air_pocket\": ").append(propsTag.getBoolean("air_pocket")).append(",\n");
        sb.append(indent).append("    \"overgrown\": ").append(propsTag.getBoolean("overgrown")).append(",\n");
        sb.append(indent).append("    \"vines\": ").append(propsTag.getBoolean("vines")).append(",\n");
        sb.append(indent).append("    \"replace_with_blackstone\": ").append(propsTag.getBoolean("replace_with_blackstone")).append("\n");
        sb.append(indent).append("  }\n");
        sb.append(indent).append("}");
    }

    static void appendVillageJson(
        StringBuilder sb, String indent, long seed,
        BiomeSource biomes, SurfaceChunkGenerator chunkGen, StructureManager structMgr,
        StructuresConfig sc, int spawnX, int spawnZ, int cx, int cz
    ) {
        Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);
        StructureConfig cfg = sc.method_28600(StructureFeature.VILLAGE);
        StructureStart<?> st = startAt(StructureFeature.VILLAGE, cfg, biomes, chunkGen, structMgr, seed, cx, cz);
        if (st == null || st.getChildren().isEmpty()) {
            sb.append(indent).append("null");
            return;
        }
        double dist = Math.hypot((cx * 16) - spawnX, (cz * 16) - spawnZ);
        String variant = extractVillageVariant(b);
        List<StructurePiece> children = st.getChildren();

        sb.append(indent).append("{\n");
        sb.append(indent).append("  \"cx\": ").append(cx).append(", \"cz\": ").append(cz).append(",\n");
        sb.append(indent).append("  \"dist_from_spawn\": ").append(String.format("%.2f", dist)).append(",\n");
        sb.append(indent).append("  \"biome\": ").append(jsonStr(biomeIdStr(b))).append(",\n");
        sb.append(indent).append("  \"biome_id\": ").append(biomeRawId(b)).append(",\n");
        sb.append(indent).append("  \"variant\": ").append(jsonStr(variant)).append(",\n");
        sb.append(indent).append("  \"bounding_box\": ").append(jsonBox(st.getBoundingBox())).append(",\n");
        sb.append(indent).append("  \"total_pieces\": ").append(children.size()).append(",\n");
        sb.append(indent).append("  \"pieces\": [\n");
        for (int i = 0; i < children.size(); i++) {
            StructurePiece sp = children.get(i);
            String template = sp.getClass().getSimpleName();
            BlockPos pos = new BlockPos(sp.getBoundingBox().minX, sp.getBoundingBox().minY, sp.getBoundingBox().minZ);
            String proj = "RIGID";
            int gld = 0;
            if (sp instanceof PoolStructurePiece) {
                PoolStructurePiece pp = (PoolStructurePiece) sp;
                template = extractPoolTemplateId(pp.getPoolElement());
                pos = pp.getPos();
                proj = pp.getPoolElement().getProjection().name();
                gld = pp.getGroundLevelDelta();
            }
            sb.append(indent).append("    { \"template\": ").append(jsonStr(template))
              .append(", \"pos\": ").append(jsonPos(pos))
              .append(", \"rotation\": ").append(jsonStr(sp.getRotation().name()))
              .append(", \"projection\": ").append(jsonStr(proj))
              .append(", \"ground_level_delta\": ").append(gld)
              .append(", \"bounding_box\": ").append(jsonBox(sp.getBoundingBox()))
              .append(" }").append(i + 1 < children.size() ? "," : "").append("\n");
        }
        sb.append(indent).append("  ]\n");
        sb.append(indent).append("}");
    }

    static void appendMonumentJson(
        StringBuilder sb, String indent, long seed,
        BiomeSource biomes, SurfaceChunkGenerator chunkGen, StructureManager structMgr,
        StructuresConfig sc, int spawnX, int spawnZ, int cx, int cz
    ) {
        StructureConfig cfg = sc.method_28600(StructureFeature.MONUMENT);
        StructureStart<?> st = startAt(StructureFeature.MONUMENT, cfg, biomes, chunkGen, structMgr, seed, cx, cz);
        if (st == null || st.getChildren().isEmpty()) {
            sb.append(indent).append("null");
            return;
        }
        double dist = Math.hypot((cx * 16 + 8) - spawnX, (cz * 16 + 8) - spawnZ);
        OceanMonumentGenerator.Base base = (OceanMonumentGenerator.Base) st.getChildren().get(0);
        List<int[]> elders = new ArrayList<>();
        List<String> elderRooms = new ArrayList<>();
        List<String> pieceSummary = new ArrayList<>();
        try {
            Field listF = getField(OceanMonumentGenerator.Base.class, "field_14465");
            @SuppressWarnings("unchecked")
            List<OceanMonumentGenerator.Piece> subPieces = (List<OceanMonumentGenerator.Piece>) listF.get(base);
            Method ax = getMethod(StructurePiece.class, "applyXTransform", int.class, int.class);
            Method ay = getMethod(StructurePiece.class, "applyYTransform", int.class);
            Method az = getMethod(StructurePiece.class, "applyZTransform", int.class, int.class);
            Field wingTypeF = getField(OceanMonumentGenerator.WingRoom.class, "field_14481");
            for (OceanMonumentGenerator.Piece p : subPieces) {
                BlockBox bb = p.getBoundingBox();
                pieceSummary.add(String.format("{ \"type\": %s, \"bounding_box\": %s }",
                    jsonStr(p.getClass().getSimpleName()), jsonBox(bb)));
                if (p instanceof OceanMonumentGenerator.Penthouse) {
                    int ex = (int) ax.invoke(p, 6, 6);
                    int ey = (int) ay.invoke(p, 1);
                    int ez = (int) az.invoke(p, 6, 6);
                    elders.add(new int[] { ex, ey, ez });
                    elderRooms.add("Penthouse");
                } else if (p instanceof OceanMonumentGenerator.WingRoom) {
                    int wt = wingTypeF.getInt(p);
                    int lx = 11;
                    int ly = (wt == 0) ? 2 : 5;
                    int lz = (wt == 0) ? 16 : 13;
                    int ex = (int) ax.invoke(p, lx, lz);
                    int ey = (int) ay.invoke(p, ly);
                    int ez = (int) az.invoke(p, lx, lz);
                    elders.add(new int[] { ex, ey, ez });
                    elderRooms.add("WingRoom_" + wt);
                }
            }
        } catch (Throwable t) {
            throw new RuntimeException("Failed inspecting OceanMonumentGenerator.Base", t);
        }

        Direction facing = base.getFacing();
        sb.append(indent).append("{\n");
        sb.append(indent).append("  \"cx\": ").append(cx).append(", \"cz\": ").append(cz).append(",\n");
        sb.append(indent).append("  \"dist_from_spawn\": ").append(String.format("%.2f", dist)).append(",\n");
        sb.append(indent).append("  \"facing\": ").append(jsonStr(facing != null ? facing.name() : "null")).append(",\n");
        sb.append(indent).append("  \"bounding_box\": ").append(jsonBox(st.getBoundingBox())).append(",\n");
        sb.append(indent).append("  \"sub_piece_count\": ").append(pieceSummary.size()).append(",\n");
        sb.append(indent).append("  \"elder_guardians\": [\n");
        for (int i = 0; i < elders.size(); i++) {
            int[] e = elders.get(i);
            sb.append(indent).append("    { \"room\": ").append(jsonStr(elderRooms.get(i)))
              .append(", \"block\": [").append(e[0]).append(", ").append(e[1]).append(", ").append(e[2]).append("]")
              .append(", \"spawn_pos\": [").append(e[0] + 0.5).append(", ").append(e[1]).append(".0, ").append(e[2] + 0.5).append("] }")
              .append(i + 1 < elders.size() ? "," : "").append("\n");
        }
        sb.append(indent).append("  ],\n");
        sb.append(indent).append("  \"sub_pieces\": [\n");
        for (int i = 0; i < pieceSummary.size(); i++) {
            sb.append(indent).append("    ").append(pieceSummary.get(i))
              .append(i + 1 < pieceSummary.size() ? "," : "").append("\n");
        }
        sb.append(indent).append("  ]\n");
        sb.append(indent).append("}");
    }

    static void appendSimpleStructureJson(
        StringBuilder sb, String indent, StructureFeature<?> feature, long seed,
        BiomeSource biomes, SurfaceChunkGenerator chunkGen, StructureManager structMgr,
        StructuresConfig sc, int spawnX, int spawnZ, int cx, int cz
    ) {
        StructureConfig cfg = sc.method_28600(feature);
        StructureStart<?> st = startAt(feature, cfg, biomes, chunkGen, structMgr, seed, cx, cz);
        if (st == null || st.getChildren().isEmpty()) {
            sb.append(indent).append("null");
            return;
        }
        CompoundTag tag = st.toTag(cx, cz);
        ListTag childrenTags = tag.getList("Children", 10);
        double dist = Math.hypot((cx * 16 + 8) - spawnX, (cz * 16 + 8) - spawnZ);
        Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);

        sb.append(indent).append("{\n");
        sb.append(indent).append("  \"cx\": ").append(cx).append(", \"cz\": ").append(cz).append(",\n");
        sb.append(indent).append("  \"dist_from_spawn\": ").append(String.format("%.2f", dist)).append(",\n");
        sb.append(indent).append("  \"biome\": ").append(jsonStr(biomeIdStr(b))).append(",\n");
        sb.append(indent).append("  \"bounding_box\": ").append(jsonBox(st.getBoundingBox())).append(",\n");
        sb.append(indent).append("  \"piece_count\": ").append(st.getChildren().size()).append(",\n");
        sb.append(indent).append("  \"pieces\": [\n");
        for (int i = 0; i < st.getChildren().size(); i++) {
            StructurePiece sp = st.getChildren().get(i);
            CompoundTag ct = childrenTags.getCompound(i);
            sb.append(indent).append("    { \"id\": ").append(jsonStr(ct.getString("id")));
            if (ct.contains("Template")) sb.append(", \"template\": ").append(jsonStr(ct.getString("Template")));
            if (ct.contains("Rot")) sb.append(", \"rotation\": ").append(jsonStr(ct.getString("Rot")));
            if (ct.contains("O")) sb.append(", \"orientation\": ").append(ct.getInt("O"));
            if (ct.contains("isBeached")) sb.append(", \"is_beached\": ").append(ct.getBoolean("isBeached"));
            if (ct.contains("TPX")) {
                sb.append(", \"pos\": [").append(ct.getInt("TPX")).append(", ")
                  .append(ct.getInt("TPY")).append(", ").append(ct.getInt("TPZ")).append("]");
            }
            sb.append(", \"bounding_box\": ").append(jsonBox(sp.getBoundingBox())).append(" }")
              .append(i + 1 < st.getChildren().size() ? "," : "").append("\n");
        }
        sb.append(indent).append("  ]\n");
        sb.append(indent).append("}");
    }

    static void appendBuriedTreasureJson(
        StringBuilder sb, String indent, long seed,
        BiomeSource biomes, SurfaceChunkGenerator chunkGen, StructureManager structMgr,
        StructuresConfig sc, int spawnX, int spawnZ, int cx, int cz
    ) {
        Biome b = biomes.getBiomeForNoiseGen((cx << 2) + 2, 0, (cz << 2) + 2);
        StructureConfig cfg = sc.method_28600(StructureFeature.BURIED_TREASURE);
        StructureStart<?> st = startAt(StructureFeature.BURIED_TREASURE, cfg, biomes, chunkGen, structMgr, seed, cx, cz);
        if (st == null || st.getChildren().isEmpty()) {
            sb.append(indent).append("null");
            return;
        }
        int chestX = cx * 16 + 9;
        int chestZ = cz * 16 + 9;
        int oceanFloorY = chunkGen.getHeight(chestX, chestZ, Heightmap.Type.OCEAN_FLOOR_WG);
        double dist = Math.hypot(chestX - spawnX, chestZ - spawnZ);
        sb.append(indent).append("{\n");
        sb.append(indent).append("  \"cx\": ").append(cx).append(", \"cz\": ").append(cz).append(",\n");
        sb.append(indent).append("  \"chest_x\": ").append(chestX).append(", \"chest_z\": ").append(chestZ).append(",\n");
        sb.append(indent).append("  \"ocean_floor_wg_y\": ").append(oceanFloorY).append(",\n");
        sb.append(indent).append("  \"dist_from_spawn\": ").append(String.format("%.2f", dist)).append(",\n");
        sb.append(indent).append("  \"biome\": ").append(jsonStr(biomeIdStr(b))).append(",\n");
        sb.append(indent).append("  \"bounding_box\": ").append(jsonBox(st.getBoundingBox())).append("\n");
        sb.append(indent).append("}");
    }

    static void appendSeedMatchList(
        StringBuilder sb, String indent, List<SeedMatch> matches, boolean isPortal,
        ChunkGeneratorType overworldType, StructureManager structMgr, StructuresConfig sc
    ) {
        sb.append(indent).append("[\n");
        for (int i = 0; i < matches.size(); i++) {
            SeedMatch m = matches.get(i);
            VanillaLayeredBiomeSource biomes = new VanillaLayeredBiomeSource(m.seed, false, false);
            SurfaceChunkGenerator chunkGen = new SurfaceChunkGenerator(biomes, m.seed, overworldType);
            sb.append(indent).append("  {\n");
            sb.append(indent).append("    \"rank\": ").append(i + 1).append(",\n");
            sb.append(indent).append("    \"seed\": ").append(m.seed).append(",\n");
            sb.append(indent).append("    \"spawn\": { \"x\": ").append(m.spawnX)
              .append(", \"z\": ").append(m.spawnZ)
              .append(", \"chunk_x\": ").append(m.spawnCx)
              .append(", \"chunk_z\": ").append(m.spawnCz)
              .append(", \"biome\": ").append(jsonStr(m.spawnBiome)).append(" },\n");
            sb.append(indent).append("    \"dist_from_spawn\": ").append(String.format("%.2f", m.distBlocks)).append(",\n");
            sb.append(indent).append("    \"detail\":\n");
            if (isPortal) {
                appendRuinedPortalJson(sb, indent + "      ", m.seed, biomes, chunkGen, structMgr, sc, m.spawnX, m.spawnZ, m.cx, m.cz);
            } else {
                appendVillageJson(sb, indent + "      ", m.seed, biomes, chunkGen, structMgr, sc, m.spawnX, m.spawnZ, m.cx, m.cz);
            }
            sb.append("\n").append(indent).append("  }").append(i + 1 < matches.size() ? "," : "").append("\n");
        }
        sb.append(indent).append("]");
    }

    static void deleteRecursive(Path p) {
        if (p == null || !Files.exists(p)) return;
        try {
            try (var stream = Files.walk(p)) {
                stream.sorted(Comparator.reverseOrder()).forEach(path -> {
                    try { Files.deleteIfExists(path); } catch (IOException ignored) {}
                });
            }
        } catch (IOException ignored) {}
    }

    public static void main(String[] args) throws Exception {
        long t0 = System.nanoTime();
        Path outPath = Path.of(args.length > 0 ? args[0] : "oracle_world_1_16_1.json");
        int scanSeeds = args.length > 1 ? Integer.parseInt(args[1]) : 1500;

        // 1. Real Vanilla 1.16.1 Bootstrap
        SharedConstants.getGameVersion();
        Bootstrap.initialize();
        spawnBiomes = ImmutableList.of(
            Biomes.FOREST,
            Biomes.PLAINS,
            Biomes.TAIGA,
            Biomes.TAIGA_HILLS,
            Biomes.WOODED_HILLS,
            Biomes.JUNGLE,
            Biomes.JUNGLE_HILLS
        );

        // 2. Real Vanilla ResourceManager + StructureManager loading real data/minecraft/structures/*.nbt from JAR
        ReloadableResourceManagerImpl resMgr = new ReloadableResourceManagerImpl(ResourceType.SERVER_DATA);
        resMgr.addPack(new DefaultResourcePack("minecraft"));
        Path tempRoot = Files.createTempDirectory("vanilla_oracle_1161_");
        LevelStorage storage = LevelStorage.create(tempRoot);
        LevelStorage.Session session = storage.createSession("oracle");
        StructureManager structMgr = new StructureManager(resMgr, session, Schemas.getFixer());

        // Sanity check: confirm real NBT template loads from minecraft-1.16.1-client-yarn.jar!
        Structure testPortal = structMgr.getStructure(new Identifier("ruined_portal/portal_1"));
        if (testPortal == null || testPortal.getSize().getX() == 0) {
            throw new IllegalStateException("Failed to load real ruined_portal/portal_1.nbt from client JAR!");
        }
        Structure testVillage = structMgr.getStructure(new Identifier("village/plains/town_centers/plains_fountain_01"));
        if (testVillage == null || testVillage.getSize().getX() == 0) {
            throw new IllegalStateException("Failed to load real village/plains/town_centers/plains_fountain_01.nbt from client JAR!");
        }

        ChunkGeneratorType overworldType = ChunkGeneratorType.Preset.OVERWORLD.getChunkGeneratorType();
        StructuresConfig sc = overworldType.getConfig();
        StructureConfig rpCfg = sc.method_28600(StructureFeature.RUINED_PORTAL);
        StructureConfig vCfg = sc.method_28600(StructureFeature.VILLAGE);
        StructureConfig mCfg = sc.method_28600(StructureFeature.MONUMENT);
        StructureConfig igCfg = sc.method_28600(StructureFeature.IGLOO);
        StructureConfig shCfg = sc.method_28600(StructureFeature.SHIPWRECK);
        StructureConfig dtCfg = sc.method_28600(StructureFeature.DESERT_PYRAMID);

        System.out.printf("Bootstrap OK (portal_1=%s, plains_fountain_01=%s). Scanning %d seeds...%n",
            testPortal.getSize(), testVillage.getSize(), scanSeeds);

        // 3. Scan seeds for top 5 spawn-near Ruined Portals & top 5 spawn-near Villages (covering Plains/Desert/Taiga/Snowy!)
        List<SeedMatch> portalMatches = new ArrayList<>();
        Map<String, List<SeedMatch>> villageByVariant = new LinkedHashMap<>();
        for (String var : new String[] { "plains", "desert", "taiga", "snowy", "savanna" }) {
            villageByVariant.put(var, new ArrayList<>());
        }
        ChunkRandom rng = new ChunkRandom();

        for (int s = 0; s < scanSeeds; s++) {
            long seed = s;
            VanillaLayeredBiomeSource biomes = new VanillaLayeredBiomeSource(seed, false, false);
            int[] sp = locateVanillaSpawn(biomes, seed);
            int spX = sp[1], spZ = sp[2], spCx = sp[3], spCz = sp[4];
            String spBiome = biomeIdStr(biomes.getBiomeForNoiseGen(spX >> 2, 0, spZ >> 2));

            // Check Ruined Portal in region (0,0) and adjacent regions
            int baseRpRx = Math.floorDiv(spCx, rpCfg.getSpacing());
            int baseRpRz = Math.floorDiv(spCz, rpCfg.getSpacing());
            for (int drz = -1; drz <= 1; drz++) {
                for (int drx = -1; drx <= 1; drx++) {
                    ChunkPos cp = StructureFeature.RUINED_PORTAL.method_27218(
                        rpCfg, seed, rng, (baseRpRx + drx) * rpCfg.getSpacing(), (baseRpRz + drz) * rpCfg.getSpacing());
                    double dist = Math.hypot((cp.x * 16 + 8) - spX, (cp.z * 16 + 8) - spZ);
                    if (dist <= 96.0) {
                        Biome b = biomes.getBiomeForNoiseGen((cp.x << 2) + 2, 0, (cp.z << 2) + 2);
                        ConfiguredStructureFeature<?, ?> csf = findBiomeStructure(b, StructureFeature.RUINED_PORTAL);
                        if (csf != null) {
                            RuinedPortalFeatureConfig rfc = (RuinedPortalFeatureConfig) csf.field_24836;
                            portalMatches.add(new SeedMatch(seed, spX, spZ, spCx, spCz, spBiome,
                                cp.x, cp.z, dist, rfc.portalType.name(), biomeIdStr(b)));
                        }
                    }
                }
            }

            // Check Village in region around spawn
            int baseVRx = Math.floorDiv(spCx, vCfg.getSpacing());
            int baseVRz = Math.floorDiv(spCz, vCfg.getSpacing());
            for (int drz = -1; drz <= 1; drz++) {
                for (int drx = -1; drx <= 1; drx++) {
                    ChunkPos cp = StructureFeature.VILLAGE.method_27218(
                        vCfg, seed, rng, (baseVRx + drx) * vCfg.getSpacing(), (baseVRz + drz) * vCfg.getSpacing());
                    double dist = Math.hypot((cp.x * 16) - spX, (cp.z * 16) - spZ);
                    if (dist <= 160.0) {
                        Biome b = biomes.getBiomeForNoiseGen((cp.x << 2) + 2, 0, (cp.z << 2) + 2);
                        if (findBiomeStructure(b, StructureFeature.VILLAGE) != null) {
                            String var = extractVillageVariant(b);
                            List<SeedMatch> list = villageByVariant.get(var);
                            if (list != null) {
                                list.add(new SeedMatch(seed, spX, spZ, spCx, spCz, spBiome,
                                    cp.x, cp.z, dist, var, biomeIdStr(b)));
                            }
                        }
                    }
                }
            }
        }

        // Deduplicate by seed and keep top 5 spawn-near portals
        portalMatches.sort(Comparator.comparingDouble(m -> m.distBlocks));
        List<SeedMatch> top5Portals = new ArrayList<>();
        for (SeedMatch m : portalMatches) {
            if (top5Portals.stream().noneMatch(x -> x.seed == m.seed)) {
                top5Portals.add(m);
                if (top5Portals.size() == 5) break;
            }
        }

        // Pick top 5 spawn-near villages ensuring all 4 requested variants (plains, desert, taiga, snowy) + best remaining!
        for (List<SeedMatch> list : villageByVariant.values()) {
            list.sort(Comparator.comparingDouble(m -> m.distBlocks));
        }
        List<SeedMatch> top5Villages = new ArrayList<>();
        for (String reqVar : new String[] { "plains", "desert", "taiga", "snowy" }) {
            for (SeedMatch m : villageByVariant.get(reqVar)) {
                if (top5Villages.stream().noneMatch(x -> x.seed == m.seed)) {
                    top5Villages.add(m);
                    break;
                }
            }
        }
        List<SeedMatch> allVillages = villageByVariant.values().stream()
            .flatMap(List::stream)
            .sorted(Comparator.comparingDouble(m -> m.distBlocks))
            .collect(Collectors.toList());
        for (SeedMatch m : allVillages) {
            if (top5Villages.size() >= 5) break;
            if (top5Villages.stream().noneMatch(x -> x.seed == m.seed)) {
                top5Villages.add(m);
            }
        }

        // 4. Write full JSON oracle
        StringBuilder sb = new StringBuilder(1 << 20);
        sb.append("{\n");
        sb.append("  \"mc_version\": \"1.16.1\",\n");
        sb.append("  \"provenance\": {\n");
        sb.append("    \"mode\": \"direct_vanilla_bytecode\",\n");
        sb.append("    \"jar\": \"minecraft-1.16.1-client-yarn.jar\",\n");
        sb.append("    \"jdk\": ").append(jsonStr(System.getProperty("java.version"))).append(",\n");
        sb.append("    \"classes_executed\": [\n");
        sb.append("      \"net.minecraft.Bootstrap\",\n");
        sb.append("      \"net.minecraft.world.biome.source.VanillaLayeredBiomeSource\",\n");
        sb.append("      \"net.minecraft.world.gen.chunk.SurfaceChunkGenerator\",\n");
        sb.append("      \"net.minecraft.world.gen.chunk.ChunkGeneratorType.Preset.OVERWORLD\",\n");
        sb.append("      \"net.minecraft.structure.StructureManager (real JAR .nbt templates)\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.RuinedPortalFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.VillageFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.OceanMonumentFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.IglooFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.ShipwreckFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.DesertPyramidFeature\",\n");
        sb.append("      \"net.minecraft.world.gen.feature.BuriedTreasureFeature\"\n");
        sb.append("    ],\n");
        sb.append("    \"scanned_seeds_range\": [0, ").append(scanSeeds).append("]\n");
        sb.append("  },\n");
        sb.append("  \"origin_height_coords\": ").append(Arrays.toString(ORIGIN_HEIGHT_COORDS)).append(",\n");
        sb.append("  \"spawn_height_offsets\": ").append(Arrays.toString(SPAWN_HEIGHT_OFFSETS)).append(",\n");
        sb.append("  \"seed_count\": ").append(BASE_SEEDS.length).append(",\n");

        // Top 5 spawn-near Ruined Portals & Villages
        sb.append("  \"top_spawn_near_ruined_portals\":\n");
        appendSeedMatchList(sb, "    ", top5Portals, true, overworldType, structMgr, sc);
        sb.append(",\n");
        sb.append("  \"top_spawn_near_villages\":\n");
        appendSeedMatchList(sb, "    ", top5Villages, false, overworldType, structMgr, sc);
        sb.append(",\n");

        // 10 representative seeds full oracle
        sb.append("  \"seeds\": [\n");
        for (int si = 0; si < BASE_SEEDS.length; si++) {
            long seed = BASE_SEEDS[si];
            VanillaLayeredBiomeSource biomes = new VanillaLayeredBiomeSource(seed, false, false);
            SurfaceChunkGenerator chunkGen = new SurfaceChunkGenerator(biomes, seed, overworldType);
            int[] sp = locateVanillaSpawn(biomes, seed);
            int spX = sp[1], spZ = sp[2], spCx = sp[3], spCz = sp[4];
            Biome spBiome = biomes.getBiomeForNoiseGen(spX >> 2, 0, spZ >> 2);

            sb.append("    {\n");
            sb.append("      \"seed\": ").append(seed).append(",\n");
            sb.append("      \"spawn\": { \"found\": ").append(sp[0] == 1)
              .append(", \"x\": ").append(spX)
              .append(", \"z\": ").append(spZ)
              .append(", \"chunk_x\": ").append(spCx)
              .append(", \"chunk_z\": ").append(spCz)
              .append(", \"biome_id\": ").append(biomeRawId(spBiome))
              .append(", \"biome\": ").append(jsonStr(biomeIdStr(spBiome))).append(" },\n");

            // Heightmaps: origin grid & around spawn
            sb.append("      \"heightmaps\": {\n");
            sb.append("        \"origin_world_surface_wg\": [");
            boolean first = true;
            for (int z : ORIGIN_HEIGHT_COORDS) {
                for (int x : ORIGIN_HEIGHT_COORDS) {
                    if (!first) sb.append(", ");
                    first = false;
                    sb.append(chunkGen.getHeight(x, z, Heightmap.Type.WORLD_SURFACE_WG));
                }
            }
            sb.append("],\n");
            sb.append("        \"origin_ocean_floor_wg\": [");
            first = true;
            for (int z : ORIGIN_HEIGHT_COORDS) {
                for (int x : ORIGIN_HEIGHT_COORDS) {
                    if (!first) sb.append(", ");
                    first = false;
                    sb.append(chunkGen.getHeight(x, z, Heightmap.Type.OCEAN_FLOOR_WG));
                }
            }
            sb.append("],\n");
            sb.append("        \"spawn_world_surface_wg\": [");
            first = true;
            for (int dz : SPAWN_HEIGHT_OFFSETS) {
                for (int dx : SPAWN_HEIGHT_OFFSETS) {
                    if (!first) sb.append(", ");
                    first = false;
                    sb.append(chunkGen.getHeight(spX + dx, spZ + dz, Heightmap.Type.WORLD_SURFACE_WG));
                }
            }
            sb.append("],\n");
            sb.append("        \"spawn_ocean_floor_wg\": [");
            first = true;
            for (int dz : SPAWN_HEIGHT_OFFSETS) {
                for (int dx : SPAWN_HEIGHT_OFFSETS) {
                    if (!first) sb.append(", ");
                    first = false;
                    sb.append(chunkGen.getHeight(spX + dx, spZ + dz, Heightmap.Type.OCEAN_FLOOR_WG));
                }
            }
            sb.append("]\n");
            sb.append("      },\n");

            // Structures
            int[] rpLoc = findNearestStartChunk(StructureFeature.RUINED_PORTAL, rpCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 2, true);
            int[] vLoc = findNearestStartChunk(StructureFeature.VILLAGE, vCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 3, true);
            int[] mLoc = findNearestStartChunk(StructureFeature.MONUMENT, mCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 4, true);
            int[] igLoc = findNearestStartChunk(StructureFeature.IGLOO, igCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 5, true);
            int[] shLoc = findNearestStartChunk(StructureFeature.SHIPWRECK, shCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 4, true);
            int[] dtLoc = findNearestStartChunk(StructureFeature.DESERT_PYRAMID, dtCfg, biomes, chunkGen, structMgr, seed, spCx, spCz, 5, true);
            int[] btLoc = findNearestBuriedTreasure(sc.method_28600(StructureFeature.BURIED_TREASURE), biomes, seed, spCx, spCz, 32);

            sb.append("      \"structures\": {\n");
            sb.append("        \"ruined_portal\":\n");
            if (rpLoc[0] == 1) appendRuinedPortalJson(sb, "          ", seed, biomes, chunkGen, structMgr, sc, spX, spZ, rpLoc[1], rpLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"village\":\n");
            if (vLoc[0] == 1) appendVillageJson(sb, "          ", seed, biomes, chunkGen, structMgr, sc, spX, spZ, vLoc[1], vLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"ocean_monument\":\n");
            if (mLoc[0] == 1) appendMonumentJson(sb, "          ", seed, biomes, chunkGen, structMgr, sc, spX, spZ, mLoc[1], mLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"igloo\":\n");
            if (igLoc[0] == 1) appendSimpleStructureJson(sb, "          ", StructureFeature.IGLOO, seed, biomes, chunkGen, structMgr, sc, spX, spZ, igLoc[1], igLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"shipwreck\":\n");
            if (shLoc[0] == 1) appendSimpleStructureJson(sb, "          ", StructureFeature.SHIPWRECK, seed, biomes, chunkGen, structMgr, sc, spX, spZ, shLoc[1], shLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"desert_temple\":\n");
            if (dtLoc[0] == 1) appendSimpleStructureJson(sb, "          ", StructureFeature.DESERT_PYRAMID, seed, biomes, chunkGen, structMgr, sc, spX, spZ, dtLoc[1], dtLoc[2]);
            else sb.append("          null");
            sb.append(",\n");

            sb.append("        \"buried_treasure\":\n");
            if (btLoc[0] == 1) appendBuriedTreasureJson(sb, "          ", seed, biomes, chunkGen, structMgr, sc, spX, spZ, btLoc[1], btLoc[2]);
            else sb.append("          null");
            sb.append("\n      }\n");

            sb.append("    }").append(si + 1 < BASE_SEEDS.length ? "," : "").append("\n");
            System.out.printf("  [%d/%d] seed=%d spawn=(%d,%d %s) rp=%s v=%s m=%s ig=%s sh=%s dt=%s bt=%s%n",
                si + 1, BASE_SEEDS.length, seed, spX, spZ, biomeIdStr(spBiome),
                rpLoc[0] == 1 ? "(" + rpLoc[1] + "," + rpLoc[2] + ")" : "none",
                vLoc[0] == 1 ? "(" + vLoc[1] + "," + vLoc[2] + ")" : "none",
                mLoc[0] == 1 ? "(" + mLoc[1] + "," + mLoc[2] + ")" : "none",
                igLoc[0] == 1 ? "(" + igLoc[1] + "," + igLoc[2] + ")" : "none",
                shLoc[0] == 1 ? "(" + shLoc[1] + "," + shLoc[2] + ")" : "none",
                dtLoc[0] == 1 ? "(" + dtLoc[1] + "," + dtLoc[2] + ")" : "none",
                btLoc[0] == 1 ? "(" + btLoc[1] + "," + btLoc[2] + ")" : "none");
        }
        sb.append("  ]\n");
        sb.append("}\n");

        Files.createDirectories(outPath.toAbsolutePath().getParent());
        Files.writeString(outPath, sb.toString(), StandardCharsets.UTF_8);

        // Close & clean temp dir
        try { session.close(); } catch (Throwable ignored) {}
        deleteRecursive(tempRoot);

        double sec = (System.nanoTime() - t0) / 1e9;
        System.out.printf("Wrote %s (%.2f s, top5_portals=%d, top5_villages=%d)%n",
            outPath.toAbsolutePath(), sec, top5Portals.size(), top5Villages.size());
        System.out.println("=== TOP 5 SPAWN-NEAR RUINED PORTALS ===");
        for (SeedMatch m : top5Portals) {
            System.out.printf("  seed=%d dist=%.1f chunk=(%d,%d) type=%s biome=%s spawn=(%d,%d)%n",
                m.seed, m.distBlocks, m.cx, m.cz, m.variant, m.biomeName, m.spawnX, m.spawnZ);
        }
        System.out.println("=== TOP 5 SPAWN-NEAR VILLAGES ===");
        for (SeedMatch m : top5Villages) {
            System.out.printf("  seed=%d dist=%.1f chunk=(%d,%d) variant=%s biome=%s spawn=(%d,%d)%n",
                m.seed, m.distBlocks, m.cx, m.cz, m.variant, m.biomeName, m.spawnX, m.spawnZ);
        }
    }
}
