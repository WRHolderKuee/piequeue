//! PieQueue — Native Rust Minecraft 1.16.1 SeedQueue + F3 Pie Chart Matrix & Preview Wall.
//!
//! Configured with `wgpu::Backends::DX12` preferred (falling back to Vulkan/GL) for
//! rock-solid Windows ARM64 (Snapdragon X Plus) performance.

mod bank;
mod launcher;
mod matrix;
mod mc_ui;
mod settings_ui;
mod theme;
mod wall;

use bank::{BankAction, BankViewState};
use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use matrix::{MatrixAction, MatrixViewState};
use scanner::{
    enforce_ram_cap, AppSettings, FilterPreset, ScanResult, ScannerEngine, SeedFilter,
    SeedQueueState, SeedSummary,
};
use settings_ui::{SettingsAction, SettingsViewState};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{
    BG_BLACK, BG_CHARCOAL, BORDER_SUBTLE, EMERALD, EMERALD_BRIGHT, GOLD_LOCK, RED_DARK,
    RED_EXCLUDE, TEXT_MUTED,
};
use wall::{PreviewCache, WallAction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveTab {
    Matrix,
    Wall,
    Bank,
    Settings,
}

struct PieQueueApp {
    tab: ActiveTab,
    settings: AppSettings,
    filter: SeedFilter,
    scanner: ScannerEngine,
    queue: SeedQueueState,
    rows: Vec<ScanResult>,
    preview_cache: PreviewCache,
    mc_gui: mc_ui::McGuiTextures,
    mod_icons: mc_ui::ModIcons,
    matrix_icons: mc_ui::MatrixIcons,
    jar_ok: bool,
    jar_tex_count: usize,

    matrix_state: MatrixViewState,
    bank_state: BankViewState,
    settings_state: SettingsViewState,

    toast: Option<(String, Instant, bool)>, // (msg, until, is_error)
    last_ram_check: Instant,
    settings_path: std::path::PathBuf,
    bank_path: std::path::PathBuf,
}

impl PieQueueApp {
    fn new(cc: &eframe::CreationContext<'_>, start_tab: ActiveTab, start_preset: Option<usize>) -> Self {
        theme::apply_theme(&cc.egui_ctx);

        let settings_path = launcher::resolve_data_path("settings.json");
        let mut settings = AppSettings::load_or_default(&settings_path);
        settings.clamp_all();

        let bank_path = launcher::resolve_data_path(&settings.misc.seed_bank_path);
        let mut queue = SeedQueueState::new(settings.wall.rows, settings.wall.columns);
        if bank_path.exists() {
            let _ = queue.load_bank_json(&bank_path);
        }

        let mut filter = SeedFilter::from_preset(FilterPreset::AllSeeds);
        if let Some(idx) = start_preset {
            if let Some(&preset) = FilterPreset::ALL.get(idx) {
                filter.apply_preset(preset);
            }
        }

        // Load read-only Minecraft 1.16.1 JAR textures once (fallback if missing).
        let assets = Arc::new(launcher::load_asset_pack(&settings.minecraft_jar_path));
        let jar_ok = assets.loaded_from_jar;
        let jar_tex_count = assets.jar_block_textures;
        let mc_gui = mc_ui::McGuiTextures::load(&cc.egui_ctx, &settings.minecraft_jar_path);
        let mods_dir = Path::new(r"C:\Users\X\AppData\Roaming\PrismLauncher\instances\1.16.1-random_seed\minecraft\mods");
        let mod_icons = mc_ui::ModIcons::load(&cc.egui_ctx, mods_dir);
        let matrix_icons = mc_ui::MatrixIcons::load(&cc.egui_ctx, &settings.minecraft_jar_path);

        let preview_workers = settings.effective_threads().clamp(2, 8);
        let preview_cache = PreviewCache::new(assets, preview_workers);

        let mut scanner = ScannerEngine::new(settings.clone(), filter.clone());

        // Pre-seed a quick initial batch so Screen 1 & Screen 2 look alive immediately on frame 1!
        let mut rows = Vec::with_capacity(28);
        let sample_seeds: [i64; 16] = [
            42, 1337, 2020, 8888, 12345, -4530634556500121041, 777, 99999,
            314159, 654321, -100, 100001, 24680, 55555, 8675309, 271828,
        ];
        for s in sample_seeds {
            let r = scanner.evaluate_specific_seed(s);
            rows.push(r);
        }
        // Populate initial Wall tiles so Screen 2 immediately displays real 1.16.1 Dual Previews!
        for r in rows.iter().take(queue.grid_size()) {
            let sum = SeedSummary::from_report(&r.report, "");
            queue.push_to_wall(sum, true, settings.wall.main_fill_order, 8);
        }

        let mut matrix_state = MatrixViewState::default();
        matrix_state.selected_seed = rows
            .iter()
            .find(|r| !r.report.pie_chart.tick_block_entities.is_empty())
            .or_else(|| rows.iter().find(|r| r.positive_count > 0))
            .or_else(|| rows.first())
            .map(|r| r.seed);

        if settings.performance.atum_auto_scan {
            scanner.start();
        }

        let mut app = Self {
            tab: start_tab,
            settings,
            filter,
            scanner,
            queue,
            rows,
            preview_cache,
            mc_gui,
            mod_icons,
            matrix_icons,
            jar_ok,
            jar_tex_count,
            matrix_state,
            bank_state: BankViewState::default(),
            settings_state: SettingsViewState::default(),
            toast: None,
            last_ram_check: Instant::now(),
            settings_path,
            bank_path,
        };
        app.set_toast(
            if jar_ok {
                format!("Ready · Loaded {jar_tex_count} real MC 1.16.1 block textures from JAR")
            } else {
                "Ready · JAR not found (using solid-color fallback textures)".to_string()
            },
            false,
        );
        app
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(4), is_error));
    }

    fn cold_play(&mut self, seed: i64, ctx: &egui::Context) {
        ctx.copy_text(seed.to_string());
        match launcher::cold_launch_client(seed, &self.settings) {
            Ok(msg) => self.set_toast(msg, false),
            Err(err) => self.set_toast(err, true),
        }
    }

    fn push_seed_to_wall(&mut self, summary: SeedSummary) {
        let seed = summary.seed;
        self.queue.push_to_wall(
            summary,
            true,
            self.settings.wall.main_fill_order,
            self.settings.effective_preparing_previews().max(4),
        );
        self.set_toast(format!("Queued seed {seed} to Preview Wall"), false);
    }

    fn add_seed_to_bank(&mut self, summary: SeedSummary) {
        let seed = summary.seed;
        if self.queue.move_to_bank(&summary, "") {
            let _ = self.queue.save_bank_json(&self.bank_path);
            self.bank_state.selected_seed = Some(seed);
            self.set_toast(format!("Saved seed {seed} to Seed Bank"), false);
        } else {
            self.set_toast(format!("Seed {seed} is already in Seed Bank"), false);
        }
    }

    fn fill_wall_from_matrix(&mut self) {
        let max_prep = self.settings.effective_preparing_previews().max(4);
        let mut added = 0usize;
        // Prefer highest positive hit rows first!
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        order.sort_by(|&a, &b| self.rows[b].positive_count.cmp(&self.rows[a].positive_count));
        for idx in order {
            if self.queue.main.iter().flatten().count() >= self.queue.grid_size()
                && self.queue.preparing.len() >= max_prep
            {
                break;
            }
            let r = &self.rows[idx];
            if !self.queue.has_seed(r.seed) {
                let sum = SeedSummary::from_report(&r.report, "");
                self.queue
                    .push_to_wall(sum, true, self.settings.wall.main_fill_order, max_prep);
                added += 1;
            }
        }
        self.set_toast(format!("Queued {added} top matrix seeds to Wall"), false);
    }

    fn drain_scanner_and_enforce_ram(&mut self) {
        let incoming = self.scanner.drain_results(512);
        if !incoming.is_empty() {
            self.rows.extend(incoming);
        }

        if self.last_ram_check.elapsed() >= Duration::from_secs(1) {
            self.last_ram_check = Instant::now();
            let tel = self.scanner.telemetry();
            let locked_set: HashSet<i64> = self
                .queue
                .locked
                .iter()
                .map(|s| s.seed)
                .chain(self.queue.seed_bank.iter().map(|b| b.seed))
                .collect();
            let evicted = enforce_ram_cap(
                &mut self.rows,
                self.settings.ram_cap_mb,
                self.settings.max_matrix_rows,
                1600,
                tel.ram_mb,
                |r| locked_set.contains(&r.seed),
            );
            if evicted > 0 {
                self.scanner.record_evicted(evicted);
            }

            let mut keep_tex: HashSet<i64> = locked_set;
            for s in self.queue.main.iter().flatten() {
                keep_tex.insert(s.seed);
            }
            for s in &self.queue.preparing {
                keep_tex.insert(s.seed);
            }
            self.preview_cache.retain_seeds(&keep_tex);
        }
    }

    fn show_top_bar(&mut self, ui: &mut egui::Ui) {
        let tel = self.scanner.telemetry();
        egui::Panel::top("top_nav_bar")
            .exact_size(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_CHARCOAL)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Brand mark
                    ui.label(
                        RichText::new("PIEQUEUE")
                            .size(13.5)
                            .monospace()
                            .strong()
                            .color(EMERALD_BRIGHT),
                    );
                    ui.label(RichText::new("1.16.1").size(10.0).color(TEXT_MUTED));
                    ui.separator();

                    // 4 Screen Tabs
                    for (tab, label) in [
                        (ActiveTab::Matrix, "1 MATRIX"),
                        (ActiveTab::Wall, "2 PREVIEW WALL"),
                        (ActiveTab::Bank, "3 SEED BANK"),
                        (ActiveTab::Settings, "4 OPTIONS"),
                    ] {
                        if theme::tab_button(ui, label, self.tab == tab).clicked() {
                            self.tab = tab;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        // JAR status badge
                        let (jar_txt, jar_col) = if self.jar_ok {
                            (format!("JAR: OK ({})", self.jar_tex_count), EMERALD)
                        } else {
                            ("JAR: Missing (Fallback)".to_string(), GOLD_LOCK)
                        };
                        theme::status_pill(ui, "", &jar_txt, jar_col);

                        // Reset button
                        if ui.button(RichText::new("Reset").size(11.0)).clicked() {
                            self.scanner.reset();
                            self.rows.clear();
                            self.matrix_state.selected_seed = None;
                            self.set_toast("Scanner counters & rows reset", false);
                        }

                        // Start / Pause button
                        let running = tel.is_running && !tel.is_paused;
                        let sp_label = if running { "Pause" } else { "Start" };
                        let sp_color = if running { GOLD_LOCK } else { EMERALD_BRIGHT };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(sp_label).size(11.0).strong().color(sp_color),
                                )
                                .corner_radius(CornerRadius::same(2)),
                            )
                            .clicked()
                        {
                            if !self.scanner.is_running() {
                                self.scanner.start();
                            } else {
                                self.scanner.toggle_pause();
                            }
                        }

                        // Live telemetry pills
                        let ram_col = if tel.ram_mb > tel.ram_cap_mb as f64 * 0.85 {
                            RED_EXCLUDE
                        } else {
                            Color32::from_rgb(200, 210, 220)
                        };
                        theme::status_pill(
                            ui,
                            "RAM",
                            &format!("{:.0}/{} MB", tel.ram_mb, tel.ram_cap_mb),
                            ram_col,
                        );
                        theme::status_pill(
                            ui,
                            "MATCH",
                            &format!("{}", tel.seeds_matched),
                            EMERALD_BRIGHT,
                        );
                        theme::status_pill(
                            ui,
                            "SCAN",
                            &format!("{}", tel.seeds_scanned),
                            Color32::from_rgb(220, 224, 230),
                        );
                        theme::status_pill(
                            ui,
                            "SPS",
                            &format!("{:.0}/s", tel.seeds_per_sec),
                            EMERALD,
                        );
                    });
                });
            });
    }

    fn show_toast(&mut self, ui: &mut egui::Ui) {
        let Some((msg, until, is_err)) = self.toast.clone() else {
            return;
        };
        if Instant::now() >= until {
            self.toast = None;
            return;
        }
        egui::Panel::bottom("toast_bar")
            .exact_size(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(if is_err { RED_DARK } else { Color32::from_rgb(10, 32, 18) })
                    .stroke(Stroke::new(1.0, if is_err { RED_EXCLUDE } else { EMERALD }))
                    .inner_margin(Margin::symmetric(12, 3)),
            )
            .show(ui, |ui| {
                ui.label(
                    RichText::new(msg)
                        .size(11.0)
                        .color(if is_err { RED_EXCLUDE } else { EMERALD_BRIGHT }),
                );
            });
    }
}

impl eframe::App for PieQueueApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Drain background scanner + preview renderer outputs without blocking
        self.drain_scanner_and_enforce_ram();
        self.preview_cache.poll(&ctx);

        // Global non-text-input shortcuts (1-4 switch tabs, Space pauses on Matrix)
        if !ctx.egui_wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(egui::Key::Num1) {
                    self.tab = ActiveTab::Matrix;
                } else if i.key_pressed(egui::Key::Num2) {
                    self.tab = ActiveTab::Wall;
                } else if i.key_pressed(egui::Key::Num3) {
                    self.tab = ActiveTab::Bank;
                } else if i.key_pressed(egui::Key::Num4) {
                    self.tab = ActiveTab::Settings;
                } else if i.key_pressed(egui::Key::Space) && self.tab == ActiveTab::Matrix {
                    if self.scanner.is_running() {
                        self.scanner.toggle_pause();
                    } else {
                        self.scanner.start();
                    }
                }
            });
        }

        self.show_top_bar(ui);
        self.show_toast(ui);

        match self.tab {
            ActiveTab::Matrix => {
                let locked_or_banked = |seed: i64| self.queue.is_seed_locked_or_banked(seed);
                let is_previewed = |seed: i64| self.preview_cache.has_seed(seed);
                let action = matrix::show_matrix(
                    ui,
                    &self.matrix_icons,
                    &self.rows,
                    &mut self.filter,
                    &mut self.settings,
                    &mut self.matrix_state,
                    locked_or_banked,
                    is_previewed,
                );
                match action {
                    MatrixAction::None => {}
                    MatrixAction::SendToWall(sum) => {
                        self.push_seed_to_wall(sum);
                        self.tab = ActiveTab::Wall;
                    }
                    MatrixAction::QueueTopN(n) => {
                        let mut order: Vec<usize> = (0..self.rows.len()).collect();
                        order.sort_by(|&a, &b| {
                            self.rows[b].positive_count.cmp(&self.rows[a].positive_count)
                        });
                        let mut pushed = 0usize;
                        for idx in order.into_iter().take(n) {
                            let r = &self.rows[idx];
                            let sum = SeedSummary::from_report(&r.report, "");
                            self.queue.push_to_wall(sum, true, self.settings.wall.main_fill_order, n.max(4));
                            pushed += 1;
                        }
                        self.set_toast(format!("Queued top {pushed} seeds to Preview Wall"), false);
                        self.tab = ActiveTab::Wall;
                    }
                    MatrixAction::AddToBank(sum) => self.add_seed_to_bank(sum),
                    MatrixAction::ColdPlay(seed) => self.cold_play(seed, &ctx),
                    MatrixAction::CopySeed(seed) => {
                        ctx.copy_text(seed.to_string());
                        self.set_toast(format!("Copied seed {seed}"), false);
                    }
                    MatrixAction::ScanSpecific(raw) => {
                        if let Some(seed) = launcher::parse_mc_seed(&raw) {
                            let res = self.scanner.evaluate_specific_seed(seed);
                            self.matrix_state.selected_seed = Some(seed);
                            self.rows.push(res);
                            self.set_toast(format!("Scanned specific seed {seed} (from '{raw}')"), false);
                        } else {
                            self.set_toast("Please enter a valid numeric or text seed", true);
                        }
                    }
                    MatrixAction::FilterChanged => {
                        self.scanner
                            .update_config(self.settings.clone(), self.filter.clone());
                    }
                    MatrixAction::ClearRows => {
                        self.rows.clear();
                        self.matrix_state.selected_seed = None;
                    }
                }
            }
            ActiveTab::Wall => {
                let action = wall::show_wall(
                    ui,
                    &mut self.queue,
                    &mut self.settings,
                    &mut self.preview_cache,
                );
                match action {
                    WallAction::None => {}
                    WallAction::ColdPlay(seed) => self.cold_play(seed, &ctx),
                    WallAction::FillFromMatrix => self.fill_wall_from_matrix(),
                    WallAction::AddToBank(sum) => self.add_seed_to_bank(sum),
                    WallAction::QuitWall => self.tab = ActiveTab::Matrix,
                    WallAction::Toast(msg) => self.set_toast(msg, false),
                }
            }
            ActiveTab::Bank => {
                let action = bank::show_bank(
                    ui,
                    &mut self.queue,
                    &self.settings,
                    &mut self.preview_cache,
                    &mut self.bank_state,
                );
                match action {
                    BankAction::None => {}
                    BankAction::ColdPlay(seed) => self.cold_play(seed, &ctx),
                    BankAction::CopySeed(seed) => {
                        ctx.copy_text(seed.to_string());
                        self.set_toast(format!("Copied seed {seed}"), false);
                    }
                    BankAction::SendBackToWall(sum) => {
                        self.push_seed_to_wall(sum);
                        self.tab = ActiveTab::Wall;
                    }
                    BankAction::Remove(seed) => {
                        self.queue.remove_from_bank(seed);
                        let _ = self.queue.save_bank_json(&self.bank_path);
                        self.set_toast(format!("Removed seed {seed} from Seed Bank"), false);
                    }
                    BankAction::ExportTxt => {
                        match self.queue.export_bank_txt("seed_bank_export.txt") {
                            Ok(()) => self.set_toast("Exported seed_bank_export.txt", false),
                            Err(e) => self.set_toast(e, true),
                        }
                    }
                    BankAction::ExportCsv => {
                        match self.queue.export_bank_csv("seed_bank_export.csv") {
                            Ok(()) => self.set_toast("Exported seed_bank_export.csv", false),
                            Err(e) => self.set_toast(e, true),
                        }
                    }
                    BankAction::SaveJson => match self.queue.save_bank_json(&self.bank_path) {
                        Ok(()) => self.set_toast(format!("Saved {}", self.bank_path.display()), false),
                        Err(e) => self.set_toast(e, true),
                    },
                    BankAction::LoadJson => match self.queue.load_bank_json(&self.bank_path) {
                        Ok(n) => self.set_toast(format!("Loaded {n} seeds from {}", self.bank_path.display()), false),
                        Err(e) => self.set_toast(e, true),
                    },
                }
            }
            ActiveTab::Settings => {
                let action = settings_ui::show_settings(
                    ui,
                    &self.mc_gui,
                    &self.mod_icons,
                    &mut self.settings,
                    &mut self.settings_state,
                );
                match action {
                    SettingsAction::None => {}
                    SettingsAction::ImportMcsr(dir) => {
                        match self.settings.import_mcsr_dir(&dir) {
                            Ok(files) => {
                                let _ = self.settings.save(&self.settings_path);
                                self.scanner
                                    .update_config(self.settings.clone(), self.filter.clone());
                                self.set_toast(
                                    format!("Imported MCSR configs: {}", files.join(", ")),
                                    false,
                                );
                            }
                            Err(e) => self.set_toast(e, true),
                        }
                    }
                    SettingsAction::SaveSettings => {
                        self.settings_path = Path::new(&self.settings.misc.settings_path).to_path_buf();
                        self.bank_path = Path::new(&self.settings.misc.seed_bank_path).to_path_buf();
                        match self.settings.save(&self.settings_path) {
                            Ok(()) => {
                                self.scanner
                                    .update_config(self.settings.clone(), self.filter.clone());
                                self.set_toast(
                                    format!("Saved settings to {}", self.settings_path.display()),
                                    false,
                                );
                            }
                            Err(e) => self.set_toast(e, true),
                        }
                    }
                    SettingsAction::ApplyToScanner => {
                        self.scanner
                            .update_config(self.settings.clone(), self.filter.clone());
                        self.set_toast("Applied settings to live scanner", false);
                    }
                    SettingsAction::ResetDefaults => {
                        self.settings = AppSettings::default();
                        self.scanner
                            .update_config(self.settings.clone(), self.filter.clone());
                        self.set_toast("Reset all settings to defaults", false);
                    }
                }
            }
        }

        // Smooth responsive repaint derived from `wall_fps` (clamped 16-200 ms) while active
        let target_ms = if self.settings.performance.wall_fps_unlimited() {
            16
        } else {
            (1000.0 / self.settings.performance.wall_fps.max(1) as f32)
                .round()
                .clamp(16.0, 200.0) as u64
        };
        if (self.scanner.is_running() && !self.scanner.is_paused())
            || self.preview_cache.has_inflight()
        {
            ctx.request_repaint_after(Duration::from_millis(target_ms));
        } else {
            ctx.request_repaint_after(Duration::from_millis(target_ms.max(200)));
        }

        let _ = BG_BLACK;
    }
}

fn parse_cli_args() -> (ActiveTab, Option<usize>) {
    let mut tab = ActiveTab::Matrix;
    let mut preset = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tab" => {
                if let Some(val) = args.get(i + 1) {
                    tab = match val.to_lowercase().as_str() {
                        "matrix" | "1" => ActiveTab::Matrix,
                        "wall" | "2" => ActiveTab::Wall,
                        "bank" | "3" => ActiveTab::Bank,
                        "settings" | "4" => ActiveTab::Settings,
                        _ => ActiveTab::Matrix,
                    };
                    i += 1;
                }
            }
            "--preset" => {
                if let Some(val) = args.get(i + 1) {
                    preset = val.parse::<usize>().ok();
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (tab, preset)
}

fn build_wgpu_options(prefer_dx12: bool) -> eframe::egui_wgpu::WgpuConfiguration {
    let mut cfg = eframe::egui_wgpu::WgpuConfiguration::default();
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    // Prefer DirectX 12 on Windows ARM64 (Snapdragon X Plus) unless user disabled `prefer_dx12`.
    setup.instance_descriptor.backends =
        wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL;
    setup.power_preference = wgpu::PowerPreference::HighPerformance;
    setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
        let pick_by = |backend: wgpu::Backend| {
            adapters.iter().find(|a| {
                a.get_info().backend == backend
                    && surface.is_none_or(|s| a.is_surface_supported(s))
            })
        };
        let first = if prefer_dx12 {
            wgpu::Backend::Dx12
        } else {
            wgpu::Backend::Vulkan
        };
        let second = if prefer_dx12 {
            wgpu::Backend::Vulkan
        } else {
            wgpu::Backend::Dx12
        };
        pick_by(first)
            .or_else(|| pick_by(second))
            .or_else(|| pick_by(wgpu::Backend::Gl))
            .or_else(|| adapters.first())
            .cloned()
            .ok_or_else(|| "No suitable wgpu graphics adapter found".to_string())
    }));
    cfg.wgpu_setup = eframe::egui_wgpu::WgpuSetup::CreateNew(setup);
    cfg
}

fn main() -> eframe::Result {
    let (start_tab, start_preset) = parse_cli_args();
    let startup_settings = AppSettings::load_or_default(launcher::resolve_data_path("settings.json"));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PieQueue — 1.16.1 Seed Matrix & Dual Preview Wall")
            .with_inner_size(Vec2::new(1400.0, 860.0))
            .with_min_inner_size(Vec2::new(980.0, 620.0)),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: build_wgpu_options(startup_settings.prefer_dx12),
        ..Default::default()
    };

    eframe::run_native(
        "PieQueue",
        options,
        Box::new(move |cc| Ok(Box::new(PieQueueApp::new(cc, start_tab, start_preset)))),
    )
}
