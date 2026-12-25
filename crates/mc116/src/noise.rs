//! Exact Vanilla Minecraft 1.16.1 noise samplers:
//! - `OctavePerlinNoiseSampler` (`net.minecraft.util.math.noise.OctavePerlinNoiseSampler`)
//! - `SimplexNoiseSampler` (`net.minecraft.util.math.noise.SimplexNoiseSampler`)
//! - `OctaveSimplexNoiseSampler` (`net.minecraft.util.math.noise.OctaveSimplexNoiseSampler`)
//!
//! Reuses `JavaRandom`, `ChunkRandom`, and `PerlinNoiseSampler` from `crate::rng`.

use crate::rng::{ChunkRandom, JavaRandom, PerlinNoiseSampler};
use std::collections::BTreeSet;

/// Exact `9.223372E18F` float literal promoted to `double` in Java.
/// Used by both `OctavePerlinNoiseSampler` and `OctaveSimplexNoiseSampler` when `max_octave > 0`.
const OCTAVE_RESEED_SCALE: f64 = 9.223_372e18_f32 as f64;

const SIMPLEX_GRADIENTS: [[i32; 3]; 16] = [
    [1, 1, 0],
    [-1, 1, 0],
    [1, -1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [-1, 0, 1],
    [1, 0, -1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, -1, 1],
    [0, 1, -1],
    [0, -1, -1],
    [1, 1, 0],
    [0, -1, 1],
    [-1, 1, 0],
    [0, -1, -1],
];

const SQRT3: f64 = 1.732_050_807_568_877_2; // Math.sqrt(3.0)
const SKEW_FACTOR_2D: f64 = 0.5 * (SQRT3 - 1.0);
const UNSKEW_FACTOR_2D: f64 = (3.0 - SQRT3) / 6.0;

/// Exact `MathHelper.floor(double)`.
#[inline]
pub(crate) fn mc_floor(d: f64) -> i32 {
    let i = d as i32;
    if d < (i as f64) { i - 1 } else { i }
}

/// Exact `MathHelper.lfloor(double)`.
#[inline]
pub(crate) fn mc_lfloor(d: f64) -> i64 {
    let l = d as i64;
    if d < (l as f64) { l - 1 } else { l }
}

/// Exact `ChunkRandom.consume(int count)` (`count` calls to `next(1)`).
#[inline]
pub fn chunk_random_consume(rng: &mut ChunkRandom, count: usize) {
    let inner = rng.as_java_random_mut();
    for _ in 0..count {
        inner.next(1);
    }
}

/// Exact `OctavePerlinNoiseSampler.maintainPrecision(double d)`.
#[inline]
pub fn maintain_precision(d: f64) -> f64 {
    d - (mc_lfloor(d / 3.355_443_2e7 + 0.5) as f64) * 3.355_443_2e7
}

/// Exact port of `net.minecraft.util.math.noise.OctavePerlinNoiseSampler`.
#[derive(Clone, Debug)]
pub struct OctavePerlinNoiseSampler {
    octave_samplers: Vec<Option<PerlinNoiseSampler>>,
    persistence: f64, // field_20659
    lacunarity: f64,  // field_20660
}

impl OctavePerlinNoiseSampler {
    /// Constructs from an arbitrary list of octave indices (matching `OctavePerlinNoiseSampler(ChunkRandom, List<Integer>)`).
    /// Panics if `octaves` is empty.
    pub fn new(rng: &mut ChunkRandom, octaves: &[i32]) -> Self {
        let set: BTreeSet<i32> = octaves.iter().copied().collect();
        Self::from_sorted_set(rng, &set)
    }

    /// Constructs from an inclusive octave range `min_octave..=max_octave`
    /// (matching `new OctavePerlinNoiseSampler(random, IntStream.rangeClosed(min, max))`).
    pub fn from_range(rng: &mut ChunkRandom, min_octave: i32, max_octave: i32) -> Self {
        assert!(min_octave <= max_octave, "Need some octaves!");
        let set: BTreeSet<i32> = (min_octave..=max_octave).collect();
        Self::from_sorted_set(rng, &set)
    }

    fn from_sorted_set(rng: &mut ChunkRandom, octaves: &BTreeSet<i32>) -> Self {
        let first = *octaves.iter().next().expect("Need some octaves!");
        let last = *octaves.iter().next_back().expect("Need some octaves!");
        let i = -first;
        let j = last;
        let k = i + j + 1;
        assert!(k >= 1, "Total number of octaves needs to be >= 1");

        let zero_sampler = PerlinNoiseSampler::new(rng.as_java_random_mut());
        let l = j;
        let mut octave_samplers: Vec<Option<PerlinNoiseSampler>> = vec![None; k as usize];

        if l >= 0 && l < k && octaves.contains(&0) {
            octave_samplers[l as usize] = Some(zero_sampler.clone());
        }

        for m in (l + 1)..k {
            if m >= 0 && octaves.contains(&(l - m)) {
                octave_samplers[m as usize] = Some(PerlinNoiseSampler::new(rng.as_java_random_mut()));
            } else {
                chunk_random_consume(rng, 262);
            }
        }

        if j > 0 {
            let n = (zero_sampler.sample(0.0, 0.0, 0.0, 0.0, 0.0) * OCTAVE_RESEED_SCALE) as i64;
            let mut rng2 = ChunkRandom::with_seed(n);
            for o in (0..l).rev() {
                if o < k && octaves.contains(&(l - o)) {
                    octave_samplers[o as usize] = Some(PerlinNoiseSampler::new(rng2.as_java_random_mut()));
                } else {
                    chunk_random_consume(&mut rng2, 262);
                }
            }
        }

        let lacunarity = 2.0_f64.powi(j);
        let persistence = 1.0 / (2.0_f64.powi(k) - 1.0);

        Self {
            octave_samplers,
            persistence,
            lacunarity,
        }
    }

    #[inline]
    pub fn octave_count(&self) -> usize {
        self.octave_samplers.len()
    }

    #[inline]
    pub fn get_octave(&self, index: usize) -> Option<&PerlinNoiseSampler> {
        self.octave_samplers.get(index).and_then(|o| o.as_ref())
    }

    /// `sample(double x, double y, double z)`.
    #[inline]
    pub fn sample(&self, x: f64, y: f64, z: f64) -> f64 {
        self.sample_ex(x, y, z, 0.0, 0.0, false)
    }

    /// `sample(double x, double y, double z, double yScale, double yMax, boolean useOriginY)`.
    #[inline]
    pub fn sample_ex(
        &self,
        x: f64,
        y: f64,
        z: f64,
        y_scale: f64,
        y_max: f64,
        use_origin_y: bool,
    ) -> f64 {
        let mut total = 0.0;
        let mut freq = self.lacunarity;
        let mut amp = self.persistence;

        for sampler in &self.octave_samplers {
            if let Some(lv) = sampler {
                let sy = if use_origin_y {
                    -lv.origin_y
                } else {
                    maintain_precision(y * freq)
                };
                total += lv.sample(
                    maintain_precision(x * freq),
                    sy,
                    maintain_precision(z * freq),
                    y_scale * freq,
                    y_max * freq,
                ) * amp;
            }
            freq /= 2.0;
            amp *= 2.0;
        }

        total
    }

    /// `NoiseSampler.sample(double x, double y, double f, double g)` implementation.
    #[inline]
    pub fn sample_2d(&self, x: f64, y: f64, y_scale: f64, y_max: f64) -> f64 {
        self.sample_ex(x, y, 0.0, y_scale, y_max, false)
    }
}

/// Exact port of `net.minecraft.util.math.noise.SimplexNoiseSampler`.
#[derive(Clone, Debug)]
pub struct SimplexNoiseSampler {
    permutations: [i32; 512],
    pub origin_x: f64,
    pub origin_y: f64,
    pub origin_z: f64,
}

impl SimplexNoiseSampler {
    pub fn new(rng: &mut JavaRandom) -> Self {
        let origin_x = rng.next_double() * 256.0;
        let origin_y = rng.next_double() * 256.0;
        let origin_z = rng.next_double() * 256.0;
        let mut permutations = [0i32; 512];
        for (i, slot) in permutations[..256].iter_mut().enumerate() {
            *slot = i as i32;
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
        self.permutations[(hash & 0xFF) as usize]
    }

    #[inline]
    fn dot(g: [i32; 3], x: f64, y: f64, z: f64) -> f64 {
        (g[0] as f64) * x + (g[1] as f64) * y + (g[2] as f64) * z
    }

    #[inline]
    fn grad(hash: i32, x: f64, y: f64, z: f64, radius: f64) -> f64 {
        let mut h = radius - x * x - y * y - z * z;
        if h < 0.0 {
            0.0
        } else {
            h *= h;
            h * h * Self::dot(SIMPLEX_GRADIENTS[hash as usize], x, y, z)
        }
    }

    /// Exact 2D `SimplexNoiseSampler.sample(double x, double y)`.
    pub fn sample(&self, x: f64, y: f64) -> f64 {
        let f = (x + y) * SKEW_FACTOR_2D;
        let i = mc_floor(x + f);
        let j = mc_floor(y + f);
        let g = ((i + j) as f64) * UNSKEW_FACTOR_2D;
        let h = (i as f64) - g;
        let k = (j as f64) - g;
        let l = x - h;
        let m = y - k;

        let (n, o) = if l > m { (1, 0) } else { (0, 1) };

        let r = l - (n as f64) + UNSKEW_FACTOR_2D;
        let s = m - (o as f64) + UNSKEW_FACTOR_2D;
        let t = l - 1.0 + 2.0 * UNSKEW_FACTOR_2D;
        let u = m - 1.0 + 2.0 * UNSKEW_FACTOR_2D;

        let v = i & 0xFF;
        let w = j & 0xFF;
        let gi0 = self.get_gradient(v + self.get_gradient(w)) % 12;
        let gi1 = self.get_gradient(v + n + self.get_gradient(w + o)) % 12;
        let gi2 = self.get_gradient(v + 1 + self.get_gradient(w + 1)) % 12;

        let aa = Self::grad(gi0, l, m, 0.0, 0.5);
        let ab = Self::grad(gi1, r, s, 0.0, 0.5);
        let ac = Self::grad(gi2, t, u, 0.0, 0.5);
        70.0 * (aa + ab + ac)
    }

    /// Exact 3D `SimplexNoiseSampler.method_22416(double d, double e, double f)`.
    pub fn sample_3d(&self, d: f64, e: f64, f: f64) -> f64 {
        const F3: f64 = 0.333_333_333_333_333_3;
        const G3: f64 = 0.166_666_666_666_666_66;

        let h = (d + e + f) * F3;
        let i = mc_floor(d + h);
        let j = mc_floor(e + h);
        let k = mc_floor(f + h);
        let m = ((i + j + k) as f64) * G3;
        let n = (i as f64) - m;
        let o = (j as f64) - m;
        let p = (k as f64) - m;
        let q = d - n;
        let r = e - o;
        let s = f - p;

        let (t, u, v, w, x, y) = if q >= r {
            if r >= s {
                (1, 0, 0, 1, 1, 0)
            } else if q >= s {
                (1, 0, 0, 1, 0, 1)
            } else {
                (0, 0, 1, 1, 0, 1)
            }
        } else if r < s {
            (0, 0, 1, 0, 1, 1)
        } else if q < s {
            (0, 1, 0, 0, 1, 1)
        } else {
            (0, 1, 0, 1, 1, 0)
        };

        let bd = q - (t as f64) + G3;
        let be = r - (u as f64) + G3;
        let bf = s - (v as f64) + G3;
        let bg = q - (w as f64) + F3;
        let bh = r - (x as f64) + F3;
        let bi = s - (y as f64) + F3;
        let bj = q - 1.0 + 0.5;
        let bk = r - 1.0 + 0.5;
        let bl = s - 1.0 + 0.5;

        let bm = i & 0xFF;
        let bn = j & 0xFF;
        let bo = k & 0xFF;
        let bp = self.get_gradient(bm + self.get_gradient(bn + self.get_gradient(bo))) % 12;
        let bq = self.get_gradient(bm + t + self.get_gradient(bn + u + self.get_gradient(bo + v))) % 12;
        let br = self.get_gradient(bm + w + self.get_gradient(bn + x + self.get_gradient(bo + y))) % 12;
        let bs = self.get_gradient(bm + 1 + self.get_gradient(bn + 1 + self.get_gradient(bo + 1))) % 12;

        let bt = Self::grad(bp, q, r, s, 0.6);
        let bu = Self::grad(bq, bd, be, bf, 0.6);
        let bv = Self::grad(br, bg, bh, bi, 0.6);
        let bw = Self::grad(bs, bj, bk, bl, 0.6);
        32.0 * (bt + bu + bv + bw)
    }
}

/// Exact port of `net.minecraft.util.math.noise.OctaveSimplexNoiseSampler`.
#[derive(Clone, Debug)]
pub struct OctaveSimplexNoiseSampler {
    octave_samplers: Vec<Option<SimplexNoiseSampler>>,
    persistence: f64, // field_20661
    lacunarity: f64,  // field_20662
}

impl OctaveSimplexNoiseSampler {
    /// Constructs from an arbitrary list of octave indices (matching `OctaveSimplexNoiseSampler(ChunkRandom, List<Integer>)`).
    pub fn new(rng: &mut ChunkRandom, octaves: &[i32]) -> Self {
        let set: BTreeSet<i32> = octaves.iter().copied().collect();
        Self::from_sorted_set(rng, &set)
    }

    /// Constructs from an inclusive octave range `min_octave..=max_octave`.
    pub fn from_range(rng: &mut ChunkRandom, min_octave: i32, max_octave: i32) -> Self {
        assert!(min_octave <= max_octave, "Need some octaves!");
        let set: BTreeSet<i32> = (min_octave..=max_octave).collect();
        Self::from_sorted_set(rng, &set)
    }

    fn from_sorted_set(rng: &mut ChunkRandom, octaves: &BTreeSet<i32>) -> Self {
        let first = *octaves.iter().next().expect("Need some octaves!");
        let last = *octaves.iter().next_back().expect("Need some octaves!");
        let i = -first;
        let j = last;
        let k = i + j + 1;
        assert!(k >= 1, "Total number of octaves needs to be >= 1");

        let zero_sampler = SimplexNoiseSampler::new(rng.as_java_random_mut());
        let l = j;
        let mut octave_samplers: Vec<Option<SimplexNoiseSampler>> = vec![None; k as usize];

        if l >= 0 && l < k && octaves.contains(&0) {
            octave_samplers[l as usize] = Some(zero_sampler.clone());
        }

        for m in (l + 1)..k {
            if m >= 0 && octaves.contains(&(l - m)) {
                octave_samplers[m as usize] = Some(SimplexNoiseSampler::new(rng.as_java_random_mut()));
            } else {
                chunk_random_consume(rng, 262);
            }
        }

        if j > 0 {
            let n = (zero_sampler.sample_3d(
                zero_sampler.origin_x,
                zero_sampler.origin_y,
                zero_sampler.origin_z,
            ) * OCTAVE_RESEED_SCALE) as i64;
            let mut rng2 = ChunkRandom::with_seed(n);
            for o in (0..l).rev() {
                if o < k && octaves.contains(&(l - o)) {
                    octave_samplers[o as usize] = Some(SimplexNoiseSampler::new(rng2.as_java_random_mut()));
                } else {
                    chunk_random_consume(&mut rng2, 262);
                }
            }
        }

        let lacunarity = 2.0_f64.powi(j);
        let persistence = 1.0 / (2.0_f64.powi(k) - 1.0);

        Self {
            octave_samplers,
            persistence,
            lacunarity,
        }
    }

    #[inline]
    pub fn octave_count(&self) -> usize {
        self.octave_samplers.len()
    }

    #[inline]
    pub fn get_octave(&self, index: usize) -> Option<&SimplexNoiseSampler> {
        self.octave_samplers.get(index).and_then(|o| o.as_ref())
    }

    /// Exact `OctaveSimplexNoiseSampler.sample(double x, double y, boolean useOrigin)`.
    #[inline]
    pub fn sample(&self, x: f64, y: f64, use_origin: bool) -> f64 {
        let mut total = 0.0;
        let mut freq = self.lacunarity;
        let mut amp = self.persistence;

        for sampler in &self.octave_samplers {
            if let Some(lv) = sampler {
                let ox = if use_origin { lv.origin_x } else { 0.0 };
                let oy = if use_origin { lv.origin_y } else { 0.0 };
                total += lv.sample(x * freq + ox, y * freq + oy) * amp;
            }
            freq /= 2.0;
            amp *= 2.0;
        }

        total
    }

    /// Exact `NoiseSampler.sample(double x, double y, double f, double g)` override.
    #[inline]
    pub fn sample_2d(&self, x: f64, y: f64, _f: f64, _g: f64) -> f64 {
        self.sample(x, y, true) * 0.55
    }
}

/// Polymorphic `NoiseSampler` used for `surfaceDepthNoise` in `SurfaceChunkGenerator`.
#[derive(Clone, Debug)]
pub enum SurfaceNoise {
    Simplex(OctaveSimplexNoiseSampler),
    Perlin(OctavePerlinNoiseSampler),
}

impl SurfaceNoise {
    #[inline]
    pub fn sample_surface(&self, x: f64, y: f64, f: f64, g: f64) -> f64 {
        match self {
            SurfaceNoise::Simplex(s) => s.sample_2d(x, y, f, g),
            SurfaceNoise::Perlin(p) => p.sample_2d(x, y, f, g),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintain_precision_wraps_at_33554432() {
        let period = 33_554_432.0_f64;
        assert_eq!(maintain_precision(0.0), 0.0);
        assert_eq!(maintain_precision(1.25), 1.25);
        assert!((maintain_precision(period + 2.5) - 2.5).abs() < 1e-12);
        assert!((maintain_precision(-period - 3.75) - (-3.75)).abs() < 1e-12);
        // Half-period rounds toward +inf via floor(x + 0.5)
        assert!((maintain_precision(period * 0.5) - (-period * 0.5)).abs() < 1e-9);
    }

    #[test]
    fn octave_perlin_seeding_order_matches_vanilla() {
        let seed = 42i64;
        // Build via OctavePerlinNoiseSampler::from_range(-15, 0)
        let mut rng_a = ChunkRandom::with_seed(seed);
        let oct = OctavePerlinNoiseSampler::from_range(&mut rng_a, -15, 0);
        assert_eq!(oct.octave_count(), 16);

        // Manually construct in exact Vanilla order:
        // octave 0 is drawn FIRST (stored at index 15), wait:
        // l = lastInt = 0, so zero_sampler is at index 0, and loop m = 1..16 creates octaves -1..-15!
        let mut rng_b = ChunkRandom::with_seed(seed);
        let s0 = PerlinNoiseSampler::new(rng_b.as_java_random_mut());
        let s1 = PerlinNoiseSampler::new(rng_b.as_java_random_mut());
        assert_eq!(oct.get_octave(0).unwrap().origin_x, s0.origin_x);
        assert_eq!(oct.get_octave(0).unwrap().origin_y, s0.origin_y);
        assert_eq!(oct.get_octave(0).unwrap().origin_z, s0.origin_z);
        assert_eq!(oct.get_octave(1).unwrap().origin_x, s1.origin_x);

        for _ in 2..16 {
            let _ = PerlinNoiseSampler::new(rng_b.as_java_random_mut());
        }
        assert_eq!(rng_a.as_java_random().raw_state(), rng_b.as_java_random().raw_state());
    }

    #[test]
    fn octave_perlin_skipped_octaves_consume_262() {
        let mut rng_a = ChunkRandom::with_seed(12345);
        let _oct = OctavePerlinNoiseSampler::new(&mut rng_a, &[-3, 0]);

        let mut rng_b = ChunkRandom::with_seed(12345);
        let _s0 = PerlinNoiseSampler::new(rng_b.as_java_random_mut());
        chunk_random_consume(&mut rng_b, 262); // octave -1 skipped
        chunk_random_consume(&mut rng_b, 262); // octave -2 skipped
        let _s3 = PerlinNoiseSampler::new(rng_b.as_java_random_mut());
        assert_eq!(rng_a.as_java_random().raw_state(), rng_b.as_java_random().raw_state());
    }

    #[test]
    fn octave_simplex_seeding_and_determinism() {
        let mut rng_a = ChunkRandom::with_seed(987654321);
        let oct_a = OctaveSimplexNoiseSampler::from_range(&mut rng_a, -3, 0);
        let mut rng_b = ChunkRandom::with_seed(987654321);
        let oct_b = OctaveSimplexNoiseSampler::from_range(&mut rng_b, -3, 0);

        assert_eq!(oct_a.octave_count(), 4);
        assert_eq!(oct_a.sample(12.34, -56.78, true), oct_b.sample(12.34, -56.78, true));
        assert_eq!(oct_a.sample_2d(12.34, -56.78, 0.0625, 0.0), oct_a.sample(12.34, -56.78, true) * 0.55);

        // Positive octave reseeding check
        let mut rng_c = ChunkRandom::with_seed(77);
        let oct_pos = OctaveSimplexNoiseSampler::from_range(&mut rng_c, -1, 1);
        assert_eq!(oct_pos.octave_count(), 3);
        let v = oct_pos.sample(3.5, -2.25, false);
        assert!(v.is_finite());
    }
}
