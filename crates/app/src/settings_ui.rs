//! Screen 4 — Full Minecraft / SeedQueue-themed Settings (all 9 categories + 14 keybinds).

use crate::theme::{
    BG_BLACK, BG_CHARCOAL, BG_STONE, BORDER_STRONG, BORDER_SUBTLE, CYAN_BIOME, EMERALD,
    EMERALD_BRIGHT, EMERALD_DARK, GOLD_LOCK, RED_DARK, RED_EXCLUDE, TEXT_DIM, TEXT_MUTED,
    TEXT_PRIMARY,
};
use crate::wall::key_to_name;
use egui::{Color32, CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Ui, Vec2};
use scanner::{AppSettings, DualViewLayout, LightingMode, MainFillOrder, SimulatedWindowSize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCategory {
    Queue,
    Wall,
    PerformanceMcsr,
    PieChartFilters,
    Keybinds,
    ThreadingRam,
    LaunchPaths,
    MiscAudio,
    ExperimentalDebug,
}

impl SettingsCategory {
    pub const ALL: &'static [Self] = &[
        Self::Queue,
        Self::Wall,
        Self::PerformanceMcsr,
        Self::PieChartFilters,
        Self::Keybinds,
        Self::ThreadingRam,
        Self::LaunchPaths,
        Self::MiscAudio,
        Self::ExperimentalDebug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Queue => "Queue",
            Self::Wall => "Wall Screen",
            Self::PerformanceMcsr => "Performance & MCSR",
            Self::PieChartFilters => "Pie Chart & Filters",
            Self::Keybinds => "Keybinds (14)",
            Self::ThreadingRam => "Threading & RAM",
            Self::LaunchPaths => "Launch & Paths",
            Self::MiscAudio => "Misc & Audio",
            Self::ExperimentalDebug => "Experimental & Debug",
        }
    }

    pub fn is_advanced(self) -> bool {
        matches!(self, Self::ThreadingRam | Self::ExperimentalDebug)
    }
}

pub enum SettingsAction {
    None,
    SaveSettings,
    ResetDefaults,
    ApplyToScanner,
}

pub struct SettingsViewState {
    pub category: SettingsCategory,
    pub rebinding_id: Option<&'static str>,
    pub pending_advanced_confirm: bool,
}

impl Default for SettingsViewState {
    fn default() -> Self {
        Self {
            category: SettingsCategory::Queue,
            rebinding_id: None,
            pending_advanced_confirm: false,
        }
    }
}

pub fn show_settings(
    ui: &mut Ui,
    settings: &mut AppSettings,
    state: &mut SettingsViewState,
) -> SettingsAction {
    let mut action = SettingsAction::None;

    // Left Category Sidebar
    egui::Panel::left("settings_sidebar")
        .resizable(false)
        .exact_size(205.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_CHARCOAL)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            ui.label(RichText::new("SETTINGS").size(10.0).strong().color(TEXT_MUTED));
            ui.add_space(4.0);

            for &cat in SettingsCategory::ALL {
                let locked = cat.is_advanced() && !settings.advanced.show_advanced_settings;
                let active = state.category == cat;
                let label = if locked {
                    format!("{} [ADV]", cat.label())
                } else {
                    cat.label().to_string()
                };
                let fill = if active { EMERALD_DARK } else { BG_STONE };
                let stroke = if active {
                    Stroke::new(1.0, EMERALD)
                } else {
                    Stroke::new(1.0, BORDER_SUBTLE)
                };
                let fg = if active {
                    EMERALD_BRIGHT
                } else if locked {
                    TEXT_DIM
                } else {
                    TEXT_PRIMARY
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).size(11.5).color(fg))
                            .fill(fill)
                            .stroke(stroke)
                            .min_size(Vec2::new(ui.available_width(), 28.0)),
                    )
                    .clicked()
                {
                    state.category = cat;
                    state.rebinding_id = None;
                }
            }

            ui.add_space(10.0);
            ui.separator();

            // Advanced Settings Gate
            let adv_label = if settings.advanced.show_advanced_settings {
                "Advanced: ON"
            } else {
                "Show Advanced…"
            };
            if ui
                .button(
                    RichText::new(adv_label)
                        .size(11.0)
                        .color(if settings.advanced.show_advanced_settings {
                            GOLD_LOCK
                        } else {
                            TEXT_MUTED
                        }),
                )
                .clicked()
            {
                if settings.advanced.show_advanced_settings {
                    settings.advanced.show_advanced_settings = false;
                } else {
                    state.pending_advanced_confirm = true;
                }
            }

            ui.add_space(10.0);
            ui.separator();

            ui.label(RichText::new("QUICK PROFILES").size(9.5).strong().color(TEXT_MUTED));
            if ui
                .add(egui::Button::new("ZRSG Fast").min_size(Vec2::new(ui.available_width(), 24.0)))
                .clicked()
            {
                settings.apply_zrsg_fast_preset();
                action = SettingsAction::ApplyToScanner;
            }
            if ui
                .add(
                    egui::Button::new("2RD PieChart")
                        .min_size(Vec2::new(ui.available_width(), 24.0)),
                )
                .clicked()
            {
                settings.apply_2rd_piechart_preset();
                action = SettingsAction::ApplyToScanner;
            }
            if ui
                .add(
                    egui::Button::new("Chunkmap 90×90")
                        .min_size(Vec2::new(ui.available_width(), 24.0)),
                )
                .clicked()
            {
                settings.apply_chunkmap_mode_preset();
                action = SettingsAction::ApplyToScanner;
            }
        });

    // Main Settings Content
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_BLACK)
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ui, |ui| {
            // Top Action Bar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(state.category.label())
                        .size(16.0)
                        .strong()
                        .color(EMERALD_BRIGHT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Save Settings")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(4, 24, 12)),
                            )
                            .fill(EMERALD_BRIGHT),
                        )
                        .clicked()
                    {
                        settings.clamp_all();
                        action = SettingsAction::SaveSettings;
                    }
                    if ui
                        .button(RichText::new("Apply to Scanner").size(11.5).color(CYAN_BIOME))
                        .clicked()
                    {
                        settings.clamp_all();
                        action = SettingsAction::ApplyToScanner;
                    }
                    if ui
                        .button(RichText::new("Reset Defaults").size(11.5).color(RED_EXCLUDE))
                        .clicked()
                    {
                        action = SettingsAction::ResetDefaults;
                    }
                });
            });

            // Advanced Settings confirmation prompt
            if state.pending_advanced_confirm {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgb(38, 28, 8))
                    .stroke(Stroke::new(1.0, GOLD_LOCK))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(
                                    "Unlock Advanced Settings (Threading, Experimental, Debug)?",
                                )
                                .color(GOLD_LOCK),
                            );
                            if ui.button("Confirm Unlock").clicked() {
                                settings.advanced.show_advanced_settings = true;
                                state.pending_advanced_confirm = false;
                            }
                            if ui.button("Cancel").clicked() {
                                state.pending_advanced_confirm = false;
                            }
                        });
                    });
            }

            ui.add_space(8.0);
            ui.separator();

            ScrollArea::vertical()
                .id_salt("settings_body_scroll")
                .show(ui, |ui| {
                    match state.category {
                        SettingsCategory::Queue => show_queue(ui, settings),
                        SettingsCategory::Wall => show_wall_settings(ui, settings),
                        SettingsCategory::PerformanceMcsr => show_performance(ui, settings),
                        SettingsCategory::PieChartFilters => show_piechart_settings(ui, settings),
                        SettingsCategory::Keybinds => show_keybinds(ui, settings, state),
                        SettingsCategory::ThreadingRam => show_threading_ram(ui, settings),
                        SettingsCategory::LaunchPaths => show_launch_paths(ui, settings),
                        SettingsCategory::MiscAudio => show_misc_audio(ui, settings),
                        SettingsCategory::ExperimentalDebug => {
                            show_experimental_debug(ui, settings)
                        }
                    }
                });
        });

    action
}

fn section_box(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(BG_CHARCOAL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(11.0).strong().color(GOLD_LOCK));
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(8.0);
}

fn show_queue(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "SEEDQUEUE CAPACITY & GENERATION", |ui| {
        ui.add(egui::Slider::new(&mut s.queue.max_capacity, 0..=30).text("Max Queued Seeds (0 = Auto)"));
        ui.add(egui::Slider::new(&mut s.queue.max_concurrently, 0..=30).text("Max Generating (Off-Wall)"));
        ui.add(egui::Slider::new(&mut s.queue.max_concurrently_on_wall, 1..=30).text("Max Generating (On-Wall)"));
        ui.add(egui::Slider::new(&mut s.queue.max_world_generation_percentage, 0..=100).suffix("%").text("Max World Gen %"));
        ui.checkbox(&mut s.queue.resume_on_filled_queue, "Resume On Filled Queue");
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "SeedQueue JVM parity formula recommends ≥ {} MiB RAM (Rust PieQueue uses ~386 MB — ~12× less than typical JVM SeedQueue 4,808 MiB!).",
                s.queue.recommended_min_ram_mb()
            ))
            .size(10.5)
            .color(TEXT_MUTED),
        );
    });

    section_box(ui, "SCANNER LOOP", |ui| {
        ui.checkbox(&mut s.sequential_scan, "Sequential Seed Scan (otherwise randomized SplitMix64)");
        ui.horizontal(|ui| {
            ui.label("Start Seed:");
            ui.add(egui::DragValue::new(&mut s.start_seed));
        });
        ui.add(egui::Slider::new(&mut s.max_matrix_rows, 100..=250_000).logarithmic(true).text("Max Matrix Rows"));
        ui.checkbox(&mut s.auto_scroll_matrix, "Auto-Scroll Matrix to Latest");
    });
}

fn show_wall_settings(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "DUAL PREVIEW WALL LAYOUT", |ui| {
        ui.checkbox(&mut s.wall.use_wall, "Use Wall Screen");
        ui.add(egui::Slider::new(&mut s.wall.rows, 1..=10).text("Wall Rows"));
        ui.add(egui::Slider::new(&mut s.wall.columns, 1..=10).text("Wall Columns"));
        ui.add(egui::Slider::new(&mut s.wall.reset_cooldown_ms, 0..=1000).suffix(" ms").text("Reset Cooldown"));
        ui.checkbox(&mut s.wall.show_pause_menu, "Show Pause Menu Overlay (No F3 style)");
        ui.checkbox(&mut s.wall.wait_for_preview_setup, "Wait for Preview Setup");
        ui.checkbox(&mut s.wall.bypass_wall, "Bypass Wall Screen (jump to locked ready)");
        ui.checkbox(&mut s.wall.smart_switch, "Smart Switch (fallback to next locked ready)");
        ui.checkbox(&mut s.wall.replace_locked_instances, "Replace Locked Positions on Main Wall");

        ui.horizontal(|ui| {
            ui.label("Dual View Layout:");
            for &layout in DualViewLayout::ALL {
                ui.selectable_value(&mut s.wall.dual_view_layout, layout, layout.label());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Main Fill Order:");
            for &order in MainFillOrder::ALL {
                ui.selectable_value(&mut s.wall.main_fill_order, order, order.label());
            }
        });
    });

    section_box(ui, "SIMULATED WINDOW & STRETCHED ASPECT", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, preset) in [
                ("Native", SimulatedWindowSize::NATIVE),
                ("16:9 (1600×900)", SimulatedWindowSize::RES_16_9),
                ("16:10 (1680×1050)", SimulatedWindowSize::RES_16_10),
                ("4:3 (1280×960)", SimulatedWindowSize::RES_4_3),
                ("Tall (384×16384)", SimulatedWindowSize::TALL),
                ("Chunkmap (90×90)", SimulatedWindowSize::CHUNKMAP),
            ] {
                if ui.button(label).clicked() {
                    s.apply_aspect_preset(preset);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Width:");
            ui.add(egui::DragValue::new(&mut s.wall.simulated_window_size.width).range(0..=16384));
            ui.label("Height:");
            ui.add(egui::DragValue::new(&mut s.wall.simulated_window_size.height).range(0..=16384));
        });
        ui.add(egui::Slider::new(&mut s.fov_deg, 30.0..=140.0).suffix("°").text("FOV (110° = Quake Pro)"));
        ui.add(egui::Slider::new(&mut s.stretched_aspect, 0.5..=2.5).text("Stretched Aspect Ratio"));
    });
}

fn show_performance(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "WALL & PREVIEW PERFORMANCE", |ui| {
        ui.add(egui::Slider::new(&mut s.performance.wall_fps, 1..=255).text("Wall FPS (255 = Unlimited)"));
        ui.add(egui::Slider::new(&mut s.performance.preview_fps, 1..=255).text("Preview FPS (255 = Unlimited)"));
        ui.add(egui::Slider::new(&mut s.performance.preparing_previews, -1..=30).text("Preparing Previews (-1 = Auto)"));
        ui.checkbox(&mut s.performance.freeze_locked_previews, "Freeze Locked Previews");
        ui.checkbox(&mut s.performance.reduce_level_list, "Reduce Saved World List");
        ui.horizontal(|ui| {
            ui.label("Lighting Mode:");
            for &m in LightingMode::ALL {
                ui.selectable_value(&mut s.performance.lighting_mode, m, m.label());
            }
        });
    });

    section_box(ui, "MCSR 1.16.1 OPTIMIZATION EMULATIONS", |ui| {
        ui.columns(2, |cols| {
            cols[0].checkbox(&mut s.skip_strongholds, "Skip Strongholds (LazyStronghold)");
            cols[0].checkbox(&mut s.skip_decorations, "Skip Extra Decorations");
            cols[0].checkbox(&mut s.performance.lazy_stronghold, "LazyStronghold");
            cols[0].checkbox(&mut s.performance.fast_reset, "FastReset (zero-disk discard)");
            cols[0].checkbox(&mut s.performance.lazy_dfu, "LazyDFU (lazy LUT init)");
            cols[0].checkbox(&mut s.performance.lithium_math, "Lithium (pure math fast-path)");
            cols[1].checkbox(&mut s.performance.sodium_meshing, "Sodium (culled meshing)");
            cols[1].checkbox(&mut s.performance.ferrite_compact, "FerriteCore (bitpacked rows)");
            cols[1].checkbox(&mut s.performance.world_preview_stream, "WorldPreview streaming");
            cols[1].checkbox(&mut s.performance.standard_settings, "StandardSettings auto-apply");
            cols[1].checkbox(&mut s.performance.atum_auto_scan, "Atum continuous auto-scan");
            cols[1].checkbox(&mut s.performance.entity_culling, "EntityCulling");
            cols[1].checkbox(&mut s.performance.speedrun_igt_timers, "SpeedRunIGT timers");
        });
    });
}

fn show_piechart_settings(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "PER-CHECK RENDER DISTANCES (CHUNKS)", |ui| {
        ui.add(egui::Slider::new(&mut s.rd_furnace, 1..=32).text("rd_furnace (tick BE furnace/BS)"));
        ui.add(egui::Slider::new(&mut s.rd_campfire, 1..=32).text("rd_campfire (taiga/village)"));
        ui.add(egui::Slider::new(&mut s.rd_monument, 1..=32).text("rd_monument (Ocean Monument / EG)"));
        ui.add(egui::Slider::new(&mut s.rd_particles, 1..=16).text("rd_particles (lava / crying obsidian)"));
        ui.add(egui::Slider::new(&mut s.rd_entities, 1..=32).text("rd_entities (chests / BT / shipwreck)"));
    });

    section_box(ui, "PIE CHART PROFILER THRESHOLDS", |ui| {
        ui.add(egui::Slider::new(&mut s.particle_radius, 1..=64).suffix(" blocks").text("Particle Radius (animateTick)"));
        ui.add(egui::Slider::new(&mut s.entity_spike_threshold, 0.0..=100.0).suffix("%").text("Entity Spike Threshold"));
        ui.add(egui::Slider::new(&mut s.fov_deg, 30.0..=140.0).suffix("°").text("FOV (110° Quake Pro)"));
        ui.add(egui::Slider::new(&mut s.stretched_aspect, 0.5..=2.5).text("Stretched Aspect Ratio"));
        ui.label(
            RichText::new("Nether mode: Vanilla / Unfiltered (ZSG / ZRSG standard).")
                .size(10.5)
                .color(CYAN_BIOME),
        );
    });
}

fn show_keybinds(ui: &mut Ui, s: &mut AppSettings, state: &mut SettingsViewState) {
    // Capture next key when rebinding
    if let Some(target_id) = state.rebinding_id {
        let captured = ui.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            })
        });
        if let Some(key) = captured {
            if key == egui::Key::Escape {
                state.rebinding_id = None;
            } else {
                let name = key_to_name(key);
                for (id, _, b) in s.wall.keybinds.all_bindings_mut() {
                    if id == target_id {
                        b.primary = Some(name.clone());
                        break;
                    }
                }
                state.rebinding_id = None;
            }
        }
    }

    let conflicts = s.wall.keybinds.find_conflicts();
    if !conflicts.is_empty() {
        egui::Frame::NONE
            .fill(RED_DARK)
            .stroke(Stroke::new(1.0, RED_EXCLUDE))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("⚠ {} Keybind Conflict(s) Detected!", conflicts.len()))
                        .strong()
                        .color(RED_EXCLUDE),
                );
                for (a, b, key) in &conflicts {
                    ui.label(
                        RichText::new(format!("• [{key}] bound to both '{a}' and '{b}'"))
                            .size(11.0)
                            .color(TEXT_PRIMARY),
                    );
                }
            });
        ui.add_space(6.0);
    }

    section_box(ui, "SEEDQUEUE WALL KEYBINDINGS (CLICK TO REBIND, ESC CANCELS)", |ui| {
        if ui.button("Reset All 14 Keybinds to Defaults").clicked() {
            s.wall.keybinds.reset_to_defaults();
            state.rebinding_id = None;
        }
        ui.add_space(6.0);

        let conflicting_ids: Vec<&'static str> = conflicts
            .iter()
            .flat_map(|(a, b, _)| [*a, *b])
            .collect();

        for (id, label, binding) in s.wall.keybinds.all_bindings_mut() {
            let is_rebinding = state.rebinding_id == Some(id);
            let has_conflict = conflicting_ids.contains(&id);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(190.0, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(label)
                                .size(11.5)
                                .color(if has_conflict { RED_EXCLUDE } else { TEXT_PRIMARY }),
                        );
                    },
                );

                let btn_txt = if is_rebinding {
                    "Press a key… (Esc cancel)".to_string()
                } else {
                    binding.display_string()
                };
                let fill = if is_rebinding {
                    EMERALD_DARK
                } else if has_conflict {
                    RED_DARK
                } else {
                    BG_STONE
                };
                let stroke = if is_rebinding {
                    Stroke::new(1.5, EMERALD_BRIGHT)
                } else if has_conflict {
                    Stroke::new(1.0, RED_EXCLUDE)
                } else {
                    Stroke::new(1.0, BORDER_STRONG)
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(btn_txt).monospace().size(11.0))
                            .fill(fill)
                            .stroke(stroke)
                            .min_size(Vec2::new(165.0, 22.0)),
                    )
                    .clicked()
                {
                    state.rebinding_id = if is_rebinding { None } else { Some(id) };
                }

                if ui.small_button("Clear").clicked() {
                    binding.primary = None;
                }
                if has_conflict {
                    ui.label(RichText::new("CONFLICT").size(9.5).strong().color(RED_EXCLUDE));
                }
            });
        }
    });
}

fn show_threading_ram(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "MEMORY & THREADING BUDGET", |ui| {
        ui.add(egui::Slider::new(&mut s.ram_cap_mb, 128..=32768).logarithmic(true).suffix(" MB").text("RAM Cap (evicts oldest unlocked rows)"));
        ui.add(egui::Slider::new(&mut s.threads, 0..=64).text("Scanner Threads (0 = Auto)"));
        ui.checkbox(&mut s.troubleshooting.check_min_memory, "Check Min Memory (SeedQueue parity warning)");
        ui.checkbox(&mut s.prefer_dx12, "Prefer DX12 Backend (Recommended on Windows ARM64 / Snapdragon X Plus!)");
    });

    if !s.advanced.show_advanced_settings {
        ui.label(
            RichText::new("Enable 'Show Advanced…' in the sidebar to tune per-pool thread priorities.")
                .color(GOLD_LOCK),
        );
        return;
    }

    section_box(ui, "ADVANCED SEEDQUEUE THREAD POOLS", |ui| {
        ui.add(egui::Slider::new(&mut s.threading.seed_queue_thread_priority, 1..=5).text("SeedQueue Coordinator Priority"));
        ui.add(egui::Slider::new(&mut s.threading.server_thread_priority, 1..=5).text("Worldgen Server Priority"));
        ui.add(egui::Slider::new(&mut s.threading.background_executor_threads, 0..=32).text("Background Worker Threads (0=Auto)"));
        ui.add(egui::Slider::new(&mut s.threading.background_executor_thread_priority, 1..=5).text("Background Worker Priority"));
        ui.add(egui::Slider::new(&mut s.threading.wall_executor_threads, 0..=32).text("Wall Worker Threads (0=Auto)"));
        ui.add(egui::Slider::new(&mut s.threading.wall_executor_thread_priority, 1..=5).text("Wall Worker Priority"));
        ui.add(egui::Slider::new(&mut s.threading.chunk_update_threads, 0..=8).text("Chunk Update Threads (0=Auto)"));
        ui.add(egui::Slider::new(&mut s.threading.chunk_update_thread_priority, 1..=5).text("Chunk Update Priority"));
    });
}

fn show_launch_paths(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "MINECRAFT 1.16.1 ASSET & LAUNCHER PATHS", |ui| {
        ui.label(RichText::new("minecraft-1.16.1-client-obf.jar (read-only textures & fonts):").size(11.0).color(TEXT_MUTED));
        ui.add(
            egui::TextEdit::singleline(&mut s.minecraft_jar_path)
                .desired_width(f32::INFINITY)
                .font(FontId::monospace(11.0)),
        );
        let jar_ok = std::path::Path::new(&s.minecraft_jar_path).exists();
        ui.label(
            RichText::new(if jar_ok {
                "Status: JAR found — real 1.16.1 block textures active!"
            } else {
                "Status: JAR missing — solid-color fallback active."
            })
            .size(10.5)
            .color(if jar_ok { EMERALD } else { GOLD_LOCK }),
        );

        ui.add_space(8.0);
        ui.label(RichText::new("Portable Java Executable (optional, only for vanilla JVM comparison):").size(11.0).color(TEXT_MUTED));
        ui.add(
            egui::TextEdit::singleline(&mut s.java_exe_path)
                .desired_width(f32::INFINITY)
                .font(FontId::monospace(11.0)),
        );
        ui.add_space(6.0);
        ui.checkbox(&mut s.prefer_dx12, "Prefer DirectX 12 (Windows ARM64 Snapdragon X Plus recommended)");
        ui.label(
            RichText::new("Cold Play launches native Rust piequeue-client.exe directly (zero JVM startup).")
                .size(10.5)
                .color(CYAN_BIOME),
        );
    });
}

fn show_misc_audio(ui: &mut Ui, s: &mut AppSettings) {
    section_box(ui, "AUDIO, BENCHMARK & STORAGE", |ui| {
        ui.add(egui::Slider::new(&mut s.wall.sound_volume, 0..=100).suffix("%").text("SeedQueue Sound Volume"));
        ui.horizontal(|ui| {
            ui.label("Benchmark Reset Goal:");
            ui.add(egui::DragValue::new(&mut s.misc.benchmark_resets).range(1..=1_000_000));
        });
        ui.label(RichText::new("Settings JSON Path:").size(11.0).color(TEXT_MUTED));
        ui.add(egui::TextEdit::singleline(&mut s.misc.settings_path).desired_width(f32::INFINITY));
        ui.label(RichText::new("Seed Bank JSON Path:").size(11.0).color(TEXT_MUTED));
        ui.add(egui::TextEdit::singleline(&mut s.misc.seed_bank_path).desired_width(f32::INFINITY));
    });
}

fn show_experimental_debug(ui: &mut Ui, s: &mut AppSettings) {
    if !s.advanced.show_advanced_settings {
        ui.label(
            RichText::new("Enable 'Show Advanced…' in the sidebar to access Experimental & Debug toggles.")
                .color(GOLD_LOCK),
        );
        return;
    }

    section_box(ui, "EXPERIMENTAL FAST-PATHS", |ui| {
        ui.checkbox(&mut s.experimental.fast_biome_prefilter, "Fast Biome Pre-filter");
        ui.checkbox(&mut s.experimental.aggressive_preview_culling, "Aggressive Preview Culling");
        ui.checkbox(&mut s.experimental.parallel_noise_gen, "Parallel Noise Generation");
        ui.checkbox(&mut s.experimental.simd_noise_path, "SIMD Noise Path (experimental)");
    });

    section_box(ui, "DEBUG OVERLAYS", |ui| {
        ui.checkbox(&mut s.debug.show_debug_menu, "Show Debug Menu (render ms on previews)");
        ui.checkbox(&mut s.debug.use_watchdog, "Enable Watchdog Stall Logger");
        ui.checkbox(&mut s.debug.show_chunk_maps, "Show Chunkmap Overlay");
    });
}
