//! Built-in F3 Debug Screen, Interactive F3+Shift Pie Chart, Crosshair, and Hotbar renderer.
//!
//! Generates compact 2D overlay quads rendered with `ascii.png` loaded directly from
//! Minecraft 1.16.1 `client.jar`.

use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};
use mc116::blocks::BlockId;
use mc116::piechart::{PieChartReport, PieSlice};

/// 2D overlay vertex matching `vs_overlay` in `shader.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct OverlayVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub mode: u32,
}

/// Snapshot of runtime telemetry displayed on the F3 debug screen.
pub struct DebugHudState {
    pub fps: f32,
    pub frame_ms: f32,
    pub chunks_loaded: usize,
    pub chunks_drawn: usize,
    pub chunks_culled: usize,
    pub triangles_drawn: usize,
    pub ram_mb: f32,
    pub pos: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub biome_name: String,
    pub biome_id: i32,
    pub sky_light: u8,
    pub block_light: u8,
    pub seed: i64,
    pub backend_name: String,
    pub adapter_name: String,
    pub render_distance: i32,
    pub fov_deg: f32,
    pub flying: bool,
    pub target_block: Option<([i32; 3], BlockId)>,
    pub hotbar: [BlockId; 9],
    pub selected_slot: usize,
    pub show_f3: bool,
    pub show_pie: bool,
    pub show_hotbar: bool,
    pub show_hand: bool,
    pub time_secs: f32,
    pub pointer_locked: bool,
    pub pie_path: Vec<usize>,
    pub pie_report: Option<PieChartReport>,
    pub live_block_entities: u32,
    pub live_furnaces: u32,
    pub live_chests: u32,
    pub live_campfires: u32,
    pub live_spawners: u32,
    pub live_lava_blocks: u32,
    pub live_crying_obs: u32,
}

/// Stateful 2D quad batch builder in pixel coordinates (top-left origin `(0, 0)`).
pub struct OverlayBuilder {
    pub verts: Vec<OverlayVertex>,
    pub indices: Vec<u32>,
    screen_w: f32,
    screen_h: f32,
}

impl OverlayBuilder {
    pub fn new(screen_w: u32, screen_h: u32) -> Self {
        Self {
            verts: Vec::with_capacity(2048),
            indices: Vec::with_capacity(3072),
            screen_w: screen_w.max(1) as f32,
            screen_h: screen_h.max(1) as f32,
        }
    }

    #[inline]
    fn px_to_ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [
            (x / self.screen_w) * 2.0 - 1.0,
            1.0 - (y / self.screen_h) * 2.0,
        ]
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let base = self.verts.len() as u32;
        let p0 = self.px_to_ndc(x, y);
        let p1 = self.px_to_ndc(x + w, y);
        let p2 = self.px_to_ndc(x + w, y + h);
        let p3 = self.px_to_ndc(x, y + h);
        self.verts.push(OverlayVertex { pos: p0, uv: [0.0, 0.0], color, mode: 0 });
        self.verts.push(OverlayVertex { pos: p1, uv: [0.0, 0.0], color, mode: 0 });
        self.verts.push(OverlayVertex { pos: p2, uv: [0.0, 0.0], color, mode: 0 });
        self.verts.push(OverlayVertex { pos: p3, uv: [0.0, 0.0], color, mode: 0 });
        self.indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }

    pub fn rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: [f32; 4]) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y, t, h, color);
        self.rect(x + w - t, y, t, h, color);
    }

    pub fn pie_wedge(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: [f32; 4],
    ) {
        let span = (end_angle - start_angle).max(0.0);
        if span <= 0.0001 {
            return;
        }
        let segs = ((span / TAU) * 48.0).ceil().clamp(2.0, 48.0) as usize;
        let center_idx = self.verts.len() as u32;
        self.verts.push(OverlayVertex {
            pos: self.px_to_ndc(cx, cy),
            uv: [0.0, 0.0],
            color,
            mode: 0,
        });
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let a = start_angle + span * t;
            let px = cx + a.cos() * radius;
            let py = cy + a.sin() * radius;
            self.verts.push(OverlayVertex {
                pos: self.px_to_ndc(px, py),
                uv: [0.0, 0.0],
                color,
                mode: 0,
            });
        }
        for i in 0..segs as u32 {
            self.indices
                .extend_from_slice(&[center_idx, center_idx + 1 + i, center_idx + 2 + i]);
        }
    }

    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        scale: f32,
        text: &str,
        color: [f32; 4],
        glyph_widths: &[u8; 256],
        shadow: bool,
    ) {
        if shadow {
            let sh = [color[0] * 0.22, color[1] * 0.22, color[2] * 0.22, color[3] * 0.9];
            self.text_pass(x + scale, y + scale, scale, text, sh, glyph_widths);
        }
        self.text_pass(x, y, scale, text, color, glyph_widths);
    }

    fn text_pass(
        &mut self,
        x: f32,
        y: f32,
        scale: f32,
        text: &str,
        color: [f32; 4],
        glyph_widths: &[u8; 256],
    ) {
        let mut cx = x;
        let cell_uv = 1.0 / 16.0;
        let glyph_px = 8.0 * scale;
        for ch in text.bytes() {
            let adv = glyph_widths[ch as usize] as f32 * scale;
            if ch > b' ' && ch < 128 {
                let col = (ch % 16) as f32;
                let row = (ch / 16) as f32;
                let u0 = col * cell_uv;
                let v0 = row * cell_uv;
                let u1 = u0 + cell_uv;
                let v1 = v0 + cell_uv;

                let base = self.verts.len() as u32;
                self.verts.push(OverlayVertex { pos: self.px_to_ndc(cx, y), uv: [u0, v0], color, mode: 1 });
                self.verts.push(OverlayVertex { pos: self.px_to_ndc(cx + glyph_px, y), uv: [u1, v0], color, mode: 1 });
                self.verts.push(OverlayVertex { pos: self.px_to_ndc(cx + glyph_px, y + glyph_px), uv: [u1, v1], color, mode: 1 });
                self.verts.push(OverlayVertex { pos: self.px_to_ndc(cx, y + glyph_px), uv: [u0, v1], color, mode: 1 });
                self.indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
            }
            cx += adv;
        }
    }

    pub fn measure_text(&self, scale: f32, text: &str, glyph_widths: &[u8; 256]) -> f32 {
        text.bytes()
            .map(|ch| glyph_widths[ch as usize] as f32 * scale)
            .sum()
    }
}

/// A single node in the interactive F3+Shift pie chart hierarchy.
#[derive(Clone, Debug)]
pub struct PieDisplaySlice {
    pub label: String,
    pub pct: f32,
    pub count: u32,
    pub color: [f32; 4],
    pub children: Vec<PieDisplaySlice>,
}

/// Build the full overlay vertex/index batch for a frame.
pub fn build_overlay(
    screen_w: u32,
    screen_h: u32,
    assets: &crate::assets::AssetPack,
    state: &DebugHudState,
) -> (Vec<OverlayVertex>, Vec<u32>) {
    let glyph_widths = &assets.glyph_widths;
    let mut b = OverlayBuilder::new(screen_w, screen_h);
    let w = screen_w as f32;
    let h = screen_h as f32;
    let scale = (h / 540.0).clamp(1.25, 2.5);
    let line_h = 10.5 * scale;

    // 1. Crosshair in center (always shown when playing).
    let cx = w * 0.5;
    let cy = h * 0.5;
    let ch_len = 8.0 * (scale * 0.75);
    let ch_t = (1.5 * scale * 0.75).max(1.5);
    b.rect(cx - ch_len, cy - ch_t * 0.5, ch_len * 2.0, ch_t, [1.0, 1.0, 1.0, 0.85]);
    b.rect(cx - ch_t * 0.5, cy - ch_len, ch_t, ch_len * 2.0, [1.0, 1.0, 1.0, 0.85]);

    // 1b. First-person right hand sampled pixel-exact from Vanilla `entity/steve.png` (with subtle sway — Horizon #66!).
    if state.show_hand {
        let sway_x = (state.time_secs * 1.4).sin() * 2.5 * scale;
        let sway_y = (state.time_secs * 2.8).cos() * 1.8 * scale;
        let arm_w = 88.0 * scale;
        let arm_h = 220.0 * scale;
        let ax = w - arm_w * 0.96 + sway_x;
        let ay = h - arm_h * 0.90 + sway_y;
        let angle = -0.38f32;
        let (sa, ca) = angle.sin_cos();
        let rot = |b: &OverlayBuilder, lx: f32, ly: f32| -> [f32; 2] {
            let rx = lx * ca - ly * sa;
            let ry = lx * sa + ly * ca;
            b.px_to_ndc(ax + rx, ay + ry)
        };
        let light_scale = (state.sky_light.max(state.block_light) as f32 / 15.0).max(0.28);
        let draw_arm_grid = |b: &mut OverlayBuilder,
                             x0: f32,
                             x1: f32,
                             u0: u32,
                             v0: u32,
                             shade: f32| {
            let cols = 4u32;
            let rows = 12u32;
            for py in 0..rows {
                let y0 = arm_h * (py as f32 / rows as f32);
                let y1 = arm_h * ((py + 1) as f32 / rows as f32);
                for px in 0..cols {
                    let c = assets.sample_steve_pixel(u0 + px, v0 + py);
                    let lx0 = x0 + (x1 - x0) * (px as f32 / cols as f32);
                    let lx1 = x0 + (x1 - x0) * ((px + 1) as f32 / cols as f32);
                    let col = [
                        (c[0] as f32 / 255.0) * light_scale * shade,
                        (c[1] as f32 / 255.0) * light_scale * shade,
                        (c[2] as f32 / 255.0) * light_scale * shade,
                        1.0,
                    ];
                    let base = b.verts.len() as u32;
                    let p0 = rot(b, lx0, y0);
                    let p1 = rot(b, lx1, y0);
                    let p2 = rot(b, lx1, y1);
                    let p3 = rot(b, lx0, y1);
                    b.verts.push(OverlayVertex { pos: p0, uv: [0.0, 0.0], color: col, mode: 0 });
                    b.verts.push(OverlayVertex { pos: p1, uv: [0.0, 0.0], color: col, mode: 0 });
                    b.verts.push(OverlayVertex { pos: p2, uv: [0.0, 0.0], color: col, mode: 0 });
                    b.verts.push(OverlayVertex { pos: p3, uv: [0.0, 0.0], color: col, mode: 0 });
                    b.indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
                }
            }
        };
        // Exact Steve right arm UVs: outer-side (40,20) shaded + front (44,20) lit!
        draw_arm_grid(&mut b, -14.0 * scale, 0.0, 40, 20, 0.80);
        draw_arm_grid(&mut b, 0.0, arm_w, 44, 20, 1.00);
    }

    // 2. Hotbar (hidden until you enter the seed; Survival Easy starts completely empty).
    if state.show_hotbar {
        let slot_sz = 24.0 * scale;
        let bar_w = slot_sz * 9.0;
        let bar_x = (w - bar_w) * 0.5;
        let bar_y = h - slot_sz - 8.0 * scale;
        b.rect(bar_x - 2.0, bar_y - 2.0, bar_w + 4.0, slot_sz + 4.0, [0.05, 0.05, 0.07, 0.78]);
        for i in 0..9 {
            let sx = bar_x + i as f32 * slot_sz;
            if state.hotbar[i] != BlockId::Air {
                let rgb = state.hotbar[i].avg_rgb();
                let pad = 4.0 * scale;
                b.rect(sx + pad, bar_y + pad, slot_sz - pad * 2.0, slot_sz - pad * 2.0, [
                    rgb[0] as f32 / 255.0,
                    rgb[1] as f32 / 255.0,
                    rgb[2] as f32 / 255.0,
                    0.95,
                ]);
            }
            let num = format!("{}", i + 1);
            b.text(sx + 2.5 * scale, bar_y + 2.0 * scale, scale * 0.6, &num, [0.9, 0.9, 0.9, 0.9], glyph_widths, true);
            if i == state.selected_slot {
                b.rect_outline(sx, bar_y, slot_sz, slot_sz, 2.0 * scale * 0.7, [1.0, 1.0, 1.0, 0.98]);
            } else {
                b.rect_outline(sx, bar_y, slot_sz, slot_sz, 1.0, [0.45, 0.45, 0.48, 0.6]);
            }
        }

        // Active block label right above hotbar (only when holding a non-empty slot).
        let active_block = state.hotbar[state.selected_slot];
        if active_block != BlockId::Air {
            let active_name = active_block.name();
            let name_w = b.measure_text(scale * 0.85, active_name, glyph_widths);
            b.text(
                (w - name_w) * 0.5,
                bar_y - 12.0 * scale,
                scale * 0.85,
                active_name,
                [1.0, 1.0, 1.0, 0.92],
                glyph_widths,
                true,
            );
        }
    }

    // 3. Minimal hint chip when F3 is hidden.
    if !state.show_f3 {
        let hint = if state.pointer_locked {
            format!(
                "Seed {} | {:.0} FPS | F3 Debug | Shift+F3 Pie | R Reset | F Fly | Esc Cursor",
                state.seed, state.fps
            )
        } else {
            format!(
                "Click to Lock Mouse | Seed {} | WASD Move | LMB/RMB Edit | R Reset | Esc Menu",
                state.seed
            )
        };
        let tw = b.measure_text(scale * 0.75, &hint, glyph_widths);
        b.rect(6.0, 6.0, tw + 12.0, 10.5 * scale * 0.85 + 6.0, [0.0, 0.0, 0.0, 0.55]);
        b.text(12.0, 10.0, scale * 0.75, &hint, [0.92, 0.96, 1.0, 0.95], glyph_widths, true);
    }

    // 4. Full F3 Debug Screen.
    if state.show_f3 {
        let bx = state.pos[0].floor() as i32;
        let by = state.pos[1].floor() as i32;
        let bz = state.pos[2].floor() as i32;
        let cx_c = bx.div_euclid(16);
        let cz_c = bz.div_euclid(16);
        let facing = yaw_to_facing(state.yaw_deg);
        let mode_str = if state.flying { "Creative Fly" } else { "Survival" };

        let left_lines = vec![
            format!("PieQueue 1.16.1 (Native Rust / Horizon-style)"),
            format!("{:.0} fps ({:.2} ms) RD: {} FOV: {:.0}", state.fps, state.frame_ms, state.render_distance, state.fov_deg),
            format!("Chunks: {} loaded | {} drawn | {} culled | {} tris", state.chunks_loaded, state.chunks_drawn, state.chunks_culled, state.triangles_drawn),
            format!("Mode: {} | Seed: {}", mode_str, state.seed),
            format!("XYZ: {:.2} / {:.2} / {:.2}", state.pos[0], state.pos[1], state.pos[2]),
            format!("Block: {} {} {} [Chunk {} {}]", bx, by, bz, cx_c, cz_c),
            format!("Facing: {} ({:.1} / {:.1})", facing, state.yaw_deg, state.pitch_deg),
            format!("Biome: {} ({})", state.biome_name, state.biome_id),
            format!("Light: sky {} block {}", state.sky_light, state.block_light),
            format!("Live BEs: {} (furn {} chest {} camp {} spawn {})", state.live_block_entities, state.live_furnaces, state.live_chests, state.live_campfires, state.live_spawners),
            format!("Live Emit: lava {} crying_obs {}", state.live_lava_blocks, state.live_crying_obs),
        ];

        for (i, line) in left_lines.iter().enumerate() {
            let tw = b.measure_text(scale * 0.85, line, glyph_widths);
            let ly = 6.0 + i as f32 * line_h;
            b.rect(4.0, ly - 1.5, tw + 8.0, line_h, [0.0, 0.0, 0.0, 0.52]);
            b.text(8.0, ly, scale * 0.85, line, [0.95, 0.95, 0.95, 1.0], glyph_widths, true);
        }

        let mut right_lines = vec![
            format!("Backend: {}", state.backend_name),
            format!("GPU: {}", state.adapter_name),
            format!("Mem: {:.1} MiB (est RSS/buffers)", state.ram_mb),
        ];
        if let Some(([tx, ty, tz], blk)) = state.target_block {
            right_lines.push(format!("Target: {} {} {}", tx, ty, tz));
            right_lines.push(format!("Block: {}", blk.name()));
        } else {
            right_lines.push("Target: none".to_string());
        }

        for (i, line) in right_lines.iter().enumerate() {
            let tw = b.measure_text(scale * 0.85, line, glyph_widths);
            let ly = 6.0 + i as f32 * line_h;
            let lx = (w - tw - 12.0).max(4.0);
            b.rect(lx - 4.0, ly - 1.5, tw + 8.0, line_h, [0.0, 0.0, 0.0, 0.52]);
            b.text(lx, ly, scale * 0.85, line, [0.95, 0.95, 0.95, 1.0], glyph_widths, true);
        }
    }

    // 5. Interactive F3+Shift Pie Chart (bottom-right, supports 0-9 drilldown).
    if state.show_pie {
        let root = build_pie_tree(state);
        let (path_name, slices) = resolve_pie_path(&root, &state.pie_path);
        let radius = (h * 0.14).clamp(58.0, 120.0);
        let px = w - radius - 22.0;
        let py = h - radius - 42.0 - slices.len() as f32 * (line_h * 0.82);

        // Background card.
        let card_w = radius * 2.0 + 28.0;
        let card_h = radius * 2.0 + 36.0 + slices.len() as f32 * (line_h * 0.85);
        b.rect(px - radius - 14.0, py - radius - 22.0, card_w, card_h, [0.02, 0.02, 0.04, 0.72]);
        b.text(
            px - radius - 8.0,
            py - radius - 17.0,
            scale * 0.78,
            &format!("{} [0:up 1-9:in]", path_name),
            [0.98, 0.92, 0.55, 1.0],
            glyph_widths,
            true,
        );

        // Pie disc wedges.
        let total: f32 = slices.iter().map(|s| s.pct.max(0.0)).sum::<f32>().max(0.001);
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for slice in slices {
            let sweep = (slice.pct.max(0.0) / total) * TAU;
            b.pie_wedge(px, py, radius, angle, angle + sweep, slice.color);
            angle += sweep;
        }
        b.rect_outline(px - radius - 1.0, py - radius - 1.0, radius * 2.0 + 2.0, radius * 2.0 + 2.0, 1.0, [0.35, 0.35, 0.4, 0.45]);

        // Legend rows under the pie.
        for (i, slice) in slices.iter().take(9).enumerate() {
            let ly = py + radius + 8.0 + i as f32 * (line_h * 0.82);
            let lx = px - radius - 8.0;
            b.rect(lx, ly + 1.0, 7.0 * scale * 0.75, 7.0 * scale * 0.75, slice.color);
            let row = format!("[{}] {} {:.1}% ({})", i + 1, slice.label, slice.pct, slice.count);
            b.text(lx + 10.0 * scale * 0.75, ly, scale * 0.72, &row, [0.95, 0.95, 0.95, 1.0], glyph_widths, true);
        }
    }

    (b.verts, b.indices)
}

fn yaw_to_facing(yaw_deg: f32) -> &'static str {
    let y = yaw_deg.rem_euclid(360.0);
    if !(45.0..315.0).contains(&y) {
        "south (+Z)"
    } else if y < 135.0 {
        "west (-X)"
    } else if y < 225.0 {
        "north (-Z)"
    } else {
        "east (+X)"
    }
}

/// Build the interactive pie-chart tree blending live loaded-chunk counts with `mc116::piechart`.
fn build_pie_tree(state: &DebugHudState) -> PieDisplaySlice {
    let be_total = state.live_block_entities.max(1) as f32;
    let be_children = vec![
        PieDisplaySlice {
            label: "furnace".into(),
            pct: state.live_furnaces as f32 / be_total * 100.0,
            count: state.live_furnaces,
            color: [0.22, 0.88, 0.36, 1.0],
            children: vec![],
        },
        PieDisplaySlice {
            label: "chest".into(),
            pct: state.live_chests as f32 / be_total * 100.0,
            count: state.live_chests,
            color: [0.95, 0.74, 0.20, 1.0],
            children: vec![],
        },
        PieDisplaySlice {
            label: "campfire".into(),
            pct: state.live_campfires as f32 / be_total * 100.0,
            count: state.live_campfires,
            color: [0.95, 0.42, 0.20, 1.0],
            children: vec![],
        },
        PieDisplaySlice {
            label: "spawner".into(),
            pct: state.live_spawners as f32 / be_total * 100.0,
            count: state.live_spawners,
            color: [0.76, 0.32, 0.92, 1.0],
            children: vec![],
        },
    ];

    let mut entity_children = vec![PieDisplaySlice {
        label: "blockEntities".into(),
        pct: 58.0,
        count: state.live_block_entities,
        color: [0.22, 0.86, 0.42, 1.0],
        children: be_children,
    }];

    // Add static mc116 piechart slices if available.
    if let Some(ref rep) = state.pie_report {
        for (i, s) in rep
            .tick_block_entities
            .iter()
            .chain(rep.render_block_entities.iter())
            .take(5)
            .enumerate()
        {
            entity_children.push(pie_slice_to_display(s, i));
        }
    }

    let emit_total = (state.live_lava_blocks + state.live_crying_obs).max(1) as f32;
    let particle_children = vec![
        PieDisplaySlice {
            label: "lava".into(),
            pct: state.live_lava_blocks as f32 / emit_total * 100.0,
            count: state.live_lava_blocks,
            color: [1.0, 0.38, 0.14, 1.0],
            children: vec![],
        },
        PieDisplaySlice {
            label: "crying_obs".into(),
            pct: state.live_crying_obs as f32 / emit_total * 100.0,
            count: state.live_crying_obs,
            color: [0.68, 0.22, 0.98, 1.0],
            children: vec![],
        },
    ];

    let tick_node = PieDisplaySlice {
        label: "tick".into(),
        pct: 42.0,
        count: state.live_block_entities + state.chunks_loaded as u32,
        color: [0.25, 0.78, 0.42, 1.0],
        children: vec![PieDisplaySlice {
            label: "level".into(),
            pct: 100.0,
            count: state.live_block_entities,
            color: [0.20, 0.72, 0.88, 1.0],
            children: vec![PieDisplaySlice {
                label: "entities".into(),
                pct: 100.0,
                count: state.live_block_entities,
                color: [0.95, 0.68, 0.20, 1.0],
                children: entity_children,
            }],
        }],
    };

    let render_node = PieDisplaySlice {
        label: "gameRenderer".into(),
        pct: 48.0,
        count: state.chunks_drawn as u32,
        color: [0.28, 0.60, 0.96, 1.0],
        children: vec![
            PieDisplaySlice {
                label: "terrain".into(),
                pct: 64.0,
                count: state.chunks_drawn as u32,
                color: [0.26, 0.82, 0.72, 1.0],
                children: vec![],
            },
            PieDisplaySlice {
                label: "particles".into(),
                pct: 22.0,
                count: state.live_lava_blocks + state.live_crying_obs,
                color: [0.98, 0.42, 0.20, 1.0],
                children: particle_children,
            },
            PieDisplaySlice {
                label: "entities".into(),
                pct: 14.0,
                count: state.live_chests + state.live_spawners,
                color: [0.88, 0.78, 0.22, 1.0],
                children: vec![],
            },
        ],
    };

    PieDisplaySlice {
        label: "root".into(),
        pct: 100.0,
        count: state.chunks_loaded as u32,
        color: [0.6, 0.6, 0.6, 1.0],
        children: vec![
            tick_node,
            render_node,
            PieDisplaySlice {
                label: "display".into(),
                pct: 10.0,
                count: 1,
                color: [0.74, 0.74, 0.78, 1.0],
                children: vec![],
            },
        ],
    }
}

fn pie_slice_to_display(s: &PieSlice, idx: usize) -> PieDisplaySlice {
    const PALETTE: [[f32; 4]; 6] = [
        [0.95, 0.35, 0.32, 1.0],
        [0.32, 0.88, 0.56, 1.0],
        [0.35, 0.66, 0.98, 1.0],
        [0.96, 0.82, 0.28, 1.0],
        [0.82, 0.40, 0.95, 1.0],
        [0.98, 0.56, 0.26, 1.0],
    ];
    PieDisplaySlice {
        label: s.name.clone(),
        pct: s.pct.max(0.1),
        count: s.count,
        color: PALETTE[idx % PALETTE.len()],
        children: vec![],
    }
}

fn resolve_pie_path<'a>(root: &'a PieDisplaySlice, path: &[usize]) -> (String, &'a [PieDisplaySlice]) {
    let mut cur = root;
    let mut label = root.label.clone();
    for &idx in path {
        if let Some(child) = cur.children.get(idx) {
            if !child.children.is_empty() {
                cur = child;
                label.push('.');
                label.push_str(&child.label);
            } else {
                break;
            }
        } else {
            break;
        }
    }
    (label, &cur.children)
}
