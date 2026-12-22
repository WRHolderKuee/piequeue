//! Faithful Minecraft 1.16.1 Options / SpeedrunAPI Mod Configs UI primitives.
//!
//! Loads `options_background.png`, `widgets.png`, and `writable_book.png` directly from
//! the user's local `minecraft-1.16.1-client-obf.jar` (zero redistributed Mojang assets!),
//! falling back to pixel-accurate procedural textures when the JAR is absent.

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use piequeue_client::assets::read_jar_png_rgba;
use std::path::Path;

/// Loaded Minecraft 1.16.1 GUI textures used by `Options` and `Mod Configs`.
pub struct McGuiTextures {
    pub dirt_bg: TextureHandle,
    pub dirt_bg_dark: TextureHandle,
    pub widgets: Option<TextureHandle>,
    pub book_icon: TextureHandle,
    pub loaded_from_jar: bool,
}

impl McGuiTextures {
    pub fn load(ctx: &egui::Context, jar_path: &str) -> Self {
        let path = Path::new(jar_path);
        let mut loaded_from_jar = false;

        // 1. Dirt background (`options_background.png`, 16x16), darkened to vanilla 0.25 & 0.14
        let (bg_w, bg_h, bg_raw) = if let Some(img) =
            read_jar_png_rgba(path, "assets/minecraft/textures/gui/options_background.png")
        {
            loaded_from_jar = true;
            img
        } else {
            procedural_dirt_tile()
        };
        let darken = |src: &[u8], factor: f32| -> Vec<u8> {
            let mut out = src.to_vec();
            for px in out.chunks_exact_mut(4) {
                px[0] = (px[0] as f32 * factor).clamp(0.0, 255.0) as u8;
                px[1] = (px[1] as f32 * factor).clamp(0.0, 255.0) as u8;
                px[2] = (px[2] as f32 * factor).clamp(0.0, 255.0) as u8;
            }
            out
        };
        let dirt_bg = ctx.load_texture(
            "mc_options_bg",
            ColorImage::from_rgba_unmultiplied([bg_w as usize, bg_h as usize], &darken(&bg_raw, 0.25)),
            TextureOptions::NEAREST_REPEAT,
        );
        let dirt_bg_dark = ctx.load_texture(
            "mc_options_bg_dark",
            ColorImage::from_rgba_unmultiplied([bg_w as usize, bg_h as usize], &darken(&bg_raw, 0.14)),
            TextureOptions::NEAREST_REPEAT,
        );

        // 2. Classic button sprite sheet (`widgets.png`, 256x256)
        let widgets = read_jar_png_rgba(path, "assets/minecraft/textures/gui/widgets.png").map(
            |(w, h, raw)| {
                ctx.load_texture(
                    "mc_widgets",
                    ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw),
                    TextureOptions::NEAREST,
                )
            },
        );

        // 3. Book & Quill icon (`writable_book.png`, 16x16) for SpeedrunAPI Mod Configs button
        let (bw, bh, braw) =
            read_jar_png_rgba(path, "assets/minecraft/textures/item/writable_book.png")
                .unwrap_or_else(procedural_book_icon);
        let book_icon = ctx.load_texture(
            "mc_writable_book",
            ColorImage::from_rgba_unmultiplied([bw as usize, bh as usize], &braw),
            TextureOptions::NEAREST,
        );

        Self {
            dirt_bg,
            dirt_bg_dark,
            widgets,
            book_icon,
            loaded_from_jar,
        }
    }
}

fn procedural_dirt_tile() -> (u32, u32, Vec<u8>) {
    let mut px = Vec::with_capacity(16 * 16 * 4);
    for y in 0u32..16 {
        for x in 0u32..16 {
            let h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
            let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
            let n = ((h >> 24) & 31) as i32 - 16;
            let r = (134 + n).clamp(80, 185) as u8;
            let g = (96 + (n * 3) / 4).clamp(55, 138) as u8;
            let b = (67 + n / 2).clamp(38, 100) as u8;
            px.extend_from_slice(&[r, g, b, 255]);
        }
    }
    (16, 16, px)
}

fn procedural_book_icon() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    let set = |px: &mut [u8], x: usize, y: usize, c: [u8; 4]| {
        let i = (y * 16 + x) * 4;
        px[i..i + 4].copy_from_slice(&c);
    };
    for y in 4..13 {
        for x in 3..12 {
            let col = if x == 3 || y == 12 {
                [92, 52, 24, 255]
            } else if y == 4 || x == 11 {
                [230, 222, 198, 255]
            } else {
                [140, 88, 42, 255]
            };
            set(&mut px, x, y, col);
        }
    }
    for i in 0..5 {
        set(&mut px, 9 + i, 6 - i.min(5), [245, 245, 245, 255]);
    }
    (16, 16, px)
}

/// Draw classic tiled Minecraft dirt background (`tile_px = 64.0`, crisp nearest-neighbor).
pub fn draw_dirt_bg(ui: &Ui, rect: Rect, tex: &TextureHandle) {
    let tile = 64.0;
    let uv = Rect::from_min_max(
        Pos2::ZERO,
        Pos2::new(rect.width() / tile, rect.height() / tile),
    );
    ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
}

/// Draw a subtle Minecraft-style dark recessed list panel with sharp top/bottom shadows.
pub fn draw_recessed_list_bg(ui: &Ui, rect: Rect, dark_tex: &TextureHandle) {
    draw_dirt_bg(ui, rect, dark_tex);
    let p = ui.painter();
    let shadow_h = 6.0;
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let alpha = ((1.0 - t) * 180.0) as u8;
        let col = Color32::from_rgba_unmultiplied(0, 0, 0, alpha);
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.min.x, rect.min.y + i as f32),
                Vec2::new(rect.width(), 1.0),
            ),
            CornerRadius::ZERO,
            col,
        );
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.min.x, rect.max.y - 1.0 - i as f32),
                Vec2::new(rect.width(), 1.0),
            ),
            CornerRadius::ZERO,
            col,
        );
    }
    let _ = shadow_h;
    p.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0, Color32::BLACK),
    );
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, Color32::BLACK),
    );
}

/// Classic white Minecraft text with 1px dark drop shadow (`#3F3F3F` style).
pub fn mc_shadow_text(
    ui: &Ui,
    pos: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    color: Color32,
) {
    let p = ui.painter();
    let font = FontId::monospace(size);
    let shadow = Color32::from_rgb(
        (color.r() as u16 / 4) as u8,
        (color.g() as u16 / 4) as u8,
        (color.b() as u16 / 4) as u8,
    );
    p.text(pos + Vec2::new(1.5, 1.5), align, text, font.clone(), shadow);
    p.text(pos, align, text, font, color);
}

/// Draw a nine-sliced / 2-half Minecraft button from `widgets.png` (or procedural fallback).
fn paint_mc_button_bg(
    ui: &Ui,
    rect: Rect,
    gui: &McGuiTextures,
    state_row: usize, // 0 = disabled, 1 = normal, 2 = hovered
) {
    let p = ui.painter();
    if let Some(ref widgets) = gui.widgets {
        let vy = match state_row {
            0 => 46.0,
            1 => 66.0,
            _ => 86.0,
        } / 256.0;
        let vh = 20.0 / 256.0;
        let half_w = rect.width() * 0.5;
        let left_r = Rect::from_min_size(rect.min, Vec2::new(half_w, rect.height()));
        let right_r = Rect::from_min_size(
            Pos2::new(rect.min.x + half_w, rect.min.y),
            Vec2::new(half_w, rect.height()),
        );
        // Vanilla splits the 200x20 button horizontally from left (0..half) and right (200-half..200).
        let src_half = (rect.width().min(400.0) * 0.25).clamp(16.0, 100.0);
        let u_left = src_half / 256.0;
        let u_right_start = (200.0 - src_half) / 256.0;
        let u_right_end = 200.0 / 256.0;

        p.image(
            widgets.id(),
            left_r,
            Rect::from_min_max(Pos2::new(0.0, vy), Pos2::new(u_left, vy + vh)),
            Color32::WHITE,
        );
        p.image(
            widgets.id(),
            right_r,
            Rect::from_min_max(Pos2::new(u_right_start, vy), Pos2::new(u_right_end, vy + vh)),
            Color32::WHITE,
        );
    } else {
        let (outer, inner, hi, lo) = match state_row {
            0 => (
                Color32::BLACK,
                Color32::from_rgb(45, 45, 45),
                Color32::from_rgb(47, 47, 47),
                Color32::from_rgb(44, 44, 44),
            ),
            1 => (
                Color32::BLACK,
                Color32::from_rgb(112, 112, 112),
                Color32::from_rgb(170, 170, 170),
                Color32::from_rgb(85, 85, 85),
            ),
            _ => (
                Color32::WHITE,
                Color32::from_rgb(122, 128, 150),
                Color32::from_rgb(184, 188, 210),
                Color32::from_rgb(90, 94, 114),
            ),
        };
        p.rect_filled(rect, CornerRadius::ZERO, inner);
        p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, outer), StrokeKind::Inside);
        let ins = rect.shrink(1.0);
        p.line_segment([ins.left_top(), ins.right_top()], Stroke::new(1.5, hi));
        p.line_segment([ins.left_top(), ins.left_bottom()], Stroke::new(1.5, hi));
        p.line_segment([ins.left_bottom(), ins.right_bottom()], Stroke::new(1.5, lo));
        p.line_segment([ins.right_top(), ins.right_bottom()], Stroke::new(1.5, lo));
    }
}

/// Classic Minecraft 1.16.1 stone button with centered shadow text.
pub fn mc_button(
    ui: &mut Ui,
    gui: &McGuiTextures,
    label: &str,
    size: Vec2,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let state_row = if !enabled {
            0
        } else if resp.hovered() {
            2
        } else {
            1
        };
        paint_mc_button_bg(ui, rect, gui, state_row);
        let txt_col = if !enabled {
            Color32::from_rgb(160, 160, 160)
        } else if resp.hovered() {
            Color32::from_rgb(255, 255, 160)
        } else {
            Color32::from_rgb(224, 224, 224)
        };
        let font_size = (size.y * 0.42).clamp(10.5, 13.5);
        mc_shadow_text(ui, rect.center(), Align2::CENTER_CENTER, label, font_size, txt_col);
    }
    resp
}

/// Classic Minecraft Book & Quill square button (SpeedrunAPI Mod Configs entry button!).
pub fn mc_book_button(ui: &mut Ui, gui: &McGuiTextures, side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    if ui.is_rect_visible(rect) {
        let state_row = if resp.hovered() { 2 } else { 1 };
        paint_mc_button_bg(ui, rect, gui, state_row);
        let icon_rect = rect.shrink(side * 0.14);
        ui.painter().image(
            gui.book_icon.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    resp
}

/// Classic Minecraft `ON` / `OFF` button with green/red or authentic white text.
pub fn mc_toggle(
    ui: &mut Ui,
    gui: &McGuiTextures,
    prefix: &str,
    value: &mut bool,
    size: Vec2,
) -> Response {
    let label = if prefix.is_empty() {
        if *value { "ON".to_string() } else { "OFF".to_string() }
    } else {
        format!("{prefix}: {}", if *value { "ON" } else { "OFF" })
    };
    let resp = mc_button(ui, gui, &label, size, true);
    if resp.clicked() {
        *value = !*value;
    }
    resp
}

/// Classic Minecraft cycle button for discrete enums (`Graphics: Fancy`, `Clouds: Fast`, etc.).
pub fn mc_cycle(
    ui: &mut Ui,
    gui: &McGuiTextures,
    prefix: &str,
    current_label: &str,
    size: Vec2,
) -> Response {
    let label = if prefix.is_empty() {
        current_label.to_string()
    } else {
        format!("{prefix}: {current_label}")
    };
    mc_button(ui, gui, &label, size, true)
}

/// Classic Minecraft dark-inset horizontal slider (`widgets.png` row `0,46` track + raised handle),
/// matching `FOV: Quake Pro` in the live Minecraft 1.16.1 Options screenshot!
pub fn mc_slider_f32(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
    size: Vec2,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let mut changed = false;
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    if (resp.clicked() || resp.dragged()) && rect.width() > 16.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let pad = 6.0;
            let t = ((pos.x - (rect.min.x + pad)) / (rect.width() - pad * 2.0)).clamp(0.0, 1.0);
            let next = min + t * span;
            if (next - *value).abs() > 1e-4 {
                *value = next;
                changed = true;
            }
        }
    }

    if ui.is_rect_visible(rect) {
        // Dark inset track (`state_row = 0`, matching mc_ref.png FOV slider!)
        paint_mc_button_bg(ui, rect, gui, 0);
        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let knob_w = 12.0;
        let travel = (rect.width() - knob_w - 2.0).max(0.0);
        let knob_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + 1.0 + t * travel, rect.min.y),
            Vec2::new(knob_w, rect.height()),
        );
        let knob_state = if resp.hovered() || resp.dragged() { 2 } else { 1 };
        paint_mc_button_bg(ui, knob_rect, gui, knob_state);

        let txt_col = if resp.hovered() || resp.dragged() {
            Color32::from_rgb(255, 255, 160)
        } else {
            Color32::from_rgb(224, 224, 224)
        };
        let font_size = (size.y * 0.42).clamp(10.5, 13.5);
        mc_shadow_text(ui, rect.center(), Align2::CENTER_CENTER, label, font_size, txt_col);
    }
    changed
}

pub fn mc_slider_i32(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    label: &str,
    size: Vec2,
) -> bool {
    let mut f = *value as f32;
    let changed = mc_slider_f32(ui, gui, &mut f, (*range.start() as f32)..=(*range.end() as f32), label, size);
    let rounded = f.round() as i32;
    if rounded != *value {
        *value = rounded.clamp(*range.start(), *range.end());
        true
    } else {
        changed && rounded != *value
    }
}

pub fn mc_slider_u32(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    label: &str,
    size: Vec2,
) -> bool {
    let mut f = *value as f32;
    let _ = mc_slider_f32(ui, gui, &mut f, (*range.start() as f32)..=(*range.end() as f32), label, size);
    let rounded = f.round().max(0.0) as u32;
    let clamped = rounded.clamp(*range.start(), *range.end());
    if clamped != *value {
        *value = clamped;
        true
    } else {
        false
    }
}
