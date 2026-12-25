//! Direct 1:1 port of Vanilla Minecraft 1.16.1 Overworld terrain noise & surface building:
//! - `SurfaceChunkGenerator` (`NoiseChunkGenerator` in Mojang mappings)
//! - `ChunkGeneratorType.Preset.OVERWORLD` exact constants
//! - All Overworld `SurfaceBuilder` implementations:
//!   `Default`, `Mountain`, `ShatteredSavanna`, `GravellyMountain`, `GiantTreeTaiga`,
//!   `Swamp`, `Badlands`, `WoodedBadlands`, `ErodedBadlands`, `FrozenOcean`.

use crate::biomes::{biome_info, BiomeId, OverworldBiomeSource};
use crate::blocks::BlockId;
use crate::noise::{
    chunk_random_consume, maintain_precision, OctavePerlinNoiseSampler, OctaveSimplexNoiseSampler,
    SurfaceNoise,
};
use crate::rng::ChunkRandom;
use crate::terrain::Chunk;
use std::sync::OnceLock;

/// Exact Vanilla 1.16.1 Overworld sea level (`ChunkGeneratorType.Preset.OVERWORLD`).
/// Water occupies `y < 63` (top water block at `y = 62`, `WORLD_SURFACE_WG = 63`).
pub const OVERWORLD_SEA_LEVEL: i32 = 63;
pub const OVERWORLD_HEIGHT: usize = 256;
pub const OVERWORLD_HORIZONTAL_SIZE: usize = 1;
pub const OVERWORLD_VERTICAL_SIZE: usize = 2;
pub const OVERWORLD_HORIZONTAL_RES: usize = OVERWORLD_HORIZONTAL_SIZE * 4; // 4
pub const OVERWORLD_VERTICAL_RES: usize = OVERWORLD_VERTICAL_SIZE * 4; // 8
pub const OVERWORLD_NOISE_SIZE_X: usize = 16 / OVERWORLD_HORIZONTAL_RES; // 4
pub const OVERWORLD_NOISE_SIZE_Y: usize = OVERWORLD_HEIGHT / OVERWORLD_VERTICAL_RES; // 32
pub const OVERWORLD_NOISE_SIZE_Z: usize = 16 / OVERWORLD_HORIZONTAL_RES; // 4
pub const OVERWORLD_DENSITY_FACTOR: f64 = 1.0;
pub const OVERWORLD_DENSITY_OFFSET: f64 = -0.46875;
pub const OVERWORLD_XZ_SCALE: f64 = 0.999_999_981_450_774_5;
pub const OVERWORLD_Y_SCALE: f64 = 0.999_999_981_450_774_5;
pub const OVERWORLD_XZ_FACTOR: f64 = 80.0;
pub const OVERWORLD_Y_FACTOR: f64 = 160.0;
pub const OVERWORLD_BEDROCK_FLOOR_Y: i32 = 0;
pub const OVERWORLD_BEDROCK_CEILING_Y: i32 = -10;

/// Alias matching the chunk data container used across `mc116`.
pub type ChunkData = Chunk;

#[inline]
fn lerp(delta: f64, start: f64, end: f64) -> f64 {
    start + delta * (end - start)
}

#[inline]
fn clamped_lerp(start: f64, end: f64, delta: f64) -> f64 {
    if delta < 0.0 {
        start
    } else if delta > 1.0 {
        end
    } else {
        lerp(delta, start, end)
    }
}

#[inline]
fn lerp2(dx: f64, dy: f64, v00: f64, v10: f64, v01: f64, v11: f64) -> f64 {
    lerp(dy, lerp(dx, v00, v10), lerp(dx, v01, v11))
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn lerp3(
    dx: f64,
    dy: f64,
    dz: f64,
    v000: f64,
    v100: f64,
    v010: f64,
    v110: f64,
    v001: f64,
    v101: f64,
    v011: f64,
    v111: f64,
) -> f64 {
    lerp(
        dz,
        lerp2(dx, dy, v000, v100, v010, v110),
        lerp2(dx, dy, v001, v101, v011, v111),
    )
}

/// Exact 5×5 parabolic biome blend kernel (`SurfaceChunkGenerator.field_24775`).
fn biome_weights() -> &'static [f32; 25] {
    static WEIGHTS: OnceLock<[f32; 25]> = OnceLock::new();
    WEIGHTS.get_or_init(|| {
        let mut out = [0.0f32; 25];
        for i in -2i32..=2 {
            for j in -2i32..=2 {
                // MathHelper.sqrt(float) computes (float)Math.sqrt((double)f)
                let dist = ((i * i + j * j) as f32 + 0.2f32).sqrt();
                out[((i + 2) + (j + 2) * 5) as usize] = 10.0f32 / dist;
            }
        }
        out
    })
}

/// Exact static `Biome.TEMPERATURE_NOISE` (seed `1234L`, octave `[0]`).
fn temperature_noise() -> &'static OctaveSimplexNoiseSampler {
    static NOISE: OnceLock<OctaveSimplexNoiseSampler> = OnceLock::new();
    NOISE.get_or_init(|| OctaveSimplexNoiseSampler::new(&mut ChunkRandom::with_seed(1234), &[0]))
}

/// Exact static `Biome.FOLIAGE_NOISE` (seed `2345L`, octave `[0]`).
fn foliage_noise() -> &'static OctaveSimplexNoiseSampler {
    static NOISE: OnceLock<OctaveSimplexNoiseSampler> = OnceLock::new();
    NOISE.get_or_init(|| OctaveSimplexNoiseSampler::new(&mut ChunkRandom::with_seed(2345), &[0]))
}

/// Exact `Biome.computeTemperature(BlockPos)` (used by surface builders for ice checks).
#[inline]
pub fn biome_temperature_at(biome: BiomeId, x: i32, y: i32, z: i32) -> f32 {
    let base = biome.temperature();
    if y > 64 {
        let f = (temperature_noise().sample(x as f64 / 8.0, z as f64 / 8.0, false) * 4.0) as f32;
        base - (f + y as f32 - 64.0) * 0.05 / 30.0
    } else {
        base
    }
}

/// Exact Vanilla 1.16.1 `(depth, scale)` for every Overworld biome.
/// Matches `biomes.rs` except for `SHATTERED_SAVANNA` (163), where Vanilla uses `(0.3625, 1.225)`.
#[inline]
pub fn biome_depth_scale(biome: BiomeId) -> (f32, f32) {
    if biome == BiomeId::SHATTERED_SAVANNA {
        return (0.3625, 1.225);
    }
    biome_info(biome)
        .map(|i| (i.base_height, i.height_variation))
        .unwrap_or((0.1, 0.2))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideConfig {
    pub target: i32,
    pub size: i32,
    pub offset: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseSamplingConfig {
    pub xz_scale: f64,
    pub y_scale: f64,
    pub xz_factor: f64,
    pub y_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseConfig {
    pub height: i32,
    pub sampling: NoiseSamplingConfig,
    pub top_slide: SlideConfig,
    pub bottom_slide: SlideConfig,
    pub size_horizontal: i32,
    pub size_vertical: i32,
    pub density_factor: f64,
    pub density_offset: f64,
    pub simplex_surface_noise: bool,
    pub random_density_offset: bool,
    pub island_noise_override: bool,
    pub amplified: bool,
}

impl NoiseConfig {
    /// Exact `ChunkGeneratorType.Preset.OVERWORLD` settings.
    pub const fn overworld() -> Self {
        Self {
            height: OVERWORLD_HEIGHT as i32,
            sampling: NoiseSamplingConfig {
                xz_scale: OVERWORLD_XZ_SCALE,
                y_scale: OVERWORLD_Y_SCALE,
                xz_factor: OVERWORLD_XZ_FACTOR,
                y_factor: OVERWORLD_Y_FACTOR,
            },
            top_slide: SlideConfig {
                target: -10,
                size: 3,
                offset: 0,
            },
            bottom_slide: SlideConfig {
                target: -30,
                size: 0,
                offset: 0,
            },
            size_horizontal: OVERWORLD_HORIZONTAL_SIZE as i32,
            size_vertical: OVERWORLD_VERTICAL_SIZE as i32,
            density_factor: OVERWORLD_DENSITY_FACTOR,
            density_offset: OVERWORLD_DENSITY_OFFSET,
            simplex_surface_noise: true,
            random_density_offset: true,
            island_noise_override: false,
            amplified: false,
        }
    }

    /// Exact `ChunkGeneratorType.Preset.AMPLIFIED` settings.
    pub const fn amplified() -> Self {
        let mut cfg = Self::overworld();
        cfg.amplified = true;
        cfg
    }
}

/// Heightmap pair produced by `populate_noise` / `estimate_surface_height`.
/// Values match Vanilla 1.16.1 heightmaps: `y_top_block + 1` (0 if column is empty).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceHeights {
    /// Highest non-air block + 1 (`Heightmap.Type.WORLD_SURFACE_WG`).
    pub world_surface_wg: i32,
    /// Highest movement-blocking block + 1 (`Heightmap.Type.OCEAN_FLOOR_WG`).
    pub ocean_floor_wg: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceBuilderKind {
    Default,
    Mountain,
    ShatteredSavanna,
    GravellyMountain,
    GiantTreeTaiga,
    Swamp,
    Badlands,
    WoodedBadlands,
    ErodedBadlands,
    FrozenOcean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TernarySurfaceConfig {
    pub top: BlockId,
    pub under: BlockId,
    pub underwater: BlockId,
}

impl TernarySurfaceConfig {
    pub const GRASS: Self = Self {
        top: BlockId::GrassBlock,
        under: BlockId::Dirt,
        underwater: BlockId::Gravel,
    };
    pub const SAND: Self = Self {
        top: BlockId::Sand,
        under: BlockId::Sand,
        underwater: BlockId::Gravel,
    };
    pub const SAND_SAND_UNDERWATER: Self = Self {
        top: BlockId::Sand,
        under: BlockId::Sand,
        underwater: BlockId::Sand,
    };
    pub const GRASS_SAND_UNDERWATER: Self = Self {
        top: BlockId::GrassBlock,
        under: BlockId::Dirt,
        underwater: BlockId::Sand,
    };
    pub const STONE: Self = Self {
        top: BlockId::Stone,
        under: BlockId::Stone,
        underwater: BlockId::Gravel,
    };
    pub const GRAVEL: Self = Self {
        top: BlockId::Gravel,
        under: BlockId::Gravel,
        underwater: BlockId::Gravel,
    };
    pub const PODZOL: Self = Self {
        top: BlockId::Podzol,
        under: BlockId::Dirt,
        underwater: BlockId::Gravel,
    };
    pub const COARSE_DIRT: Self = Self {
        top: BlockId::CoarseDirt,
        under: BlockId::Dirt,
        underwater: BlockId::Gravel,
    };
    pub const MYCELIUM: Self = Self {
        top: BlockId::Mycelium,
        under: BlockId::Dirt,
        underwater: BlockId::Gravel,
    };
    pub const BADLANDS: Self = Self {
        top: BlockId::RedSand,
        under: BlockId::Terracotta, // Vanilla: WHITE_TERRACOTTA
        underwater: BlockId::Gravel,
    };
    pub const ICE_SPIKES: Self = Self {
        top: BlockId::SnowBlock,
        under: BlockId::Dirt,
        underwater: BlockId::Gravel,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeSurfaceSpec {
    pub builder: SurfaceBuilderKind,
    pub config: TernarySurfaceConfig,
}

/// Exact Overworld biome -> `(SurfaceBuilder, TernarySurfaceConfig)` mapping from 1.16.1 Java biome classes.
pub fn biome_surface_spec(biome: BiomeId) -> BiomeSurfaceSpec {
    let spec = |builder, config| BiomeSurfaceSpec { builder, config };
    match biome.0 {
        2 | 16 | 17 | 26 | 130 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::SAND),
        3 => spec(SurfaceBuilderKind::Mountain, TernarySurfaceConfig::GRASS),
        6 | 134 => spec(SurfaceBuilderKind::Swamp, TernarySurfaceConfig::GRASS),
        10 | 50 => spec(SurfaceBuilderKind::FrozenOcean, TernarySurfaceConfig::GRASS),
        14 | 15 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::MYCELIUM),
        25 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::STONE),
        32 | 33 | 160 | 161 => spec(SurfaceBuilderKind::GiantTreeTaiga, TernarySurfaceConfig::GRASS),
        37 | 39 | 167 => spec(SurfaceBuilderKind::Badlands, TernarySurfaceConfig::BADLANDS),
        38 | 166 => spec(SurfaceBuilderKind::WoodedBadlands, TernarySurfaceConfig::BADLANDS),
        44 | 47 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::SAND_SAND_UNDERWATER),
        45 | 48 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::GRASS_SAND_UNDERWATER),
        131 | 162 => spec(SurfaceBuilderKind::GravellyMountain, TernarySurfaceConfig::GRASS),
        140 => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::ICE_SPIKES),
        163 | 164 => spec(SurfaceBuilderKind::ShatteredSavanna, TernarySurfaceConfig::GRASS),
        165 => spec(SurfaceBuilderKind::ErodedBadlands, TernarySurfaceConfig::BADLANDS),
        _ => spec(SurfaceBuilderKind::Default, TernarySurfaceConfig::GRASS),
    }
}

/// Vanilla terracotta band palette used by `BadlandsSurfaceBuilder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TerracottaBand {
    Terracotta,
    Orange,
    Yellow,
    Brown,
    Red,
    White,
    LightGray,
}

impl TerracottaBand {
    #[inline]
    fn to_block_id(self) -> BlockId {
        match self {
            TerracottaBand::Terracotta => BlockId::Terracotta,
            TerracottaBand::Orange => BlockId::OrangeTerracotta,
            TerracottaBand::Yellow => BlockId::YellowTerracotta,
            TerracottaBand::Brown => BlockId::BrownTerracotta,
            TerracottaBand::Red => BlockId::RedTerracotta,
            TerracottaBand::White => BlockId::WhiteTerracotta,
            TerracottaBand::LightGray => BlockId::LightGrayTerracotta,
        }
    }
}

/// Precomputed per-seed noise & strata state for `Badlands*SurfaceBuilder`.
#[derive(Clone, Debug)]
struct BadlandsState {
    layer_blocks: [TerracottaBand; 64],
    layer_noise: OctaveSimplexNoiseSampler,
    height_cutoff_noise: OctaveSimplexNoiseSampler,
    height_noise: OctaveSimplexNoiseSampler,
}

impl BadlandsState {
    fn new(seed: i64) -> Self {
        let mut layer_blocks = [TerracottaBand::Terracotta; 64];
        let mut rng = ChunkRandom::with_seed(seed);
        let layer_noise = OctaveSimplexNoiseSampler::new(&mut rng, &[0]);

        let mut i = 0i32;
        while i < 64 {
            i += rng.next_int_bound(5) + 1;
            if i < 64 {
                layer_blocks[i as usize] = TerracottaBand::Orange;
            }
            i += 1;
        }

        let j = rng.next_int_bound(4) + 2;
        for _ in 0..j {
            let m = rng.next_int_bound(3) + 1;
            let n = rng.next_int_bound(64);
            let mut o = 0;
            while n + o < 64 && o < m {
                layer_blocks[(n + o) as usize] = TerracottaBand::Yellow;
                o += 1;
            }
        }

        let p = rng.next_int_bound(4) + 2;
        for _ in 0..p {
            let r = rng.next_int_bound(3) + 2;
            let s = rng.next_int_bound(64);
            let mut t = 0;
            while s + t < 64 && t < r {
                layer_blocks[(s + t) as usize] = TerracottaBand::Brown;
                t += 1;
            }
        }

        let u = rng.next_int_bound(4) + 2;
        for _ in 0..u {
            let w = rng.next_int_bound(3) + 1;
            let x = rng.next_int_bound(64);
            let mut y = 0;
            while x + y < 64 && y < w {
                layer_blocks[(x + y) as usize] = TerracottaBand::Red;
                y += 1;
            }
        }

        let z = rng.next_int_bound(3) + 3;
        let mut aa = 0i32;
        for _ in 0..z {
            aa += rng.next_int_bound(16) + 4;
            if aa < 64 {
                layer_blocks[aa as usize] = TerracottaBand::White;
                if aa > 1 && rng.next_boolean() {
                    layer_blocks[(aa - 1) as usize] = TerracottaBand::LightGray;
                }
                if aa < 63 && rng.next_boolean() {
                    layer_blocks[(aa + 1) as usize] = TerracottaBand::LightGray;
                }
            }
        }

        let mut rng2 = ChunkRandom::with_seed(seed);
        let height_cutoff_noise = OctaveSimplexNoiseSampler::from_range(&mut rng2, -3, 0);
        let height_noise = OctaveSimplexNoiseSampler::new(&mut rng2, &[0]);

        Self {
            layer_blocks,
            layer_noise,
            height_cutoff_noise,
            height_noise,
        }
    }

    #[inline]
    fn layer_block(&self, x: i32, y: i32, z: i32) -> TerracottaBand {
        let offset = (self.layer_noise.sample(x as f64 / 512.0, z as f64 / 512.0, false) * 2.0).round() as i32;
        let idx = (y + offset + 64).rem_euclid(64) as usize;
        self.layer_blocks[idx]
    }
}

/// Precomputed per-seed noise state for `FrozenOceanSurfaceBuilder`.
#[derive(Clone, Debug)]
struct FrozenOceanState {
    iceberg_noise: OctaveSimplexNoiseSampler,
    iceberg_height_noise: OctaveSimplexNoiseSampler,
}

impl FrozenOceanState {
    fn new(seed: i64) -> Self {
        let mut rng = ChunkRandom::with_seed(seed);
        let iceberg_noise = OctaveSimplexNoiseSampler::from_range(&mut rng, -3, 0);
        let iceberg_height_noise = OctaveSimplexNoiseSampler::new(&mut rng, &[0]);
        Self {
            iceberg_noise,
            iceberg_height_noise,
        }
    }
}

/// Exact port of Vanilla Minecraft 1.16.1 Overworld `SurfaceChunkGenerator` (`NoiseChunkGenerator`).
#[derive(Clone, Debug)]
pub struct NoiseChunkGenerator {
    seed: i64,
    config: NoiseConfig,
    sea_level: i32,
    bedrock_floor_y: i32,
    bedrock_ceiling_y: i32,
    default_block: BlockId,
    default_fluid: BlockId,
    lower_interpolated_noise: OctavePerlinNoiseSampler,
    upper_interpolated_noise: OctavePerlinNoiseSampler,
    interpolation_noise: OctavePerlinNoiseSampler,
    surface_depth_noise: SurfaceNoise,
    density_offset_noise: OctavePerlinNoiseSampler, // field_24776
    badlands: BadlandsState,
    frozen_ocean: FrozenOceanState,
}

impl NoiseChunkGenerator {
    /// Creates an Overworld `NoiseChunkGenerator` with exact 1.16.1 `Preset.OVERWORLD` settings.
    pub fn new_overworld(seed: i64) -> Self {
        Self::with_config(
            seed,
            NoiseConfig::overworld(),
            OVERWORLD_SEA_LEVEL,
            OVERWORLD_BEDROCK_FLOOR_Y,
            OVERWORLD_BEDROCK_CEILING_Y,
        )
    }

    /// Creates a `NoiseChunkGenerator` with custom `NoiseConfig` / sea level / bedrock bounds.
    /// Constructor RNG seeding order matches `SurfaceChunkGenerator.java` line-for-line.
    pub fn with_config(
        seed: i64,
        config: NoiseConfig,
        sea_level: i32,
        bedrock_floor_y: i32,
        bedrock_ceiling_y: i32,
    ) -> Self {
        let mut rng = ChunkRandom::with_seed(seed);
        let lower_interpolated_noise = OctavePerlinNoiseSampler::from_range(&mut rng, -15, 0);
        let upper_interpolated_noise = OctavePerlinNoiseSampler::from_range(&mut rng, -15, 0);
        let interpolation_noise = OctavePerlinNoiseSampler::from_range(&mut rng, -7, 0);
        let surface_depth_noise = if config.simplex_surface_noise {
            SurfaceNoise::Simplex(OctaveSimplexNoiseSampler::from_range(&mut rng, -3, 0))
        } else {
            SurfaceNoise::Perlin(OctavePerlinNoiseSampler::from_range(&mut rng, -3, 0))
        };
        chunk_random_consume(&mut rng, 2620);
        let density_offset_noise = OctavePerlinNoiseSampler::from_range(&mut rng, -15, 0);

        let badlands = BadlandsState::new(seed);
        let frozen_ocean = FrozenOceanState::new(seed);

        Self {
            seed,
            config,
            sea_level,
            bedrock_floor_y,
            bedrock_ceiling_y,
            default_block: BlockId::Stone,
            default_fluid: BlockId::Water,
            lower_interpolated_noise,
            upper_interpolated_noise,
            interpolation_noise,
            surface_depth_noise,
            density_offset_noise,
            badlands,
            frozen_ocean,
        }
    }

    #[inline]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    #[inline]
    pub fn sea_level(&self) -> i32 {
        self.sea_level
    }

    #[inline]
    pub fn config(&self) -> &NoiseConfig {
        &self.config
    }

    /// Exact `SurfaceChunkGenerator.sampleNoise(...)`.
    #[allow(clippy::too_many_arguments)]
    fn sample_noise_point(
        &self,
        x: i32,
        y: i32,
        z: i32,
        horizontal_scale: f64,
        vertical_scale: f64,
        horizontal_stretch: f64,
        vertical_stretch: f64,
    ) -> f64 {
        let mut h = 0.0;
        let mut l = 0.0;
        let mut m = 0.0;
        let mut n = 1.0;

        for o in 0..16 {
            let p = maintain_precision((x as f64) * horizontal_scale * n);
            let q = maintain_precision((y as f64) * vertical_scale * n);
            let r = maintain_precision((z as f64) * horizontal_scale * n);
            let s = vertical_scale * n;
            let y_max = (y as f64) * s;

            if let Some(lv) = self.lower_interpolated_noise.get_octave(o) {
                h += lv.sample(p, q, r, s, y_max) / n;
            }
            if let Some(lv2) = self.upper_interpolated_noise.get_octave(o) {
                l += lv2.sample(p, q, r, s, y_max) / n;
            }
            if o < 8 {
                if let Some(lv3) = self.interpolation_noise.get_octave(o) {
                    m += lv3.sample(
                        maintain_precision((x as f64) * horizontal_stretch * n),
                        maintain_precision((y as f64) * vertical_stretch * n),
                        maintain_precision((z as f64) * horizontal_stretch * n),
                        vertical_stretch * n,
                        (y as f64) * vertical_stretch * n,
                    ) / n;
                }
            }
            n /= 2.0;
        }

        clamped_lerp(h / 512.0, l / 512.0, (m / 10.0 + 1.0) / 2.0)
    }

    /// Exact `SurfaceChunkGenerator.method_28553(int i, int j)`.
    #[inline]
    fn sample_random_density_offset(&self, qx: i32, qz: i32) -> f64 {
        let d = self
            .density_offset_noise
            .sample_ex((qx * 200) as f64, 10.0, (qz * 200) as f64, 1.0, 0.0, true);
        let e = if d < 0.0 { -d * 0.3 } else { d };
        let g = e * 24.575625 - 2.0;
        if g < 0.0 {
            g * 0.009_486_607_142_857_142
        } else {
            g.min(1.0) * 0.006_640_625
        }
    }

    /// Exact `SurfaceChunkGenerator.sampleNoiseColumn(double[] buffer, int x, int z)`
    /// where `(qx, qz)` are 1:4 biome/noise-cell coordinates (`chunk_x * 4 + n`, `chunk_z * 4 + o`).
    pub fn sample_noise_column(
        &self,
        qx: i32,
        qz: i32,
        biomes: &OverworldBiomeSource,
        out: &mut [f64; OVERWORLD_NOISE_SIZE_Y + 1],
    ) {
        self.sample_noise_column_fn(qx, qz, |bx, bz| biomes.sample_biome_quart(bx, bz), out);
    }

    /// Allocation-returning wrapper around `sample_noise_column`.
    pub fn sample_noise_column_vec(
        &self,
        qx: i32,
        qz: i32,
        biomes: &OverworldBiomeSource,
    ) -> Vec<f64> {
        let mut buf = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        self.sample_noise_column(qx, qz, biomes, &mut buf);
        buf.to_vec()
    }

    /// Same as `sample_noise_column`, accepting a custom quart-resolution biome lookup closure.
    /// Useful for cached halo sampling and deterministic unit tests on single biomes.
    pub fn sample_noise_column_fn(
        &self,
        qx: i32,
        qz: i32,
        biome_at: impl Fn(i32, i32) -> BiomeId,
        out: &mut [f64; OVERWORLD_NOISE_SIZE_Y + 1],
    ) {
        let weights = biome_weights();
        let center_depth = biome_depth_scale(biome_at(qx, qz)).0;

        let mut scale_sum = 0.0f32;
        let mut depth_sum = 0.0f32;
        let mut weight_sum = 0.0f32;

        for o in -2i32..=2 {
            for p in -2i32..=2 {
                let (q, r) = biome_depth_scale(biome_at(qx + o, qz + p));
                let (s, t) = if self.config.amplified && q > 0.0 {
                    (1.0 + q * 2.0, 1.0 + r * 4.0)
                } else {
                    (q, r)
                };
                let w = if q > center_depth { 0.5f32 } else { 1.0f32 };
                let xx = w * weights[((o + 2) + (p + 2) * 5) as usize] / (s + 2.0f32);
                scale_sum += t * xx;
                depth_sum += s * xx;
                weight_sum += xx;
            }
        }

        let avg_depth = depth_sum / weight_sum;
        let avg_scale = scale_sum / weight_sum;
        let aa = (avg_depth * 0.5f32 - 0.125f32) as f64;
        let ab = (avg_scale * 0.9f32 + 0.1f32) as f64;
        let d = aa * 0.265625;
        let e = 96.0 / ab;

        let ae = 684.412 * self.config.sampling.xz_scale;
        let af = 684.412 * self.config.sampling.y_scale;
        let ag = ae / self.config.sampling.xz_factor;
        let ah = af / self.config.sampling.y_factor;
        let ai = self.config.top_slide.target as f64;
        let aj = self.config.top_slide.size as f64;
        let ak = self.config.top_slide.offset as f64;
        let al = self.config.bottom_slide.target as f64;
        let am = self.config.bottom_slide.size as f64;
        let an = self.config.bottom_slide.offset as f64;
        let ao = if self.config.random_density_offset {
            self.sample_random_density_offset(qx, qz)
        } else {
            0.0
        };
        let ap = self.config.density_factor;
        let aq = self.config.density_offset;

        let noise_size_y = OVERWORLD_NOISE_SIZE_Y;
        for ar in 0..=noise_size_y {
            let mut density = self.sample_noise_point(qx, ar as i32, qz, ae, af, ag, ah);
            let at = 1.0 - (ar as f64) * 2.0 / (noise_size_y as f64) + ao;
            let au = at * ap + aq;
            let av = (au + d) * e;
            if av > 0.0 {
                density += av * 4.0;
            } else {
                density += av;
            }
            if aj > 0.0 {
                let aw = ((noise_size_y as f64) - (ar as f64) - ak) / aj;
                density = clamped_lerp(ai, density, aw);
            }
            if am > 0.0 {
                let ax = ((ar as f64) - an) / am;
                density = clamped_lerp(al, density, ax);
            }
            out[ar] = density;
        }
    }

    #[inline]
    fn block_for_density(&self, density: f64, y: i32) -> BlockId {
        if density > 0.0 {
            self.default_block
        } else if y < self.sea_level {
            self.default_fluid
        } else {
            BlockId::Air
        }
    }

    /// Exact `WORLD_SURFACE_WG` and `OCEAN_FLOOR_WG` heights at world block `(x, z)`.
    /// Mirrors `SurfaceChunkGenerator.sampleHeightmap(...)`.
    pub fn estimate_surface_height(&self, x: i32, z: i32, biomes: &OverworldBiomeSource) -> SurfaceHeights {
        self.estimate_surface_height_fn(x, z, |qx, qz| biomes.sample_biome_quart(qx, qz))
    }

    /// Same as `estimate_surface_height`, accepting a custom quart-resolution biome lookup closure.
    pub fn estimate_surface_height_fn(
        &self,
        x: i32,
        z: i32,
        biome_at: impl Fn(i32, i32) -> BiomeId,
    ) -> SurfaceHeights {
        let hres = OVERWORLD_HORIZONTAL_RES as i32;
        let vres = OVERWORLD_VERTICAL_RES;
        let k = x.div_euclid(hres);
        let l = z.div_euclid(hres);
        let m = x.rem_euclid(hres);
        let n = z.rem_euclid(hres);
        let dx = (m as f64) / (hres as f64);
        let dz = (n as f64) / (hres as f64);

        let mut c00 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c01 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c10 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c11 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        self.sample_noise_column_fn(k, l, &biome_at, &mut c00);
        self.sample_noise_column_fn(k, l + 1, &biome_at, &mut c01);
        self.sample_noise_column_fn(k + 1, l, &biome_at, &mut c10);
        self.sample_noise_column_fn(k + 1, l + 1, &biome_at, &mut c11);

        let mut world_surface_wg = 0i32;
        let mut ocean_floor_wg = 0i32;
        let mut found_ws = false;
        let mut found_of = false;

        for o in (0..OVERWORLD_NOISE_SIZE_Y).rev() {
            let f = c00[o];
            let g = c01[o];
            let h = c10[o];
            let p = c11[o];
            let q = c00[o + 1];
            let r = c01[o + 1];
            let s = c10[o + 1];
            let t = c11[o + 1];

            for u in (0..vres).rev() {
                let dy = (u as f64) / (vres as f64);
                let w = lerp3(dy, dx, dz, f, q, h, s, g, r, p, t);
                let y = (o * vres + u) as i32;
                let block = self.block_for_density(w, y);

                if !found_ws && block != BlockId::Air {
                    world_surface_wg = y + 1;
                    found_ws = true;
                }
                if !found_of && block.is_solid() {
                    ocean_floor_wg = y + 1;
                    found_of = true;
                }
                if found_ws && found_of {
                    return SurfaceHeights {
                        world_surface_wg,
                        ocean_floor_wg,
                    };
                }
            }
        }

        SurfaceHeights {
            world_surface_wg,
            ocean_floor_wg,
        }
    }

    #[inline]
    pub fn world_surface_wg(&self, x: i32, z: i32, biomes: &OverworldBiomeSource) -> i32 {
        self.estimate_surface_height(x, z, biomes).world_surface_wg
    }

    #[inline]
    pub fn ocean_floor_wg(&self, x: i32, z: i32, biomes: &OverworldBiomeSource) -> i32 {
        self.estimate_surface_height(x, z, biomes).ocean_floor_wg
    }

    /// Exact `SurfaceChunkGenerator.populateNoise(...)` (without structure terrain adaptation).
    /// Returns `(world_surface_wg, ocean_floor_wg)` indexed by `(lz << 4) | lx`.
    pub fn populate_noise(
        &self,
        chunk: &mut Chunk,
        biomes: &OverworldBiomeSource,
    ) -> ([i32; 256], [i32; 256]) {
        self.populate_noise_fn(chunk, |qx, qz| biomes.sample_biome_quart(qx, qz))
    }

    /// Same as `populate_noise`, accepting a custom quart-resolution biome lookup closure.
    pub fn populate_noise_fn(
        &self,
        chunk: &mut Chunk,
        biome_at: impl Fn(i32, i32) -> BiomeId,
    ) -> ([i32; 256], [i32; 256]) {
        let cx = chunk.cx;
        let cz = chunk.cz;
        let nsx = OVERWORLD_NOISE_SIZE_X;
        let nsy = OVERWORLD_NOISE_SIZE_Y;
        let nsz = OVERWORLD_NOISE_SIZE_Z;
        let hres = OVERWORLD_HORIZONTAL_RES;
        let vres = OVERWORLD_VERTICAL_RES;

        // Pre-sample the quart biome halo once:
        // noise cells span qx in [cx*4 - 2 ..= cx*4 + 4 + 2] (9×9 quarts)
        let qx0 = cx * (nsx as i32) - 2;
        let qz0 = cz * (nsz as i32) - 2;
        let halo_w = nsx + 1 + 4; // 9
        let halo_h = nsz + 1 + 4; // 9
        let mut halo = vec![BiomeId::PLAINS; halo_w * halo_h];
        for dz in 0..halo_h {
            for dx in 0..halo_w {
                halo[dz * halo_w + dx] = biome_at(qx0 + dx as i32, qz0 + dz as i32);
            }
        }
        let halo_at = |qx: i32, qz: i32| -> BiomeId {
            let ix = (qx - qx0) as usize;
            let iz = (qz - qz0) as usize;
            halo[iz * halo_w + ix]
        };

        // Populate chunk biome grid (block -> quart matches OverworldBiomeSource::sample_biome).
        for lz in 0..16 {
            for lx in 0..16 {
                let wx = cx * 16 + lx as i32;
                let wz = cz * 16 + lz as i32;
                chunk.biomes[(lz << 4) | lx] = halo_at(wx >> 2, wz >> 2);
            }
        }

        let mut slice0 = vec![[0.0f64; OVERWORLD_NOISE_SIZE_Y + 1]; nsz + 1];
        let mut slice1 = vec![[0.0f64; OVERWORLD_NOISE_SIZE_Y + 1]; nsz + 1];

        for m in 0..=nsz {
            self.sample_noise_column_fn(
                cx * (nsx as i32),
                cz * (nsz as i32) + m as i32,
                halo_at,
                &mut slice0[m],
            );
        }

        let mut world_surface_wg = [0i32; 256];
        let mut ocean_floor_wg = [0i32; 256];

        for n in 0..nsx {
            for o in 0..=nsz {
                self.sample_noise_column_fn(
                    cx * (nsx as i32) + n as i32 + 1,
                    cz * (nsz as i32) + o as i32,
                    halo_at,
                    &mut slice1[o],
                );
            }

            for p in 0..nsz {
                for q in (0..nsy).rev() {
                    let d = slice0[p][q];
                    let e = slice0[p + 1][q];
                    let f = slice1[p][q];
                    let g = slice1[p + 1][q];
                    let h = slice0[p][q + 1];
                    let r = slice0[p + 1][q + 1];
                    let s = slice1[p][q + 1];
                    let t = slice1[p + 1][q + 1];

                    for u in (0..vres).rev() {
                        let y = q * vres + u;
                        let dy = (u as f64) / (vres as f64);
                        let z = lerp(dy, d, h);
                        let aa = lerp(dy, f, s);
                        let ab = lerp(dy, e, r);
                        let ac = lerp(dy, g, t);

                        for ad in 0..hres {
                            let lx = n * hres + ad;
                            let dx = (ad as f64) / (hres as f64);
                            let ah = lerp(dx, z, aa);
                            let ai = lerp(dx, ab, ac);

                            for aj in 0..hres {
                                let lz = p * hres + aj;
                                let dz = (aj as f64) / (hres as f64);
                                let an = lerp(dz, ah, ai);
                                let ao = (an / 200.0).clamp(-1.0, 1.0);
                                let ao = ao / 2.0 - ao * ao * ao / 24.0;
                                let block = self.block_for_density(ao, y as i32);
                                if block != BlockId::Air {
                                    chunk.set_block(lx, y, lz, block);
                                    let idx = (lz << 4) | lx;
                                    let hval = (y + 1) as i32;
                                    if hval > world_surface_wg[idx] {
                                        world_surface_wg[idx] = hval;
                                    }
                                    if block.is_solid() && hval > ocean_floor_wg[idx] {
                                        ocean_floor_wg[idx] = hval;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            std::mem::swap(&mut slice0, &mut slice1);
        }

        (world_surface_wg, ocean_floor_wg)
    }

    /// Exact `SurfaceChunkGenerator.buildSurface(...)` followed by `buildBedrock(...)`.
    pub fn build_surface(
        &self,
        chunk: &mut Chunk,
        world_surface_wg: &[i32; 256],
    ) {
        let mut rng = ChunkRandom::new();
        rng.set_terrain_seed(chunk.cx, chunk.cz);
        let x0 = chunk.cx * 16;
        let z0 = chunk.cz * 16;

        for m in 0..16usize {
            for n in 0..16usize {
                let wx = x0 + m as i32;
                let wz = z0 + n as i32;
                let height = world_surface_wg[(n << 4) | m] + 1;
                let noise = self
                    .surface_depth_noise
                    .sample_surface(wx as f64 * 0.0625, wz as f64 * 0.0625, 0.0625, m as f64 * 0.0625)
                    * 15.0;
                let biome = chunk.biome_at(m, n);
                self.apply_surface_builder(chunk, &mut rng, biome, wx, wz, height, noise);
            }
        }

        self.build_bedrock(chunk, &mut rng);
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_surface_builder(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        biome: BiomeId,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
    ) {
        let spec = biome_surface_spec(biome);
        match spec.builder {
            SurfaceBuilderKind::Default => {
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, spec.config);
            }
            SurfaceBuilderKind::Mountain => {
                let cfg = if noise > 1.0 {
                    TernarySurfaceConfig::STONE
                } else {
                    TernarySurfaceConfig::GRASS
                };
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, cfg);
            }
            SurfaceBuilderKind::GravellyMountain => {
                let cfg = if noise < -1.0 || noise > 2.0 {
                    TernarySurfaceConfig::GRAVEL
                } else if noise > 1.0 {
                    TernarySurfaceConfig::STONE
                } else {
                    TernarySurfaceConfig::GRASS
                };
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, cfg);
            }
            SurfaceBuilderKind::GiantTreeTaiga => {
                let cfg = if noise > 1.75 {
                    TernarySurfaceConfig::COARSE_DIRT
                } else if noise > -0.95 {
                    TernarySurfaceConfig::PODZOL
                } else {
                    TernarySurfaceConfig::GRASS
                };
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, cfg);
            }
            SurfaceBuilderKind::ShatteredSavanna => {
                let cfg = if noise > 1.75 {
                    TernarySurfaceConfig::STONE
                } else if noise > -0.5 {
                    TernarySurfaceConfig::COARSE_DIRT
                } else {
                    TernarySurfaceConfig::GRASS
                };
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, cfg);
            }
            SurfaceBuilderKind::Swamp => {
                let e = foliage_noise().sample(x as f64 * 0.25, z as f64 * 0.25, false);
                if e > 0.0 {
                    let lx = (x & 15) as usize;
                    let lz = (z & 15) as usize;
                    for p in (0..=height.min(255)).rev() {
                        let b = chunk.get_block(lx, p as usize, lz);
                        if b != BlockId::Air {
                            if p == 62 && b != self.default_fluid {
                                chunk.set_block(lx, p as usize, lz, self.default_fluid);
                            }
                            break;
                        }
                    }
                }
                self.build_default_surface(chunk, rng, biome, x, z, height, noise, spec.config);
            }
            SurfaceBuilderKind::Badlands => {
                self.build_badlands_surface(chunk, rng, x, z, height, noise, spec.config);
            }
            SurfaceBuilderKind::WoodedBadlands => {
                self.build_wooded_badlands_surface(chunk, rng, x, z, height, noise, spec.config);
            }
            SurfaceBuilderKind::ErodedBadlands => {
                self.build_eroded_badlands_surface(chunk, rng, x, z, height, noise, spec.config);
            }
            SurfaceBuilderKind::FrozenOcean => {
                self.build_frozen_ocean_surface(chunk, rng, biome, x, z, height, noise, spec.config);
            }
        }
    }

    /// Exact port of `DefaultSurfaceBuilder.generate(...)`.
    #[allow(clippy::too_many_arguments)]
    fn build_default_surface(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        biome: BiomeId,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
        cfg: TernarySurfaceConfig,
    ) {
        let mut top = cfg.top;
        let mut under = cfg.under;
        let mut run = -1i32;
        let run_len = (noise / 3.0 + 3.0 + rng.next_double() * 0.25) as i32;
        let lx = (x & 15) as usize;
        let lz = (z & 15) as usize;
        let sea_level = self.sea_level;

        for q in (0..=height.min(255)).rev() {
            let cur = chunk.get_block(lx, q as usize, lz);
            if cur == BlockId::Air {
                run = -1;
            } else if cur == self.default_block {
                if run == -1 {
                    if run_len <= 0 {
                        top = BlockId::Air;
                        under = self.default_block;
                    } else if q >= sea_level - 4 && q <= sea_level + 1 {
                        top = cfg.top;
                        under = cfg.under;
                    }

                    if q < sea_level && top == BlockId::Air {
                        if biome_temperature_at(biome, x, q, z) < 0.15 {
                            top = BlockId::Ice;
                        } else {
                            top = self.default_fluid;
                        }
                    }

                    run = run_len;
                    if q >= sea_level - 1 {
                        chunk.set_block(lx, q as usize, lz, top);
                    } else if q < sea_level - 7 - run_len {
                        top = BlockId::Air;
                        under = self.default_block;
                        chunk.set_block(lx, q as usize, lz, cfg.underwater);
                    } else {
                        chunk.set_block(lx, q as usize, lz, under);
                    }
                } else if run > 0 {
                    run -= 1;
                    chunk.set_block(lx, q as usize, lz, under);
                    if run == 0 && (under == BlockId::Sand || under == BlockId::RedSand) && run_len > 1 {
                        run = rng.next_int_bound(4) + (q - 63).max(0);
                        under = if under == BlockId::RedSand {
                            BlockId::RedSandstone
                        } else {
                            BlockId::Sandstone
                        };
                    }
                }
            }
        }
    }

    /// Exact port of `BadlandsSurfaceBuilder.generate(...)`.
    #[allow(clippy::too_many_arguments)]
    fn build_badlands_surface(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
        cfg: TernarySurfaceConfig,
    ) {
        let lx = (x & 15) as usize;
        let lz = (z & 15) as usize;
        let mut top = TerracottaBand::White.to_block_id();
        let mut under = cfg.under;
        let p = (noise / 3.0 + 3.0 + rng.next_double() * 0.25) as i32;
        let bl = (noise / 3.0 * std::f64::consts::PI).cos() > 0.0;
        let mut q = -1i32;
        let mut bl2 = false;
        let mut r = 0i32;
        let sea_level = self.sea_level;

        for s in (0..=height.min(255)).rev() {
            if r >= 15 {
                break;
            }
            let cur = chunk.get_block(lx, s as usize, lz);
            if cur == BlockId::Air {
                q = -1;
            } else if cur == self.default_block {
                if q == -1 {
                    bl2 = false;
                    if p <= 0 {
                        top = BlockId::Air;
                        under = self.default_block;
                    } else if s >= sea_level - 4 && s <= sea_level + 1 {
                        top = TerracottaBand::White.to_block_id();
                        under = cfg.under;
                    }
                    if s < sea_level && top == BlockId::Air {
                        top = self.default_fluid;
                    }

                    q = p + (s - sea_level).max(0);
                    if s >= sea_level - 1 {
                        if s <= sea_level + 3 + p {
                            chunk.set_block(lx, s as usize, lz, cfg.top);
                            bl2 = true;
                        } else {
                            let band = if !(64..=127).contains(&s) {
                                TerracottaBand::Orange
                            } else if bl {
                                TerracottaBand::Terracotta
                            } else {
                                self.badlands.layer_block(x, s, z)
                            };
                            chunk.set_block(lx, s as usize, lz, band.to_block_id());
                        }
                    } else {
                        let out_block = if under == BlockId::Terracotta {
                            TerracottaBand::Orange.to_block_id()
                        } else {
                            under
                        };
                        chunk.set_block(lx, s as usize, lz, out_block);
                    }
                } else if q > 0 {
                    q -= 1;
                    let out_block = if bl2 {
                        TerracottaBand::Orange.to_block_id()
                    } else {
                        self.badlands.layer_block(x, s, z).to_block_id()
                    };
                    chunk.set_block(lx, s as usize, lz, out_block);
                }
                r += 1;
            }
        }
        let _ = top;
    }

    /// Exact port of `WoodedBadlandsSurfaceBuilder.generate(...)`.
    #[allow(clippy::too_many_arguments)]
    fn build_wooded_badlands_surface(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
        cfg: TernarySurfaceConfig,
    ) {
        let lx = (x & 15) as usize;
        let lz = (z & 15) as usize;
        let mut top = TerracottaBand::White.to_block_id();
        let mut under = cfg.under;
        let p = (noise / 3.0 + 3.0 + rng.next_double() * 0.25) as i32;
        let bl = (noise / 3.0 * std::f64::consts::PI).cos() > 0.0;
        let mut q = -1i32;
        let mut bl2 = false;
        let mut r = 0i32;
        let sea_level = self.sea_level;

        for s in (0..=height.min(255)).rev() {
            if r >= 15 {
                break;
            }
            let cur = chunk.get_block(lx, s as usize, lz);
            if cur == BlockId::Air {
                q = -1;
            } else if cur == self.default_block {
                if q == -1 {
                    bl2 = false;
                    if p <= 0 {
                        top = BlockId::Air;
                        under = self.default_block;
                    } else if s >= sea_level - 4 && s <= sea_level + 1 {
                        top = TerracottaBand::White.to_block_id();
                        under = cfg.under;
                    }
                    if s < sea_level && top == BlockId::Air {
                        top = self.default_fluid;
                    }

                    q = p + (s - sea_level).max(0);
                    if s < sea_level - 1 {
                        let out_block = if under == TerracottaBand::White.to_block_id() {
                            TerracottaBand::Orange.to_block_id()
                        } else {
                            under
                        };
                        chunk.set_block(lx, s as usize, lz, out_block);
                    } else if s > 86 + p * 2 {
                        let b = if bl {
                            BlockId::CoarseDirt
                        } else {
                            BlockId::GrassBlock
                        };
                        chunk.set_block(lx, s as usize, lz, b);
                    } else if s <= sea_level + 3 + p {
                        chunk.set_block(lx, s as usize, lz, cfg.top);
                        bl2 = true;
                    } else {
                        let band = if !(64..=127).contains(&s) {
                            TerracottaBand::Orange
                        } else if bl {
                            TerracottaBand::Terracotta
                        } else {
                            self.badlands.layer_block(x, s, z)
                        };
                        chunk.set_block(lx, s as usize, lz, band.to_block_id());
                    }
                } else if q > 0 {
                    q -= 1;
                    let out_block = if bl2 {
                        TerracottaBand::Orange.to_block_id()
                    } else {
                        self.badlands.layer_block(x, s, z).to_block_id()
                    };
                    chunk.set_block(lx, s as usize, lz, out_block);
                }
                r += 1;
            }
        }
        let _ = top;
    }

    /// Exact port of `ErodedBadlandsSurfaceBuilder.generate(...)`.
    #[allow(clippy::too_many_arguments)]
    fn build_eroded_badlands_surface(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
        cfg: TernarySurfaceConfig,
    ) {
        let mut e = 0.0;
        let f = noise
            .abs()
            .min(self.badlands.height_cutoff_noise.sample(x as f64 * 0.25, z as f64 * 0.25, false) * 15.0);
        if f > 0.0 {
            let h = self
                .badlands
                .height_noise
                .sample(x as f64 * 0.001_953_125, z as f64 * 0.001_953_125, false)
                .abs();
            e = f * f * 2.5;
            let n = (h * 50.0).ceil() + 14.0;
            if e > n {
                e = n;
            }
            e += 64.0;
        }

        let lx = (x & 15) as usize;
        let lz = (z & 15) as usize;
        let mut top = TerracottaBand::White.to_block_id();
        let mut under = cfg.under;
        let q = (noise / 3.0 + 3.0 + rng.next_double() * 0.25) as i32;
        let bl = (noise / 3.0 * std::f64::consts::PI).cos() > 0.0;
        let mut r = -1i32;
        let mut bl2 = false;
        let sea_level = self.sea_level;
        let start_y = height.max(e as i32 + 1).min(255);

        for s in (0..=start_y).rev() {
            if chunk.get_block(lx, s as usize, lz) == BlockId::Air && s < e as i32 {
                chunk.set_block(lx, s as usize, lz, self.default_block);
            }
            let cur = chunk.get_block(lx, s as usize, lz);
            if cur == BlockId::Air {
                r = -1;
            } else if cur == self.default_block {
                if r == -1 {
                    bl2 = false;
                    if q <= 0 {
                        top = BlockId::Air;
                        under = self.default_block;
                    } else if s >= sea_level - 4 && s <= sea_level + 1 {
                        top = TerracottaBand::White.to_block_id();
                        under = cfg.under;
                    }
                    if s < sea_level && top == BlockId::Air {
                        top = self.default_fluid;
                    }

                    r = q + (s - sea_level).max(0);
                    if s >= sea_level - 1 {
                        if s > sea_level + 3 + q {
                            let band = if !(64..=127).contains(&s) {
                                TerracottaBand::Orange
                            } else if bl {
                                TerracottaBand::Terracotta
                            } else {
                                self.badlands.layer_block(x, s, z)
                            };
                            chunk.set_block(lx, s as usize, lz, band.to_block_id());
                        } else {
                            chunk.set_block(lx, s as usize, lz, cfg.top);
                            bl2 = true;
                        }
                    } else {
                        let out_block = if under == BlockId::Terracotta {
                            TerracottaBand::Orange.to_block_id()
                        } else {
                            under
                        };
                        chunk.set_block(lx, s as usize, lz, out_block);
                    }
                } else if r > 0 {
                    r -= 1;
                    let out_block = if bl2 {
                        TerracottaBand::Orange.to_block_id()
                    } else {
                        self.badlands.layer_block(x, s, z).to_block_id()
                    };
                    chunk.set_block(lx, s as usize, lz, out_block);
                }
            }
        }
        let _ = top;
    }

    /// Exact port of `FrozenOceanSurfaceBuilder.generate(...)`.
    #[allow(clippy::too_many_arguments)]
    fn build_frozen_ocean_surface(
        &self,
        chunk: &mut Chunk,
        rng: &mut ChunkRandom,
        biome: BiomeId,
        x: i32,
        z: i32,
        height: i32,
        noise: f64,
        cfg: TernarySurfaceConfig,
    ) {
        let mut e = 0.0;
        let mut f = 0.0;
        let sea_level = self.sea_level;
        let temp63 = biome_temperature_at(biome, x, 63, z);
        let h = noise
            .abs()
            .min(self.frozen_ocean.iceberg_noise.sample(x as f64 * 0.1, z as f64 * 0.1, false) * 15.0);
        if h > 1.8 {
            let o = self
                .frozen_ocean
                .iceberg_height_noise
                .sample(x as f64 * 0.097_656_25, z as f64 * 0.097_656_25, false)
                .abs();
            e = h * h * 1.2;
            let p = (o * 40.0).ceil() + 14.0;
            if e > p {
                e = p;
            }
            if temp63 > 0.1 {
                e -= 2.0;
            }
            if e > 2.0 {
                f = (sea_level as f64) - e - 7.0;
                e += sea_level as f64;
            } else {
                e = 0.0;
            }
        }

        let lx = (x & 15) as usize;
        let lz = (z & 15) as usize;
        let mut under = cfg.under;
        let mut top = cfg.top;
        let s = (noise / 3.0 + 3.0 + rng.next_double() * 0.25) as i32;
        let mut t = -1i32;
        let mut u = 0i32;
        let v = 2 + rng.next_int_bound(4);
        let w = sea_level + 18 + rng.next_int_bound(10);
        let start_y = height.max(e as i32 + 1).min(255);

        for y in (0..=start_y).rev() {
            let cur_pre = chunk.get_block(lx, y as usize, lz);
            if cur_pre == BlockId::Air && y < e as i32 && rng.next_double() > 0.01 {
                chunk.set_block(lx, y as usize, lz, BlockId::PackedIce);
            } else if cur_pre == BlockId::Water
                && y > f as i32
                && y < sea_level
                && f != 0.0
                && rng.next_double() > 0.15
            {
                chunk.set_block(lx, y as usize, lz, BlockId::PackedIce);
            }

            let cur = chunk.get_block(lx, y as usize, lz);
            if cur == BlockId::Air {
                t = -1;
            } else if cur == self.default_block {
                if t == -1 {
                    if s <= 0 {
                        top = BlockId::Air;
                        under = self.default_block;
                    } else if y >= sea_level - 4 && y <= sea_level + 1 {
                        top = cfg.top;
                        under = cfg.under;
                    }
                    if y < sea_level && top == BlockId::Air {
                        if biome_temperature_at(biome, x, y, z) < 0.15 {
                            top = BlockId::Ice;
                        } else {
                            top = self.default_fluid;
                        }
                    }

                    t = s;
                    if y >= sea_level - 1 {
                        chunk.set_block(lx, y as usize, lz, top);
                    } else if y < sea_level - 7 - s {
                        top = BlockId::Air;
                        under = self.default_block;
                        chunk.set_block(lx, y as usize, lz, BlockId::Gravel);
                    } else {
                        chunk.set_block(lx, y as usize, lz, under);
                    }
                } else if t > 0 {
                    t -= 1;
                    chunk.set_block(lx, y as usize, lz, under);
                    if t == 0 && under == BlockId::Sand && s > 1 {
                        t = rng.next_int_bound(4) + (y - 63).max(0);
                        under = BlockId::Sandstone;
                    }
                }
            } else if cur == BlockId::PackedIce && u <= v && y > w {
                chunk.set_block(lx, y as usize, lz, BlockId::SnowBlock);
                u += 1;
            }
        }
    }

    /// Exact port of `SurfaceChunkGenerator.buildBedrock(Chunk chunk, Random random)`.
    /// Iterates `z` outer, `x` inner (matching `BlockPos.iterate`).
    pub fn build_bedrock(&self, chunk: &mut Chunk, rng: &mut ChunkRandom) {
        let height = self.config.height;
        let floor_y = self.bedrock_floor_y;
        let ceiling_y = height - 1 - self.bedrock_ceiling_y;
        let do_ceiling = ceiling_y + 4 >= 0 && ceiling_y < height;
        let do_floor = floor_y + 4 >= 0 && floor_y < height;

        if !do_ceiling && !do_floor {
            return;
        }

        for lz in 0..16usize {
            for lx in 0..16usize {
                if do_ceiling {
                    for n in 0..5i32 {
                        if n <= rng.next_int_bound(5) {
                            let y = ceiling_y - n;
                            if (0..height).contains(&y) {
                                chunk.set_block(lx, y as usize, lz, BlockId::Bedrock);
                            }
                        }
                    }
                }
                if do_floor {
                    for o in (0..5i32).rev() {
                        if o <= rng.next_int_bound(5) {
                            let y = floor_y + o;
                            if (0..height).contains(&y) {
                                chunk.set_block(lx, y as usize, lz, BlockId::Bedrock);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Generates base terrain (Stone/Water/Air), real Vanilla surface strata, and bedrock
    /// for chunk `(chunk_x, chunk_z)`.
    pub fn build_chunk_terrain_and_surface(
        &self,
        chunk_x: i32,
        chunk_z: i32,
        biomes: &OverworldBiomeSource,
    ) -> ChunkData {
        let mut chunk = Chunk::empty(chunk_x, chunk_z);
        let (ws_wg, _of_wg) = self.populate_noise(&mut chunk, biomes);
        self.build_surface(&mut chunk, &ws_wg);
        chunk.recompute_heightmap_and_sky_light();
        chunk
    }
}

/// Convenience free function constructing an Overworld `NoiseChunkGenerator` from `biomes.seed()`
/// and building chunk `(chunk_x, chunk_z)`.
pub fn build_chunk_terrain_and_surface(
    chunk_x: i32,
    chunk_z: i32,
    biomes: &OverworldBiomeSource,
) -> ChunkData {
    NoiseChunkGenerator::new_overworld(biomes.seed())
        .build_chunk_terrain_and_surface(chunk_x, chunk_z, biomes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overworld_constants_and_weights() {
        assert_eq!(OVERWORLD_SEA_LEVEL, 63);
        assert_eq!(OVERWORLD_HEIGHT, 256);
        assert_eq!(OVERWORLD_HORIZONTAL_RES, 4);
        assert_eq!(OVERWORLD_VERTICAL_RES, 8);
        assert_eq!(OVERWORLD_NOISE_SIZE_X, 4);
        assert_eq!(OVERWORLD_NOISE_SIZE_Y, 32);
        assert_eq!(OVERWORLD_NOISE_SIZE_Z, 4);
        let w = biome_weights();
        // Center weight: 10 / sqrt(0.2)
        let center = 10.0f32 / 0.2f32.sqrt();
        assert!((w[12] - center).abs() < 1e-5);
        // Symmetric across quadrants
        assert!((w[0] - w[24]).abs() < 1e-6);
        assert!((w[4] - w[20]).abs() < 1e-6);
    }

    #[test]
    fn shattered_savanna_depth_scale_override() {
        let (d, s) = biome_depth_scale(BiomeId::SHATTERED_SAVANNA);
        assert!((d - 0.3625).abs() < 1e-6);
        assert!((s - 1.225).abs() < 1e-6);
    }

    #[test]
    fn deterministic_chunk_generation_and_sea_level() {
        let seed = 42i64;
        let biomes = OverworldBiomeSource::new(seed);
        let gen = NoiseChunkGenerator::new_overworld(seed);

        let c1 = gen.build_chunk_terrain_and_surface(0, 0, &biomes);
        let c2 = gen.build_chunk_terrain_and_surface(0, 0, &biomes);

        for y in 0..256 {
            for lz in 0..16 {
                for lx in 0..16 {
                    assert_eq!(c1.get_block(lx, y, lz), c2.get_block(lx, y, lz));
                }
            }
        }
        // Bedrock layer at y=0 must be solid bedrock everywhere.
        for lz in 0..16 {
            for lx in 0..16 {
                assert_eq!(c1.get_block(lx, 0, lz), BlockId::Bedrock);
            }
        }
    }

    #[test]
    fn ocean_floor_below_63_and_mountains_above_80() {
        let gen = NoiseChunkGenerator::new_overworld(12345);

        let mut ocean_max_floor = 0;
        let mut ocean_water_surface = 0;
        for z in 0..16 {
            for x in 0..16 {
                let h = gen.estimate_surface_height_fn(x, z, |_, _| BiomeId::DEEP_OCEAN);
                ocean_max_floor = ocean_max_floor.max(h.ocean_floor_wg);
                ocean_water_surface = ocean_water_surface.max(h.world_surface_wg);
            }
        }
        assert!(
            ocean_max_floor < 63,
            "expected deep ocean floor < 63, got {ocean_max_floor}"
        );
        assert_eq!(
            ocean_water_surface, 63,
            "expected ocean water surface WG == 63, got {ocean_water_surface}"
        );

        let mut mountain_max = 0;
        for z in 0..64 {
            for x in 0..64 {
                let h = gen.estimate_surface_height_fn(x, z, |_, _| BiomeId::MOUNTAINS);
                mountain_max = mountain_max.max(h.ocean_floor_wg);
            }
        }
        assert!(
            mountain_max > 80,
            "expected mountains height > 80, got {mountain_max}"
        );
    }

    #[test]
    fn real_world_biome_column_matches_noise_chunk() {
        let seed = 42i64;
        let biomes = OverworldBiomeSource::new(seed);
        let gen = NoiseChunkGenerator::new_overworld(seed);
        let chunk = gen.build_chunk_terrain_and_surface(0, 0, &biomes);

        // Verify surface heightmap matches estimate_surface_height within surface builder rules
        for lz in [0usize, 7, 15] {
            for lx in [0usize, 8, 15] {
                let est = gen.estimate_surface_height(lx as i32, lz as i32, &biomes);
                let top_y = chunk.surface_y(lx, lz) as i32 + 1;
                // Eroded badlands / frozen ocean can raise spires/icebergs above stone surface
                assert!(
                    (top_y - est.world_surface_wg).abs() <= 4 || chunk.biome_at(lx, lz) == BiomeId::FROZEN_OCEAN || chunk.biome_at(lx, lz) == BiomeId::DEEP_FROZEN_OCEAN || chunk.biome_at(lx, lz) == BiomeId::ERODED_BADLANDS,
                    "chunk ({lx},{lz}) top_y={top_y} vs est_ws={}",
                    est.world_surface_wg
                );
            }
        }
    }
}
