//! Screen 1 — Seed Matrix (Pure `#000000` black horizontal box grid + live F3 Pie Chart Inspector).

use crate::theme::{
    self, BG_BLACK, BG_BOX_ABSENT, BG_CHARCOAL, BG_STONE, BORDER_STRONG, BORDER_SUBTLE,
    CYAN_BIOME, EMERALD, EMERALD_BRIGHT, EMERALD_DARK, GOLD_LOCK, RED_DARK, RED_EXCLUDE,
    TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY,
};
use egui::{
    Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use scanner::{
    column_value, AppSettings, ColumnId, FilterMode, ScanResult, SeedFilter,
    SeedSummary, COLUMNS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieChartTab {
    TickBlockEntities,
    RenderBlockEntities,
    AnimateTickParticles,
    RenderEntities,
}

impl PieChartTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::TickBlockEntities => "tick BE (All)",
            Self::RenderBlockEntities => "render BE (FOV)",
            Self::AnimateTickParticles => "animateTick",
            Self::RenderEntities => "entities",
        }
    }
}

pub enum MatrixAction {
    None,
    SendToWall(SeedSummary),
    QueueTopN(usize),
    AddToBank(SeedSummary),
    ColdPlay(i64),
    CopySeed(i64),
    ScanSpecific(String),
    FilterChanged,
    ClearRows,
}

pub struct MatrixViewState {
    pub selected_seed: Option<i64>,
    pub specific_seed_input: String,
    pub pie_tab: PieChartTab,
}

impl Default for MatrixViewState {
    fn default() -> Self {
        Self {
            selected_seed: None,
            specific_seed_input: String::new(),
            pie_tab: PieChartTab::TickBlockEntities,
        }
    }
}

const BOX_SIZE: f32 = 17.0;
const BOX_GAP: f32 = 2.0;
const CELL_STRIDE: f32 = BOX_SIZE + BOX_GAP;
const SEED_COL_W: f32 = 152.0;
const HITS_COL_W: f32 = 34.0;
const ROW_H: f32 = 21.0;

pub fn show_matrix(
    ui: &mut Ui,
    rows: &[ScanResult],
    filter: &mut SeedFilter,
    settings: &mut AppSettings,
    state: &mut MatrixViewState,
    locked_or_banked: impl Fn(i64) -> bool,
) -> MatrixAction {
    let mut action = MatrixAction::None;

    // Right Inspector Panel (shown whenever a seed is selected or rows exist).
    let selected_row = state
        .selected_seed
        .and_then(|s| rows.iter().find(|r| r.seed == s))
        .or_else(|| rows.first());

    if let Some(sel) = selected_row {
        if state.selected_seed.is_none() {
            state.selected_seed = Some(sel.seed);
        }
        egui::Panel::right("matrix_inspector")
            .resizable(true)
            .default_size(318.0)
            .min_size(270.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_CHARCOAL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| {
                let insp_action = show_inspector(ui, sel, settings, state);
                if !matches!(insp_action, MatrixAction::None) {
                    action = insp_action;
                }
            });
    }

    // Main Pure Black Matrix Canvas
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_BLACK)
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| {
            // Row 1: Individual variable filters (click to cycle Any -> REQ -> EXC)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.label(RichText::new("VARS").size(10.0).strong().color(TEXT_MUTED));
                for def in &COLUMNS {
                    let mode = filter.get(def.id);
                    let (fill, stroke, text_col, prefix) = match mode {
                        FilterMode::Any => (
                            BG_STONE,
                            Stroke::new(1.0, BORDER_SUBTLE),
                            TEXT_MUTED,
                            "",
                        ),
                        FilterMode::Require => (
                            EMERALD_DARK,
                            Stroke::new(1.0, EMERALD),
                            EMERALD_BRIGHT,
                            "+",
                        ),
                        FilterMode::Exclude => (
                            RED_DARK,
                            Stroke::new(1.0, RED_EXCLUDE),
                            Color32::from_rgb(252, 165, 165),
                            "−",
                        ),
                    };
                    let label = format!("{}{}", prefix, def.short_header);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(10.5).strong().color(text_col))
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(2)),
                        )
                        .on_hover_text(format!(
                            "{}\n{}\nClick to cycle: Any → Require (+) → Exclude (−)",
                            def.full_label, def.tooltip
                        ))
                        .clicked()
                    {
                        filter.cycle(def.id);
                        action = MatrixAction::FilterChanged;
                    }
                }
            });

            ui.add_space(4.0);

            // Row 2: Scan Specific Seed + Matrix controls
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("SEED").size(10.0).strong().color(TEXT_MUTED));
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.specific_seed_input)
                        .desired_width(165.0)
                        .hint_text("Numeric or text seed...")
                        .font(FontId::monospace(11.5)),
                );
                let enter_pressed =
                    edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button(RichText::new("Scan Seed").size(11.0)).clicked() || enter_pressed)
                    && !state.specific_seed_input.trim().is_empty()
                {
                    action = MatrixAction::ScanSpecific(state.specific_seed_input.clone());
                }

                ui.separator();

                if ui
                    .checkbox(&mut filter.only_matches, RichText::new("Only Matches").size(11.0))
                    .changed()
                {
                    action = MatrixAction::FilterChanged;
                }
                ui.checkbox(
                    &mut settings.auto_scroll_matrix,
                    RichText::new("Auto-Scroll").size(11.0),
                );

                ui.separator();

                if ui
                    .button(RichText::new("Queue Top 4 → Wall").size(11.0).color(EMERALD_BRIGHT))
                    .clicked()
                {
                    action = MatrixAction::QueueTopN(4);
                }
                if ui
                    .button(RichText::new("Queue Top 8").size(11.0))
                    .clicked()
                {
                    action = MatrixAction::QueueTopN(8);
                }
                if ui.button(RichText::new("Clear Rules").size(11.0)).clicked() {
                    filter.clear_all();
                    action = MatrixAction::FilterChanged;
                }
                if ui
                    .button(RichText::new("Clear List").size(11.0).color(TEXT_MUTED))
                    .clicked()
                {
                    action = MatrixAction::ClearRows;
                }
            });

            ui.add_space(6.0);

            // Sticky Header Strip (clickable columns cycle Any -> REQ -> EXC)
            let header_action = draw_column_headers(ui, filter);
            if !matches!(header_action, MatrixAction::None) {
                action = header_action;
            }

            // Thin emerald rule under header
            let (line_rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width().max(600.0), 1.0),
                Sense::hover(),
            );
            ui.painter().rect_filled(line_rect, CornerRadius::ZERO, BORDER_STRONG);
            ui.add_space(4.0);

            // Virtualized pure-black matrix body
            let available_h = (ui.available_height() - 26.0).max(120.0);
            let mut scroll = ScrollArea::vertical()
                .id_salt("seed_matrix_scroll")
                .max_height(available_h)
                .auto_shrink([false, false]);
            if settings.auto_scroll_matrix {
                scroll = scroll.stick_to_bottom(true);
            }

            scroll.show_rows(ui, ROW_H, rows.len(), |ui, row_range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for idx in row_range {
                    let row = &rows[idx];
                    let is_selected = state.selected_seed == Some(row.seed);
                    let is_protected = locked_or_banked(row.seed);
                    let (row_rect, resp) = ui.allocate_exact_size(
                        Vec2::new(SEED_COL_W + HITS_COL_W + COLUMNS.len() as f32 * CELL_STRIDE + 180.0, ROW_H),
                        Sense::click(),
                    );

                    if resp.clicked() {
                        state.selected_seed = Some(row.seed);
                    }
                    if resp.double_clicked() {
                        state.selected_seed = Some(row.seed);
                        action = MatrixAction::SendToWall(SeedSummary::from_report(
                            &row.report,
                            "",
                        ));
                    }

                    let painter = ui.painter();
                    let bg = if is_selected {
                        Color32::from_rgb(16, 40, 26)
                    } else if resp.hovered() {
                        Color32::from_rgb(18, 18, 22)
                    } else {
                        BG_BLACK
                    };
                    painter.rect_filled(row_rect, CornerRadius::ZERO, bg);
                    if is_selected {
                        painter.rect_stroke(
                            row_rect,
                            CornerRadius::ZERO,
                            Stroke::new(1.0, EMERALD),
                            StrokeKind::Inside,
                        );
                    }

                    // Left marker for locked/banked seed
                    let seed_text_x = row_rect.min.x + 6.0;
                    if is_protected {
                        painter.rect_filled(
                            Rect::from_min_size(Pos2::new(row_rect.min.x + 1.0, row_rect.min.y + 3.0), Vec2::new(3.0, ROW_H - 6.0)),
                            CornerRadius::ZERO,
                            GOLD_LOCK,
                        );
                    }

                    // Seed ID (monospace)
                    let seed_color = if row.matched {
                        if is_selected {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(220, 228, 224)
                        }
                    } else {
                        TEXT_DIM
                    };
                    painter.text(
                        Pos2::new(seed_text_x + if is_protected { 4.0 } else { 0.0 }, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("{}", row.seed),
                        FontId::monospace(11.0),
                        seed_color,
                    );

                    // Positive hit count pill
                    let hits_color = if row.positive_count >= 5 {
                        EMERALD_BRIGHT
                    } else if row.positive_count >= 3 {
                        EMERALD
                    } else if row.positive_count >= 1 {
                        TEXT_MUTED
                    } else {
                        TEXT_DIM
                    };
                    painter.text(
                        Pos2::new(row_rect.min.x + SEED_COL_W + HITS_COL_W - 8.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}", row.positive_count),
                        FontId::monospace(10.5),
                        hits_color,
                    );

                    // Horizontal pixel squares! (Pure black when absent, bright green/white/cyan/amber when hit)
                    let box_y = row_rect.min.y + (ROW_H - BOX_SIZE) * 0.5;
                    let start_x = row_rect.min.x + SEED_COL_W + HITS_COL_W;
                    for (ci, def) in COLUMNS.iter().enumerate() {
                        let x = start_x + ci as f32 * CELL_STRIDE;
                        let cell = Rect::from_min_size(Pos2::new(x, box_y), Vec2::splat(BOX_SIZE));
                        let present = (row.feature_bits & def.id.bit()) != 0;
                        let fill = if present {
                            theme::box_color(def.id, true)
                        } else {
                            BG_BOX_ABSENT
                        };
                        painter.rect_filled(cell, CornerRadius::ZERO, fill);
                        if !present {
                            painter.rect_stroke(
                                cell,
                                CornerRadius::ZERO,
                                Stroke::new(0.5, Color32::from_rgb(24, 24, 28)),
                                StrokeKind::Inside,
                            );
                        }
                    }

                    // Compact biome + closest distance summary trailing the boxes
                    let info_x = start_x + COLUMNS.len() as f32 * CELL_STRIDE + 8.0;
                    let dist_txt = if let Some(d) = row.report.closest_village_dist {
                        format!("{} · Vil {:.0}m", row.report.spawn_biome_name, d)
                    } else if let Some(d) = row.report.closest_bt_dist {
                        format!("{} · BT {:.0}m", row.report.spawn_biome_name, d)
                    } else if let Some(d) = row.report.closest_monument_dist {
                        format!("{} · Mon {:.0}m", row.report.spawn_biome_name, d)
                    } else {
                        row.report.spawn_biome_name.clone()
                    };
                    painter.text(
                        Pos2::new(info_x, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        dist_txt,
                        FontId::proportional(10.5),
                        TEXT_MUTED,
                    );

                    // Hover tooltip detailing which boxes are lit
                    if resp.hovered() {
                        resp.on_hover_ui(|ui| {
                            ui.label(
                                RichText::new(format!("Seed {}", row.seed))
                                    .monospace()
                                    .strong()
                                    .color(EMERALD_BRIGHT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Spawn: ({}, {}, {}) · {}",
                                    row.report.spawn.spawn_x,
                                    row.report.spawn.spawn_y,
                                    row.report.spawn.spawn_z,
                                    row.report.spawn_biome_name
                                ))
                                .size(11.0),
                            );
                            ui.label(RichText::new("Double-click row to send to Preview Wall").size(10.0).color(TEXT_MUTED));
                            ui.separator();
                            for def in &COLUMNS {
                                if column_value(&row.report, def.id) {
                                    let [r, g, b] = def.active_rgb;
                                    ui.label(
                                        RichText::new(format!("■ {}", def.full_label))
                                            .size(11.0)
                                            .color(Color32::from_rgb(r, g, b)),
                                    );
                                }
                            }
                        });
                    }
                }
            });

            // Footer hint strip
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Rows: {}  ·  Click header to cycle Any → REQ → EXC  ·  Green = Feature  ·  White/Cyan/Amber = Biome/Tag  ·  Double-click row → Wall",
                        rows.len()
                    ))
                    .size(10.0)
                    .color(TEXT_MUTED),
                );
            });
        });

    action
}

fn draw_column_headers(ui: &mut Ui, filter: &mut SeedFilter) -> MatrixAction {
    let mut action = MatrixAction::None;
    let header_h = 46.0;
    let total_w = SEED_COL_W + HITS_COL_W + COLUMNS.len() as f32 * CELL_STRIDE + 180.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, header_h), Sense::hover());
    let painter = ui.painter();

    painter.text(
        Pos2::new(rect.min.x + 6.0, rect.max.y - 12.0),
        Align2::LEFT_CENTER,
        "SEED",
        FontId::monospace(10.5),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(rect.min.x + SEED_COL_W + HITS_COL_W - 8.0, rect.max.y - 12.0),
        Align2::RIGHT_CENTER,
        "HIT",
        FontId::monospace(9.5),
        TEXT_MUTED,
    );

    let start_x = rect.min.x + SEED_COL_W + HITS_COL_W;
    for (ci, def) in COLUMNS.iter().enumerate() {
        let x = start_x + ci as f32 * CELL_STRIDE;
        let col_rect = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(BOX_SIZE, header_h));
        let id = ui.scope_id().with(("matrix_hdr", ci));
        let resp = ui.interact(col_rect, id, Sense::click());
        let mode = filter.get(def.id);

        if resp.clicked() {
            filter.cycle(def.id);
            action = MatrixAction::FilterChanged;
        }

        let (bg, border, badge_txt, badge_color) = match mode {
            FilterMode::Any => (
                if resp.hovered() { Color32::from_rgb(24, 24, 28) } else { BG_BLACK },
                BORDER_SUBTLE,
                "·",
                TEXT_DIM,
            ),
            FilterMode::Require => (EMERALD_DARK, EMERALD, "REQ", EMERALD_BRIGHT),
            FilterMode::Exclude => (RED_DARK, RED_EXCLUDE, "EXC", RED_EXCLUDE),
        };

        painter.rect_filled(col_rect, CornerRadius::same(1), bg);
        if mode != FilterMode::Any || resp.hovered() {
            painter.rect_stroke(col_rect, CornerRadius::same(1), Stroke::new(1.0, border), StrokeKind::Inside);
        }

        // Stacked compact vertical header label (uniform neutral styling when Any so all headers align cleanly)
        let [r, g, b] = def.active_rgb;
        let hdr_color = match mode {
            FilterMode::Exclude => RED_EXCLUDE,
            FilterMode::Require => EMERALD_BRIGHT,
            FilterMode::Any => {
                if def.is_biome_tag {
                    Color32::from_rgb(228, 232, 238)
                } else {
                    Color32::from_rgb(205, 222, 212)
                }
            }
        };
        painter.text(
            Pos2::new(col_rect.center().x, col_rect.min.y + 15.0),
            Align2::CENTER_CENTER,
            def.short_header,
            FontId::monospace(8.0),
            hdr_color,
        );
        painter.text(
            Pos2::new(col_rect.center().x, col_rect.max.y - 10.0),
            Align2::CENTER_CENTER,
            badge_txt,
            FontId::monospace(7.5),
            badge_color,
        );

        resp.on_hover_ui(|ui| {
            ui.label(RichText::new(def.full_label).strong().color(Color32::from_rgb(r, g, b)));
            ui.label(RichText::new(def.tooltip).size(11.0));
            ui.label(
                RichText::new(format!("Filter: {} (click to cycle Any → REQ → EXC)", mode.label()))
                    .size(10.5)
                    .color(badge_color),
            );
        });
    }

    painter.text(
        Pos2::new(start_x + COLUMNS.len() as f32 * CELL_STRIDE + 8.0, rect.max.y - 12.0),
        Align2::LEFT_CENTER,
        "BIOME / CLOSEST",
        FontId::monospace(9.5),
        TEXT_MUTED,
    );

    action
}

fn show_inspector(
    ui: &mut Ui,
    sel: &ScanResult,
    settings: &AppSettings,
    state: &mut MatrixViewState,
) -> MatrixAction {
    let mut action = MatrixAction::None;
    let r = &sel.report;

    ScrollArea::vertical()
        .id_salt("matrix_inspector_scroll")
        .show(ui, |ui| {
            ui.label(RichText::new("SEED INSPECTOR").size(10.0).strong().color(TEXT_MUTED));
            ui.label(
                RichText::new(format!("{}", sel.seed))
                    .monospace()
                    .size(17.0)
                    .strong()
                    .color(EMERALD_BRIGHT),
            );
            ui.add_space(4.0);

            // Spawn summary card
            egui::Frame::NONE
                .fill(BG_STONE)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Spawn:").size(11.0).color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!(
                                "({}, {}, {})",
                                r.spawn.spawn_x, r.spawn.spawn_y, r.spawn.spawn_z
                            ))
                            .monospace()
                            .strong()
                            .color(TEXT_PRIMARY),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Chunk:").size(11.0).color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!("({}, {})", r.spawn.chunk_x, r.spawn.chunk_z))
                                .monospace()
                                .size(11.0),
                        );
                        ui.label(
                            RichText::new(format!("· fuzz ±{}m", r.spawn.fuzz_radius))
                                .size(10.5)
                                .color(GOLD_LOCK),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Biome:").size(11.0).color(TEXT_MUTED));
                        ui.label(RichText::new(&r.spawn_biome_name).size(11.0).color(CYAN_BIOME));
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Hits:").size(11.0).color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!("{} / {}", sel.positive_count, ColumnId::COUNT))
                                .monospace()
                                .color(EMERALD),
                        );
                        ui.label(
                            RichText::new(format!(
                                "· vFOV {:.0}° / hFOV {:.0}°",
                                r.pie_chart.fov_deg, r.pie_chart.horizontal_fov_deg
                            ))
                            .size(10.0)
                            .color(TEXT_MUTED),
                        );
                    });
                });

            ui.add_space(6.0);

            // Quick Action Buttons
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Send to Wall").size(11.0).strong().color(EMERALD_BRIGHT))
                            .fill(EMERALD_DARK)
                            .stroke(Stroke::new(1.0, EMERALD)),
                    )
                    .clicked()
                {
                    action = MatrixAction::SendToWall(SeedSummary::from_report(r, ""));
                }
                if ui.button(RichText::new("Add to Bank").size(11.0)).clicked() {
                    action = MatrixAction::AddToBank(SeedSummary::from_report(r, ""));
                }
                if ui.button(RichText::new("Copy Seed").size(11.0)).clicked() {
                    action = MatrixAction::CopySeed(sel.seed);
                }
            });
            ui.add_space(4.0);
            if theme::cold_play_button(
                ui,
                "COLD PLAY — RUST 1.16.1",
                Vec2::new(ui.available_width(), 30.0),
            )
            .clicked()
            {
                action = MatrixAction::ColdPlay(sel.seed);
            }

            ui.add_space(8.0);
            ui.separator();

            // Rendered F3 Pie Chart Profiler
            ui.label(RichText::new("F3 PIE CHART EMULATOR").size(10.0).strong().color(TEXT_MUTED));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                for tab in [
                    PieChartTab::TickBlockEntities,
                    PieChartTab::RenderBlockEntities,
                    PieChartTab::AnimateTickParticles,
                    PieChartTab::RenderEntities,
                ] {
                    let active = state.pie_tab == tab;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tab.label())
                                    .size(9.5)
                                    .color(if active { EMERALD_BRIGHT } else { TEXT_MUTED }),
                            )
                            .fill(if active { EMERALD_DARK } else { BG_STONE })
                            .stroke(Stroke::new(1.0, if active { EMERALD } else { BORDER_SUBTLE })),
                        )
                        .clicked()
                    {
                        state.pie_tab = tab;
                    }
                }
            });

            let (slices, subtitle) = match state.pie_tab {
                PieChartTab::TickBlockEntities => (
                    &r.pie_chart.tick_block_entities,
                    "tick.level.entities.blockEntities (FOV-independent, includes furnaces!)",
                ),
                PieChartTab::RenderBlockEntities => (
                    &r.pie_chart.render_block_entities,
                    "gameRenderer.level.entities.blockentities (frustum-culled, BER-only, NO furnaces)",
                ),
                PieChartTab::AnimateTickParticles => (
                    &r.pie_chart.animate_tick_particles,
                    "animateTick particles (lava / crying obsidian / campfire)",
                ),
                PieChartTab::RenderEntities => (
                    &r.pie_chart.render_entities,
                    "gameRenderer.level.entities (Elder Guardian & mobs)",
                ),
            };

            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                theme::draw_pie_chart(ui, slices, 156.0, subtitle);
            });
            ui.label(RichText::new(subtitle).size(9.5).color(TEXT_MUTED));
            ui.add_space(4.0);

            // Slice breakdown legend
            if slices.is_empty() {
                ui.label(RichText::new("No matching entries in selected RD.").size(11.0).color(TEXT_DIM));
            } else {
                for (idx, s) in slices.iter().enumerate() {
                    let c = theme::slice_color(idx, &s.name);
                    ui.horizontal(|ui| {
                        ui.colored_label(c, "■");
                        ui.label(
                            RichText::new(s.name.strip_prefix("minecraft:").unwrap_or(&s.name))
                                .monospace()
                                .size(11.0),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:5.1}% ({})", s.pct, s.count))
                                    .monospace()
                                    .size(10.5)
                                    .color(c),
                            );
                        });
                    });
                }
            }

            ui.add_space(8.0);
            ui.separator();

            // Key counts & nearby structures
            ui.label(
                RichText::new(format!(
                    "BE Total: {} · Render BE (FOV): {} · Spike: {:.1}% (thr {:.0}%)",
                    r.pie_chart.block_entity_count_total,
                    r.pie_chart.render_be_count_fov,
                    r.pie_chart.entity_spike_pct,
                    settings.entity_spike_threshold
                ))
                .size(10.0)
                .color(TEXT_MUTED),
            );
            ui.label(
                RichText::new(format!(
                    "Fur: {} · Cmp: {} · Chs: {} · Lava: {} · Cry: {} · EG: {}",
                    r.furnace_count,
                    r.campfire_count,
                    r.chest_count,
                    r.lava_count,
                    r.crying_obsidian_count,
                    r.elder_guardian_count
                ))
                .monospace()
                .size(10.5)
                .color(TEXT_PRIMARY),
            );

            ui.add_space(6.0);
            ui.label(RichText::new("NEARBY STRUCTURES").size(10.0).strong().color(TEXT_MUTED));
            if r.structures.is_empty() {
                ui.label(RichText::new("None within scan radius.").size(10.5).color(TEXT_DIM));
            } else {
                for s in r.structures.iter().take(12) {
                    let dx = (s.block_x - r.spawn.spawn_x) as f32;
                    let dz = (s.block_z - r.spawn.spawn_z) as f32;
                    let dist = (dx * dx + dz * dz).sqrt();
                    ui.label(
                        RichText::new(format!(
                            "• {:?} @ ({}, {}) — {:.0}m",
                            s.kind,
                            s.block_x,
                            s.block_z,
                            dist
                        ))
                        .monospace()
                        .size(10.0)
                        .color(TEXT_PRIMARY),
                    );
                }
            }
        });

    action
}
