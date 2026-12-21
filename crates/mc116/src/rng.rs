//! Exact Minecraft 1.16.1 PRNG primitives:
//! - `JavaRandom` (`java.util.Random` 48-bit LCG)
//! - `SeedMixer` (`net.minecraft.world.biome.source.SeedMixer` + `CachingLayerContext` salt mixing)
//! - `ChunkRandom` (`net.minecraft.world.gen.ChunkRandom`)
//! - `PerlinNoiseSampler` (`net.minecraft.util.math.noise.PerlinNoiseSampler`)

use serde::{Deserialize, Serialize};

pub const LCG_MULTIPLIER: u64 = 0x5DEE_CE66_D;
pub const LCG_ADDEND: u64 = 0xB;
pub const LCG_MASK: u64 = (1u64 << 48) - 1;

/// Exact implementation of `java.util.Random` (48-bit Linear Congruential Generator).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JavaRandom {
    state: u64,
}

impl JavaRandom {
    #[inline]
    pub fn new(seed: i64) -> Self {
        Self {
            state: ((seed as u64) ^ LCG_MULTIPLIER) & LCG_MASK,
        }
    }

    #[inline]
    pub fn set_seed(&mut self, seed: i64) {
        self.state = ((seed as u64) ^ LCG_MULTIPLIER) & LCG_MASK;
    }

    #[inline]
    pub fn raw_state(&self) -> u64 {
        self.state
    }

    #[inline]
    pub fn next(&mut self, bits: i32) -> i32 {
        self.state = (self.state.wrapping_mul(LCG_MULTIPLIER).wrapping_add(LCG_ADDEND)) & LCG_MASK;
        (self.state >> (48 - bits)) as i32
    }

    #[inline]
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// Exact `java.util.Random.nextInt(int bound)`.
    /// Panics if `bound <= 0`.
    #[inline]
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let b = bound;
        if (b & -b) == b {
            // Power of two fast path: (int)((bound * (long)next(31)) >> 31)
            return (((b as i64).wrapping_mul(self.next(31) as i64)) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % b;
            if bits.wrapping_sub(val).wrapping_add(b - 1) >= 0 {
                return val;
            }
        }
    }

    #[inline]
    pub fn next_long(&mut self) -> i64 {
        let hi = self.next(32) as i64;
        let lo = self.next(32) as i64;
        (hi << 32).wrapping_add(lo)
    }

    #[inline]
    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    #[inline]
    pub fn next_float(&mut self) -> f32 {
        (self.next(24) as f32) / ((1u32 << 24) as f32)
    }

    #[inline]
    pub fn next_double(&mut self) -> f64 {
        let hi = (self.next(26) as i64) << 27;
        let lo = self.next(27) as i64;
        (hi.wrapping_add(lo) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

/// Exact `net.minecraft.world.biome.source.SeedMixer` and `CachingLayerContext` salt mixing.
pub struct SeedMixer;

impl SeedMixer {
    pub const MUL: i64 = 6_364_136_223_846_793_005;
    pub const INC: i64 = 1_442_695_040_888_963_407;

    #[inline]
    pub fn mix_seed(mut seed: i64, salt: i64) -> i64 {
        seed = seed.wrapping_mul(seed.wrapping_mul(Self::MUL).wrapping_add(Self::INC));
        seed.wrapping_add(salt)
    }

    /// Exact `CachingLayerContext.addSalt(worldSeed, layerSalt)`.
    #[inline]
    pub fn add_salt(world_seed: i64, layer_salt: i64) -> i64 {
        let mut n = layer_salt;
        n = Self::mix_seed(n, layer_salt);
        n = Self::mix_seed(n, layer_salt);
        n = Self::mix_seed(n, layer_salt);
        let mut o = world_seed;
        o = Self::mix_seed(o, n);
        o = Self::mix_seed(o, n);
        Self::mix_seed(o, n)
    }
}

/// Exact `net.minecraft.world.gen.ChunkRandom` wrapper around `JavaRandom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkRandom {
    inner: JavaRandom,
}

impl ChunkRandom {
    #[inline]
    pub fn new() -> Self {
        Self {
            inner: JavaRandom::new(0),
        }
    }

    #[inline]
    pub fn with_seed(seed: i64) -> Self {
        Self {
            inner: JavaRandom::new(seed),
        }
    }

    #[inline]
    pub fn as_java_random(&self) -> &JavaRandom {
        &self.inner
    }

    #[inline]
    pub fn as_java_random_mut(&mut self) -> &mut JavaRandom {
        &mut self.inner
    }

    #[inline]
    pub fn set_seed(&mut self, seed: i64) {
        self.inner.set_seed(seed);
    }

    #[inline]
    pub fn next_int(&mut self) -> i32 {
        self.inner.next_int()
    }

    #[inline]
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        self.inner.next_int_bound(bound)
    }

    #[inline]
    pub fn next_long(&mut self) -> i64 {
        self.inner.next_long()
    }

    #[inline]
    pub fn next_float(&mut self) -> f32 {
        self.inner.next_float()
    }

    #[inline]
    pub fn next_double(&mut self) -> f64 {
        self.inner.next_double()
    }

    #[inline]
    pub fn next_boolean(&mut self) -> bool {
        self.inner.next_boolean()
    }

    /// `ChunkRandom.setTerrainSeed(chunkX, chunkZ)`.
    #[inline]
    pub fn set_terrain_seed(&mut self, chunk_x: i32, chunk_z: i32) -> i64 {
        let s = (chunk_x as i64)
            .wrapping_mul(341_873_128_712)
            .wrapping_add((chunk_z as i64).wrapping_mul(132_897_987_541));
        self.inner.set_seed(s);
        s
    }

    /// `ChunkRandom.setPopulationSeed(worldSeed, blockX, blockZ)`.
    #[inline]
    pub fn set_population_seed(&mut self, world_seed: i64, block_x: i32, block_z: i32) -> i64 {
        self.inner.set_seed(world_seed);
        let a = self.inner.next_long() | 1;
        let b = self.inner.next_long() | 1;
        let s = (block_x as i64)
            .wrapping_mul(a)
            .wrapping_add((block_z as i64).wrapping_mul(b))
            ^ world_seed;
        self.inner.set_seed(s);
        s
    }

    /// `ChunkRandom.setDecoratorSeed(populationSeed, index, step)`.
    #[inline]
    pub fn set_decorator_seed(&mut self, population_seed: i64, index: i32, step: i32) -> i64 {
        let s = population_seed
            .wrapping_add(index as i64)
            .wrapping_add(10_000i64.wrapping_mul(step as i64));
        self.inner.set_seed(s);
        s
    }

    /// `ChunkRandom.setCarverSeed(worldSeed, chunkX, chunkZ)`.
    #[inline]
    pub fn set_carver_seed(&mut self, world_seed: i64, chunk_x: i32, chunk_z: i32) -> i64 {
        self.inner.set_seed(world_seed);
        let a = self.inner.next_long();
        let b = self.inner.next_long();
        let s = (chunk_x as i64).wrapping_mul(a) ^ (chunk_z as i64).wrapping_mul(b) ^ world_seed;
        self.inner.set_seed(s);
        s
    }

    /// `ChunkRandom.setRegionSeed(worldSeed, regionX, regionZ, salt)`.
    #[inline]
    pub fn set_region_seed(&mut self, world_seed: i64, region_x: i32, region_z: i32, salt: i32) -> i64 {
        let s = (region_x as i64)
            .wrapping_mul(341_873_128_712)
            .wrapping_add((region_z as i64).wrapping_mul(132_897_987_541))
            .wrapping_add(world_seed)
            .wrapping_add(salt as i64);
        self.inner.set_seed(s);
        s
    }

    /// `ChunkRandom.getSlimeRandom(chunkX, chunkZ, worldSeed, scrambler)`.
    /// Matches Java's exact 32-bit `int` overflow on X/Z terms except `chunkZ*chunkZ*4392871L`.
    #[inline]
    pub fn get_slime_random(chunk_x: i32, chunk_z: i32, world_seed: i64, scrambler: i64) -> JavaRandom {
        let term1 = chunk_x.wrapping_mul(chunk_x).wrapping_mul(4_987_142) as i64;
        let term2 = chunk_x.wrapping_mul(5_947_611) as i64;
        let term3 = (chunk_z.wrapping_mul(chunk_z) as i64).wrapping_mul(4_392_871);
        let term4 = chunk_z.wrapping_mul(389_711) as i64;
        let seed = world_seed
            .wrapping_add(term1)
            .wrapping_add(term2)
            .wrapping_add(term3)
            .wrapping_add(term4)
            ^ scrambler;
        JavaRandom::new(seed)
    }
}

impl Default for ChunkRandom {
    fn default() -> Self {
        Self::new()
    }
}

const SIMPLEX_GRADIENTS: [[f64; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, -1.0],
];

#[inline]
fn mc_floor(d: f64) -> i32 {
    let i = d as i32;
    if d < (i as f64) {
        i - 1
    } else {
        i
    }
}

#[inline]
fn perlin_fade(d: f64) -> f64 {
    d * d * d * (d * (d * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(delta: f64, start: f64, end: f64) -> f64 {
    start + delta * (end - start)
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

/// Exact `net.minecraft.util.math.noise.PerlinNoiseSampler` (used by `OceanTemperatureLayer`).
#[derive(Clone, Debug)]
pub struct PerlinNoiseSampler {
    permutations: [u8; 256],
    pub origin_x: f64,
    pub origin_y: f64,
    pub origin_z: f64,
}

impl PerlinNoiseSampler {
    pub fn new(rng: &mut JavaRandom) -> Self {
        let origin_x = rng.next_double() * 256.0;
        let origin_y = rng.next_double() * 256.0;
        let origin_z = rng.next_double() * 256.0;
        let mut permutations = [0u8; 256];
        for (i, p) in permutations.iter_mut().enumerate() {
            *p = i as u8;
        }
        for j in 0..256 {
            let k = rng.next_int_bound(256 - j as i32) as usize;
            permutations.swap(j, j + k);
        }
        Self {
            permutations,
            origin_x,
            origin_y,
            origin_z,
        }
    }

    #[inline]
    fn get_gradient(&self, hash: i32) -> i32 {
        self.permutations[(hash & 0xFF) as usize] as i32
    }

    #[inline]
    fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
        let g = SIMPLEX_GRADIENTS[(hash & 15) as usize];
        g[0] * x + g[1] * y + g[2] * z
    }

    #[inline]
    pub fn sample(&self, x: f64, y: f64, z: f64, y_scale: f64, y_max: f64) -> f64 {
        let i = x + self.origin_x;
        let j = y + self.origin_y;
        let k = z + self.origin_z;
        let l = mc_floor(i);
        let m = mc_floor(j);
        let n = mc_floor(k);
        let o = i - (l as f64);
        let p = j - (m as f64);
        let q = k - (n as f64);
        let r = perlin_fade(o);
        let s = perlin_fade(p);
        let t = perlin_fade(q);
        let v = if y_scale != 0.0 {
            let u = y_max.min(p);
            (mc_floor(u / y_scale) as f64) * y_scale
        } else {
            0.0
        };
        self.sample_section(l, m, n, o, p - v, q, r, s, t)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn sample_section(
        &self,
        sx: i32,
        sy: i32,
        sz: i32,
        lx: f64,
        ly: f64,
        lz: f64,
        fx: f64,
        fy: f64,
        fz: f64,
    ) -> f64 {
        let m = self.get_gradient(sx) + sy;
        let n = self.get_gradient(m) + sz;
        let o = self.get_gradient(m + 1) + sz;
        let p = self.get_gradient(sx + 1) + sy;
        let q = self.get_gradient(p) + sz;
        let r = self.get_gradient(p + 1) + sz;
        let s = Self::grad(self.get_gradient(n), lx, ly, lz);
        let t = Self::grad(self.get_gradient(q), lx - 1.0, ly, lz);
        let u = Self::grad(self.get_gradient(o), lx, ly - 1.0, lz);
        let v = Self::grad(self.get_gradient(r), lx - 1.0, ly - 1.0, lz);
        let w = Self::grad(self.get_gradient(n + 1), lx, ly, lz - 1.0);
        let x = Self::grad(self.get_gradient(q + 1), lx - 1.0, ly, lz - 1.0);
        let y = Self::grad(self.get_gradient(o + 1), lx, ly - 1.0, lz - 1.0);
        let z = Self::grad(self.get_gradient(r + 1), lx - 1.0, ly - 1.0, lz - 1.0);
        lerp3(fx, fy, fz, s, t, u, v, w, x, y, z)
    }
}
