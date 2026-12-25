//! Screen 4 — Authentic Minecraft 1.16.1 Options → SpeedrunAPI Mod Configs UI.
//!
//! Styled directly from the user's running `Minecraft* 1.16.1` Options screen & MCSR modpack:
//! - Tiled dark dirt background (`options_background.png` from user's `client.jar`)
//! - Classic beveled stone buttons & dark-inset sliders (`widgets.png` from `client.jar`)
//! - Book & Quill icon (`writable_book.png`) launching SpeedrunAPI-style **Mod Configs**
//! - Separate mod tabs/pages: **PieQueue**, **StandardSettings**, **WorldPreview**, **SeedQueue**,
//!   **Sodium**, and **Fast Reset**
//! - **WorldPreview** includes `Show Back Preview: ON/OFF` and `Mirror Front Settings: ON/OFF`
//!   (toggle OFF to customize independent Back FOV, Pitch, Eye Height, Gamma, and Fog!)

use crate::mc_ui::{
    draw_dirt_bg, draw_recessed_list_bg, mc_book_button, mc_button, mc_cycle, mc_mod_list_row,
    mc_shadow_text, mc_slider_f32, mc_slider_i32, mc_slider_u32, mc_toggle, McGuiTextures,
    ModIcons,
};
use crate::wall::key_to_name;
use egui::{
    Align2, Color32, Margin, Pos2, Rect, RichText, ScrollArea, Ui, Vec2,
};
use scanner::{
    AppSettings, DualViewLayout, LightingMode, MainFillOrder, StandardSettings,
};

pub const DEFAULT_PRISM_MCSR_DIR: &str =
    r"C:\Users\X\AppData\Roaming\PrismLauncher\instances\1.16.1-random_seed\minecraft\config\mcsr";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsPage {
    OptionsHub,
    VideoSettings,
    Controls,
    MusicSounds,
    SkinCustomization,
    ChatSettings,
    AccessibilitySettings,
    Language,
    ResourcePacks,
    ModConfigsList,
    ModPieQueue,
    ModAtum,
    ModFastReset,
    ModForcePort,
    ModMcsrFairplay,
    ModSeedQueue,
    ModSleepBackground,
    ModSodium,
    ModSpeedRunIgt,
    ModStandardSettings,
    ModWorldPreview,
}

impl OptionsPage {
    pub fn title(self) -> &'static str {
        match self {
            Self::OptionsHub => "Options",
            Self::VideoSettings => "Video Settings",
            Self::Controls => "Controls",
            Self::MusicSounds => "Music & Sounds",
            Self::SkinCustomization => "Skin Customization",
            Self::ChatSettings => "Chat Settings",
            Self::AccessibilitySettings => "Accessibility Settings",
            Self::Language => "Language",
            Self::ResourcePacks => "Resource Packs",
            Self::ModConfigsList => "Mod Configs",
            Self::ModPieQueue => "PieQueue",
            Self::ModAtum => "Atum",
            Self::ModFastReset => "FastReset",
            Self::ModForcePort => "Force Port Mod",
            Self::ModMcsrFairplay => "MCSR Fairplay",
            Self::ModSeedQueue => "SeedQueue",
            Self::ModSleepBackground => "SleepBackground",
            Self::ModSodium => "Sodium",
            Self::ModSpeedRunIgt => "SpeedRunIGT",
            Self::ModStandardSettings => "StandardSettings",
            Self::ModWorldPreview => "WorldPreview",
        }
    }

    pub fn parent(self) -> Self {
        match self {
            Self::OptionsHub => Self::OptionsHub,
            Self::VideoSettings
            | Self::Controls
            | Self::MusicSounds
            | Self::SkinCustomization
            | Self::ChatSettings
            | Self::AccessibilitySettings
            | Self::Language
            | Self::ResourcePacks
            | Self::ModConfigsList => Self::OptionsHub,
            Self::ModPieQueue
            | Self::ModAtum
            | Self::ModFastReset
            | Self::ModForcePort
            | Self::ModMcsrFairplay
            | Self::ModSeedQueue
            | Self::ModSleepBackground
            | Self::ModSodium
            | Self::ModSpeedRunIgt
            | Self::ModStandardSettings
            | Self::ModWorldPreview => Self::ModConfigsList,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedQueueSubTab {
    Queue,
    Wall,
    Performance,
    Keybinds,
    Threading,
    MiscDebug,
}

impl SeedQueueSubTab {
    pub const ALL: &'static [Self] = &[
        Self::Queue,
        Self::Wall,
        Self::Performance,
        Self::Keybinds,
        Self::Threading,
        Self::MiscDebug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Queue => "Queue",
            Self::Wall => "Wall",
            Self::Performance => "Perf",
            Self::Keybinds => "Keybinds (14)",
            Self::Threading => "Threading",
            Self::MiscDebug => "Misc & Debug",
        }
    }
}

pub enum SettingsAction {
    None,
    SaveSettings,
    ResetDefaults,
    ApplyToScanner,
    ImportMcsr(String),
}

pub struct SettingsViewState {
    pub page: OptionsPage,
    pub mod_search: String,
    pub std_search: String,
    pub sq_tab: SeedQueueSubTab,
    pub rebinding_id: Option<&'static str>,
    pub pending_advanced_confirm: bool,
    pub mcsr_dir: String,
}

impl Default for SettingsViewState {
    fn default() -> Self {
        Self {
            page: OptionsPage::OptionsHub,
            mod_search: String::new(),
            std_search: String::new(),
            sq_tab: SeedQueueSubTab::Queue,
            rebinding_id: None,
            pending_advanced_confirm: false,
            mcsr_dir: DEFAULT_PRISM_MCSR_DIR.to_string(),
        }
    }
}

pub fn show_settings(
    ui: &mut Ui,
    gui: &McGuiTextures,
    mod_icons: &ModIcons,
    settings: &mut AppSettings,
    state: &mut SettingsViewState,
) -> SettingsAction {
    let mut action = SettingsAction::None;

    // Dedicated bottom bar so Done / Apply & Save / Reset Defaults are NEVER clipped at any DPI.
    egui::Panel::bottom("mc_options_bottom_bar")
        .exact_size(48.0)
        .frame(egui::Frame::NONE.inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let bot_rect = ui.max_rect();
            draw_dirt_bg(ui, bot_rect, &gui.dirt_bg);
            ui.painter().line_segment(
                [bot_rect.left_top(), bot_rect.right_top()],
                egui::Stroke::new(1.0, Color32::BLACK),
            );
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let group_w = if state.page == OptionsPage::OptionsHub {
                    200.0 + 10.0 + 120.0 + 10.0 + 120.0
                } else {
                    200.0 + 10.0 + 150.0 + 10.0 + 120.0
                };
                let pad = ((ui.available_width() - group_w) * 0.5).max(8.0);
                ui.add_space(pad);

                if mc_button(ui, gui, "Done", Vec2::new(200.0, 28.0), true).clicked() {
                    settings.fov_deg = settings.standard.fov;
                    settings.clamp_all();
                    action = SettingsAction::SaveSettings;
                    if state.page != OptionsPage::OptionsHub {
                        state.page = state.page.parent();
                    }
                }
                if state.page != OptionsPage::OptionsHub {
                    if mc_button(ui, gui, "Apply & Save", Vec2::new(150.0, 28.0), true).clicked() {
                        settings.fov_deg = settings.standard.fov;
                        settings.clamp_all();
                        action = SettingsAction::SaveSettings;
                    }
                } else if mc_button(ui, gui, "Apply", Vec2::new(120.0, 28.0), true).clicked() {
                    settings.fov_deg = settings.standard.fov;
                    settings.clamp_all();
                    action = SettingsAction::ApplyToScanner;
                }
                if mc_button(ui, gui, "Reset Defaults", Vec2::new(120.0, 28.0), true).clicked() {
                    action = SettingsAction::ResetDefaults;
                }
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let full = ui.max_rect();
            // Authentic tiled dark Minecraft dirt background!
            draw_dirt_bg(ui, full, &gui.dirt_bg);

            // Layout regions: Top header (title + quick mod tabs), Recessed center list
            let top_h = 68.0;
            let list_rect = Rect::from_min_max(
                Pos2::new(full.min.x, full.min.y + top_h),
                Pos2::new(full.max.x, full.max.y.max(full.min.y + top_h + 80.0)),
            );

            // Recessed darker dirt list area with classic MC top/bottom drop shadows (for subpages)
            if state.page != OptionsPage::OptionsHub {
                draw_recessed_list_bg(ui, list_rect, &gui.dirt_bg_dark);
            }

            // Centered Minecraft Title
            let title_pos = Pos2::new(full.center().x, full.min.y + 20.0);
            mc_shadow_text(
                ui,
                title_pos,
                Align2::CENTER_CENTER,
                state.page.title(),
                17.0,
                Color32::WHITE,
            );

            // Compact quick-jump breadcrumb/tab strip matching user's request for separate tabs
            let tabs_rect = Rect::from_min_max(
                Pos2::new(full.min.x + 12.0, full.min.y + 38.0),
                Pos2::new(full.max.x - 12.0, full.min.y + 64.0),
            );
            let mut tabs_ui = ui.new_child(egui::UiBuilder::new().max_rect(tabs_rect));
            tabs_ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let total_tabs_w = 92.0 + 100.0 + 92.0 + 126.0 + 104.0 + 92.0 + 92.0 + 6.0 * 5.0;
                let pad = ((ui.available_width() - total_tabs_w) * 0.5).max(0.0);
                ui.add_space(pad);
                for (p, lbl) in [
                    (OptionsPage::OptionsHub, "Options"),
                    (OptionsPage::ModConfigsList, "Mod Configs"),
                    (OptionsPage::ModPieQueue, "PieQueue"),
                    (OptionsPage::ModStandardSettings, "StandardSettings"),
                    (OptionsPage::ModWorldPreview, "WorldPreview"),
                    (OptionsPage::ModSeedQueue, "SeedQueue"),
                    (OptionsPage::ModSodium, "Sodium"),
                ] {
                    let is_active = state.page == p;
                    let w = match lbl {
                        "StandardSettings" => 126.0,
                        "WorldPreview" => 104.0,
                        "Mod Configs" => 100.0,
                        _ => 92.0,
                    };
                    let btn = mc_button(ui, gui, lbl, Vec2::new(w, 22.0), !is_active);
                    if btn.clicked() {
                        state.page = p;
                        state.rebinding_id = None;
                    }
                }
            });

            // Main Content Area
            let content_pad = Margin::symmetric(24, 10);
            let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect.shrink2(Vec2::new(content_pad.left as f32, content_pad.top as f32))));
            ScrollArea::vertical()
                .id_salt(("mc_options_scroll", format!("{:?}", state.page)))
                .auto_shrink([false, false])
                .show(&mut body_ui, |ui| {
                    match state.page {
                        OptionsPage::OptionsHub => show_options_hub(ui, gui, settings, state),
                        OptionsPage::VideoSettings => show_video_settings(ui, gui, settings),
                        OptionsPage::Controls => show_controls(ui, gui, settings),
                        OptionsPage::MusicSounds => show_music_sounds(ui, gui, settings),
                        OptionsPage::SkinCustomization => show_skin_customization(ui, gui, settings),
                        OptionsPage::ChatSettings => show_chat_settings(ui, gui, settings),
                        OptionsPage::AccessibilitySettings => show_accessibility(ui, gui, settings),
                        OptionsPage::Language => show_language(ui, gui, settings),
                        OptionsPage::ResourcePacks => show_resource_packs(ui, gui, settings),
                        OptionsPage::ModConfigsList => show_mod_configs_list(ui, gui, mod_icons, state, &mut action),
                        OptionsPage::ModPieQueue => show_mod_piequeue(ui, gui, settings, &mut action),
                        OptionsPage::ModAtum => show_mod_atum(ui, gui, settings),
                        OptionsPage::ModFastReset => show_mod_fast_reset(ui, gui, settings),
                        OptionsPage::ModForcePort => show_mod_force_port(ui, gui, settings),
                        OptionsPage::ModMcsrFairplay => show_mod_fairplay(ui, gui, settings),
                        OptionsPage::ModSeedQueue => show_mod_seedqueue(ui, gui, settings, state),
                        OptionsPage::ModSleepBackground => show_mod_sleep_bg(ui, gui, settings),
                        OptionsPage::ModSodium => show_mod_sodium(ui, gui, settings),
                        OptionsPage::ModSpeedRunIgt => show_mod_speedrun_igt(ui, gui, settings),
                        OptionsPage::ModStandardSettings => {
                            show_mod_standard_settings(ui, gui, settings, state, &mut action)
                        }
                        OptionsPage::ModWorldPreview => show_mod_world_preview(ui, gui, settings),
                    }
                });
        });

    action
}

fn mc_slider_f32_fmt(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label_fn: impl FnOnce(f32) -> String,
    size: Vec2,
) -> bool {
    let label = label_fn(*value);
    mc_slider_f32(ui, gui, value, range, &label, size)
}

fn mc_slider_i32_fmt(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    label_fn: impl FnOnce(i32) -> String,
    size: Vec2,
) -> bool {
    let label = label_fn(*value);
    mc_slider_i32(ui, gui, value, range, &label, size)
}

fn mc_slider_u32_fmt(
    ui: &mut Ui,
    gui: &McGuiTextures,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    label_fn: impl FnOnce(u32) -> String,
    size: Vec2,
) -> bool {
    let label = label_fn(*value);
    mc_slider_u32(ui, gui, value, range, &label, size)
}

fn mc_two_col_pair(
    ui: &mut Ui,
    add_left: impl FnOnce(&mut Ui, Vec2) -> bool,
    add_right: impl FnOnce(&mut Ui, Vec2) -> bool,
) -> (bool, bool) {
    let col_w = ((ui.available_width() - 12.0).min(560.0) * 0.5).max(160.0);
    let total_w = col_w * 2.0 + 12.0;
    let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
    let sz = Vec2::new(col_w, 28.0);
    let mut l = false;
    let mut r = false;
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.spacing_mut().item_spacing.x = 12.0;
        l = add_left(ui, sz);
        r = add_right(ui, sz);
    });
    ui.add_space(6.0);
    (l, r)
}

/// Helper: centered 2-column Minecraft Options row (`260px` wide each, `12px` gap).
fn mc_two_col(ui: &mut Ui, add_left: impl FnOnce(&mut Ui, Vec2), add_right: impl FnOnce(&mut Ui, Vec2)) {
    let col_w = ((ui.available_width() - 12.0).min(560.0) * 0.5).max(160.0);
    let total_w = col_w * 2.0 + 12.0;
    let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
    let sz = Vec2::new(col_w, 28.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.spacing_mut().item_spacing.x = 12.0;
        add_left(ui, sz);
        add_right(ui, sz);
    });
    ui.add_space(6.0);
}

fn mc_single_centered(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui, Vec2)) {
    let w = width.min(ui.available_width());
    let pad = ((ui.available_width() - w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        add(ui, Vec2::new(w, 28.0));
    });
    ui.add_space(6.0);
}

/// Exact Minecraft 1.16.1 Options screen layout matching `mc_ref.png` + SpeedrunAPI Book & Quill!
fn show_options_hub(
    ui: &mut Ui,
    gui: &McGuiTextures,
    s: &mut AppSettings,
    state: &mut SettingsViewState,
) {
    ui.add_space(18.0);

    // Top row: FOV slider (matches mc_ref.png "FOV: Quake Pro") | Realms Notifications
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = format!("FOV: {}", StandardSettings::fov_label(s.standard.fov));
            if mc_slider_f32(ui, gui, &mut s.standard.fov, 30.0..=110.0, &lbl, sz) {
                s.fov_deg = s.standard.fov;
            }
        },
        |ui, sz| {
            mc_toggle(ui, gui, "Realms Notifications", &mut s.standard.realms_notifications, sz);
        },
    );

    ui.add_space(18.0);

    // Classic 4x2 grid from mc_ref.png
    let mut nav: Option<OptionsPage> = None;
    let (l, r) = mc_two_col_pair(
        ui,
        |ui, sz| mc_button(ui, gui, "Skin Customization...", sz, true).clicked(),
        |ui, sz| mc_button(ui, gui, "Music & Sounds...", sz, true).clicked(),
    );
    if l { nav = Some(OptionsPage::SkinCustomization); }
    if r { nav = Some(OptionsPage::MusicSounds); }
    let (l, r) = mc_two_col_pair(
        ui,
        |ui, sz| mc_button(ui, gui, "Video Settings...", sz, true).clicked(),
        |ui, sz| mc_button(ui, gui, "Controls...", sz, true).clicked(),
    );
    if l { nav = Some(OptionsPage::VideoSettings); }
    if r { nav = Some(OptionsPage::Controls); }
    let (l, r) = mc_two_col_pair(
        ui,
        |ui, sz| mc_button(ui, gui, "Language...", sz, true).clicked(),
        |ui, sz| mc_button(ui, gui, "Chat Settings...", sz, true).clicked(),
    );
    if l { nav = Some(OptionsPage::Language); }
    if r { nav = Some(OptionsPage::ChatSettings); }
    let (l, r) = mc_two_col_pair(
        ui,
        |ui, sz| mc_button(ui, gui, "Resource Packs...", sz, true).clicked(),
        |ui, sz| mc_button(ui, gui, "Accessibility Settings...", sz, true).clicked(),
    );
    if l { nav = Some(OptionsPage::ResourcePacks); }
    if r { nav = Some(OptionsPage::AccessibilitySettings); }

    ui.add_space(14.0);

    // Clean alignment for Book & Quill + Mod Configs button (flush with left column!)
    let col_w = ((ui.available_width() - 12.0).min(560.0) * 0.5).max(160.0);
    let total_w = col_w * 2.0 + 12.0;
    let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
    let book_tip = if gui.loaded_from_jar {
        "SpeedrunAPI Mod Configs (GUI textures loaded from 1.16.1 JAR)"
    } else {
        "SpeedrunAPI Mod Configs (procedural GUI fallback)"
    };
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.spacing_mut().item_spacing.x = 0.0;
        if mc_book_button(ui, gui, 28.0)
            .on_hover_text(book_tip)
            .clicked()
        {
            nav = Some(OptionsPage::ModConfigsList);
        }
        ui.add_space(4.0);
        if mc_button(ui, gui, "Mod Configs...", Vec2::new(col_w - 32.0, 28.0), true).clicked() {
            nav = Some(OptionsPage::ModConfigsList);
        }
        ui.add_space(12.0);
        if mc_button(ui, gui, "PieQueue Config...", Vec2::new(col_w, 28.0), true).clicked() {
            nav = Some(OptionsPage::ModPieQueue);
        }
    });

    ui.add_space(6.0);
    let (l, r) = mc_two_col_pair(
        ui,
        |ui, sz| mc_button(ui, gui, "StandardSettings...", sz, true).clicked(),
        |ui, sz| mc_button(ui, gui, "WorldPreview...", sz, true).clicked(),
    );
    if l { nav = Some(OptionsPage::ModStandardSettings); }
    if r { nav = Some(OptionsPage::ModWorldPreview); }
    if let Some(p) = nav {
        state.page = p;
    }
}

fn show_video_settings(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(8.0);
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = match std.graphics_mode {
                0 => "Fast",
                1 => "Fancy",
                _ => "Fabulous!",
            };
            if mc_cycle(ui, gui, "Graphics", lbl, sz).clicked() {
                std.graphics_mode = (std.graphics_mode + 1) % 3;
            }
        },
        |ui, sz| {
            let lbl = format!("Render Distance: {:.0} chunks", std.render_distance);
            mc_slider_f32(ui, gui, &mut std.render_distance, 2.0..=32.0, &lbl, sz);
        },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = match std.ao {
                0 => "OFF",
                1 => "Minimum",
                _ => "Maximum",
            };
            if mc_cycle(ui, gui, "Smooth Lighting", lbl, sz).clicked() {
                std.ao = (std.ao + 1) % 3;
            }
        },
        |ui, sz| {
            let lbl = if std.max_fps >= 259.5 {
                "Max Framerate: Unlimited".to_string()
            } else {
                format!("Max Framerate: {:.0} fps", std.max_fps)
            };
            mc_slider_f32(ui, gui, &mut std.max_fps, 10.0..=260.0, &lbl, sz);
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Use VSync", &mut std.enable_vsync, sz); },
        |ui, sz| { mc_toggle(ui, gui, "View Bobbing", &mut std.bob_view, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = if std.gui_scale == 0 {
                "Auto".to_string()
            } else {
                format!("{}", std.gui_scale)
            };
            if mc_cycle(ui, gui, "GUI Scale", &lbl, sz).clicked() {
                std.gui_scale = (std.gui_scale + 1) % 5;
            }
        },
        |ui, sz| {
            let lbl = match std.attack_indicator {
                0 => "OFF",
                1 => "Crosshair",
                _ => "Hotbar",
            };
            if mc_cycle(ui, gui, "Attack Indicator", lbl, sz).clicked() {
                std.attack_indicator = (std.attack_indicator + 1) % 3;
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = format!("Brightness: {}", StandardSettings::gamma_label(std.gamma));
            mc_slider_f32(ui, gui, &mut std.gamma, 0.0..=1.0, &lbl, sz);
        },
        |ui, sz| {
            let lbl = match std.render_clouds {
                0 => "OFF",
                1 => "Fast",
                _ => "Fancy",
            };
            if mc_cycle(ui, gui, "Clouds", lbl, sz).clicked() {
                std.render_clouds = (std.render_clouds + 1) % 3;
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Fullscreen", &mut std.fullscreen, sz); },
        |ui, sz| {
            let lbl = match std.particles {
                0 => "All",
                1 => "Decreased",
                _ => "Minimal",
            };
            if mc_cycle(ui, gui, "Particles", lbl, sz).clicked() {
                std.particles = (std.particles + 1) % 3;
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = if std.mipmap_levels <= 0.1 {
                "Mipmap Levels: OFF".to_string()
            } else {
                format!("Mipmap Levels: {:.0}", std.mipmap_levels)
            };
            mc_slider_f32(ui, gui, &mut std.mipmap_levels, 0.0..=4.0, &lbl, sz);
        },
        |ui, sz| {
            let r = std.biome_blend_radius.round() as i32;
            let lbl = format!("Biome Blend: {}x{}", r * 2 + 1, r * 2 + 1);
            mc_slider_f32(ui, gui, &mut std.biome_blend_radius, 0.0..=7.0, &lbl, sz);
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Entity Shadows", &mut std.entity_shadows, sz); },
        |ui, sz| {
            let lbl = format!("Entity Distance: {:.0}%", std.entity_distance_scaling * 100.0);
            mc_slider_f32(ui, gui, &mut std.entity_distance_scaling, 0.5..=5.0, &lbl, sz);
        },
    );
    mc_single_centered(ui, 274.0, |ui, sz| {
        mc_toggle(ui, gui, "Entity Culling (Sodium)", &mut std.entity_culling, sz);
    });
}

fn show_controls(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(8.0);
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = if std.mouse_sensitivity <= 0.01 {
                "Sensitivity: *yawn*".to_string()
            } else if std.mouse_sensitivity >= 0.99 {
                "Sensitivity: HYPERSPEED!!!".to_string()
            } else {
                format!("Sensitivity: {:.0}%", std.mouse_sensitivity * 200.0)
            };
            mc_slider_f32(ui, gui, &mut std.mouse_sensitivity, 0.0..=1.0, &lbl, sz);
        },
        |ui, sz| { mc_toggle(ui, gui, "Invert Mouse", &mut std.invert_y_mouse, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = format!("Scroll Sensitivity: {:.2}", std.mouse_wheel_sensitivity);
            mc_slider_f32(ui, gui, &mut std.mouse_wheel_sensitivity, 0.1..=5.0, &lbl, sz);
        },
        |ui, sz| { mc_toggle(ui, gui, "Discrete Scrolling", &mut std.discrete_mouse_scroll, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Raw Input", &mut std.raw_mouse_input, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Auto-Jump", &mut std.auto_jump, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = if std.toggle_crouch == 0 { "Hold" } else { "Toggle" };
            if mc_cycle(ui, gui, "Sneak", lbl, sz).clicked() {
                std.toggle_crouch = 1 - std.toggle_crouch;
            }
        },
        |ui, sz| {
            let lbl = if std.toggle_sprint == 0 { "Hold" } else { "Toggle" };
            if mc_cycle(ui, gui, "Sprint", lbl, sz).clicked() {
                std.toggle_sprint = 1 - std.toggle_sprint;
            }
        },
    );
}

fn show_music_sounds(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(8.0);
    mc_single_centered(ui, 420.0, |ui, sz| {
        mc_slider_f32_fmt(ui, gui, &mut std.sound_master, 0.0..=1.0, |v| format!("Master Volume: {:.0}%", v * 100.0), sz);
    });
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_music, 0.0..=1.0, |v| format!("Music: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_record, 0.0..=1.0, |v| format!("Jukebox/Note Blocks: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_weather, 0.0..=1.0, |v| format!("Weather: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_block, 0.0..=1.0, |v| format!("Blocks: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_hostile, 0.0..=1.0, |v| format!("Hostile Creatures: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_neutral, 0.0..=1.0, |v| format!("Friendly Creatures: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_player, 0.0..=1.0, |v| format!("Players: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_ambient, 0.0..=1.0, |v| format!("Ambient/Environment: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.sound_voice, 0.0..=1.0, |v| format!("Voice/Speech: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_toggle(ui, gui, "Show Subtitles", &mut std.show_subtitles, sz); },
    );
}

fn show_skin_customization(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Cape", &mut std.model_part_cape, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Jacket", &mut std.model_part_jacket, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Left Sleeve", &mut std.model_part_left_sleeve, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Right Sleeve", &mut std.model_part_right_sleeve, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Left Pants Leg", &mut std.model_part_left_pants_leg, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Right Pants Leg", &mut std.model_part_right_pants_leg, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Hat", &mut std.model_part_hat, sz); },
        |ui, sz| {
            let lbl = if std.main_hand == 0 { "Left" } else { "Right" };
            if mc_cycle(ui, gui, "Main Hand", lbl, sz).clicked() {
                std.main_hand = 1 - std.main_hand;
            }
        },
    );
}

fn show_chat_settings(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = match std.chat_visibility {
                0 => "Shown",
                1 => "Commands Only",
                _ => "Hidden",
            };
            if mc_cycle(ui, gui, "Chat", lbl, sz).clicked() {
                std.chat_visibility = (std.chat_visibility + 1) % 3;
            }
        },
        |ui, sz| { mc_toggle(ui, gui, "Colors", &mut std.chat_colors, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Web Links", &mut std.chat_links, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Prompt on Links", &mut std.chat_links_prompt, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.chat_opacity, 0.0..=1.0, |v| format!("Chat Text Opacity: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.text_background_opacity, 0.0..=1.0, |v| format!("Text Background Opacity: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.chat_scale, 0.0..=1.0, |v| format!("Chat Text Size: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut std.chat_width, 0.0..=1.0, |v| format!("Width: {:.0}px", 40.0 + v * 280.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Command Suggestions", &mut std.auto_suggestions, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Reduced Debug Info", &mut std.reduced_debug_info, sz); },
    );
}

fn show_accessibility(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let std = &mut s.standard;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = match std.narrator {
                0 => "OFF",
                1 => "Narrates All",
                2 => "Narrates Chat",
                _ => "Narrates System",
            };
            if mc_cycle(ui, gui, "Narrator", lbl, sz).clicked() {
                std.narrator = (std.narrator + 1) % 4;
            }
        },
        |ui, sz| { mc_toggle(ui, gui, "Show Subtitles", &mut std.show_subtitles, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Auto-Jump", &mut std.auto_jump, sz); },
        |ui, sz| {
            let lbl = if std.background_for_chat_only == 0 { "Everywhere" } else { "Chat" };
            if mc_cycle(ui, gui, "Text Background", lbl, sz).clicked() {
                std.background_for_chat_only = 1 - std.background_for_chat_only;
            }
        },
    );
}

fn show_language(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    ui.add_space(10.0);
    mc_single_centered(ui, 300.0, |ui, sz| {
        mc_toggle(ui, gui, "Force Unicode Font", &mut s.standard.force_unicode_font, sz);
    });
    for (code, label) in [
        ("en_us", "English (US)"),
        ("en_gb", "English (UK)"),
        ("lt_lt", "Lietuvių (Lietuva)"),
        ("de_de", "Deutsch (Deutschland)"),
        ("fr_fr", "Français (France)"),
    ] {
        let active = s.standard.language == code;
        mc_single_centered(ui, 340.0, |ui, sz| {
            if mc_button(ui, gui, label, sz, !active).clicked() {
                s.standard.language = code.to_string();
            }
        });
    }
}

fn show_resource_packs(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    ui.add_space(10.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Client JAR Textures Source (zero redistributed Mojang files)")
                .monospace()
                .size(11.5)
                .color(Color32::from_rgb(200, 200, 200)),
        );
    });
    ui.add_space(6.0);
    let jar_ok = std::path::Path::new(&s.minecraft_jar_path).exists();
    ui.horizontal(|ui| {
        let pad = ((ui.available_width() - 520.0) * 0.5).max(0.0);
        ui.add_space(pad);
        ui.add(
            egui::TextEdit::singleline(&mut s.minecraft_jar_path)
                .desired_width(520.0)
                .hint_text("Path to minecraft-1.16.1-client-obf.jar"),
        );
    });
    ui.add_space(6.0);
    mc_single_centered(ui, 260.0, |ui, sz| {
        mc_button(
            ui,
            gui,
            if jar_ok { "Status: 1.16.1 JAR Found" } else { "Status: JAR Missing (Fallback)" },
            sz,
            false,
        );
    });
}

/// SpeedrunAPI **Mod Configs** list screen matching the user's screenshot (icons, versions, authors, 2-line descriptions).
fn show_mod_configs_list(
    ui: &mut Ui,
    gui: &McGuiTextures,
    icons: &ModIcons,
    state: &mut SettingsViewState,
    action: &mut SettingsAction,
) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let pad = ((ui.available_width() - 360.0) * 0.5).max(0.0);
        ui.add_space(pad);
        ui.add(
            egui::TextEdit::singleline(&mut state.mod_search)
                .desired_width(360.0)
                .hint_text("Search mods..."),
        );
    });
    ui.add_space(10.0);

    let mods: &[(&egui::TextureHandle, &str, &str, &str, &str, OptionsPage)] = &[
        (&icons.piequeue, "PieQueue", "1.08", "WRHolderKuee", "Rust 1.16.1 pie-chart seed scanner, dual previews & native client.", OptionsPage::ModPieQueue),
        (&icons.atum, "Atum", "2.7.2", "Void_X_Walker", "Mod to automatically reset Random and Set Seeds.", OptionsPage::ModAtum),
        (&icons.fast_reset, "FastReset", "2.4.1", "closet_witch", "Skips saving worlds to reset faster.", OptionsPage::ModFastReset),
        (&icons.force_port, "Force Port Mod", "1.3.0", "DuncanRuns", "Forces the port of open to lan to a set number.", OptionsPage::ModForcePort),
        (&icons.mcsr_fairplay, "MCSR Fairplay", "1.2.1", "ExeRSolver", "Provides verification and anti-cheat functionality for MCSR.", OptionsPage::ModMcsrFairplay),
        (&icons.seedqueue, "SeedQueue", "1.8.2", "contaria", "Generates worlds in the background for faster resetting.", OptionsPage::ModSeedQueue),
        (&icons.sleep_background, "SleepBackground", "4.1", "RedLime", "Puts the instance to sleep by reducing framerate in background.", OptionsPage::ModSleepBackground),
        (&icons.sodium, "Sodium", "2.5.1", "jellysquid3", "Free and open-source optimization mod for better FPS.", OptionsPage::ModSodium),
        (&icons.speedrun_igt, "SpeedRunIGT", "16.0", "RedLime", "Displays the timer with RTA, IGT in Minecraft.", OptionsPage::ModSpeedRunIgt),
        (&icons.standard_settings, "StandardSettings", "2.3", "contaria", "Resets settings to a configured default at run start.", OptionsPage::ModStandardSettings),
        (&icons.world_preview, "WorldPreview", "6.3.1", "Void_X_Walker", "Shows Front (and optional Back) preview while generating.", OptionsPage::ModWorldPreview),
    ];

    let row_w = ui.available_width().min(560.0);
    let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
    let q = state.mod_search.trim().to_lowercase();
    for &(icon, name, ver, author, desc, page) in mods {
        if !q.is_empty() && !name.to_lowercase().contains(&q) && !desc.to_lowercase().contains(&q) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.add_space(pad);
            if mc_mod_list_row(ui, icon, name, ver, author, desc, row_w).clicked() {
                state.page = page;
            }
        });
        ui.add_space(2.0);
    }

    ui.add_space(12.0);
    mc_single_centered(ui, 320.0, |ui, sz| {
        if mc_button(ui, gui, "Import Prism MCSR Configs...", sz, true).clicked() {
            *action = SettingsAction::ImportMcsr(state.mcsr_dir.clone());
        }
    });
}

/// Draw a clean, strictly aligned F3+Shift Pie Chart route row (every slider flush right!).
fn mc_pie_route_row(
    ui: &mut Ui,
    route: &str,
    note: &str,
    add_control: impl FnOnce(&mut Ui, Vec2),
) {
    let row_w = ui.available_width().min(640.0);
    let ctrl_w = 240.0;
    let label_w = (row_w - ctrl_w - 16.0).max(160.0);
    let row_h = 44.0;
    let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);

    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(pad + row_w, row_h), egui::Sense::hover());
    let left_rect = Rect::from_min_size(
        Pos2::new(full_rect.min.x + pad, full_rect.min.y),
        Vec2::new(label_w, row_h),
    );
    let right_rect = Rect::from_min_size(
        Pos2::new(full_rect.min.x + pad + label_w + 16.0, full_rect.min.y + 8.0),
        Vec2::new(ctrl_w, 28.0),
    );

    let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    left_ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(
            RichText::new(route)
                .monospace()
                .size(10.5)
                .strong()
                .color(Color32::from_rgb(125, 211, 252)),
        );
        ui.label(
            RichText::new(note)
                .monospace()
                .size(9.5)
                .color(Color32::from_rgb(180, 180, 188)),
        );
    });

    let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
    add_control(&mut right_ui, Vec2::new(ctrl_w, 28.0));
    ui.add_space(6.0);
}

/// Separate **PieQueue** mod config tab — exact Minecraft dot-notation routes,
/// flush-aligned sliders, and hardcoded vanilla particle bounds locked.
fn show_mod_piequeue(
    ui: &mut Ui,
    gui: &McGuiTextures,
    s: &mut AppSettings,
    action: &mut SettingsAction,
) {
    ui.add_space(8.0);

    // 1. Furnace (tickable BE — FOV-independent)
    mc_pie_route_row(
        ui,
        "root.tick.level.entities.blockEntities → furnace",
        "FOV-independent tickable block entity (weaponsmith, snowy house, igloo)",
        |ui, sz| {
            mc_slider_i32_fmt(ui, gui, &mut s.rd_furnace, 1..=16, |v| format!("Furnace RD: {v}"), sz);
        },
    );

    // 2. Campfire (tickable BE — FOV-independent)
    mc_pie_route_row(
        ui,
        "root.tick.level.entities.blockEntities → campfire",
        "FOV-independent tickable block entity (filters taiga villages)",
        |ui, sz| {
            mc_slider_i32_fmt(ui, gui, &mut s.rd_campfire, 1..=16, |v| format!("Campfire RD: {v}"), sz);
        },
    );

    // 3. Elder Guardian (inside Entities pie chart)
    mc_pie_route_row(
        ui,
        "root.gameRenderer.level.entities → entities → Elder Guardian",
        "Elder Guardian entities (3 per Ocean Monument)",
        |ui, sz| {
            mc_slider_i32_fmt(
                ui,
                gui,
                &mut s.rd_monument,
                1..=24,
                |v| format!("Elder Guardian RD: {v}"),
                sz,
            );
        },
    );

    // 4. Entities pie chart (PREVIEW-ONLY Front+Back check — measures blockentities spike % vs total entities!)
    mc_pie_route_row(
        ui,
        "root.gameRenderer.level.entities  [PREVIEW-ONLY]",
        "FOV + F5 dependent — blockentities spike % vs total entities in Front/Back view",
        |ui, sz| {
            mc_slider_i32_fmt(
                ui,
                gui,
                &mut s.rd_entities,
                1..=16,
                |v| format!("Entities RD: {v}"),
                sz,
            );
        },
    );

    // 5. Particles (HARDCODED in vanilla ClientWorld.java:350-359 & ParticleManager.java:345-355)
    mc_pie_route_row(
        ui,
        "root.tick.animateTick / root.gameRenderer.level.particles",
        "Binary only · player-centered 16/32m (667×2/tick), NO CPU frustum cull",
        |ui, sz| {
            mc_button(ui, gui, "Particles: FIXED (16/32m)", sz, false);
        },
    );

    // Preview-Only Pie Chart Checks (FOV & F5 perspective for Front & Back!)
    ui.add_space(10.0);
    mc_shadow_text(
        ui,
        Pos2::new(ui.max_rect().center().x, ui.cursor().min.y + 8.0),
        Align2::CENTER_CENTER,
        "Preview-Only Pie Chart Checks (PRT / ENT)",
        12.5,
        Color32::from_rgb(255, 255, 160),
    );
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("FUR, CMP & EG are known pre-gen (tick BEs & exact monument chunks). PRT & ENT depend on FOV + F5 view.")
                .monospace()
                .size(9.5)
                .color(Color32::from_rgb(185, 185, 195)),
        );
    });
    ui.add_space(6.0);
    mc_two_col(
        ui,
        |ui, sz| {
            mc_slider_f32_fmt(
                ui,
                gui,
                &mut s.preview_check_front_fov,
                30.0..=110.0,
                |v| format!("Front Check FOV: {}", StandardSettings::fov_label(v)),
                sz,
            );
        },
        |ui, sz| {
            let lbl = match s.preview_check_front_f5 {
                0 => "First Person",
                1 => "Third Person Back",
                _ => "Third Person Front",
            };
            if mc_cycle(ui, gui, "Front F5", lbl, sz).clicked() {
                s.preview_check_front_f5 = (s.preview_check_front_f5 + 1) % 3;
            }
        },
    );
    mc_single_centered(ui, 274.0, |ui, sz| {
        mc_toggle(ui, gui, "Mirror Front Settings", &mut s.preview_check_mirror, sz);
    });
    if !s.preview_check_mirror {
        mc_two_col(
            ui,
            |ui, sz| {
                mc_slider_f32_fmt(
                    ui,
                    gui,
                    &mut s.preview_check_back_fov,
                    30.0..=110.0,
                    |v| format!("Back Check FOV: {}", StandardSettings::fov_label(v)),
                    sz,
                );
            },
            |ui, sz| {
                let lbl = match s.preview_check_back_f5 {
                    0 => "First Person",
                    1 => "Third Person Back",
                    _ => "Third Person Front",
                };
                if mc_cycle(ui, gui, "Back F5", lbl, sz).clicked() {
                    s.preview_check_back_f5 = (s.preview_check_back_f5 + 1) % 3;
                }
            },
        );
    } else {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Back check mirrors Front FOV and F5 perspective mode.")
                    .monospace()
                    .size(9.5)
                    .color(Color32::from_rgb(175, 220, 185)),
            );
        });
        ui.add_space(4.0);
    }

    // Verified 1.16.1 Particle Emitters Reference (for players resetting — PRT stays strictly binary!)
    ui.add_space(8.0);
    let ref_w = ui.available_width().min(640.0);
    let ref_pad = ((ui.available_width() - ref_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(ref_pad);
        ui.allocate_ui(Vec2::new(ref_w, 10.0), |ui| {
            egui::CollapsingHeader::new(
                RichText::new("1.16.1 Particle Emitters Reference (verified from client src/)")
                    .monospace()
                    .size(11.0)
                    .strong()
                    .color(Color32::from_rgb(125, 211, 252)),
            )
            .default_open(false)
            .show(ui, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(12, 12, 16, 220))
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(56, 56, 68)))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Note: The PRT check is strictly binary (particles YES / NO). It NEVER tells you which block or entity caused them — use this full 1.16.1 list when interpreting resets.")
                                .monospace()
                                .size(9.5)
                                .color(Color32::from_rgb(250, 204, 21)),
                        );
                        ui.add_space(6.0);
                        for (cat, items) in [
                            (
                                "Fluids (2 — randomDisplayTick)",
                                "LavaFluid (LAVA, DRIPPING_LAVA), WaterFluid (DRIPPING_WATER, UNDERWATER)",
                            ),
                            (
                                "Natural Overworld Blocks (10 — randomDisplayTick, r=16/32)",
                                "CryingObsidianBlock, CampfireBlock, BubbleColumnBlock, LeavesBlock (rain drip), FallingBlock (sand/gravel dust), MyceliumBlock, TorchBlock, WallTorchBlock, AbstractFireBlock, BeehiveBlock",
                            ),
                            (
                                "Conditional / Lit / Redstone / Structure / Other-Dim Blocks (20)",
                                "FurnaceBlock, BlastFurnaceBlock, SmokerBlock, BrewingStandBlock (lit), RedstoneTorchBlock, WallRedstoneTorchBlock, RedstoneOreBlock, RedstoneWireBlock, RepeaterBlock, LeverBlock, EndPortalBlock, EndGatewayBlock, NetherPortalBlock, EnderChestBlock, EnchantingTableBlock, EndRodBlock, RespawnAnchorBlock, WetSpongeBlock, WitherRoseBlock, StairsBlock (delegates to baseBlock)",
                            ),
                            (
                                "Event / Interaction Blocks (4)",
                                "ComposterBlock, DragonEggBlock, HoneyBlock, NoteBlock",
                            ),
                            (
                                "Block Entities (3)",
                                "BellBlockEntity, CampfireBlockEntity, ConduitBlockEntity",
                            ),
                            (
                                "Hostile Mobs & Bosses (15 + 3 dragon phases)",
                                "BlazeEntity, EnderDragonEntity (Dying/Landing/SittingFlaming phases), EndermanEntity, EndermiteEntity, EvokerFangsEntity, GuardianEntity, IllusionerEntity, MagmaCubeEntity, MobEntity, PhantomEntity, RavagerEntity, SlimeEntity, SpellcastingIllagerEntity, WitchEntity, WitherEntity",
                            ),
                            (
                                "Passive / Neutral Mobs (16)",
                                "AbstractTraderEntity, AnimalEntity, BeeEntity, DolphinEntity, FoxEntity, HorseBaseEntity, IronGolemEntity, LlamaEntity, MooshroomEntity, OcelotEntity, PandaEntity, PassiveEntity, SquidEntity, TameableEntity, VillagerEntity, WolfEntity",
                            ),
                            (
                                "Projectiles, Vehicles & Misc Entities (20)",
                                "AreaEffectCloudEntity, ArrowEntity, BoatEntity, EggEntity, EnderPearlEntity, Entity (walk/swim/splash), ExplosiveProjectileEntity, EyeOfEnderEntity, FireworkRocketEntity, FurnaceMinecartEntity, LivingEntity, LlamaSpitEntity, PersistentProjectileEntity, PlayerEntity, ShulkerBulletEntity, SnowballEntity, SpectralArrowEntity, ThrownEntity, TntEntity, TntMinecartEntity",
                            ),
                        ] {
                            ui.label(
                                RichText::new(cat)
                                    .monospace()
                                    .size(10.0)
                                    .strong()
                                    .color(Color32::from_rgb(130, 255, 175)),
                            );
                            ui.label(
                                RichText::new(items)
                                    .monospace()
                                    .size(9.5)
                                    .color(Color32::from_rgb(215, 215, 224)),
                            );
                            ui.add_space(4.0);
                        }
                    });
            });
        });
    });

    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut s.entity_spike_threshold, 1.0..=80.0, |v| format!("blockentities Spike: {v:.0}%"), sz); },
        |ui, sz| {
            let mut ram = s.ram_cap_mb as u32;
            if mc_slider_u32_fmt(ui, gui, &mut ram, 256..=16384, |v| format!("RAM Cap: {v} MB"), sz) {
                s.ram_cap_mb = ram as u64;
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Sequential Scan", &mut s.sequential_scan, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Auto-Scroll Matrix", &mut s.auto_scroll_matrix, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            let lbl = if s.prefer_dx12 { "DX12 (ARM64)" } else { "Vulkan" };
            if mc_cycle(ui, gui, "GPU Backend", lbl, sz).clicked() {
                s.prefer_dx12 = !s.prefer_dx12;
            }
        },
        |ui, sz| {
            let mut rows = s.max_matrix_rows as u32;
            if mc_slider_u32_fmt(ui, gui, &mut rows, 100..=50_000, |v| format!("Max Matrix Rows: {v}"), sz) {
                s.max_matrix_rows = rows as usize;
            }
        },
    );
    ui.add_space(6.0);
    let path_w = ui.available_width().min(540.0);
    let pad = ((ui.available_width() - path_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.label(RichText::new("Client JAR:").monospace().size(11.0).color(Color32::LIGHT_GRAY));
        ui.add(egui::TextEdit::singleline(&mut s.minecraft_jar_path).desired_width((path_w - 95.0).max(180.0)));
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.label(RichText::new("Java Exe:  ").monospace().size(11.0).color(Color32::LIGHT_GRAY));
        ui.add(egui::TextEdit::singleline(&mut s.java_exe_path).desired_width((path_w - 95.0).max(180.0)));
    });
    ui.add_space(8.0);
    mc_single_centered(ui, 240.0, |ui, sz| {
        if mc_button(ui, gui, "Apply to Scanner", sz, true).clicked() {
            *action = SettingsAction::ApplyToScanner;
        }
    });
}

/// Separate **StandardSettings** mod config tab — faithful to SpeedrunAPI `StandardSettings 2.3`
/// with search bar, global toggle, and per-option right-side ON/OFF toggles!
fn show_mod_standard_settings(
    ui: &mut Ui,
    gui: &McGuiTextures,
    s: &mut AppSettings,
    state: &mut SettingsViewState,
    action: &mut SettingsAction,
) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let w = ui.available_width().min(560.0);
        let pad = ((ui.available_width() - w) * 0.5).max(0.0);
        ui.add_space(pad);
        ui.add(
            egui::TextEdit::singleline(&mut state.std_search)
                .desired_width((w - 205.0).max(160.0))
                .hint_text("Search StandardSettings..."),
        );
        ui.add_space(6.0);
        if mc_button(ui, gui, "Import Prism MCSR", Vec2::new(195.0, 22.0), true).clicked() {
            *action = SettingsAction::ImportMcsr(state.mcsr_dir.clone());
        }
    });
    ui.add_space(8.0);

    let std = &mut s.standard;
    let q = state.std_search.trim().to_lowercase();
    let show = |name: &str| q.is_empty() || name.to_lowercase().contains(&q);

    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Toggle StandardSettings", &mut std.toggle_standard_settings, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Toggle All", &mut std.toggle_all, sz); },
    );

    if show("fov") {
        let lbl = format!("FOV: {}", StandardSettings::fov_label(std.fov));
        mc_std_row(ui, gui, "FOV", &mut std.fov_on_world_join.enabled, |ui, sz| {
            if mc_slider_f32(ui, gui, &mut std.fov, 30.0..=110.0, &lbl, sz) {
                s.fov_deg = std.fov;
            }
        });
    }
    if show("render distance") {
        let lbl = format!("Render Distance: {:.0}", std.render_distance);
        mc_std_row(ui, gui, "Render Distance", &mut std.render_distance_on_world_join.enabled, |ui, sz| {
            mc_slider_f32(ui, gui, &mut std.render_distance, 2.0..=32.0, &lbl, sz);
        });
    }
    if show("brightness gamma") {
        let lbl = format!("Brightness: {}", StandardSettings::gamma_label(std.gamma));
        mc_single_centered(ui, 440.0, |ui, sz| {
            mc_slider_f32(ui, gui, &mut std.gamma, 0.0..=1.0, &lbl, sz);
        });
    }
    if show("entity distance") {
        let lbl = format!("Entity Distance: {:.0}%", std.entity_distance_scaling * 100.0);
        mc_std_row(ui, gui, "Entity Distance", &mut std.entity_distance_scaling_on_world_join.enabled, |ui, sz| {
            mc_slider_f32(ui, gui, &mut std.entity_distance_scaling, 0.5..=5.0, &lbl, sz);
        });
    }
    if show("gui scale") {
        let lbl = if std.gui_scale == 0 { "Auto".to_string() } else { format!("{}", std.gui_scale) };
        mc_std_row(ui, gui, "GUI Scale", &mut std.gui_scale_on_world_join.enabled, |ui, sz| {
            if mc_cycle(ui, gui, "GUI Scale", &lbl, sz).clicked() {
                std.gui_scale = (std.gui_scale + 1) % 5;
            }
        });
    }
    if show("perspective") {
        let lbl = match std.perspective.value {
            0 => "First Person",
            1 => "Third Person Back",
            _ => "Third Person Front",
        };
        mc_std_row(ui, gui, "Perspective", &mut std.perspective.enabled, |ui, sz| {
            if mc_cycle(ui, gui, "Perspective", lbl, sz).clicked() {
                std.perspective.value = (std.perspective.value + 1) % 3;
            }
        });
    }
    if show("hitboxes") {
        mc_std_row(ui, gui, "Hitboxes", &mut std.hitboxes.enabled, |ui, sz| {
            mc_toggle(ui, gui, "Hitboxes", &mut std.hitboxes.value, sz);
        });
    }
    if show("chunk borders") {
        mc_std_row(ui, gui, "Chunk Borders", &mut std.chunkborders.enabled, |ui, sz| {
            mc_toggle(ui, gui, "Chunk Borders", &mut std.chunkborders.value, sz);
        });
    }
    if show("f1") {
        mc_std_row(ui, gui, "F1 Mode", &mut std.f1.enabled, |ui, sz| {
            mc_toggle(ui, gui, "F1", &mut std.f1.value, sz);
        });
    }
    if show("sneaking") {
        mc_std_row(ui, gui, "Sneaking", &mut std.sneaking.enabled, |ui, sz| {
            mc_toggle(ui, gui, "Sneaking", &mut std.sneaking.value, sz);
        });
    }
    if show("sprinting") {
        mc_std_row(ui, gui, "Sprinting", &mut std.sprinting.enabled, |ui, sz| {
            mc_toggle(ui, gui, "Sprinting", &mut std.sprinting.value, sz);
        });
    }
    if show("pie directory") {
        let row_w = ui.available_width().min(560.0);
        let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.label(RichText::new("Pie Directory").monospace().size(11.0).color(Color32::WHITE));
            ui.add(egui::TextEdit::singleline(&mut std.pie_directory.value).desired_width(240.0));
            mc_toggle(ui, gui, "", &mut std.pie_directory.enabled, Vec2::new(72.0, 26.0));
        });
        ui.add_space(5.0);
    }
    if show("f3 esc") || show("auto") {
        mc_two_col(
            ui,
            |ui, sz| { mc_toggle(ui, gui, "Auto F3+Esc", &mut std.auto_f3_esc, sz); },
            |ui, sz| {
                let lbl = format!("First F3+Esc Delay: {}", std.first_auto_f3_esc_delay);
                mc_slider_i32(ui, gui, &mut std.first_auto_f3_esc_delay, 0..=100, &lbl, sz);
            },
        );
    }
    if show("resize") || show("culling") {
        mc_two_col(
            ui,
            |ui, sz| { mc_toggle(ui, gui, "Trigger On Resize", &mut std.trigger_on_resize, sz); },
            |ui, sz| { mc_toggle(ui, gui, "Entity Culling", &mut std.entity_culling, sz); },
        );
    }
}

fn mc_std_row(
    ui: &mut Ui,
    gui: &McGuiTextures,
    _name: &str,
    enabled_on_join: &mut bool,
    add_widget: impl FnOnce(&mut Ui, Vec2),
) {
    let row_w = ui.available_width().min(560.0);
    let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
    let widget_w = (row_w - 82.0).max(160.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        add_widget(ui, Vec2::new(widget_w, 26.0));
        ui.add_space(6.0);
        mc_toggle(ui, gui, "", enabled_on_join, Vec2::new(76.0, 26.0))
            .on_hover_text("Enable/Disable resetting this setting on world join");
    });
    ui.add_space(5.0);
}

/// Separate **WorldPreview** mod config tab — exact `worldpreview.json` options PLUS
/// `Show Back Preview` and `Mirror Front Settings` toggle!
fn show_mod_world_preview(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let wp = &mut s.world_preview;
    ui.add_space(8.0);

    // Original WorldPreview 6.3.1+1.16.1 config options
    mc_two_col(
        ui,
        |ui, sz| {
            mc_slider_u32_fmt(
                ui,
                gui,
                &mut wp.chunk_distance,
                2..=32,
                |v| format!("Chunk Distance: {v}"),
                sz,
            );
        },
        |ui, sz| {
            mc_slider_u32_fmt(
                ui,
                gui,
                &mut wp.instant_render_distance,
                1..=5,
                |v| format!("Instant Render Distance: {v}"),
                sz,
            );
        },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            mc_slider_u32_fmt(
                ui,
                gui,
                &mut wp.data_limit,
                1..=500,
                |v| format!("Data Limit: {v}"),
                sz,
            );
        },
        |ui, sz| {
            mc_toggle(ui, gui, "Fog", &mut wp.fog_enabled, sz);
        },
    );
    mc_single_centered(ui, 274.0, |ui, sz| {
        mc_toggle(ui, gui, "Show Hotbar [F1]", &mut wp.show_hotbar, sz);
    });

    ui.add_space(8.0);
    // High-quality preview resolution selector + editable W x H (up to 1920x1080!)
    let row_w = ui.available_width().min(560.0);
    let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        let lbl = format!("Quality Res: {}x{}", wp.preview_width, wp.preview_height);
        if mc_cycle(ui, gui, "", &lbl, Vec2::new(260.0, 28.0)).clicked() {
            let next = match (wp.preview_width, wp.preview_height) {
                (320, 180) => (480, 270),
                (480, 270) => (640, 360),
                (640, 360) => (960, 540),
                (960, 540) => (1280, 720),
                (1280, 720) => (1920, 1080),
                _ => (320, 180),
            };
            wp.preview_width = next.0;
            wp.preview_height = next.1;
        }
        ui.add_space(14.0);
        ui.add(egui::DragValue::new(&mut wp.preview_width).range(64..=1920).speed(16));
        ui.label(RichText::new("x").monospace().color(Color32::WHITE));
        ui.add(egui::DragValue::new(&mut wp.preview_height).range(36..=1080).speed(9));
    });
    ui.add_space(4.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Click Quality Res to cycle 320×180 → 480×270 → 640×360 → 960×540 → 1280×720 → 1920×1080")
                .monospace()
                .size(9.5)
                .color(Color32::from_rgb(175, 175, 185)),
        );
    });

    // Front Preview camera controls
    ui.add_space(6.0);
    mc_shadow_text(
        ui,
        Pos2::new(ui.max_rect().center().x, ui.cursor().min.y + 8.0),
        Align2::CENTER_CENTER,
        "Front Preview",
        13.0,
        Color32::from_rgb(255, 255, 160),
    );
    ui.add_space(18.0);
    mc_two_col(
        ui,
        |ui, sz| {
            mc_slider_f32_fmt(
                ui,
                gui,
                &mut wp.pitch_deg,
                -45.0..=45.0,
                |v| format!("Pitch: {v:.0}°"),
                sz,
            );
        },
        |ui, sz| {
            mc_slider_f32_fmt(
                ui,
                gui,
                &mut wp.eye_height,
                1.6..=10.0,
                |v| format!("Eye Height: {v:.1}m"),
                sz,
            );
        },
    );
    mc_two_col(
        ui,
        |ui, sz| {
            mc_toggle(ui, gui, "Auto-Aim Structure", &mut wp.auto_aim_structure, sz);
        },
        |ui, sz| {
            mc_slider_f32_fmt(ui, gui, &mut wp.front_yaw_deg, -180.0..=180.0, |v| format!("Front Yaw: {v:.0}°"), sz);
        },
    );

    // Back Preview (PieQueue addition: ON/OFF + Mirror Front Settings toggle!)
    ui.add_space(10.0);
    mc_shadow_text(
        ui,
        Pos2::new(ui.max_rect().center().x, ui.cursor().min.y + 8.0),
        Align2::CENTER_CENTER,
        "Back Preview (Same Seed)",
        13.0,
        Color32::from_rgb(130, 255, 175),
    );
    ui.add_space(18.0);
    mc_two_col(
        ui,
        |ui, sz| {
            mc_toggle(ui, gui, "Back Preview", &mut wp.show_back_preview, sz);
        },
        |ui, sz| {
            mc_toggle(ui, gui, "Mirror Front Settings", &mut wp.mirror_front_settings, sz);
        },
    );

    if wp.show_back_preview && !wp.mirror_front_settings {
        ui.add_space(4.0);
        mc_two_col(
            ui,
            |ui, sz| {
                mc_slider_f32_fmt(ui, gui, &mut wp.back_fov_deg, 30.0..=110.0, |v| format!("Back FOV: {}", StandardSettings::fov_label(v)), sz);
            },
            |ui, sz| {
                mc_slider_f32_fmt(ui, gui, &mut wp.back_gamma, 0.0..=1.0, |v| format!("Back Brightness: {}", StandardSettings::gamma_label(v)), sz);
            },
        );
        mc_two_col(
            ui,
            |ui, sz| {
                mc_slider_f32_fmt(
                    ui,
                    gui,
                    &mut wp.back_pitch_deg,
                    -45.0..=45.0,
                    |v| format!("Back Pitch: {v:.0}°"),
                    sz,
                );
            },
            |ui, sz| {
                mc_slider_f32_fmt(
                    ui,
                    gui,
                    &mut wp.back_eye_height,
                    1.6..=10.0,
                    |v| format!("Back Eye Height: {v:.1}m"),
                    sz,
                );
            },
        );
        mc_single_centered(ui, 274.0, |ui, sz| {
            mc_toggle(ui, gui, "Back Fog", &mut wp.back_fog_enabled, sz);
        });
    } else if wp.show_back_preview {
        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Back preview mirrors Front FOV, Pitch, Eye Height, Brightness, and Fog.")
                    .monospace()
                    .size(10.5)
                    .color(Color32::from_rgb(175, 220, 185)),
            );
        });
    }
}

/// Separate **SeedQueue** mod config tab (all 9 SeedQueue categories + 14 keybinds in MC style).
fn show_mod_seedqueue(
    ui: &mut Ui,
    gui: &McGuiTextures,
    s: &mut AppSettings,
    state: &mut SettingsViewState,
) {
    ui.add_space(4.0);
    // Sub-tabs row
    ui.horizontal(|ui| {
        let total = SeedQueueSubTab::ALL.len() as f32 * 98.0 + (SeedQueueSubTab::ALL.len() - 1) as f32 * 6.0;
        let pad = ((ui.available_width() - total) * 0.5).max(0.0);
        ui.add_space(pad);
        ui.spacing_mut().item_spacing.x = 6.0;
        for &t in SeedQueueSubTab::ALL {
            if mc_button(ui, gui, t.label(), Vec2::new(98.0, 22.0), state.sq_tab != t).clicked() {
                state.sq_tab = t;
                state.rebinding_id = None;
            }
        }
    });
    ui.add_space(10.0);

    match state.sq_tab {
        SeedQueueSubTab::Queue => {
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.queue.max_capacity, 0..=30, |v| format!("Max Queued: {v}"), sz); },
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.queue.max_concurrently, 0..=30, |v| format!("Max Gen (Off-Wall): {v}"), sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.queue.max_concurrently_on_wall, 1..=30, |v| format!("Max Gen (Wall): {v}"), sz); },
                |ui, sz| {
                    let mut pct = s.queue.max_world_generation_percentage as u32;
                    if mc_slider_u32_fmt(ui, gui, &mut pct, 0..=100, |v| format!("Max World Gen: {v}%"), sz) {
                        s.queue.max_world_generation_percentage = pct as u8;
                    }
                },
            );
            mc_single_centered(ui, 300.0, |ui, sz| {
                mc_toggle(ui, gui, "Resume On Filled Queue", &mut s.queue.resume_on_filled_queue, sz);
            });
        }
        SeedQueueSubTab::Wall => {
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Use Wall Screen", &mut s.wall.use_wall, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Bypass Wall", &mut s.wall.bypass_wall, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.wall.rows, 1..=6, |v| format!("Rows: {v}"), sz); },
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.wall.columns, 1..=6, |v| format!("Columns: {v}"), sz); },
            );
            // Exact SeedQueue "Simulated Window Size  [1920] x [1111]" editable boxes!
            let row_w = ui.available_width().min(560.0);
            let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.allocate_ui_with_layout(
                    Vec2::new(260.0, 28.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new("Simulated Window Size")
                                .monospace()
                                .size(12.5)
                                .color(Color32::WHITE),
                        );
                    },
                );
                ui.add_space(12.0);
                let mut w_str = s.wall.simulated_window_size.width.to_string();
                let mut h_str = s.wall.simulated_window_size.height.to_string();
                let w_edit = ui.add(
                    egui::TextEdit::singleline(&mut w_str)
                        .desired_width(114.0)
                        .font(egui::FontId::monospace(13.0))
                        .align(egui::Align2::CENTER_CENTER),
                );
                if w_edit.changed() {
                    if let Ok(n) = w_str.trim().parse::<u32>() {
                        s.wall.simulated_window_size.width = n.min(16384);
                        if let Some(a) = s.wall.simulated_window_size.aspect_ratio() {
                            s.stretched_aspect = a.clamp(0.1, 8.0);
                        }
                    }
                }
                ui.label(RichText::new("x").monospace().size(13.0).color(Color32::WHITE));
                let h_edit = ui.add(
                    egui::TextEdit::singleline(&mut h_str)
                        .desired_width(114.0)
                        .font(egui::FontId::monospace(13.0))
                        .align(egui::Align2::CENTER_CENTER),
                );
                if h_edit.changed() {
                    if let Ok(n) = h_str.trim().parse::<u32>() {
                        s.wall.simulated_window_size.height = n.min(16384);
                        if let Some(a) = s.wall.simulated_window_size.aspect_ratio() {
                            s.stretched_aspect = a.clamp(0.1, 8.0);
                        }
                    }
                }
            });
            ui.add_space(6.0);
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.wall.reset_cooldown_ms, 0..=1000, |v| format!("Reset Cooldown: {v}ms"), sz); },
                |ui, sz| {
                    let mut vol = s.wall.sound_volume as u32;
                    if mc_slider_u32_fmt(ui, gui, &mut vol, 0..=100, |v| format!("Sound Volume: {v}%"), sz) {
                        s.wall.sound_volume = vol as u8;
                    }
                },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Wait For Preview", &mut s.wall.wait_for_preview_setup, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Show Pause Menu", &mut s.wall.show_pause_menu, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Smart Switch", &mut s.wall.smart_switch, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Replace Locked", &mut s.wall.replace_locked_instances, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| {
                    if mc_cycle(ui, gui, "Fill Order", s.wall.main_fill_order.label(), sz).clicked() {
                        s.wall.main_fill_order = match s.wall.main_fill_order {
                            MainFillOrder::Forward => MainFillOrder::Backward,
                            MainFillOrder::Backward => MainFillOrder::Random,
                            MainFillOrder::Random => MainFillOrder::Forward,
                        };
                    }
                },
                |ui, sz| {
                    if mc_cycle(ui, gui, "Dual Layout", s.wall.dual_view_layout.label(), sz).clicked() {
                        s.wall.dual_view_layout = match s.wall.dual_view_layout {
                            DualViewLayout::SideBySide => DualViewLayout::Stacked,
                            DualViewLayout::Stacked => DualViewLayout::SideBySide,
                        };
                    }
                },
            );
        }
        SeedQueueSubTab::Performance => {
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.performance.wall_fps, 1..=255, |v| format!("Wall FPS: {v}"), sz); },
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.performance.preview_fps, 1..=255, |v| format!("Preview FPS: {v}"), sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Freeze Locked", &mut s.performance.freeze_locked_previews, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Reduce Level List", &mut s.performance.reduce_level_list, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "LazyStronghold", &mut s.performance.lazy_stronghold, sz); },
                |ui, sz| { mc_toggle(ui, gui, "FastReset", &mut s.performance.fast_reset, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "LazyDFU", &mut s.performance.lazy_dfu, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Lithium Math", &mut s.performance.lithium_math, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Sodium Meshing", &mut s.performance.sodium_meshing, sz); },
                |ui, sz| { mc_toggle(ui, gui, "FerriteCore Compact", &mut s.performance.ferrite_compact, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Atum Auto-Scan", &mut s.performance.atum_auto_scan, sz); },
                |ui, sz| {
                    if mc_cycle(ui, gui, "Lighting", s.performance.lighting_mode.label(), sz).clicked() {
                        s.performance.lighting_mode = match s.performance.lighting_mode {
                            LightingMode::Off => LightingMode::Fast,
                            LightingMode::Fast => LightingMode::Full,
                            LightingMode::Full => LightingMode::Off,
                        };
                    }
                },
            );
        }
        SeedQueueSubTab::Keybinds => {
            show_keybinds(ui, gui, s, state);
        }
        SeedQueueSubTab::Threading => {
            if !s.advanced.show_advanced_settings {
                ui.add_space(12.0);
                mc_single_centered(ui, 300.0, |ui, sz| {
                    if mc_button(ui, gui, "Unlock Advanced Threading...", sz, true).clicked() {
                        state.pending_advanced_confirm = true;
                    }
                });
                if state.pending_advanced_confirm {
                    let (confirm, cancel) = mc_two_col_pair(
                        ui,
                        |ui, sz| mc_button(ui, gui, "Confirm Unlock", sz, true).clicked(),
                        |ui, sz| mc_button(ui, gui, "Cancel", sz, true).clicked(),
                    );
                    if confirm {
                        s.advanced.show_advanced_settings = true;
                        state.pending_advanced_confirm = false;
                    } else if cancel {
                        state.pending_advanced_confirm = false;
                    }
                }
            } else {
                mc_two_col(
                    ui,
                    |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.threading.background_executor_threads, 0..=32, |v| format!("BG Threads (0=Auto): {v}"), sz); },
                    |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.threading.wall_executor_threads, 0..=32, |v| format!("Wall Threads (0=Auto): {v}"), sz); },
                );
                mc_two_col(
                    ui,
                    |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.threading.chunk_update_threads, 0..=8, |v| format!("Chunk Threads (0=Auto): {v}"), sz); },
                    |ui, sz| {
                        let mut t = s.threads as u32;
                        if mc_slider_u32_fmt(ui, gui, &mut t, 0..=32, |v| format!("Scanner Threads: {v}"), sz) {
                            s.threads = t as usize;
                        }
                    },
                );
            }
        }
        SeedQueueSubTab::MiscDebug => {
            mc_two_col(
                ui,
                |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut s.misc.benchmark_resets, 10..=5000, |v| format!("Benchmark Resets: {v}"), sz); },
                |ui, sz| { mc_toggle(ui, gui, "Check Min Memory", &mut s.troubleshooting.check_min_memory, sz); },
            );
            mc_two_col(
                ui,
                |ui, sz| { mc_toggle(ui, gui, "Show Debug Menu", &mut s.debug.show_debug_menu, sz); },
                |ui, sz| { mc_toggle(ui, gui, "Show Chunk Maps", &mut s.debug.show_chunk_maps, sz); },
            );
            mc_single_centered(ui, 274.0, |ui, sz| {
                mc_toggle(ui, gui, "Use Watchdog", &mut s.debug.use_watchdog, sz);
            });
        }
    }
}

fn show_keybinds(
    ui: &mut Ui,
    gui: &McGuiTextures,
    s: &mut AppSettings,
    state: &mut SettingsViewState,
) {
    if let Some(target_id) = state.rebinding_id {
        let captured = ui.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, pressed: true, .. } = ev {
                    return Some(key_to_name(*key).to_string());
                }
            }
            None
        });
        if let Some(key_name) = captured {
            for (id, _, bind) in s.wall.keybinds.all_bindings_mut() {
                if id == target_id {
                    bind.primary = if key_name == "Backspace" { None } else { Some(key_name) };
                    break;
                }
            }
            state.rebinding_id = None;
        }
    }

    let conflicts = s.wall.keybinds.find_conflicts();
    if !conflicts.is_empty() {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("⚠ {} Keybind Conflict(s)!", conflicts.len()))
                    .monospace()
                    .color(Color32::from_rgb(255, 110, 110)),
            );
        });
        ui.add_space(4.0);
    }

    let mut toggle_rebind: Option<&'static str> = None;
    let mut clear_id: Option<&'static str> = None;

    for (id, label, bind) in s.wall.keybinds.all_bindings() {
        let is_listening = state.rebinding_id == Some(id);
        let row_w = ui.available_width().min(540.0);
        let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.allocate_ui_with_layout(
                Vec2::new(220.0, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(RichText::new(label).monospace().size(11.5).color(Color32::WHITE));
                },
            );
            let btn_lbl = if is_listening {
                "> Press key... <".to_string()
            } else {
                bind.display_string()
            };
            if mc_button(ui, gui, &btn_lbl, Vec2::new(190.0, 24.0), true).clicked() {
                toggle_rebind = Some(id);
            }
            ui.add_space(6.0);
            if mc_button(ui, gui, "Clear", Vec2::new(72.0, 24.0), bind.is_bound()).clicked() {
                clear_id = Some(id);
            }
        });
        ui.add_space(3.0);
    }

    if let Some(id) = toggle_rebind {
        state.rebinding_id = if state.rebinding_id == Some(id) { None } else { Some(id) };
    }
    if let Some(id) = clear_id {
        for (bid, _, bind) in s.wall.keybinds.all_bindings_mut() {
            if bid == id {
                bind.primary = None;
                break;
            }
        }
    }
}

/// Separate **Sodium** mod config tab.
fn show_mod_sodium(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let sod = &mut s.sodium;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Vignette", &mut sod.enable_vignette, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Chunk Multidraw", &mut sod.use_chunk_multidraw, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Block Face Culling", &mut sod.use_block_face_culling, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Compact Vertex Format", &mut sod.use_compact_vertex_format, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Fog Occlusion", &mut sod.use_fog_occlusion, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Entity Culling", &mut sod.use_entity_culling, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Particle Culling", &mut sod.use_particle_culling, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Animate Visible Only", &mut sod.animate_only_visible_textures, sz); },
    );
    mc_single_centered(ui, 274.0, |ui, sz| {
        mc_toggle(ui, gui, "Planar Fog", &mut sod.use_planar_fog, sz);
    });
}

/// Separate **FastReset** mod config tab (`fast_reset.json`).
fn show_mod_fast_reset(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let fr = &mut s.fast_reset;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| {
            if mc_cycle(ui, gui, "Button Location", &fr.button_location, sz).clicked() {
                fr.button_location = match fr.button_location.as_str() {
                    "BOTTOM_RIGHT" => "TOP_LEFT".to_string(),
                    "TOP_LEFT" => "TOP_RIGHT".to_string(),
                    "TOP_RIGHT" => "REPLACE_SQ".to_string(),
                    _ => "BOTTOM_RIGHT".to_string(),
                };
            }
        },
        |ui, sz| {
            mc_slider_u32_fmt(
                ui,
                gui,
                &mut fr.always_save_after,
                0..=1000,
                |v| format!("Always Save After: {v}"),
                sz,
            );
        },
    );
}

/// Separate **Atum** mod config tab (`atum.json`).
fn show_mod_atum(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let a = &mut s.atum;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| {
            if mc_cycle(ui, gui, "Game Mode", &a.game_mode, sz).clicked() {
                a.game_mode = match a.game_mode.as_str() {
                    "SURVIVAL" => "HARDCORE".to_string(),
                    "HARDCORE" => "CREATIVE".to_string(),
                    _ => "SURVIVAL".to_string(),
                };
            }
        },
        |ui, sz| {
            if mc_cycle(ui, gui, "Difficulty", &a.difficulty, sz).clicked() {
                a.difficulty = match a.difficulty.as_str() {
                    "PEACEFUL" => "EASY".to_string(),
                    "EASY" => "NORMAL".to_string(),
                    "NORMAL" => "HARD".to_string(),
                    _ => "PEACEFUL".to_string(),
                };
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Generate Structures", &mut a.structures, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Bonus Chest", &mut a.bonus_chest, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Allow Cheats", &mut a.cheats_enabled, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Demo Mode", &mut a.demo_mode, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Hotkey Only", &mut a.hotkey_only, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Safe Hotkey", &mut a.safe_hotkey, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Illegal Settings Warning", &mut a.illegal_settings_warning, sz); },
        |ui, sz| {
            if mc_cycle(ui, gui, "World Type", &a.generator_type, sz).clicked() {
                a.generator_type = match a.generator_type.as_str() {
                    "DEFAULT" => "FLAT".to_string(),
                    "FLAT" => "LARGE_BIOMES".to_string(),
                    "LARGE_BIOMES" => "AMPLIFIED".to_string(),
                    _ => "DEFAULT".to_string(),
                };
            }
        },
    );
    let row_w = ui.available_width().min(560.0);
    let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.label(RichText::new("Set Seed (blank = random):").monospace().size(11.0).color(Color32::WHITE));
        ui.add(egui::TextEdit::singleline(&mut a.seed).desired_width((row_w - 200.0).max(160.0)));
    });
}

/// Separate **Force Port Mod** config tab (`forceport.json`).
fn show_mod_force_port(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let mut port = s.force_port.port as u32;
    ui.add_space(16.0);
    mc_single_centered(ui, 320.0, |ui, sz| {
        if mc_slider_u32_fmt(ui, gui, &mut port, 1024..=65535, |v| format!("LAN Port: {v}"), sz) {
            s.force_port.port = port as u16;
        }
    });
}

/// Separate **MCSR Fairplay** config tab (`mcsrfairplay.json`).
fn show_mod_fairplay(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    ui.add_space(16.0);
    mc_single_centered(ui, 340.0, |ui, sz| {
        mc_toggle(ui, gui, "Save Reversion Mode", &mut s.mcsr_fairplay.save_reversion_mode, sz);
    });
}

/// Separate **SleepBackground** mod config tab (`sleepbackground.json`).
fn show_mod_sleep_bg(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let sb = &mut s.sleep_background;
    ui.add_space(8.0);
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Background FPS", &mut sb.background_enabled, sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.background_frame_limit, 1..=260, |v| format!("BG Limit: {v} fps"), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Loading Screen FPS", &mut sb.loading_screen_enabled, sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.loading_screen_frame_limit, 1..=260, |v| format!("Loading Limit: {v} fps"), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "World Setup FPS", &mut sb.world_setup_enabled, sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.world_setup_frame_limit, 1..=260, |v| format!("Setup Limit: {v} fps"), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.world_setup_max_ticks, 1..=600, |v| format!("Setup Max Ticks: {v}"), sz); },
        |ui, sz| { mc_toggle(ui, gui, "Locked Instance FPS", &mut sb.locked_instance_enabled, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.locked_instance_frame_limit, 1..=260, |v| format!("Locked Limit: {v} fps"), sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.locked_instance_tick_interval, 1..=200, |v| format!("Locked Tick Int: {v}"), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Loading Tick Interval", &mut sb.loading_tick_enabled, sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.loading_tick_interval, 1..=100, |v| format!("Loading Tick: {v}"), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Log Interval", &mut sb.log_enabled, sz); },
        |ui, sz| { mc_slider_u32_fmt(ui, gui, &mut sb.log_interval, 50..=5000, |v| format!("Log Int: {v}ms"), sz); },
    );
}

/// Separate **SpeedRunIGT** mod config tab (timer RTA/IGT shown when playing).
fn show_mod_speedrun_igt(ui: &mut Ui, gui: &McGuiTextures, s: &mut AppSettings) {
    let igt = &mut s.speedrun_igt;
    ui.add_space(10.0);
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Timer Enabled", &mut igt.enabled, sz); },
        |ui, sz| {
            if mc_cycle(ui, gui, "Category", &igt.category, sz).clicked() {
                igt.category = match igt.category.as_str() {
                    "ANY" => "ALL_ADVANCEMENTS".to_string(),
                    "ALL_ADVANCEMENTS" => "ALL_ACHIEVEMENTS".to_string(),
                    "ALL_ACHIEVEMENTS" => "HALF".to_string(),
                    _ => "ANY".to_string(),
                };
            }
        },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Show IGT", &mut igt.show_igt, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Show RTA", &mut igt.show_rta, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_toggle(ui, gui, "Show Milliseconds", &mut igt.show_millis, sz); },
        |ui, sz| { mc_toggle(ui, gui, "Hide Until Start", &mut igt.hide_until_start, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut igt.timer_scale, 0.5..=3.0, |v| format!("Timer Scale: {v:.1}x"), sz); },
        |ui, sz| { mc_toggle(ui, gui, "Lock On Pause", &mut igt.lock_timer_on_pause, sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut igt.igt_x, 0.0..=1.0, |v| format!("IGT X: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut igt.igt_y, 0.0..=1.0, |v| format!("IGT Y: {:.0}%", v * 100.0), sz); },
    );
    mc_two_col(
        ui,
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut igt.rta_x, 0.0..=1.0, |v| format!("RTA X: {:.0}%", v * 100.0), sz); },
        |ui, sz| { mc_slider_f32_fmt(ui, gui, &mut igt.rta_y, 0.0..=1.0, |v| format!("RTA Y: {:.0}%", v * 100.0), sz); },
    );
}
