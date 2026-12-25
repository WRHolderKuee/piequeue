//! Runtime Minecraft 1.16.1 asset loader (zero redistributed Mojang files).
//!
//! Reads block textures, grass/foliage colormaps, and `ascii.png` directly from the
//! user's `minecraft-1.16.1-client-obf.jar` into a uniform `16x16xN` RGBA8 array.
//! Gracefully falls back to crisp solid-color `16x16` layers from `BlockId::avg_rgb()`
//! whenever the JAR is absent or a texture entry is missing.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use image::RgbaImage;
use mc116::blocks::{BlockId, Face, TintKind, ALL_BLOCKS, BLOCK_COUNT};
use zip::ZipArchive;

pub const TILE_SIZE: u32 = 16;
pub const FONT_SIZE: u32 = 128;

/// All CPU-side decoded textures and lookup tables shared by the wgpu renderer
/// and the parallel pure-Rust CPU preview raycaster.
#[derive(Clone)]
pub struct AssetPack {
    /// Tightly packed `layer_count * 16 * 16 * 4` RGBA8 pixels for `Texture2DArray`.
    pub atlas_rgba: Vec<u8>,
    pub layer_count: u32,
    /// Per-layer average RGBA color (useful for mip/distant fallback & UI swatches).
    pub layer_avg_rgba: Vec<[u8; 4]>,
    /// Per-layer transparency flag (`true` if any texel has alpha < 250).
    pub layer_has_alpha: Vec<bool>,
    /// Lookup `block_face_layers[block_id as usize][face_index] -> layer`.
    pub block_face_layers: Vec<[u16; 6]>,
    /// `grass.png` 256x256 RGBA8 colormap (if loaded from JAR).
    pub grass_colormap: Vec<u8>,
    /// `foliage.png` 256x256 RGBA8 colormap (if loaded from JAR).
    pub foliage_colormap: Vec<u8>,
    /// `ascii.png` 128x128 RGBA8 font sheet (loaded from JAR or crisp fallback).
    pub font_rgba: Vec<u8>,
    pub font_width: u32,
    pub font_height: u32,
    /// `entity/steve.png` 64x64 RGBA8 player skin (loaded from user's `client.jar` at runtime).
    pub steve_rgba: Vec<u8>,
    pub steve_width: u32,
    pub steve_height: u32,
    /// Pixel advance width for each ASCII glyph (0..255), computed from `ascii.png`.
    pub glyph_widths: [u8; 256],
    /// Whether assets were loaded from a real Minecraft 1.16.1 JAR.
    pub loaded_from_jar: bool,
    /// Number of distinct block PNGs decoded from the JAR.
    pub jar_block_textures: usize,
}

impl AssetPack {
    /// Load assets directly from `jar_path`, falling back cleanly on missing file/entries.
    pub fn load_from_jar(jar_path: &Path) -> Self {
        let mut atlas_rgba: Vec<u8> = Vec::new();
        let mut layer_avg_rgba: Vec<[u8; 4]> = Vec::new();
        let mut layer_has_alpha: Vec<bool> = Vec::new();
        let mut name_to_layer: HashMap<String, u16> = HashMap::new();

        let mut grass_colormap = default_colormap([121, 192, 90]);
        let mut foliage_colormap = default_colormap([89, 174, 48]);
        let mut font_rgba = build_fallback_font();
        let mut font_width = FONT_SIZE;
        let mut font_height = FONT_SIZE;
        let mut steve_rgba = build_fallback_steve();
        let mut steve_width = 64u32;
        let mut steve_height = 64u32;
        let mut loaded_from_jar = false;
        let mut jar_block_textures = 0usize;

        // Layer 0: crisp white/magenta-safe blank tile used if an unknown face needs a slot.
        push_solid_layer(
            &mut atlas_rgba,
            &mut layer_avg_rgba,
            &mut layer_has_alpha,
            [255, 255, 255, 255],
        );

        if jar_path.exists() {
            if let Ok(file) = File::open(jar_path) {
                if let Ok(mut archive) = ZipArchive::new(file) {
                    loaded_from_jar = true;

                    // Collect relevant texture entry names first (avoids borrow issues).
                    let mut block_entries: Vec<(String, String)> = Vec::new();
                    for i in 0..archive.len() {
                        if let Ok(entry) = archive.by_index(i) {
                            if let Ok(name_cow) = entry.name() {
                                let name = name_cow.into_owned();
                                if let Some(rest) =
                                    name.strip_prefix("assets/minecraft/textures/block/")
                                {
                                    if let Some(stem) = rest.strip_suffix(".png") {
                                        if !stem.contains('/') {
                                            let stem_owned = stem.to_string();
                                            block_entries.push((name, stem_owned));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    block_entries.sort_by(|a, b| a.1.cmp(&b.1));

                    // Only keep textures that we can reasonably fit (all ~694 block PNGs are tiny, ~287 KiB total).
                    let mut buf = Vec::with_capacity(8192);
                    for (entry_name, stem) in block_entries {
                        buf.clear();
                        if let Ok(mut entry) = archive.by_name(&entry_name) {
                            if entry.read_to_end(&mut buf).is_ok() {
                                if let Some(tile) = decode_block_tile(&buf) {
                                    let idx = layer_avg_rgba.len();
                                    if idx < u16::MAX as usize {
                                        push_tile_layer(
                                            &mut atlas_rgba,
                                            &mut layer_avg_rgba,
                                            &mut layer_has_alpha,
                                            &tile,
                                        );
                                        name_to_layer.insert(stem, idx as u16);
                                        jar_block_textures += 1;
                                    }
                                }
                            }
                        }
                    }

                    // Grass & foliage colormaps (256x256).
                    if let Some(rgba) = read_zip_png(&mut archive, "assets/minecraft/textures/colormap/grass.png") {
                        if rgba.width() == 256 && rgba.height() == 256 {
                            grass_colormap = rgba.into_raw();
                        }
                    }
                    if let Some(rgba) = read_zip_png(&mut archive, "assets/minecraft/textures/colormap/foliage.png") {
                        if rgba.width() == 256 && rgba.height() == 256 {
                            foliage_colormap = rgba.into_raw();
                        }
                    }

                    // Crisp Minecraft bitmap font sheet (`ascii.png`, 128x128).
                    if let Some(rgba) = read_zip_png(&mut archive, "assets/minecraft/textures/font/ascii.png") {
                        font_width = rgba.width();
                        font_height = rgba.height();
                        font_rgba = rgba.into_raw();
                    }

                    // Authentic Vanilla 1.16.1 Steve player skin (`entity/steve.png`, 64x64).
                    if let Some(rgba) = read_zip_png(&mut archive, "assets/minecraft/textures/entity/steve.png") {
                        steve_width = rgba.width();
                        steve_height = rgba.height();
                        steve_rgba = rgba.into_raw();
                    }
                }
            }
        }

        // Map every BlockId + Face to its Texture2DArray layer (creating avg_rgb fallback layer if missing).
        let mut block_face_layers = vec![[0u16; 6]; BLOCK_COUNT.max(128)];
        for &block in &ALL_BLOCKS {
            let bi = block as usize;
            if bi >= block_face_layers.len() {
                block_face_layers.resize(bi + 1, [0u16; 6]);
            }
            for f in 0..6 {
                let face = face_from_index(f);
                let tex_stem = block.texture_name(face);
                let layer = resolve_or_fallback_layer(
                    block,
                    tex_stem,
                    &mut name_to_layer,
                    &mut atlas_rgba,
                    &mut layer_avg_rgba,
                    &mut layer_has_alpha,
                );
                block_face_layers[bi][f] = layer;
            }
        }

        let glyph_widths = compute_glyph_widths(&font_rgba, font_width, font_height);

        Self {
            layer_count: layer_avg_rgba.len() as u32,
            atlas_rgba,
            layer_avg_rgba,
            layer_has_alpha,
            block_face_layers,
            grass_colormap,
            foliage_colormap,
            font_rgba,
            font_width,
            font_height,
            steve_rgba,
            steve_width,
            steve_height,
            glyph_widths,
            loaded_from_jar,
            jar_block_textures,
        }
    }

    /// Pure fallback pack using `BlockId::avg_rgb()` solid tiles (zero file I/O).
    pub fn fallback_only() -> Self {
        Self::load_from_jar(Path::new(""))
    }

    /// Inspect `jar_path` and return any `(block, face, stem)` whose PNG is missing from
    /// `assets/minecraft/textures/block/<stem>.png`. Returns an empty Vec on 100% coverage.
    pub fn missing_block_textures(jar_path: &Path) -> Vec<(BlockId, Face, &'static str)> {
        let mut stems = std::collections::HashSet::new();
        if let Ok(file) = File::open(jar_path) {
            if let Ok(archive) = ZipArchive::new(file) {
                for i in 0..archive.len() {
                    if let Some(Ok(name)) = archive.name_for_index(i) {
                        if let Some(rest) = name.strip_prefix("assets/minecraft/textures/block/") {
                            if let Some(stem) = rest.strip_suffix(".png") {
                                if !stem.contains('/') {
                                    stems.insert(stem.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut missing = Vec::new();
        for &block in &ALL_BLOCKS {
            if block == BlockId::Air {
                continue;
            }
            for face in Face::ALL {
                let stem = block.texture_name(face);
                if !stems.contains(stem) {
                    missing.push((block, face, stem));
                }
            }
        }
        missing
    }

    /// Layer index for a given block and face (`0..6`).
    #[inline]
    pub fn layer_for(&self, block: BlockId, face: Face) -> u16 {
        let bi = block as usize;
        let fi = face_to_index(face);
        self.block_face_layers
            .get(bi)
            .map(|arr| arr[fi])
            .unwrap_or(0)
    }

    /// Sample a single pixel `(u, v)` from the loaded Vanilla `entity/steve.png` skin (`64x64`).
    #[inline]
    pub fn sample_steve_pixel(&self, u: u32, v: u32) -> [u8; 4] {
        let x = u.min(self.steve_width.saturating_sub(1));
        let y = v.min(self.steve_height.saturating_sub(1));
        let i = ((y * self.steve_width + x) * 4) as usize;
        if i + 3 < self.steve_rgba.len() {
            [self.steve_rgba[i], self.steve_rgba[i + 1], self.steve_rgba[i + 2], self.steve_rgba[i + 3]]
        } else {
            [198, 142, 104, 255]
        }
    }

    /// Sample biome tint color `[R, G, B]` from `grass.png` / `foliage.png` or water tint.
    #[inline]
    pub fn sample_tint(&self, kind: TintKind, temperature: f32, downfall: f32) -> [u8; 3] {
        match kind {
            TintKind::None => [255, 255, 255],
            TintKind::Water => [63, 118, 228],
            TintKind::Grass => sample_colormap(&self.grass_colormap, temperature, downfall),
            TintKind::Foliage => sample_colormap(&self.foliage_colormap, temperature, downfall),
        }
    }

    /// Sample a texel from layer `layer` at UV `(u, v)` in `[0, 1]` (nearest-neighbor, clamped).
    #[inline]
    pub fn sample_texel(&self, layer: u16, u: f32, v: f32) -> [u8; 4] {
        let l = (layer as usize).min(self.layer_count.saturating_sub(1) as usize);
        let px = (u.clamp(0.0, 0.9999) * TILE_SIZE as f32) as usize;
        let py = (v.clamp(0.0, 0.9999) * TILE_SIZE as f32) as usize;
        let off = (l * (TILE_SIZE as usize * TILE_SIZE as usize) + py * TILE_SIZE as usize + px) * 4;
        [
            self.atlas_rgba[off],
            self.atlas_rgba[off + 1],
            self.atlas_rgba[off + 2],
            self.atlas_rgba[off + 3],
        ]
    }

    /// Upload the `16x16xN` block texture array to the GPU.
    pub fn create_block_texture_array(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("piequeue_block_texture_array"),
            size: wgpu::Extent3d {
                width: TILE_SIZE,
                height: TILE_SIZE,
                depth_or_array_layers: self.layer_count.max(1),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.atlas_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TILE_SIZE * 4),
                rows_per_image: Some(TILE_SIZE),
            },
            wgpu::Extent3d {
                width: TILE_SIZE,
                height: TILE_SIZE,
                depth_or_array_layers: self.layer_count.max(1),
            },
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("piequeue_block_texture_array_view"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        (texture, view)
    }

    /// Upload the `ascii.png` bitmap font sheet to the GPU.
    pub fn create_font_texture(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("piequeue_font_ascii"),
            size: wgpu::Extent3d {
                width: self.font_width,
                height: self.font_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.font_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.font_width * 4),
                rows_per_image: Some(self.font_height),
            },
            wgpu::Extent3d {
                width: self.font_width,
                height: self.font_height,
                depth_or_array_layers: 1,
            },
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }
}

#[inline]
pub fn face_to_index(face: Face) -> usize {
    match face {
        Face::Top => 0,
        Face::Bottom => 1,
        Face::South => 2,
        Face::North => 3,
        Face::East => 4,
        Face::West => 5,
    }
}

#[inline]
pub fn face_from_index(idx: usize) -> Face {
    match idx {
        0 => Face::Top,
        1 => Face::Bottom,
        2 => Face::South,
        3 => Face::North,
        4 => Face::East,
        _ => Face::West,
    }
}

fn resolve_or_fallback_layer(
    block: BlockId,
    tex_stem: &str,
    name_to_layer: &mut HashMap<String, u16>,
    atlas_rgba: &mut Vec<u8>,
    layer_avg_rgba: &mut Vec<[u8; 4]>,
    layer_has_alpha: &mut Vec<bool>,
) -> u16 {
    if let Some(&idx) = name_to_layer.get(tex_stem) {
        return idx;
    }
    // Strip optional prefix/suffix aliases used by older/newer names.
    let key = format!("__fallback_{:?}", block);
    if let Some(&idx) = name_to_layer.get(&key) {
        return idx;
    }
    let rgb = block.avg_rgb();
    let alpha = match block {
        BlockId::Water => 170,
        BlockId::Ice => 190,
        BlockId::Glass
        | BlockId::GlassPane
        | BlockId::WhiteStainedGlass
        | BlockId::OrangeStainedGlass
        | BlockId::YellowStainedGlass
        | BlockId::WhiteStainedGlassPane
        | BlockId::OrangeStainedGlassPane
        | BlockId::YellowStainedGlassPane => 115,
        BlockId::Air => 0,
        _ => 255,
    };
    let idx = layer_avg_rgba.len() as u16;
    push_solid_layer(
        atlas_rgba,
        layer_avg_rgba,
        layer_has_alpha,
        [rgb[0], rgb[1], rgb[2], alpha],
    );
    name_to_layer.insert(key, idx);
    idx
}

fn read_zip_png(archive: &mut ZipArchive<File>, path: &str) -> Option<RgbaImage> {
    let mut entry = archive.by_name(path).ok()?;
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).ok()?;
    image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()
        .map(|img| img.to_rgba8())
}

/// Decode a 1.16.1 block PNG into a single `16x16` RGBA8 tile.
/// Animated vertical strips (`H = k * W`) take frame 0 (top `W x W` square).
/// `32x32` frames (`water_flow`, `lava_flow`) are box-downsampled to `16x16`.
fn decode_block_tile(bytes: &[u8]) -> Option<[u8; (TILE_SIZE * TILE_SIZE * 4) as usize]> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }

    let mut out = [0u8; (TILE_SIZE * TILE_SIZE * 4) as usize];
    // Frame 0 is the top `w x w` region (handles animated vertical strips).
    let frame_h = w.min(h);
    if w == TILE_SIZE && frame_h == TILE_SIZE {
        let len = out.len();
        out.copy_from_slice(&img.as_raw()[..len]);
    } else if w == 32 && frame_h == 32 {
        // Box downsample 2x2 -> 16x16.
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let mut acc = [0u32; 4];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let p = img.get_pixel(x * 2 + dx, y * 2 + dy);
                        for c in 0..4 {
                            acc[c] += p[c] as u32;
                        }
                    }
                }
                let idx = ((y * TILE_SIZE + x) * 4) as usize;
                for c in 0..4 {
                    out[idx + c] = (acc[c] / 4) as u8;
                }
            }
        }
    } else {
        // Generic nearest resample of top square.
        for y in 0..TILE_SIZE {
            let sy = (y * frame_h) / TILE_SIZE;
            for x in 0..TILE_SIZE {
                let sx = (x * w) / TILE_SIZE;
                let p = img.get_pixel(sx.min(w - 1), sy.min(h - 1));
                let idx = ((y * TILE_SIZE + x) * 4) as usize;
                out[idx..idx + 4].copy_from_slice(&p.0);
            }
        }
    }
    Some(out)
}

fn push_tile_layer(
    atlas_rgba: &mut Vec<u8>,
    layer_avg_rgba: &mut Vec<[u8; 4]>,
    layer_has_alpha: &mut Vec<bool>,
    tile: &[u8; (TILE_SIZE * TILE_SIZE * 4) as usize],
) {
    atlas_rgba.extend_from_slice(tile);
    let mut sum = [0u64; 4];
    let mut has_alpha = false;
    let pixels = (TILE_SIZE * TILE_SIZE) as u64;
    for chunk in tile.chunks_exact(4) {
        sum[0] += chunk[0] as u64;
        sum[1] += chunk[1] as u64;
        sum[2] += chunk[2] as u64;
        sum[3] += chunk[3] as u64;
        if chunk[3] < 250 {
            has_alpha = true;
        }
    }
    layer_avg_rgba.push([
        (sum[0] / pixels) as u8,
        (sum[1] / pixels) as u8,
        (sum[2] / pixels) as u8,
        (sum[3] / pixels) as u8,
    ]);
    layer_has_alpha.push(has_alpha);
}

fn push_solid_layer(
    atlas_rgba: &mut Vec<u8>,
    layer_avg_rgba: &mut Vec<[u8; 4]>,
    layer_has_alpha: &mut Vec<bool>,
    rgba: [u8; 4],
) {
    let mut tile = [0u8; (TILE_SIZE * TILE_SIZE * 4) as usize];
    for px in tile.chunks_exact_mut(4) {
        px.copy_from_slice(&rgba);
    }
    atlas_rgba.extend_from_slice(&tile);
    layer_avg_rgba.push(rgba);
    layer_has_alpha.push(rgba[3] < 250);
}

#[inline]
fn sample_colormap(map: &[u8], temperature: f32, downfall: f32) -> [u8; 3] {
    let t = temperature.clamp(0.0, 1.0);
    let d = downfall.clamp(0.0, 1.0) * t;
    let x = ((1.0 - t) * 255.0) as usize;
    let y = ((1.0 - d) * 255.0) as usize;
    let off = (y.min(255) * 256 + x.min(255)) * 4;
    if off + 2 < map.len() {
        [map[off], map[off + 1], map[off + 2]]
    } else {
        [121, 192, 90]
    }
}

fn build_fallback_steve() -> Vec<u8> {
    vec![198u8; 64 * 64 * 4]
}

fn default_colormap(rgb: [u8; 3]) -> Vec<u8> {
    let mut v = vec![0u8; 256 * 256 * 4];
    for px in v.chunks_exact_mut(4) {
        px[0] = rgb[0];
        px[1] = rgb[1];
        px[2] = rgb[2];
        px[3] = 255;
    }
    v
}

/// Measure authentic proportional glyph widths from Minecraft's `16x16` glyph grid.
fn compute_glyph_widths(rgba: &[u8], w: u32, h: u32) -> [u8; 256] {
    let mut widths = [6u8; 256];
    let cell_w = (w / 16).max(1);
    let cell_h = (h / 16).max(1);
    for ch in 0..256u32 {
        if ch == b' ' as u32 {
            widths[ch as usize] = 4;
            continue;
        }
        let gx = (ch % 16) * cell_w;
        let gy = (ch / 16) * cell_h;
        let mut max_x = 0u32;
        let mut found = false;
        for col in (0..cell_w).rev() {
            for row in 0..cell_h {
                let px = gx + col;
                let py = gy + row;
                let off = ((py * w + px) * 4) as usize;
                if off + 3 < rgba.len() && rgba[off + 3] > 20 {
                    max_x = col;
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        widths[ch as usize] = if found {
            ((max_x + 2) * 8 / cell_w).clamp(2, 8) as u8
        } else {
            4
        };
    }
    widths
}

/// Minimal crisp fallback bitmap font (used only if `client.jar` is unavailable).
fn build_fallback_font() -> Vec<u8> {
    let mut rgba = vec![0u8; (FONT_SIZE * FONT_SIZE * 4) as usize];
    // Render minimal 5x7 glyphs for printable ASCII using a tiny embedded stroke table.
    for ch in 33u8..=126u8 {
        let gx = (ch as u32 % 16) * 8;
        let gy = (ch as u32 / 16) * 8;
        let rows = fallback_glyph_5x7(ch);
        for (r, bits) in rows.iter().enumerate() {
            for c in 0..5u32 {
                if (bits >> (4 - c)) & 1 != 0 {
                    let px = gx + c;
                    let py = gy + r as u32;
                    let off = ((py * FONT_SIZE + px) * 4) as usize;
                    rgba[off] = 255;
                    rgba[off + 1] = 255;
                    rgba[off + 2] = 255;
                    rgba[off + 3] = 255;
                }
            }
        }
    }
    rgba
}

fn fallback_glyph_5x7(ch: u8) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        b'3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        b':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        b'/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        b'=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        b'[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        b']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        b'%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        _ => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    }
}

/// Read an arbitrary PNG entry (e.g. `assets/minecraft/textures/gui/widgets.png`) from a
/// Minecraft 1.16.1 client JAR as raw RGBA8 pixels. Zero Mojang assets are redistributed.
pub fn read_jar_png_rgba(jar_path: &Path, entry_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    if !jar_path.exists() {
        return None;
    }
    let file = File::open(jar_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let rgba = read_zip_png(&mut archive, entry_path)?;
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}
