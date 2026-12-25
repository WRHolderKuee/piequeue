// PieQueue native Rust Minecraft 1.16.1 WGSL shaders.
// Terrain pass (opaque + cutout + translucent) and selection wireframe line pass.
//
// Lighting, directional face shading, AO, and fog follow Minecraft 1.16.1 Java ground truth:
// - `DimensionType.java:227-237`: brightness curve `g / (4.0 - 3.0 * g)`.
// - `LightmapTextureManager.java:97-160`: warm blocklight tint, additive sky + block blend,
//   dual `0.04` lerp toward `0.75`, `method_23795` gamma curve `1 - (1 - c)^4` at `gamma = 0.5`.
// - `ClientWorld.java:727-747`: directional face shade (`+Y=1.0, NS=0.8, EW=0.6, -Y=0.5`).
// - `AbstractBlock.java:251` & `BlockModelRenderer.java:384-485`: AO (`0.4, 0.6, 0.8, 1.0`).
// - `BackgroundRenderer.java:223-230`: radial distance fog (`setupNvFogDistance`).
// - All WGSL math avoids `pow(0.0, y)` (Horizon `#25464` NaN safety on DX12/Vulkan/Metal).

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    // x = fog_start, y = fog_end, z = time_secs, w = alpha_cutoff
    fog_params: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> uniforms: FrameUniforms;

@group(0) @binding(1)
var t_blocks: texture_2d_array<f32>;

@group(0) @binding(2)
var s_blocks: sampler;

struct TerrainVertexInput {
    @location(0) pos: vec3<f32>,
    // bits 0..8 = u (0..255 -> 0..1), 8..16 = v (0..255 -> 0..1), 16..32 = layer
    @location(1) uv_layer: u32,
    // bits 0..4 = sky_light (0..15), 4..8 = block_light (0..15), 8..11 = face (0..5),
    // bits 11..13 = ao (0..3), 13 = cutout, 14 = translucent, 16..24 = vertex_alpha (0..255)
    @location(2) light_ao_face: u32,
    // packed 0x00RRGGBB sRGB tint (biome tint or Steve skin pixel)
    @location(3) tint_rgb: u32,
};

struct TerrainVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) color: vec3<f32>,
    @location(3) alpha: f32,
    @location(4) fog_factor: f32,
};

fn face_shade(face: u32) -> f32 {
    // Vanilla 1.16.1 `ClientWorld.getBrightness`:
    // 0 = +Y (Top), 1 = -Y (Bottom), 2 = +Z (South), 3 = -Z (North), 4 = +X (East), 5 = -X (West)
    switch face {
        case 0u: { return 1.00; }
        case 1u: { return 0.50; }
        case 2u: { return 0.80; }
        case 3u: { return 0.80; }
        case 4u: { return 0.60; }
        default: { return 0.60; }
    }
}

fn ao_curve(ao: u32) -> f32 {
    // Vanilla 1.16.1 `AbstractBlock.getAmbientOcclusionLightLevel` (0.2 full cube, 1.0 open):
    // average of 4 corners = (0.4, 0.6, 0.8, 1.0).
    switch ao {
        case 0u: { return 0.40; }
        case 1u: { return 0.60; }
        case 2u: { return 0.80; }
        default: { return 1.00; }
    }
}

// Vanilla 1.16.1 `DimensionType.method_28515` for ambientLight = 0.0 (Overworld).
fn mc_light_brightness(level_norm: f32) -> f32 {
    return level_norm / (4.0 - 3.0 * level_norm);
}

// Vanilla 1.16.1 `LightmapTextureManager.method_23795`: 1 - (1 - x)^4.
fn mc_gamma_lift(c: vec3<f32>) -> vec3<f32> {
    let u = vec3<f32>(1.0) - c;
    let u2 = u * u;
    return vec3<f32>(1.0) - u2 * u2;
}

// IEC 61966-2-1 sRGB -> linear (NaN-safe: pow base is always >= 0.055).
fn srgb_to_linear_channel(c: f32) -> f32 {
    let cc = max(c, 0.0);
    let lo = cc / 12.92;
    let hi = pow((cc + 0.055) / 1.055, 2.4);
    return select(hi, lo, cc <= 0.04045);
}

fn srgb_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(rgb.r),
        srgb_to_linear_channel(rgb.g),
        srgb_to_linear_channel(rgb.b),
    );
}

// Exact Vanilla 1.16.1 Overworld noon lightmap evaluation (sRGB output space, gamma = 0.5).
fn mc_lightmap_srgb(sky_norm: f32, blk_norm: f32, time_secs: f32) -> vec3<f32> {
    // Subtle deterministic blocklight flicker matching `LightmapTextureManager.tick` (0 at t=0).
    let flicker = (sin(time_secs * 7.13) * 0.5
        + sin(time_secs * 13.37) * 0.3
        + sin(time_secs * 23.11) * 0.2) * 0.025;
    let blk_scale = 1.5 + flicker;
    let sky_darken = 1.0; // Noon clear sky (matches `engine.rs` daylight clear color).
    let sky_factor = sky_darken * 0.95 + 0.05;

    let q = mc_light_brightness(sky_norm) * sky_factor;
    let r = mc_light_brightness(blk_norm) * blk_scale;

    // Warm torch/lava curve (`LightmapTextureManager.java:106-109`).
    let blk_rgb = vec3<f32>(
        r,
        r * ((r * 0.6 + 0.4) * 0.6 + 0.4),
        r * (r * r * 0.6 + 0.4),
    );
    // Cool sky tint (`LightmapTextureManager.java:97-98,113-115`).
    let sky_tint = mix(vec3<f32>(sky_darken, sky_darken, 1.0), vec3<f32>(1.0), 0.35);

    // Additive blend (NOT max), dual 0.04 lerp to 0.75, and gamma=0.5 lift matching `preview.rs`.
    var c = blk_rgb + sky_tint * q;
    c = mix(c, vec3<f32>(0.75), 0.04);
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    c = mix(c, mc_gamma_lift(c), 0.5);
    c = mix(c, vec3<f32>(0.75), 0.04);
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_terrain(in: TerrainVertexInput) -> TerrainVertexOutput {
    var out: TerrainVertexOutput;
    out.clip_pos = uniforms.view_proj * vec4<f32>(in.pos, 1.0);

    let u = f32(in.uv_layer & 0xFFu) / 255.0;
    let v = f32((in.uv_layer >> 8u) & 0xFFu) / 255.0;
    out.uv = vec2<f32>(u, v);
    out.layer = (in.uv_layer >> 16u) & 0xFFFFu;

    let sky = f32(in.light_ao_face & 0xFu) / 15.0;
    let blk = f32((in.light_ao_face >> 4u) & 0xFu) / 15.0;
    let face = (in.light_ao_face >> 8u) & 0x7u;
    let ao = (in.light_ao_face >> 11u) & 0x3u;
    let alpha_u8 = (in.light_ao_face >> 16u) & 0xFFu;

    let r = f32((in.tint_rgb >> 16u) & 0xFFu) / 255.0;
    let g = f32((in.tint_rgb >> 8u) & 0xFFu) / 255.0;
    let b = f32(in.tint_rgb & 0xFFu) / 255.0;
    let tint_srgb = vec3<f32>(r, g, b);

    // Combine Vanilla sRGB lighting, face shade, AO, and tint, then convert to linear space
    // to multiply cleanly against `Rgba8UnormSrgb` block textures on an sRGB swapchain.
    let light_srgb = mc_lightmap_srgb(sky, blk, uniforms.fog_params.z);
    let shade_srgb = face_shade(face) * ao_curve(ao);
    out.color = srgb_to_linear(tint_srgb * light_srgb * shade_srgb);
    // Do NOT multiply alpha by face shade (Horizon `#491`).
    out.alpha = select(f32(alpha_u8) / 255.0, 1.0, alpha_u8 == 0u);

    // Radial eye distance matching `RenderSystem.setupNvFogDistance()`.
    let dist = length(in.pos - uniforms.camera_pos.xyz);
    let fog_span = max(uniforms.fog_params.y - uniforms.fog_params.x, 1.0);
    out.fog_factor = clamp((dist - uniforms.fog_params.x) / fog_span, 0.0, 1.0);

    return out;
}

@fragment
fn fs_terrain_opaque(in: TerrainVertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(t_blocks, s_blocks, in.uv, i32(in.layer));
    if (texel.a < uniforms.fog_params.w) {
        discard;
    }
    let lit = texel.rgb * in.color;
    // Squared falloff keeps fog gentle from `engine.rs`'s 0.62..0.75 band to match Vanilla 0.75..1.0.
    let fogged = mix(lit, uniforms.fog_color.rgb, in.fog_factor * in.fog_factor);
    return vec4<f32>(fogged, 1.0);
}

@fragment
fn fs_terrain_translucent(in: TerrainVertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(t_blocks, s_blocks, in.uv, i32(in.layer));
    let out_a = texel.a * in.alpha;
    if (out_a < 0.02) {
        discard;
    }
    let lit = texel.rgb * in.color;
    let fogged = mix(lit, uniforms.fog_color.rgb, in.fog_factor * in.fog_factor);
    return vec4<f32>(fogged, out_a);
}

// ---------- Selection Wireframe / Simple Line Shader ----------

struct LineVertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(in: LineVertexInput) -> LineVertexOutput {
    var out: LineVertexOutput;
    out.clip_pos = uniforms.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_line(in: LineVertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
