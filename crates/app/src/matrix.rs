//! Screen 1 — Seed Matrix (Pure `#000000` black horizontal box grid + live F3 Pie Chart Inspector).

use crate::mc_ui::MatrixIcons;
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

const BOX_SIZE: f32 = 34.0;
const BOX_GAP: f32 = 10.0;
const CELL_STRIDE: f32 = BOX_SIZE + BOX_GAP;
const ROW_H: f32 = 38.0;

pub fn show_matrix(
    ui: &mut Ui,
    icons: &MatrixIcons,
    rows: &[ScanResult],
    filter: &mut SeedFilter,
    settings: &mut AppSettings,
    state: &mut MatrixViewState,
    locked_or_banked: impl Fn(i64) -> bool,
    is_previewed: impl Fn(i64) -> bool,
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
                let insp_action = show_inspector(ui, sel, settings, state, is_previewed(sel.seed));
                if !matches!(insp_action, MatrixAction::None) {
                    action = insp_action;
                }
            });
    }

    // Main Pure Black Matrix Canvas — starts cleanly right at the hotbar/entity icon headers!
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_BLACK)
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| {
            // Sticky Icon Column Header Strip (clickable icons cycle Any -> REQ -> EXC)
            let header_action = draw_column_headers(ui, icons, filter);
            if !matches!(header_action, MatrixAction::None) {
                action = header_action;
            }

            // Thin emerald rule under header
            let (line_rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width().max(640.0), 1.0),
                Sense::hover(),
            );
            ui.painter().rect_filled(line_rect, CornerRadius::ZERO, BORDER_STRONG);
            ui.add_space(4.0);

            // Virtualized pure-black matrix body
            let available_h = (ui.available_height() - 32.0).max(120.0);
            let mut scroll = ScrollArea::vertical()
                .id_salt("seed_matrix_scroll")
                .max_height(available_h)
                .auto_shrink([false, false]);
            if settings.auto_scroll_matrix {
                scroll = scroll.stick_to_bottom(true);
            }

            let grid_w = COLUMNS.len() as f32 * CELL_STRIDE;
            let row_pad = ((ui.available_width() - grid_w) * 0.5).max(8.0);

            scroll.show_rows(ui, ROW_H, rows.len(), |ui, row_range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for idx in row_range {
                    let row = &rows[idx];
                    let is_selected = state.selected_seed == Some(row.seed);
                    let is_protected = locked_or_banked(row.seed);
                    let row_previewed = is_previewed(row.seed);
                    let (row_rect, resp) = ui.allocate_exact_size(
                        Vec2::new(row_pad + grid_w + 16.0, ROW_H),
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
                    let strip_rect = Rect::from_min_size(
                        Pos2::new(row_rect.min.x + row_pad - 6.0, row_rect.min.y),
                        Vec2::new(grid_w + 4.0, ROW_H),
                    );
                    painter.rect_filled(strip_rect, CornerRadius::ZERO, bg);
                    if is_selected {
                        painter.rect_stroke(
                            strip_rect,
                            CornerRadius::ZERO,
                            Stroke::new(1.0, EMERALD),
                            StrokeKind::Inside,
                        );
                    }

                    if is_protected {
                        painter.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(strip_rect.min.x + 1.0, strip_rect.min.y + 4.0),
                                Vec2::new(3.0, ROW_H - 8.0),
                            ),
                            CornerRadius::ZERO,
                            GOLD_LOCK,
                        );
                    }

                    // Pure 5 Pie-Chart horizontal squares with crisp vertical separator lines!
                    let box_y = row_rect.min.y + (ROW_H - BOX_SIZE) * 0.5;
                    let start_x = row_rect.min.x + row_pad;
                    let sep_col = Color32::from_rgb(44, 44, 54);
                    for (ci, def) in COLUMNS.iter().enumerate() {
                        let x = start_x + ci as f32 * CELL_STRIDE;
                        let sep_x = x - (BOX_GAP * 0.5);
                        painter.line_segment(
                            [Pos2::new(sep_x, row_rect.min.y), Pos2::new(sep_x, row_rect.max.y)],
                            Stroke::new(1.0, sep_col),
                        );
                        let cell = Rect::from_min_size(Pos2::new(x, box_y), Vec2::splat(BOX_SIZE));
                        let is_preview_only = matches!(
                            def.id,
                            ColumnId::ParticlesLavaOrCrying | ColumnId::ChestEntitySpike
                        );
                        if is_preview_only && !row_previewed {
                            painter.rect_filled(cell, CornerRadius::ZERO, Color32::from_rgb(16, 16, 22));
                            painter.rect_stroke(
                                cell,
                                CornerRadius::ZERO,
                                Stroke::new(0.8, Color32::from_rgb(44, 44, 56)),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                cell.center(),
                                Align2::CENTER_CENTER,
                                "?",
                                FontId::monospace(14.0),
                                TEXT_DIM,
                            );
                        } else {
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
                                    Stroke::new(0.8, Color32::from_rgb(28, 28, 34)),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                    }
                    let end_sep_x = start_x + COLUMNS.len() as f32 * CELL_STRIDE - (BOX_GAP * 0.5);
                    painter.line_segment(
                        [Pos2::new(end_sep_x, row_rect.min.y), Pos2::new(end_sep_x, row_rect.max.y)],
                        Stroke::new(1.0, sep_col),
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
                                let is_preview_only = matches!(
                                    def.id,
                                    ColumnId::ParticlesLavaOrCrying | ColumnId::ChestEntitySpike
                                );
                                if is_preview_only && !row_previewed {
                                    ui.label(
                                        RichText::new(format!(
                                            "? {} — Preview required (send to 2 PREVIEW WALL for Front/Back FOV + F5)",
                                            def.full_label
                                        ))
                                        .size(10.5)
                                        .color(TEXT_DIM),
                                    );
                                } else if column_value(&row.report, def.id) {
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

            // Compact bottom utility bar (keeps the top pure & clean!)
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.specific_seed_input)
                        .desired_width(140.0)
                        .hint_text("Scan seed...")
                        .font(FontId::monospace(10.5)),
                );
                let enter_pressed =
                    edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button(RichText::new("Scan").size(10.5)).clicked() || enter_pressed)
                    && !state.specific_seed_input.trim().is_empty()
                {
                    action = MatrixAction::ScanSpecific(state.specific_seed_input.clone());
                }
                if ui
                    .checkbox(&mut filter.only_matches, RichText::new("Only Matches").size(10.5))
                    .changed()
                {
                    action = MatrixAction::FilterChanged;
                }
                ui.checkbox(&mut settings.auto_scroll_matrix, RichText::new("Auto-Scroll").size(10.5));
                if ui
                    .button(RichText::new("Queue 4 → Wall").size(10.5).color(EMERALD_BRIGHT))
                    .clicked()
                {
                    action = MatrixAction::QueueTopN(4);
                }
                if ui.button(RichText::new("Clear Rules").size(10.5)).clicked() {
                    filter.clear_all();
                    action = MatrixAction::FilterChanged;
                }
                if ui.button(RichText::new("Clear List").size(10.5).color(TEXT_MUTED)).clicked() {
                    action = MatrixAction::ClearRows;
                }
                ui.label(RichText::new(format!("Rows: {}", rows.len())).size(10.0).color(TEXT_DIM));
            });
        });

    action
}

fn draw_column_headers(ui: &mut Ui, icons: &MatrixIcons, filter: &mut SeedFilter) -> MatrixAction {
    let mut action = MatrixAction::None;
    let header_h = 68.0;
    let grid_w = COLUMNS.len() as f32 * CELL_STRIDE;
    let row_pad = ((ui.available_width() - grid_w) * 0.5).max(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(row_pad + grid_w + 16.0, header_h), Sense::hover());
    let painter = ui.painter();

    let sep_col = Color32::from_rgb(44, 44, 54);
    let start_x = rect.min.x + row_pad;
    for (ci, def) in COLUMNS.iter().enumerate() {
        let x = start_x + ci as f32 * CELL_STRIDE;
        let sep_x = x - (BOX_GAP * 0.5);
        painter.line_segment(
            [Pos2::new(sep_x, rect.min.y), Pos2::new(sep_x, rect.max.y)],
            Stroke::new(1.0, sep_col),
        );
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
            FilterMode::Require => (EMERALD_DARK, EMERALD, "+", EMERALD_BRIGHT),
            FilterMode::Exclude => (RED_DARK, RED_EXCLUDE, "−", RED_EXCLUDE),
        };

        painter.rect_filled(col_rect, CornerRadius::same(1), bg);
        if mode != FilterMode::Any || resp.hovered() {
            painter.rect_stroke(col_rect, CornerRadius::same(1), Stroke::new(1.0, border), StrokeKind::Inside);
        }

        // Authentic Minecraft hotbar/entity icon right above the column box!
        let icon_rect = Rect::from_center_size(
            Pos2::new(col_rect.center().x, col_rect.min.y + 18.0),
            Vec2::splat(28.0),
        );
        if let Some(Some(tex)) = icons.icons.get(ci) {
            painter.image(
                tex.id(),
                icon_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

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
            Pos2::new(col_rect.center().x, col_rect.min.y + 42.0),
            Align2::CENTER_CENTER,
            def.short_header,
            FontId::monospace(10.0),
            hdr_color,
        );
        painter.text(
            Pos2::new(col_rect.center().x, col_rect.max.y - 10.0),
            Align2::CENTER_CENTER,
            badge_txt,
            FontId::monospace(10.5),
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
    let end_sep_x = start_x + COLUMNS.len() as f32 * CELL_STRIDE - (BOX_GAP * 0.5);
    painter.line_segment(
        [Pos2::new(end_sep_x, rect.min.y), Pos2::new(end_sep_x, rect.max.y)],
        Stroke::new(1.0, sep_col),
    );

    action
}

fn f5_mode_label(mode: u8) -> &'static str {
    match mode {
        0 => "1P",
        1 => "F5 Back",
        _ => "F5 Front",
    }
}

fn show_inspector(
    ui: &mut Ui,
    sel: &ScanResult,
    settings: &AppSettings,
    state: &mut MatrixViewState,
    previewed: bool,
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
                        ui.label(RichText::new("Preview:").size(11.0).color(TEXT_MUTED));
                        let (p_txt, p_col) = if previewed {
                            ("EVALUATED", EMERALD_BRIGHT)
                        } else {
                            ("PENDING (send to Wall)", GOLD_LOCK)
                        };
                        ui.label(RichText::new(p_txt).monospace().size(10.5).color(p_col));
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Checks:").size(10.5).color(TEXT_MUTED));
                        let back_fov = if settings.preview_check_mirror {
                            settings.preview_check_front_fov
                        } else {
                            settings.preview_check_back_fov
                        };
                        let back_f5 = if settings.preview_check_mirror {
                            settings.preview_check_front_f5
                        } else {
                            settings.preview_check_back_f5
                        };
                        let label = if settings.preview_check_mirror {
                            format!(
                                "F {:.0}° {} (mirrored)",
                                settings.preview_check_front_fov,
                                f5_mode_label(settings.preview_check_front_f5)
                            )
                        } else {
                            format!(
                                "F {:.0}° {} · B {:.0}° {}",
                                settings.preview_check_front_fov,
                                f5_mode_label(settings.preview_check_front_f5),
                                back_fov,
                                f5_mode_label(back_f5)
                            )
                        };
                        ui.label(RichText::new(label).monospace().size(10.0).color(TEXT_PRIMARY));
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

            if state.pie_tab == PieChartTab::AnimateTickParticles {
                ui.add_space(6.0);
                let subtitle = "root.tick.animateTick / root.gameRenderer.level.particles (PREVIEW-ONLY binary check)";
                egui::Frame::NONE
                    .fill(BG_STONE)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if !previewed {
                                ui.label(
                                    RichText::new("PREVIEW REQUIRED")
                                        .monospace()
                                        .size(13.0)
                                        .strong()
                                        .color(GOLD_LOCK),
                                );
                                ui.label(
                                    RichText::new("Send to 2 PREVIEW WALL to check in Front/Back FOV + F5 view.")
                                        .size(10.5)
                                        .color(TEXT_MUTED),
                                );
                            } else {
                                let has_particles = r.features.particles_lava_or_crying;
                                ui.label(
                                    RichText::new(if has_particles {
                                        "PARTICLES: YES"
                                    } else {
                                        "PARTICLES: NO"
                                    })
                                    .monospace()
                                    .size(15.0)
                                    .strong()
                                    .color(if has_particles { EMERALD_BRIGHT } else { TEXT_MUTED }),
                                );
                                ui.label(
                                    RichText::new("Binary only — emitter type is intentionally hidden (see Mod Configs → PieQueue for full 1.16.1 emitter list).")
                                        .size(10.0)
                                        .color(TEXT_DIM),
                                );
                            }
                        });
                    });
                ui.add_space(4.0);
                ui.label(RichText::new(subtitle).size(9.5).color(TEXT_MUTED));
            } else {
                let (slices, subtitle) = match state.pie_tab {
                    PieChartTab::TickBlockEntities => (
                        &r.pie_chart.tick_block_entities,
                        "tick.level.entities.blockEntities (FOV-independent, includes furnaces!)",
                    ),
                    PieChartTab::RenderBlockEntities => (
                        &r.pie_chart.render_block_entities,
                        "gameRenderer.level.entities.blockentities (PREVIEW-ONLY FOV+F5, BER-only, NO furnaces)",
                    ),
                    PieChartTab::RenderEntities => (
                        &r.pie_chart.render_entities,
                        "gameRenderer.level.entities (Elder Guardian & mobs)",
                    ),
                    PieChartTab::AnimateTickParticles => unreachable!(),
                };

                if matches!(state.pie_tab, PieChartTab::RenderBlockEntities) && !previewed {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("? Preview required for exact Front/Back FOV + F5 spike evaluation.")
                            .size(10.0)
                            .color(GOLD_LOCK),
                    );
                }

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
            }

            ui.add_space(8.0);
            ui.separator();

            // Key counts & nearby structures (NO emitter spoilers — particles stay strictly binary!)
            let prt_status = if !previewed {
                "?"
            } else if r.features.particles_lava_or_crying {
                "YES"
            } else {
                "NO"
            };
            if previewed {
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
            } else {
                ui.label(
                    RichText::new(format!(
                        "BE Total: {} · ENT Spike: Preview req. (thr {:.0}%)",
                        r.pie_chart.block_entity_count_total,
                        settings.entity_spike_threshold
                    ))
                    .size(10.0)
                    .color(TEXT_MUTED),
                );
            }
            ui.label(
                RichText::new(format!(
                    "Fur: {} · Cmp: {} · EG: {} · PRT: {}",
                    r.furnace_count,
                    r.campfire_count,
                    r.elder_guardian_count,
                    prt_status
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
