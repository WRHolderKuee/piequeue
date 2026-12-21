//! Pure `#000000` black + Minecraft/SeedQueue dark stone theme & shared painters.

use egui::{
    Align2, Color32, CornerRadius, FontId, Margin, Painter, Pos2, Rect, Response, RichText, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2,
};
use mc116::PieSlice;
use scanner::{ColumnId, COLUMNS};
use std::f32::consts::TAU;

pub const BG_BLACK: Color32 = Color32::from_rgb(0, 0, 0);
pub const BG_CHARCOAL: Color32 = Color32::from_rgb(13, 13, 15);
pub const BG_STONE: Color32 = Color32::from_rgb(20, 20, 23);
pub const BG_STONE_HOVER: Color32 = Color32::from_rgb(31, 31, 36);
pub const BG_BOX_ABSENT: Color32 = Color32::from_rgb(9, 9, 9);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(32, 32, 36);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(56, 56, 64);

pub const EMERALD: Color32 = Color32::from_rgb(34, 197, 94); // #22C55E
pub const EMERALD_BRIGHT: Color32 = Color32::from_rgb(0, 230, 118); // #00E676
pub const EMERALD_DARK: Color32 = Color32::from_rgb(14, 58, 32);
pub const GOLD_LOCK: Color32 = Color32::from_rgb(250, 204, 21); // #FACC15
pub const CYAN_BIOME: Color32 = Color32::from_rgb(125, 211, 252); // #7DD3FC
pub const RED_EXCLUDE: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444
pub const RED_DARK: Color32 = Color32::from_rgb(66, 20, 20);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(235, 237, 240);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 142, 152);
pub const TEXT_DIM: Color32 = Color32::from_rgb(92, 96, 106);

/// Slice palette approximating Minecraft's F3 debug profiler colors.
pub const PIE_COLORS: [Color32; 10] = [
    Color32::from_rgb(34, 197, 94),  // emerald
    Color32::from_rgb(250, 204, 21), // amber/gold
    Color32::from_rgb(56, 189, 248), // sky cyan
    Color32::from_rgb(249, 115, 22), // orange (lava)
    Color32::from_rgb(168, 85, 247), // purple (crying obsidian)
    Color32::from_rgb(239, 68, 68),  // crimson
    Color32::from_rgb(236, 72, 153), // pink
    Color32::from_rgb(20, 184, 166), // teal
    Color32::from_rgb(226, 232, 240),// white/silver
    Color32::from_rgb(132, 204, 22), // lime
];

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_BLACK;
    visuals.window_fill = BG_CHARCOAL;
    visuals.extreme_bg_color = BG_BLACK;
    visuals.faint_bg_color = BG_CHARCOAL;
    visuals.window_stroke = Stroke::new(1.0, BORDER_STRONG);
    visuals.window_corner_radius = CornerRadius::same(2);
    visuals.menu_corner_radius = CornerRadius::same(2);

    visuals.selection.bg_fill = Color32::from_rgb(20, 83, 45);
    visuals.selection.stroke = Stroke::new(1.0, EMERALD);

    let set_widget = |w: &mut egui::style::WidgetVisuals, bg: Color32, fg: Color32, border: Color32| {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.fg_stroke = Stroke::new(1.0, fg);
        w.bg_stroke = Stroke::new(1.0, border);
        w.corner_radius = CornerRadius::same(2);
        w.expansion = 0.0;
    };
    set_widget(&mut visuals.widgets.noninteractive, BG_BLACK, TEXT_PRIMARY, BORDER_SUBTLE);
    set_widget(&mut visuals.widgets.inactive, BG_STONE, TEXT_PRIMARY, BORDER_SUBTLE);
    set_widget(&mut visuals.widgets.hovered, BG_STONE_HOVER, Color32::WHITE, BORDER_STRONG);
    set_widget(&mut visuals.widgets.active, EMERALD_DARK, Color32::WHITE, EMERALD);
    set_widget(&mut visuals.widgets.open, BG_STONE_HOVER, Color32::WHITE, EMERALD);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.window_margin = Margin::same(8);
    style.spacing.slider_width = 160.0;
    style.interaction.tooltip_delay = 0.15;
    ctx.set_global_style(style);
}

/// Compact status pill for the top nav bar.
pub fn status_pill(ui: &mut Ui, label: &str, value: &str, accent: Color32) {
    egui::Frame::NONE
        .fill(BG_STONE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(label).size(10.0).color(TEXT_MUTED));
                ui.label(RichText::new(value).size(11.5).monospace().strong().color(accent));
            });
        });
}

/// Color for a matrix box given its `ColumnId` and whether the feature is present.
#[inline]
pub fn box_color(col: ColumnId, present: bool) -> Color32 {
    if present {
        let [r, g, b] = COLUMNS[col.index()].active_rgb;
        Color32::from_rgb(r, g, b)
    } else {
        BG_BOX_ABSENT
    }
}

/// Render a compact horizontal mini strip of all 20 feature boxes (used on Wall & Seed Bank).
pub fn draw_feature_mini_strip(ui: &mut Ui, feature_bits: u32, box_size: f32, gap: f32) -> Response {
    let n = ColumnId::COUNT as f32;
    let total_w = n * box_size + (n - 1.0) * gap;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, box_size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        for (i, def) in COLUMNS.iter().enumerate() {
            let x = rect.min.x + i as f32 * (box_size + gap);
            let cell = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::splat(box_size));
            let present = (feature_bits & def.id.bit()) != 0;
            let fill = box_color(def.id, present);
            painter.rect_filled(
                cell,
                CornerRadius::ZERO,
                if present { fill } else { Color32::from_rgb(16, 16, 19) },
            );
            if !present {
                painter.rect_stroke(
                    cell,
                    CornerRadius::ZERO,
                    Stroke::new(0.8, Color32::from_rgb(46, 46, 54)),
                    StrokeKind::Inside,
                );
            }
        }
    }
    resp.on_hover_ui(|ui| {
        ui.label(RichText::new("Active Features").strong().color(EMERALD));
        let mut any = false;
        for def in &COLUMNS {
            if (feature_bits & def.id.bit()) != 0 {
                any = true;
                let [r, g, b] = def.active_rgb;
                ui.label(
                    RichText::new(format!("■ {} ({})", def.full_label, def.short_header))
                        .size(11.0)
                        .color(Color32::from_rgb(r, g, b)),
                );
            }
        }
        if !any {
            ui.label(RichText::new("None").color(TEXT_MUTED));
        }
    })
}

/// Crisp Minecraft-style F3 circular pie chart drawn directly with `egui::Painter`.
pub fn draw_pie_chart(ui: &mut Ui, slices: &[PieSlice], diameter: f32, title: &str) {
    let size = Vec2::splat(diameter);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let radius = diameter * 0.45;

    // Subtle dark backing disc.
    painter.circle_filled(center, radius + 3.0, BG_BLACK);
    painter.circle_stroke(center, radius + 3.0, Stroke::new(1.0, BORDER_STRONG));

    let total: f32 = slices.iter().map(|s| s.pct.max(0.0)).sum();
    if slices.is_empty() || total <= 0.001 {
        painter.circle_filled(center, radius, Color32::from_rgb(18, 18, 22));
        painter.text(
            center,
            Align2::CENTER_CENTER,
            "No Data",
            FontId::monospace(11.0),
            TEXT_MUTED,
        );
        return;
    }

    let mut angle = -TAU * 0.25; // start at 12 o'clock
    for (idx, slice) in slices.iter().enumerate() {
        let frac = (slice.pct / total).clamp(0.0, 1.0);
        let sweep = frac * TAU;
        let color = slice_color(idx, &slice.name);
        if frac >= 0.999 {
            painter.circle_filled(center, radius, color);
        } else {
            draw_pie_wedge(painter, center, radius, angle, angle + sweep, color);
        }
        angle += sweep;
    }

    // Center cutout ring for a crisp modern F3 profiler aesthetic.
    painter.circle_stroke(center, radius, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 140)));

    resp.on_hover_ui(|ui| {
        ui.label(RichText::new(title).monospace().strong().color(TEXT_PRIMARY));
        for (idx, s) in slices.iter().enumerate() {
            let c = slice_color(idx, &s.name);
            ui.horizontal(|ui| {
                ui.colored_label(c, "■");
                ui.label(RichText::new(format!("{}: {:.1}% ({})", s.name, s.pct, s.count)).monospace().size(11.0));
            });
        }
    });
}

fn draw_pie_wedge(painter: &Painter, center: Pos2, radius: f32, start: f32, end: f32, color: Color32) {
    let sweep = (end - start).max(0.0);
    let steps = ((sweep / TAU) * 48.0).ceil().clamp(2.0, 48.0) as usize;
    let mut pts = Vec::with_capacity(steps + 2);
    pts.push(center);
    for i in 0..=steps {
        let a = start + sweep * (i as f32 / steps as f32);
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn slice_color(idx: usize, name: &str) -> Color32 {
    if name.contains("blast_furnace") {
        Color32::from_rgb(16, 185, 129)
    } else if name.contains("furnace") {
        EMERALD
    } else if name.contains("campfire") {
        GOLD_LOCK
    } else if name.contains("chest") {
        Color32::from_rgb(245, 158, 11)
    } else if name.contains("lava") {
        Color32::from_rgb(249, 115, 22)
    } else if name.contains("obsidian") {
        Color32::from_rgb(168, 85, 247)
    } else if name.contains("elder_guardian") {
        CYAN_BIOME
    } else if name.contains("spawner") {
        RED_EXCLUDE
    } else if name.contains("brewing") {
        Color32::from_rgb(236, 72, 153)
    } else if name.contains("bell") {
        Color32::from_rgb(253, 224, 71)
    } else if name.contains("passive") {
        Color32::from_rgb(100, 116, 139)
    } else {
        PIE_COLORS[idx % PIE_COLORS.len()]
    }
}

/// Prominent glowing emerald Cold Play button.
pub fn cold_play_button(ui: &mut Ui, label: &str, min_size: Vec2) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(13.5)
            .strong()
            .color(Color32::from_rgb(4, 24, 12)),
    )
    .fill(EMERALD_BRIGHT)
    .stroke(Stroke::new(1.5, Color32::from_rgb(134, 239, 172)))
    .corner_radius(CornerRadius::same(2))
    .min_size(min_size);
    ui.add(btn)
}

/// Minecraft-stone style accent button (active state glows emerald).
pub fn tab_button(ui: &mut Ui, label: &str, active: bool) -> Response {
    let fill = if active { EMERALD_DARK } else { BG_STONE };
    let stroke = if active {
        Stroke::new(1.5, EMERALD)
    } else {
        Stroke::new(1.0, BORDER_SUBTLE)
    };
    let text_color = if active { EMERALD_BRIGHT } else { TEXT_PRIMARY };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).strong().color(text_color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(2)),
    )
}
