// PieQueue native Rust Minecraft 1.16.1 WGSL shaders.
// Terrain pass (opaque + cutout + translucent) and 2D HUD / F3 / Pie Chart overlay pass.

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
    // packed 0x00RRGGBB tint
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
    // Authentic Minecraft directional face shading:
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
    switch ao {
        case 0u: { return 0.52; }
        case 1u: { return 0.70; }
        case 2u: { return 0.86; }
        default: { return 1.00; }
    }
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
    let tint = vec3<f32>(r, g, b);

    // Non-linear MC-style light curves: cool daylight sky light vs warm torch/lava block light.
    let sky_curve = pow(sky, 1.55);
    let blk_curve = pow(blk, 1.45);
    let sky_rgb = vec3<f32>(0.94, 0.97, 1.00) * sky_curve;
    let blk_rgb = vec3<f32>(1.00, 0.84, 0.62) * blk_curve * 1.08;
    let ambient = vec3<f32>(0.09, 0.10, 0.12);
    let light_rgb = clamp(max(sky_rgb, blk_rgb) + ambient, vec3<f32>(0.0), vec3<f32>(1.15));

    let shade = face_shade(face) * ao_curve(ao);
    out.color = tint * light_rgb * shade;
    out.alpha = select(f32(alpha_u8) / 255.0, 1.0, alpha_u8 == 0u);

    let dx = in.pos.x - uniforms.camera_pos.x;
    let dy = in.pos.y - uniforms.camera_pos.y;
    let dz = in.pos.z - uniforms.camera_pos.z;
    let dist = sqrt(dx * dx + dy * dy + dz * dz);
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
