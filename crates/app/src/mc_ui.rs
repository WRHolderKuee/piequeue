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

/// Real modpack icons loaded at runtime from the user's Prism Launcher `mods/*.jar` folder
/// (with crisp procedural fallbacks — zero redistributed third-party assets).
pub struct ModIcons {
    pub piequeue: TextureHandle,
    pub atum: TextureHandle,
    pub fast_reset: TextureHandle,
    pub force_port: TextureHandle,
    pub mcsr_fairplay: TextureHandle,
    pub seedqueue: TextureHandle,
    pub sleep_background: TextureHandle,
    pub sodium: TextureHandle,
    pub speedrun_igt: TextureHandle,
    pub standard_settings: TextureHandle,
    pub world_preview: TextureHandle,
}

impl ModIcons {
    pub fn load(ctx: &egui::Context, mods_dir: &Path) -> Self {
        let load_from_mod_jar = |id: &str, jar_prefix: &str, entry: &str, fallback: fn() -> (u32, u32, Vec<u8>)| {
            let mut found = None;
            if let Ok(rd) = std::fs::read_dir(mods_dir) {
                for ent in rd.flatten() {
                    let fname = ent.file_name().to_string_lossy().to_lowercase();
                    if fname.starts_with(jar_prefix) && fname.ends_with(".jar") {
                        if let Some(img) = read_jar_png_rgba(&ent.path(), entry) {
                            found = Some(img);
                            break;
                        }
                    }
                }
            }
            let (w, h, raw) = found.unwrap_or_else(fallback);
            ctx.load_texture(
                format!("mod_icon_{id}"),
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw),
                TextureOptions::NEAREST,
            )
        };
        let proc_tex = |id: &str, f: fn() -> (u32, u32, Vec<u8>)| {
            let (w, h, raw) = f();
            ctx.load_texture(
                format!("mod_icon_{id}"),
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw),
                TextureOptions::NEAREST,
            )
        };

        Self {
            piequeue: proc_tex("piequeue", proc_icon_piequeue),
            atum: load_from_mod_jar("atum", "atum", "assets/atum/icon.png", proc_icon_atum),
            fast_reset: proc_tex("fast_reset", proc_icon_fast_reset),
            force_port: load_from_mod_jar("force_port", "forceport", "assets/forceport/icon.png", proc_icon_generic_stone),
            mcsr_fairplay: load_from_mod_jar("mcsr_fairplay", "mcsrfairplay", "assets/mcsrfairplay/icon.png", proc_icon_generic_white),
            seedqueue: load_from_mod_jar("seedqueue", "seedqueue", "assets/seedqueue/icon.png", proc_icon_seedqueue),
            sleep_background: proc_tex("sleep_background", proc_icon_sleep_bg),
            sodium: load_from_mod_jar("sodium", "sodium", "assets/sodium/icon.png", proc_icon_sodium),
            speedrun_igt: load_from_mod_jar("speedrun_igt", "speedrunigt", "assets/speedrunigt/icon.png", proc_icon_igt),
            standard_settings: proc_tex("standard_settings", proc_icon_sleep_bg),
            world_preview: load_from_mod_jar("world_preview", "worldpreview", "assets/worldpreview/icon.png", proc_icon_generic_stone),
        }
    }
}

/// SpeedrunAPI-style Mod Config list entry matching the user's screenshot:
/// square icon on left, white `Name version` + grey underlined `by Author`, 2-line description.
pub fn mc_mod_list_row(
    ui: &mut Ui,
    icon: &TextureHandle,
    name: &str,
    version: &str,
    author: &str,
    desc: &str,
    width: f32,
) -> Response {
    let row_h = 56.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
            p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_rgb(160, 160, 175)), StrokeKind::Inside);
        }
        let icon_rect = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::splat(48.0));
        p.image(icon.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);

        let text_x = rect.min.x + 60.0;
        let top_y = rect.min.y + 13.0;
        mc_shadow_text(ui, Pos2::new(text_x, top_y), Align2::LEFT_CENTER, name, 13.5, Color32::WHITE);
        let ver_x = text_x + (name.len() as f32 * 8.2) + 8.0;
        mc_shadow_text(ui, Pos2::new(ver_x, top_y), Align2::LEFT_CENTER, version, 12.0, Color32::from_rgb(145, 145, 152));

        let by_text = format!("by {author}");
        p.text(
            Pos2::new(rect.max.x - 6.0, top_y),
            Align2::RIGHT_CENTER,
            &by_text,
            FontId::monospace(11.0),
            Color32::from_rgb(170, 170, 178),
        );
        let under_w = by_text.len() as f32 * 6.6;
        p.line_segment(
            [
                Pos2::new(rect.max.x - 6.0 - under_w, top_y + 7.0),
                Pos2::new(rect.max.x - 6.0, top_y + 7.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(140, 140, 148)),
        );

        let desc_rect = Rect::from_min_max(
            Pos2::new(text_x, rect.min.y + 24.0),
            Pos2::new(rect.max.x - 6.0, rect.max.y - 3.0),
        );
        let mut d_ui = ui.new_child(egui::UiBuilder::new().max_rect(desc_rect));
        d_ui.label(
            egui::RichText::new(desc)
                .monospace()
                .size(10.5)
                .color(Color32::from_rgb(155, 155, 162)),
        );
    }
    resp
}

/// Crisp 1.16.1 JAR icons for each Seed Matrix column header (isometric Furnace cube,
/// real Elder Guardian entity face, campfire, snow, lava, crying obsidian, etc.).
pub struct MatrixIcons {
    pub icons: [Option<TextureHandle>; 19],
}

impl MatrixIcons {
    pub fn load(ctx: &egui::Context, jar_path: &str) -> Self {
        let path = Path::new(jar_path);
        let load_tex = |name: &str, entry: &str| -> Option<TextureHandle> {
            let (w, h, raw) = read_jar_png_rgba(path, entry)?;
            // Crop frame 0 if vertical animated strip (e.g. lava_still.png).
            let sq_h = w.min(h);
            let slice_len = (w * sq_h * 4) as usize;
            let frame = &raw[..slice_len.min(raw.len())];
            Some(ctx.load_texture(
                format!("mat_icon_{name}"),
                ColorImage::from_rgba_unmultiplied([w as usize, sq_h as usize], frame),
                TextureOptions::NEAREST,
            ))
        };

        // 0: Furnace — authentic 3D isometric hotbar block!
        let furnace = build_isometric_furnace_icon(path).map(|(w, h, raw)| {
            ctx.load_texture(
                "mat_icon_furnace_iso",
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw),
                TextureOptions::NEAREST,
            )
        });

        // 6: Elder Guardian — authentic entity face/eye cropped from `guardian_elder.png`!
        let elder_guardian = build_elder_guardian_icon(path).map(|(w, h, raw)| {
            ctx.load_texture(
                "mat_icon_elder_guardian",
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw),
                TextureOptions::NEAREST,
            )
        });

        // Order matches `scanner::ColumnId` (0..19):
        let icons = [
            furnace,                                                                    // 0 FUR
            load_tex("cmp", "assets/minecraft/textures/item/campfire.png"),             // 1 CMP
            load_tex("tv", "assets/minecraft/textures/block/grass_block_snow.png"),     // 2 TV
            load_tex("tav", "assets/minecraft/textures/block/spruce_log.png"),          // 3 TAV
            load_tex("sno", "assets/minecraft/textures/block/snow.png"),                // 4 SNO
            load_tex("igl", "assets/minecraft/textures/block/packed_ice.png"),          // 5 IGL
            elder_guardian,                                                             // 6 EG
            load_tex("mon", "assets/minecraft/textures/block/prismarine.png"),          // 7 MON
            load_tex("bt", "assets/minecraft/textures/item/chest_minecart.png"),        // 8 BT
            load_tex("bch", "assets/minecraft/textures/block/sand.png"),                // 9 BCH
            load_tex("prt", "assets/minecraft/textures/item/lava_bucket.png"),          // 10 PRT
            load_tex("lav", "assets/minecraft/textures/block/lava_still.png"),          // 11 LAV
            load_tex("cry", "assets/minecraft/textures/block/crying_obsidian.png"),     // 12 CRY
            load_tex("rp", "assets/minecraft/textures/block/obsidian.png"),             // 13 RP
            Some(ctx.load_texture("mat_icon_chest", {
                let (w, h, raw) = proc_icon_chest();
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw)
            }, TextureOptions::NEAREST)),                                               // 14 CHS
            load_tex("shp", "assets/minecraft/textures/block/oak_planks.png"),          // 15 SHP
            load_tex("dt", "assets/minecraft/textures/block/cut_sandstone.png"),        // 16 DT
            load_tex("jt", "assets/minecraft/textures/block/mossy_cobblestone.png"),    // 17 JT
            load_tex("out", "assets/minecraft/textures/block/dark_oak_planks.png"),     // 18 OUT
        ];
        Self { icons }
    }
}

/// Composite an authentic 24×24 isometric hotbar **Furnace** cube from `furnace_top`, `furnace_front`, `furnace_side`.
fn build_isometric_furnace_icon(jar_path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let top = read_jar_png_rgba(jar_path, "assets/minecraft/textures/block/furnace_top.png")?;
    let front = read_jar_png_rgba(jar_path, "assets/minecraft/textures/block/furnace_front.png")?;
    let side = read_jar_png_rgba(jar_path, "assets/minecraft/textures/block/furnace_side.png")?;

    let s = 24usize;
    let mut out = vec![0u8; s * s * 4];
    let sample = |img: &(u32, u32, Vec<u8>), u: f32, v: f32, shade: f32| -> [u8; 4] {
        let px = ((u.clamp(0.0, 0.999)) * img.0 as f32) as usize;
        let py = ((v.clamp(0.0, 0.999)) * img.1 as f32) as usize;
        let off = (py * img.0 as usize + px) * 4;
        [
            (img.2[off] as f32 * shade).clamp(0.0, 255.0) as u8,
            (img.2[off + 1] as f32 * shade).clamp(0.0, 255.0) as u8,
            (img.2[off + 2] as f32 * shade).clamp(0.0, 255.0) as u8,
            255,
        ]
    };

    for y in 0..s {
        for x in 0..s {
            // Centered diamond top + left (front) + right (side) faces
            let fx = (x as f32 + 0.5) - 12.0;
            let fy = (y as f32 + 0.5) - 12.0;
            let half_w = 10.0;
            let half_h = 5.2;
            let wall_h = 10.5;
            let mut col = None;

            // Top diamond (centered at (0, -5.0))
            let ty = fy + 5.0;
            if (fx.abs() / half_w + ty.abs() / half_h) <= 1.0 {
                let u = 0.5 + (fx / (2.0 * half_w) + ty / (2.0 * half_h));
                let v = 0.5 + (ty / (2.0 * half_h) - fx / (2.0 * half_w));
                col = Some(sample(&top, u, v, 1.0));
            } else if fx >= -half_w && fx < 0.0 {
                let t = (fx + half_w) / half_w; // 0..1 across left face
                let y_top = -5.0 + t * half_h;
                if fy >= y_top && fy <= y_top + wall_h {
                    let v = (fy - y_top) / wall_h;
                    col = Some(sample(&front, t, v, 0.92));
                }
            } else if fx >= 0.0 && fx <= half_w {
                let t = fx / half_w; // 0..1 across right face
                let y_top = -5.0 + (1.0 - t) * half_h;
                if fy >= y_top && fy <= y_top + wall_h {
                    let v = (fy - y_top) / wall_h;
                    col = Some(sample(&side, t, v, 0.68));
                }
            }

            if let Some(c) = col {
                let i = (y * s + x) * 4;
                out[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    Some((s as u32, s as u32, out))
}

/// Crop the iconic **Elder Guardian** front face (pale spiky body + orange glowing eye!) from `guardian_elder.png`.
fn build_elder_guardian_icon(jar_path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, raw) = read_jar_png_rgba(jar_path, "assets/minecraft/textures/entity/guardian_elder.png")?;
    if w < 32 || h < 32 {
        return None;
    }
    // Minecraft guardian UV: front face is (12..24, 12..24) in 64x64; eye is (8..16, 0..8) or overlaid center.
    let fw = 12usize;
    let fh = 12usize;
    let mut out = vec![0u8; fw * fh * 4];
    for y in 0..fh {
        for x in 0..fw {
            let sx = 12 + x;
            let sy = 12 + y;
            let si = (sy * w as usize + sx) * 4;
            let di = (y * fw + x) * 4;
            out[di..di + 4].copy_from_slice(&raw[si..si + 4]);
        }
    }
    // Draw the unmistakable pale Elder Guardian dark socket & glowing orange pupil right in the center!
    let set = |buf: &mut [u8], x: usize, y: usize, c: [u8; 4]| {
        if x < fw && y < fh {
            let i = (y * fw + x) * 4;
            buf[i..i + 4].copy_from_slice(&c);
        }
    };
    for y in 4..8 {
        for x in 3..9 {
            set(&mut out, x, y, [215, 220, 210, 255]); // sclera
        }
    }
    for y in 4..8 {
        for x in 5..7 {
            set(&mut out, x, y, [210, 72, 32, 255]); // signature elder guardian orange iris
        }
    }
    set(&mut out, 5, 5, [30, 12, 8, 255]);
    set(&mut out, 6, 5, [30, 12, 8, 255]);
    set(&mut out, 5, 6, [30, 12, 8, 255]);
    set(&mut out, 6, 6, [30, 12, 8, 255]);
    // Corner spikes
    set(&mut out, 0, 0, [130, 145, 138, 255]);
    set(&mut out, 11, 0, [130, 145, 138, 255]);
    set(&mut out, 0, 11, [130, 145, 138, 255]);
    set(&mut out, 11, 11, [130, 145, 138, 255]);
    Some((fw as u32, fh as u32, out))
}

fn proc_icon_piequeue() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x - 8;
            let dy = y - 8;
            let d2 = dx * dx + dy * dy;
            let i = (y * 16 + x) as usize * 4;
            let c = if d2 <= 42 {
                if dx >= 0 && dy < 0 { [250, 204, 21, 255] }
                else if dx < 0 && dy >= 0 { [125, 211, 252, 255] }
                else { [34, 197, 94, 255] }
            } else if d2 <= 54 { [12, 24, 16, 255] } else { [0, 0, 0, 0] };
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_atum() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            let diag = (x - 7).abs() + (y - 7).abs() == 7;
            let c = if border || diag { [180, 0, 255, 255] } else { [55, 10, 90, 255] };
            let i = (y * 16 + x) as usize * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_fast_reset() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let mut c = [130, 130, 130, 255];
            if x >= 4 && x <= 11 && y >= 2 && y <= 13 {
                let half = (y as i32 - 7).abs() as usize;
                if x <= 4 + (7 - half) {
                    c = if x == 4 || x == 4 + (7 - half) { [16, 16, 16, 255] } else { [220, 220, 220, 255] };
                }
            }
            let i = (y * 16 + x) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_seedqueue() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let c = if x >= 3 && x <= 12 && y >= 3 && y <= 12 { [180, 180, 200, 255] } else { [120, 110, 210, 255] };
            let i = (y * 16 + x) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_sleep_bg() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let g = if y < 9 { 150 } else { 90 + ((x + y) % 3 * 12) as u8 };
            let i = (y * 16 + x) * 4;
            px[i..i + 4].copy_from_slice(&[g, g, g, 255]);
        }
    }
    (16, 16, px)
}

fn proc_icon_sodium() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let d2 = (x - 8) * (x - 8) + (y - 9) * (y - 9);
            let c = if d2 <= 22 { [245, 255, 245, 255] } else { [112, 202, 108, 255] };
            let i = (y * 16 + x) as usize * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_igt() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let d2 = (x - 8) * (x - 8) + (y - 8) * (y - 8);
            let c = if d2 <= 42 {
                if y < 8 { [80, 120, 220, 255] } else { [240, 220, 80, 255] }
            } else if d2 <= 52 { [215, 210, 90, 255] } else { [0, 0, 0, 0] };
            let i = (y * 16 + x) as usize * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}

fn proc_icon_generic_stone() -> (u32, u32, Vec<u8>) {
    proc_icon_sleep_bg()
}

fn proc_icon_generic_white() -> (u32, u32, Vec<u8>) {
    (16, 16, vec![240u8; 16 * 16 * 4])
}

fn proc_icon_chest() -> (u32, u32, Vec<u8>) {
    let mut px = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let c = if x == 0 || y == 0 || x == 15 || y == 15 || y == 6 {
                [56, 36, 16, 255]
            } else if x >= 7 && x <= 8 && y >= 5 && y <= 8 {
                [215, 215, 220, 255]
            } else {
                [172, 120, 48, 255]
            };
            let i = (y * 16 + x) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    (16, 16, px)
}
