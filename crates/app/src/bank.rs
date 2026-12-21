//! Screen 3 — Seed Bank & Cold Launch (Rust 1.16.1 zero-JVM instant launch).

use crate::theme::{
    self, BG_BLACK, BG_CHARCOAL, BG_STONE, BORDER_STRONG, BORDER_SUBTLE, CYAN_BIOME, EMERALD,
    EMERALD_BRIGHT, GOLD_LOCK, RED_EXCLUDE, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::wall::PreviewCache;
use egui::{Color32, CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Ui, Vec2};
use scanner::{AppSettings, BankEntry, SeedQueueState, SeedSummary};

pub enum BankAction {
    None,
    ColdPlay(i64),
    CopySeed(i64),
    SendBackToWall(SeedSummary),
    Remove(i64),
    ExportTxt,
    ExportCsv,
    SaveJson,
    LoadJson,
}

pub struct BankViewState {
    pub selected_seed: Option<i64>,
    pub search: String,
    pub sort_by_hits: bool,
}

impl Default for BankViewState {
    fn default() -> Self {
        Self {
            selected_seed: None,
            search: String::new(),
            sort_by_hits: false,
        }
    }
}

pub fn show_bank(
    ui: &mut Ui,
    queue: &mut SeedQueueState,
    settings: &AppSettings,
    preview_cache: &mut PreviewCache,
    state: &mut BankViewState,
) -> BankAction {
    let mut action = BankAction::None;

    // Ensure selected seed points at a valid entry
    if state
        .selected_seed
        .is_none_or(|s| !queue.seed_bank.iter().any(|e| e.seed == s))
    {
        state.selected_seed = queue.seed_bank.first().map(|e| e.seed);
    }

    // Right Cold Launch Panel
    egui::Panel::right("bank_launch_panel")
        .resizable(true)
        .default_size(340.0)
        .min_size(290.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHARCOAL)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .inner_margin(Margin::same(12)),
        )
        .show(ui, |ui| {
            let Some(sel_seed) = state.selected_seed else {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(RichText::new("SEED BANK EMPTY").strong().color(TEXT_MUTED));
                    ui.label(
                        RichText::new("Lock seeds on the Preview Wall or click 'Add to Bank' from Screen 1.")
                            .size(11.0)
                            .color(TEXT_DIM),
                    );
                });
                return;
            };

            let Some(entry_idx) = queue.seed_bank.iter().position(|e| e.seed == sel_seed) else {
                return;
            };
            let entry = &mut queue.seed_bank[entry_idx];

            ui.label(RichText::new("COLD LAUNCH TARGET").size(10.0).strong().color(TEXT_MUTED));
            ui.label(
                RichText::new(format!("{}", entry.seed))
                    .monospace()
                    .size(20.0)
                    .strong()
                    .color(EMERALD_BRIGHT),
            );
            ui.label(
                RichText::new(format!(
                    "Spawn ({}, {}, {}) · {}",
                    entry.spawn_xyz[0], entry.spawn_xyz[1], entry.spawn_xyz[2], entry.biome_name
                ))
                .size(11.5)
                .color(CYAN_BIOME),
            );
            if !entry.key_distances.is_empty() {
                ui.label(RichText::new(&entry.key_distances).size(11.0).color(TEXT_PRIMARY));
            }
            ui.add_space(6.0);
            theme::draw_feature_mini_strip(ui, entry.feature_bits, 12.0, 2.0);
            ui.add_space(8.0);

            // Front + Back thumbnail previews (real 1.16.1 terrain)
            preview_cache.request(entry.seed, settings);
            if let Some(tex) = preview_cache.get(entry.seed) {
                let half_w = ((ui.available_width() - 4.0) * 0.5).max(80.0);
                let h = (half_w * 9.0 / 16.0).clamp(60.0, 120.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.image((tex.front.id(), Vec2::new(half_w, h)));
                    ui.image((tex.back.id(), Vec2::new(half_w, h)));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("FRONT").size(9.0).monospace().color(TEXT_MUTED));
                    ui.add_space((ui.available_width() - 40.0).max(4.0));
                    ui.label(RichText::new("BACK").size(9.0).monospace().color(TEXT_MUTED));
                });
            } else {
                egui::Frame::NONE
                    .fill(BG_BLACK)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(12, 24))
                    .show(ui, |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new("Rendering Front + Back 3D preview…")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
            }

            ui.add_space(10.0);

            // MASSIVE PROMINENT COLD PLAY BUTTON
            if theme::cold_play_button(
                ui,
                "COLD PLAY — RUST 1.16.1",
                Vec2::new(ui.available_width(), 48.0),
            )
            .on_hover_text("Spawns piequeue-client.exe directly — zero JVM startup!")
            .clicked()
            {
                action = BankAction::ColdPlay(entry.seed);
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Zero JVM · {} · FOV {:.0}° · RD {} · Aspect {:.2}",
                    if settings.prefer_dx12 { "DX12 (ARM64)" } else { "Vulkan" },
                    settings.fov_deg,
                    settings.rd_monument.max(settings.rd_entities).clamp(2, 16),
                    settings.effective_preview_aspect(),
                ))
                .size(10.0)
                .color(TEXT_MUTED),
            );

            ui.add_space(10.0);
            ui.separator();

            // Editable Notes
            ui.label(RichText::new("NOTES").size(10.0).strong().color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::multiline(&mut entry.notes)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("e.g., Double blacksmith, ravine magma, exposed RP…"),
            );

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy Seed").clicked() {
                    action = BankAction::CopySeed(entry.seed);
                }
                if ui.button("Send Back to Wall").clicked() {
                    action = BankAction::SendBackToWall(entry_to_summary(entry));
                }
                if ui
                    .button(RichText::new("Remove").color(RED_EXCLUDE))
                    .clicked()
                {
                    action = BankAction::Remove(entry.seed);
                }
            });
        });

    // Main Seed Bank List
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_BLACK)
                .inner_margin(Margin::symmetric(12, 8)),
        )
        .show(ui, |ui| {
            // Toolbar
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("SEED BANK").size(12.0).strong().color(GOLD_LOCK));
                ui.label(
                    RichText::new(format!("({} saved)", queue.seed_bank.len()))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut state.search)
                        .desired_width(170.0)
                        .hint_text("Filter seed / biome / note…"),
                );
                ui.checkbox(&mut state.sort_by_hits, "Sort by Hits");
                ui.separator();
                if ui.button("Export .txt").clicked() {
                    action = BankAction::ExportTxt;
                }
                if ui.button("Export .csv").clicked() {
                    action = BankAction::ExportCsv;
                }
                if ui.button("Save Bank JSON").clicked() {
                    action = BankAction::SaveJson;
                }
                if ui.button("Load Bank JSON").clicked() {
                    action = BankAction::LoadJson;
                }
            });

            ui.add_space(8.0);

            let q_lower = state.search.trim().to_lowercase();
            let mut indices: Vec<usize> = (0..queue.seed_bank.len())
                .filter(|&i| {
                    if q_lower.is_empty() {
                        return true;
                    }
                    let e = &queue.seed_bank[i];
                    e.seed.to_string().contains(&q_lower)
                        || e.biome_name.to_lowercase().contains(&q_lower)
                        || e.preset_tag.to_lowercase().contains(&q_lower)
                        || e.notes.to_lowercase().contains(&q_lower)
                })
                .collect();

            if state.sort_by_hits {
                indices.sort_by(|&a, &b| {
                    queue.seed_bank[b]
                        .positive_count
                        .cmp(&queue.seed_bank[a].positive_count)
                });
            }

            if indices.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No seeds in the bank yet.")
                            .size(13.0)
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new("Lock promising seeds on Screen 2 (Wall) or click 'Add to Bank' on Screen 1 (Matrix).")
                            .size(11.0)
                            .color(TEXT_DIM),
                    );
                });
                return;
            }

            ScrollArea::vertical()
                .id_salt("seed_bank_list")
                .show(ui, |ui| {
                    for idx in indices {
                        let e = &queue.seed_bank[idx];
                        let selected = state.selected_seed == Some(e.seed);
                        let frame_stroke = if selected {
                            Stroke::new(1.5, EMERALD)
                        } else {
                            Stroke::new(1.0, BORDER_SUBTLE)
                        };
                        let bg = if selected {
                            Color32::from_rgb(14, 34, 22)
                        } else {
                            BG_STONE
                        };

                        let resp = egui::Frame::NONE
                            .fill(bg)
                            .stroke(frame_stroke)
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("{}", e.seed))
                                                    .font(FontId::monospace(13.5))
                                                    .strong()
                                                    .color(if selected { EMERALD_BRIGHT } else { TEXT_PRIMARY }),
                                            );
                                            ui.label(
                                                RichText::new(format!("{} hits", e.positive_count))
                                                    .size(10.5)
                                                    .color(EMERALD),
                                            );
                                            if !e.preset_tag.is_empty() {
                                                ui.label(
                                                    RichText::new(format!("[{}]", e.preset_tag))
                                                        .size(10.0)
                                                        .color(GOLD_LOCK),
                                                );
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · ({}, {}, {})",
                                                    e.biome_name, e.spawn_xyz[0], e.spawn_xyz[1], e.spawn_xyz[2]
                                                ))
                                                .size(10.5)
                                                .color(CYAN_BIOME),
                                            );
                                            if !e.key_distances.is_empty() {
                                                ui.label(
                                                    RichText::new(format!("· {}", e.key_distances))
                                                        .size(10.5)
                                                        .color(TEXT_MUTED),
                                                );
                                            }
                                        });
                                        ui.add_space(2.0);
                                        theme::draw_feature_mini_strip(ui, e.feature_bits, 10.0, 2.0);
                                        if !e.notes.is_empty() {
                                            ui.label(
                                                RichText::new(&e.notes).size(10.0).color(TEXT_MUTED),
                                            );
                                        }
                                    });

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if theme::cold_play_button(
                                            ui,
                                            "PLAY",
                                            Vec2::new(66.0, 32.0),
                                        )
                                        .clicked()
                                        {
                                            action = BankAction::ColdPlay(e.seed);
                                        }
                                        if ui.button("Copy").clicked() {
                                            action = BankAction::CopySeed(e.seed);
                                        }
                                        // Thumbnail pair if already rendered
                                        if let Some(tex) = preview_cache.get(e.seed) {
                                            ui.image((tex.back.id(), Vec2::new(64.0, 36.0)));
                                            ui.image((tex.front.id(), Vec2::new(64.0, 36.0)));
                                        }
                                    });
                                });
                            })
                            .response;

                        if resp.interact(egui::Sense::click()).clicked() {
                            state.selected_seed = Some(e.seed);
                        }
                        if selected {
                            let _ = BORDER_STRONG;
                        }
                        ui.add_space(4.0);
                    }
                });
        });

    action
}

fn entry_to_summary(e: &BankEntry) -> SeedSummary {
    SeedSummary {
        seed: e.seed,
        preset_tag: e.preset_tag.clone(),
        biome_name: e.biome_name.clone(),
        spawn_xyz: e.spawn_xyz,
        feature_bits: e.feature_bits,
        positive_count: e.positive_count,
        key_distances: e.key_distances.clone(),
    }
}
