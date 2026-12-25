//! Complete settings persistence covering all 9 SeedQueue categories,
//! all 14 multi-key bindings, MCSR optimization toggles, and PieChart/Scanner settings.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Default local path to the Minecraft 1.16.1 client JAR (read-only asset & reference source).
pub const DEFAULT_MINECRAFT_JAR_PATH: &str =
    r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";

/// Default local path to the portable JDK 21 executable.
pub const DEFAULT_JAVA_EXE_PATH: &str =
    r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\tools\jdk-21.0.13.1+2\bin\java.exe";

/// Default stretched aspect ratio (16:9).
pub const DEFAULT_STRETCHED_ASPECT: f32 = 16.0 / 9.0;

/// Quake Pro FOV in degrees.
pub const QUAKE_PRO_FOV_DEG: f32 = 110.0;

/// Fill order for populating slots in SeedQueue's `main` wall group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MainFillOrder {
    #[default]
    Forward,
    Backward,
    Random,
}

impl MainFillOrder {
    pub const ALL: &'static [Self] = &[Self::Forward, Self::Backward, Self::Random];

    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "Forward",
            Self::Backward => "Backward",
            Self::Random => "Random",
        }
    }
}

/// Dual Front+Back preview split orientation on Screen 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DualViewLayout {
    #[default]
    SideBySide,
    Stacked,
}

impl DualViewLayout {
    pub const ALL: &'static [Self] = &[Self::SideBySide, Self::Stacked];

    pub fn label(self) -> &'static str {
        match self {
            Self::SideBySide => "Side-by-Side",
            Self::Stacked => "Stacked",
        }
    }
}

/// Lighting mode emulated for preview rendering (Starlight vs Phosphor vs Off).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LightingMode {
    Off,
    #[default]
    Fast,
    Full,
}

impl LightingMode {
    pub const ALL: &'static [Self] = &[Self::Off, Self::Fast, Self::Full];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Fast => "Fast (Starlight-style)",
            Self::Full => "Full (Sky + Block)",
        }
    }
}

/// Virtual resolution used by SeedQueue previews (`0` = match host window).
/// Values `<= 90 x 90` with `wait_for_preview_setup == false` activate Chunkmap Resetting Mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SimulatedWindowSize {
    pub width: u32,
    pub height: u32,
}

impl SimulatedWindowSize {
    pub const NATIVE: Self = Self { width: 0, height: 0 };
    pub const RES_16_9: Self = Self { width: 1600, height: 900 };
    pub const RES_16_10: Self = Self { width: 1680, height: 1050 };
    pub const RES_4_3: Self = Self { width: 1280, height: 960 };
    pub const TALL: Self = Self { width: 384, height: 16384 };
    pub const CHUNKMAP: Self = Self { width: 90, height: 90 };

    pub fn clamp(&mut self) {
        self.width = self.width.min(16384);
        self.height = self.height.min(16384);
    }

    pub fn aspect_ratio(self) -> Option<f32> {
        if self.width > 0 && self.height > 0 {
            Some(self.width as f32 / self.height as f32)
        } else {
            None
        }
    }

    pub fn is_chunkmap_size(self) -> bool {
        self.width > 0 && self.height > 0 && self.width <= 90 && self.height <= 90
    }
}

/// 3-part SeedQueue multi-key binding (keyboard key or mouse button names).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MultiKeyBinding {
    pub primary: Option<String>,
    pub secondary: Vec<String>,
    pub blocking: Vec<String>,
}

impl MultiKeyBinding {
    pub fn key(name: &str) -> Self {
        Self {
            primary: Some(name.to_string()),
            secondary: Vec::new(),
            blocking: Vec::new(),
        }
    }

    pub fn unbound() -> Self {
        Self::default()
    }

    pub fn display_string(&self) -> String {
        let Some(ref primary) = self.primary else {
            return "Unbound".to_string();
        };
        let mut out = String::new();
        for s in &self.secondary {
            out.push_str(s);
            out.push('+');
        }
        out.push_str(primary);
        if !self.blocking.is_empty() {
            out.push_str(" (!");
            out.push_str(&self.blocking.join(","));
            out.push(')');
        }
        out
    }

    pub fn is_bound(&self) -> bool {
        self.primary.is_some()
    }

    /// Check whether this binding triggers given currently pressed key/button names.
    pub fn matches_trigger(&self, trigger: &str, held: &[String]) -> bool {
        let Some(ref primary) = self.primary else {
            return false;
        };
        if !primary.eq_ignore_ascii_case(trigger) {
            return false;
        }
        if !self
            .secondary
            .iter()
            .all(|req| held.iter().any(|h| h.eq_ignore_ascii_case(req)))
        {
            return false;
        }
        if self
            .blocking
            .iter()
            .any(|blk| held.iter().any(|h| h.eq_ignore_ascii_case(blk)))
        {
            return false;
        }
        true
    }
}

/// All 14 SeedQueue Wall keybindings (`SeedQueueKeyBindings.java`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeedQueueKeybinds {
    pub play: MultiKeyBinding,
    pub lock: MultiKeyBinding,
    pub reset: MultiKeyBinding,
    pub reset_all: MultiKeyBinding,
    pub focus_reset: MultiKeyBinding,
    pub reset_row: MultiKeyBinding,
    pub reset_column: MultiKeyBinding,
    pub play_next_lock: MultiKeyBinding,
    pub reset_last_lock: MultiKeyBinding,
    pub schedule_join: MultiKeyBinding,
    pub schedule_all: MultiKeyBinding,
    pub start_benchmark: MultiKeyBinding,
    pub cancel_benchmark: MultiKeyBinding,
    pub quit_wall: MultiKeyBinding,
}

impl Default for SeedQueueKeybinds {
    fn default() -> Self {
        Self {
            play: MultiKeyBinding::key("R"),
            lock: MultiKeyBinding::key("L"),
            reset: MultiKeyBinding::key("E"),
            reset_all: MultiKeyBinding::key("T"),
            focus_reset: MultiKeyBinding::key("F"),
            reset_row: MultiKeyBinding::unbound(),
            reset_column: MultiKeyBinding::unbound(),
            play_next_lock: MultiKeyBinding::unbound(),
            reset_last_lock: MultiKeyBinding::unbound(),
            schedule_join: MultiKeyBinding::unbound(),
            schedule_all: MultiKeyBinding::unbound(),
            start_benchmark: MultiKeyBinding::unbound(),
            cancel_benchmark: MultiKeyBinding::unbound(),
            quit_wall: MultiKeyBinding::key("Esc"),
        }
    }
}

impl SeedQueueKeybinds {
    pub fn reset_to_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn all_bindings(&self) -> [(&'static str, &'static str, &MultiKeyBinding); 14] {
        [
            ("play", "Play Instance", &self.play),
            ("lock", "Lock Instance", &self.lock),
            ("reset", "Reset Instance", &self.reset),
            ("reset_all", "Reset All", &self.reset_all),
            ("focus_reset", "Focus Reset", &self.focus_reset),
            ("reset_row", "Reset Row", &self.reset_row),
            ("reset_column", "Reset Column", &self.reset_column),
            ("play_next_lock", "Play Next Lock", &self.play_next_lock),
            ("reset_last_lock", "Reset Last Lock", &self.reset_last_lock),
            ("schedule_join", "Schedule Instance", &self.schedule_join),
            ("schedule_all", "Schedule All", &self.schedule_all),
            ("start_benchmark", "Start Benchmark", &self.start_benchmark),
            ("cancel_benchmark", "Stop Benchmark", &self.cancel_benchmark),
            ("quit_wall", "Quit Wall Screen", &self.quit_wall),
        ]
    }

    pub fn all_bindings_mut(&mut self) -> [(&'static str, &'static str, &mut MultiKeyBinding); 14] {
        [
            ("play", "Play Instance", &mut self.play),
            ("lock", "Lock Instance", &mut self.lock),
            ("reset", "Reset Instance", &mut self.reset),
            ("reset_all", "Reset All", &mut self.reset_all),
            ("focus_reset", "Focus Reset", &mut self.focus_reset),
            ("reset_row", "Reset Row", &mut self.reset_row),
            ("reset_column", "Reset Column", &mut self.reset_column),
            ("play_next_lock", "Play Next Lock", &mut self.play_next_lock),
            ("reset_last_lock", "Reset Last Lock", &mut self.reset_last_lock),
            ("schedule_join", "Schedule Instance", &mut self.schedule_join),
            ("schedule_all", "Schedule All", &mut self.schedule_all),
            ("start_benchmark", "Start Benchmark", &mut self.start_benchmark),
            ("cancel_benchmark", "Stop Benchmark", &mut self.cancel_benchmark),
            ("quit_wall", "Quit Wall Screen", &mut self.quit_wall),
        ]
    }

    /// Detect pairs of bindings that share the same primary key with identical secondary modifiers.
    pub fn find_conflicts(&self) -> Vec<(&'static str, &'static str, String)> {
        let bindings = self.all_bindings();
        let mut conflicts = Vec::new();
        for i in 0..bindings.len() {
            let (id_a, _, a) = bindings[i];
            let Some(ref pa) = a.primary else {
                continue;
            };
            for &(id_b, _, b) in &bindings[i + 1..] {
                let Some(ref pb) = b.primary else {
                    continue;
                };
                if pa.eq_ignore_ascii_case(pb) && a.secondary == b.secondary {
                    conflicts.push((id_a, id_b, pa.clone()));
                }
            }
        }
        conflicts
    }
}

/// Category 1: Queue Settings (`queue`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueSettings {
    /// Max seeds kept queued (`0..=30`, `0` = Auto/Off).
    pub max_capacity: u32,
    /// Max seeds generating concurrently while not on the Wall Screen (`0..=30`, `0` = Auto).
    pub max_concurrently: u32,
    /// Max seeds generating concurrently while viewing the Wall Screen (`1..=30`).
    pub max_concurrently_on_wall: u32,
    /// Pauses unlocked seed generation at this percentage (`0..=100`).
    pub max_world_generation_percentage: u8,
    /// Overrides `max_world_generation_percentage` once queue reaches `max_capacity`.
    pub resume_on_filled_queue: bool,
}

impl Default for QueueSettings {
    fn default() -> Self {
        Self {
            max_capacity: 16,
            max_concurrently: 0,
            max_concurrently_on_wall: 4,
            max_world_generation_percentage: 100,
            resume_on_filled_queue: false,
        }
    }
}

impl QueueSettings {
    pub fn clamp(&mut self) {
        self.max_capacity = self.max_capacity.min(30);
        self.max_concurrently = self.max_concurrently.min(30);
        self.max_concurrently_on_wall = self.max_concurrently_on_wall.clamp(1, 30);
        self.max_world_generation_percentage = self.max_world_generation_percentage.min(100);
    }

    /// Upstream SeedQueue RAM check formula: `1800 + (maxCapacity * 180) + 128` MiB.
    pub fn recommended_min_ram_mb(&self) -> u32 {
        1800 + self.max_capacity.saturating_mul(180) + 128
    }
}

/// Category 2: Wall Screen Settings (`wall`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallSettings {
    pub use_wall: bool,
    pub rows: u32,
    pub columns: u32,
    pub simulated_window_size: SimulatedWindowSize,
    pub reset_cooldown_ms: u32,
    pub show_pause_menu: bool,
    pub wait_for_preview_setup: bool,
    pub bypass_wall: bool,
    pub smart_switch: bool,
    pub sound_volume: u8,
    pub dual_view_layout: DualViewLayout,
    pub main_fill_order: MainFillOrder,
    pub replace_locked_instances: bool,
    pub keybinds: SeedQueueKeybinds,
}

impl Default for WallSettings {
    fn default() -> Self {
        Self {
            use_wall: true,
            rows: 2,
            columns: 2,
            simulated_window_size: SimulatedWindowSize::NATIVE,
            reset_cooldown_ms: 150,
            show_pause_menu: false,
            wait_for_preview_setup: true,
            bypass_wall: false,
            smart_switch: false,
            sound_volume: 100,
            dual_view_layout: DualViewLayout::SideBySide,
            main_fill_order: MainFillOrder::Forward,
            replace_locked_instances: true,
            keybinds: SeedQueueKeybinds::default(),
        }
    }
}

impl WallSettings {
    pub fn clamp(&mut self) {
        self.rows = self.rows.clamp(1, 10);
        self.columns = self.columns.clamp(1, 10);
        self.simulated_window_size.clamp();
        self.reset_cooldown_ms = self.reset_cooldown_ms.min(1000);
        self.sound_volume = self.sound_volume.min(100);
    }

    pub fn grid_size(&self) -> usize {
        (self.rows as usize) * (self.columns as usize)
    }

    /// Upstream chunkmap resetting mode condition.
    pub fn is_chunkmap_mode(&self) -> bool {
        !self.wait_for_preview_setup && self.simulated_window_size.is_chunkmap_size()
    }
}

/// Category 3: Performance Settings (`performance`) + MCSR optimization toggles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceSettings {
    pub wall_fps: u32,
    pub preview_fps: u32,
    /// `-1` = Auto, `0..=30` explicit off-screen preparing slots.
    pub preparing_previews: i32,
    pub freeze_locked_previews: bool,
    pub reduce_level_list: bool,
    // MCSR 1.16.1 optimization emulations:
    pub lighting_mode: LightingMode,
    pub lazy_stronghold: bool,
    pub fast_reset: bool,
    pub lazy_dfu: bool,
    pub lithium_math: bool,
    pub sodium_meshing: bool,
    pub ferrite_compact: bool,
    pub world_preview_stream: bool,
    pub standard_settings: bool,
    pub atum_auto_scan: bool,
    pub speedrun_igt_timers: bool,
    pub entity_culling: bool,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            wall_fps: 60,
            preview_fps: 15,
            preparing_previews: -1,
            freeze_locked_previews: false,
            reduce_level_list: true,
            lighting_mode: LightingMode::Fast,
            lazy_stronghold: true,
            fast_reset: true,
            lazy_dfu: true,
            lithium_math: true,
            sodium_meshing: true,
            ferrite_compact: true,
            world_preview_stream: true,
            standard_settings: true,
            atum_auto_scan: true,
            speedrun_igt_timers: true,
            entity_culling: true,
        }
    }
}

impl PerformanceSettings {
    pub fn clamp(&mut self) {
        self.wall_fps = self.wall_fps.clamp(1, 255);
        self.preview_fps = self.preview_fps.clamp(1, 255);
        self.preparing_previews = self.preparing_previews.clamp(-1, 30);
    }

    pub fn wall_fps_unlimited(&self) -> bool {
        self.wall_fps >= 255
    }

    pub fn preview_fps_unlimited(&self) -> bool {
        self.preview_fps >= 255
    }
}

/// Category 4: Misc. Settings (`misc`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MiscSettings {
    pub benchmark_resets: u32,
    pub seed_bank_path: String,
    pub settings_path: String,
}

impl Default for MiscSettings {
    fn default() -> Self {
        Self {
            benchmark_resets: 1000,
            seed_bank_path: "seed_bank.json".to_string(),
            settings_path: "settings.json".to_string(),
        }
    }
}

impl MiscSettings {
    pub fn clamp(&mut self) {
        self.benchmark_resets = self.benchmark_resets.clamp(1, i32::MAX as u32);
    }
}

/// Category 5: Troubleshooting Settings (`troubleshooting`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TroubleshootingSettings {
    pub check_min_memory: bool,
}

impl Default for TroubleshootingSettings {
    fn default() -> Self {
        Self {
            check_min_memory: true,
        }
    }
}

/// Category 6: Advanced Settings Gate (`advanced`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AdvancedSettings {
    pub show_advanced_settings: bool,
}

/// Category 7: Threading Settings (`threading` — Advanced).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadingSettings {
    pub seed_queue_thread_priority: u8,
    pub server_thread_priority: u8,
    pub background_executor_threads: u32,
    pub background_executor_thread_priority: u8,
    pub wall_executor_threads: u32,
    pub wall_executor_thread_priority: u8,
    pub chunk_update_threads: u32,
    pub chunk_update_thread_priority: u8,
}

impl Default for ThreadingSettings {
    fn default() -> Self {
        Self {
            seed_queue_thread_priority: 5,
            server_thread_priority: 4,
            background_executor_threads: 0,
            background_executor_thread_priority: 3,
            wall_executor_threads: 0,
            wall_executor_thread_priority: 4,
            chunk_update_threads: 0,
            chunk_update_thread_priority: 3,
        }
    }
}

impl ThreadingSettings {
    pub fn clamp(&mut self) {
        self.seed_queue_thread_priority = self.seed_queue_thread_priority.clamp(1, 5);
        self.server_thread_priority = self.server_thread_priority.clamp(1, 5);
        self.background_executor_threads = self.background_executor_threads.min(32);
        self.background_executor_thread_priority =
            self.background_executor_thread_priority.clamp(1, 5);
        self.wall_executor_threads = self.wall_executor_threads.min(32);
        self.wall_executor_thread_priority = self.wall_executor_thread_priority.clamp(1, 5);
        self.chunk_update_threads = self.chunk_update_threads.min(8);
        self.chunk_update_thread_priority = self.chunk_update_thread_priority.clamp(1, 5);
    }

    /// Upstream Auto formula: `max(1, min(maxConcurrently + 1, CPUs))`.
    pub fn effective_background_threads(&self, max_concurrently: u32, cpus: usize) -> usize {
        if self.background_executor_threads > 0 {
            self.background_executor_threads as usize
        } else {
            let max_c = if max_concurrently == 0 {
                cpus
            } else {
                max_concurrently as usize
            };
            1.max((max_c + 1).min(cpus.max(1)))
        }
    }

    /// Upstream Auto formula: `max(1, CPUs)`.
    pub fn effective_wall_threads(&self, cpus: usize) -> usize {
        if self.wall_executor_threads > 0 {
            self.wall_executor_threads as usize
        } else {
            cpus.max(1)
        }
    }

    /// Upstream Auto formula: `min(max(2, ceil(CPUs / maxConcurrently_onWall)), CPUs)`.
    pub fn effective_chunk_update_threads(&self, max_on_wall: u32, cpus: usize) -> usize {
        if self.chunk_update_threads > 0 {
            self.chunk_update_threads as usize
        } else {
            let cpus = cpus.max(1);
            let denom = max_on_wall.max(1) as usize;
            let ceil_div = cpus.div_ceil(denom);
            ceil_div.max(2).min(cpus)
        }
    }
}

/// Category 8: Experimental Settings (`experimental` — Advanced).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExperimentalSettings {
    pub fast_biome_prefilter: bool,
    pub aggressive_preview_culling: bool,
    pub parallel_noise_gen: bool,
    pub simd_noise_path: bool,
}

impl Default for ExperimentalSettings {
    fn default() -> Self {
        Self {
            fast_biome_prefilter: true,
            aggressive_preview_culling: false,
            parallel_noise_gen: true,
            simd_noise_path: false,
        }
    }
}

/// Category 9: Debug Settings (`debug` — Advanced).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DebugSettings {
    pub show_debug_menu: bool,
    pub use_watchdog: bool,
    pub show_chunk_maps: bool,
}

/// Optional reset-on-world-join toggle matching StandardSettings' JSON shape `{ "enabled": bool, "value": T }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandardToggle<T: Default> {
    pub enabled: bool,
    pub value: T,
}

impl<T: Default> Default for StandardToggle<T> {
    fn default() -> Self {
        Self {
            enabled: false,
            value: T::default(),
        }
    }
}

impl<T: Default> StandardToggle<T> {
    pub fn new(enabled: bool, value: T) -> Self {
        Self { enabled, value }
    }
}

/// Complete **StandardSettings** (`standardsettings.json` v2.3+1.16-1.16.1) — controls
/// how seed previews look and which vanilla/Sodium options reset on world join.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandardSettings {
    pub toggle_standard_settings: bool,
    pub toggle_all: bool,

    // Video Settings (drives preview FOV, brightness, render distance, etc.)
    pub fov: f32,
    pub render_distance: f32,
    pub biome_blend_radius: f32,
    /// `0` = Fast, `1` = Fancy, `2` = Fabulous!
    pub graphics_mode: u8,
    /// `0` = OFF, `1` = Minimum, `2` = Maximum
    pub ao: u8,
    pub max_fps: f32,
    pub enable_vsync: bool,
    pub bob_view: bool,
    /// `0` = Auto, `1..=4`
    pub gui_scale: u8,
    /// `0` = OFF, `1` = Crosshair, `2` = Hotbar
    pub attack_indicator: u8,
    /// `0.0` = Moody .. `1.0` = Bright
    pub gamma: f32,
    /// `0` = OFF, `1` = Fast, `2` = Fancy
    pub render_clouds: u8,
    pub fullscreen: bool,
    /// `0` = All, `1` = Decreased, `2` = Minimal
    pub particles: u8,
    pub mipmap_levels: f32,
    pub entity_shadows: bool,
    pub entity_distance_scaling: f32,
    pub entity_culling: bool,

    // Skin Customization
    pub model_part_cape: bool,
    pub model_part_jacket: bool,
    pub model_part_left_sleeve: bool,
    pub model_part_right_sleeve: bool,
    pub model_part_left_pants_leg: bool,
    pub model_part_right_pants_leg: bool,
    pub model_part_hat: bool,
    /// `0` = Left, `1` = Right
    pub main_hand: u8,

    // Music & Sounds
    pub sound_master: f32,
    pub sound_music: f32,
    pub sound_record: f32,
    pub sound_weather: f32,
    pub sound_block: f32,
    pub sound_hostile: f32,
    pub sound_neutral: f32,
    pub sound_player: f32,
    pub sound_ambient: f32,
    pub sound_voice: f32,
    pub show_subtitles: bool,

    // Controls
    pub mouse_sensitivity: f32,
    pub invert_y_mouse: bool,
    pub mouse_wheel_sensitivity: f32,
    pub discrete_mouse_scroll: bool,
    pub touchscreen: bool,
    pub raw_mouse_input: bool,
    pub auto_jump: bool,
    pub toggle_crouch: u8,
    pub toggle_sprint: u8,

    // Chat & Accessibility & Misc
    pub chat_visibility: u8,
    pub chat_colors: bool,
    pub chat_links: bool,
    pub chat_links_prompt: bool,
    pub chat_opacity: f32,
    pub text_background_opacity: f32,
    pub chat_scale: f32,
    pub chat_width: f32,
    pub narrator: u8,
    pub auto_suggestions: bool,
    pub reduced_debug_info: bool,
    pub background_for_chat_only: u8,
    pub pause_on_lost_focus: bool,
    pub advanced_item_tooltips: bool,
    pub realms_notifications: bool,
    pub language: String,
    pub force_unicode_font: bool,

    // StandardSettings-specific On-World-Join toggles:
    pub hitboxes: StandardToggle<bool>,
    pub chunkborders: StandardToggle<bool>,
    pub pie_directory: StandardToggle<String>,
    /// `0` = First Person, `1` = Third Person Back, `2` = Third Person Front
    pub perspective: StandardToggle<u8>,
    pub f1: StandardToggle<bool>,
    pub sneaking: StandardToggle<bool>,
    pub sprinting: StandardToggle<bool>,
    pub fov_on_world_join: StandardToggle<f32>,
    pub render_distance_on_world_join: StandardToggle<f32>,
    pub entity_distance_scaling_on_world_join: StandardToggle<f32>,
    pub gui_scale_on_world_join: StandardToggle<u8>,
    pub auto_f3_esc: bool,
    pub first_auto_f3_esc_delay: i32,
    pub trigger_on_resize: bool,
}

impl Default for StandardSettings {
    fn default() -> Self {
        Self {
            toggle_standard_settings: true,
            toggle_all: true,
            fov: QUAKE_PRO_FOV_DEG,
            render_distance: 12.0,
            biome_blend_radius: 2.0,
            graphics_mode: 1,
            ao: 2,
            max_fps: 120.0,
            enable_vsync: true,
            bob_view: true,
            gui_scale: 0,
            attack_indicator: 1,
            gamma: 0.75,
            render_clouds: 2,
            fullscreen: false,
            particles: 0,
            mipmap_levels: 4.0,
            entity_shadows: true,
            entity_distance_scaling: 1.0,
            entity_culling: false,
            model_part_cape: true,
            model_part_jacket: true,
            model_part_left_sleeve: true,
            model_part_right_sleeve: true,
            model_part_left_pants_leg: true,
            model_part_right_pants_leg: true,
            model_part_hat: true,
            main_hand: 1,
            sound_master: 1.0,
            sound_music: 1.0,
            sound_record: 1.0,
            sound_weather: 1.0,
            sound_block: 1.0,
            sound_hostile: 1.0,
            sound_neutral: 1.0,
            sound_player: 1.0,
            sound_ambient: 1.0,
            sound_voice: 1.0,
            show_subtitles: false,
            mouse_sensitivity: 0.5,
            invert_y_mouse: false,
            mouse_wheel_sensitivity: 1.0,
            discrete_mouse_scroll: false,
            touchscreen: false,
            raw_mouse_input: true,
            auto_jump: false,
            toggle_crouch: 0,
            toggle_sprint: 0,
            chat_visibility: 0,
            chat_colors: true,
            chat_links: true,
            chat_links_prompt: true,
            chat_opacity: 1.0,
            text_background_opacity: 0.5,
            chat_scale: 1.0,
            chat_width: 1.0,
            narrator: 0,
            auto_suggestions: true,
            reduced_debug_info: false,
            background_for_chat_only: 1,
            pause_on_lost_focus: true,
            advanced_item_tooltips: false,
            realms_notifications: false,
            language: "en_us".to_string(),
            force_unicode_font: false,
            hitboxes: StandardToggle::new(false, false),
            chunkborders: StandardToggle::new(false, false),
            pie_directory: StandardToggle::new(false, "root".to_string()),
            perspective: StandardToggle::new(false, 0),
            f1: StandardToggle::new(false, false),
            sneaking: StandardToggle::new(false, false),
            sprinting: StandardToggle::new(false, false),
            fov_on_world_join: StandardToggle::new(false, 70.0),
            render_distance_on_world_join: StandardToggle::new(false, 12.0),
            entity_distance_scaling_on_world_join: StandardToggle::new(false, 1.0),
            gui_scale_on_world_join: StandardToggle::new(false, 0),
            auto_f3_esc: false,
            first_auto_f3_esc_delay: 22,
            trigger_on_resize: false,
        }
    }
}

impl StandardSettings {
    pub fn clamp(&mut self) {
        self.fov = self.fov.clamp(30.0, 110.0);
        self.render_distance = self.render_distance.clamp(2.0, 32.0);
        self.biome_blend_radius = self.biome_blend_radius.clamp(0.0, 7.0);
        self.graphics_mode = self.graphics_mode.min(2);
        self.ao = self.ao.min(2);
        self.max_fps = self.max_fps.clamp(10.0, 260.0);
        self.gui_scale = self.gui_scale.min(4);
        self.attack_indicator = self.attack_indicator.min(2);
        self.gamma = self.gamma.clamp(0.0, 1.0);
        self.render_clouds = self.render_clouds.min(2);
        self.particles = self.particles.min(2);
        self.mipmap_levels = self.mipmap_levels.clamp(0.0, 4.0);
        self.entity_distance_scaling = self.entity_distance_scaling.clamp(0.5, 5.0);
        self.main_hand = self.main_hand.min(1);
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(0.0, 1.0);
        self.mouse_wheel_sensitivity = self.mouse_wheel_sensitivity.clamp(0.01, 10.0);
        self.toggle_crouch = self.toggle_crouch.min(1);
        self.toggle_sprint = self.toggle_sprint.min(1);
        self.chat_visibility = self.chat_visibility.min(2);
        self.chat_opacity = self.chat_opacity.clamp(0.0, 1.0);
        self.text_background_opacity = self.text_background_opacity.clamp(0.0, 1.0);
        self.chat_scale = self.chat_scale.clamp(0.0, 1.0);
        self.chat_width = self.chat_width.clamp(0.0, 1.0);
        self.narrator = self.narrator.min(3);
        self.perspective.value = self.perspective.value.min(2);
        self.fov_on_world_join.value = self.fov_on_world_join.value.clamp(30.0, 110.0);
        self.render_distance_on_world_join.value =
            self.render_distance_on_world_join.value.clamp(2.0, 32.0);
        self.entity_distance_scaling_on_world_join.value =
            self.entity_distance_scaling_on_world_join.value.clamp(0.5, 5.0);
        self.gui_scale_on_world_join.value = self.gui_scale_on_world_join.value.min(4);
        self.first_auto_f3_esc_delay = self.first_auto_f3_esc_delay.clamp(0, 200);
    }

    pub fn fov_label(fov: f32) -> String {
        if fov <= 30.5 {
            "Normal (30)".to_string()
        } else if (fov - 70.0).abs() < 0.5 {
            "Normal".to_string()
        } else if fov >= 109.5 {
            "Quake Pro".to_string()
        } else {
            format!("{:.0}", fov)
        }
    }

    pub fn gamma_label(gamma: f32) -> String {
        if gamma <= 0.01 {
            "Moody".to_string()
        } else if gamma >= 0.99 {
            "Bright".to_string()
        } else {
            format!("+{:.0}%", gamma * 100.0)
        }
    }
}

/// **WorldPreview** mod settings (`worldpreview.json` v6.3.1+1.16-1.16.1 + preview camera controls).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldPreviewSettings {
    pub chunk_distance: u32,
    pub instant_render_distance: u32,
    pub data_limit: u32,
    // Preview camera & visual controls:
    pub preview_width: u32,
    pub preview_height: u32,
    pub pitch_deg: f32,
    pub eye_height: f32,
    pub auto_aim_structure: bool,
    pub front_yaw_deg: f32,
    pub fog_enabled: bool,
    pub show_chunk_map: bool,
    /// Show the Survival hotbar inside playable worlds (`F1` toggles in-game too).
    pub show_hotbar: bool,
    /// PieQueue extension: render the Back view (yaw + 180°) alongside the Front preview.
    pub show_back_preview: bool,
    /// Mirror all Front preview camera/visual settings to the Back preview (toggle OFF to customize).
    pub mirror_front_settings: bool,
    pub back_fov_deg: f32,
    pub back_pitch_deg: f32,
    pub back_eye_height: f32,
    pub back_gamma: f32,
    pub back_fog_enabled: bool,
}

impl Default for WorldPreviewSettings {
    fn default() -> Self {
        Self {
            chunk_distance: 16,
            instant_render_distance: 3,
            data_limit: 100,
            preview_width: 480,
            preview_height: 270,
            pitch_deg: -9.0,
            eye_height: 3.4,
            auto_aim_structure: true,
            front_yaw_deg: 0.0,
            fog_enabled: true,
            show_chunk_map: false,
            show_hotbar: true,
            show_back_preview: true,
            mirror_front_settings: true,
            back_fov_deg: QUAKE_PRO_FOV_DEG,
            back_pitch_deg: -9.0,
            back_eye_height: 3.4,
            back_gamma: 0.75,
            back_fog_enabled: true,
        }
    }
}

impl WorldPreviewSettings {
    pub fn clamp(&mut self) {
        self.chunk_distance = self.chunk_distance.clamp(2, 32);
        self.instant_render_distance = self.instant_render_distance.clamp(1, 16);
        self.data_limit = self.data_limit.clamp(1, 1000);
        self.preview_width = self.preview_width.clamp(64, 1920);
        self.preview_height = self.preview_height.clamp(36, 1080);
        self.pitch_deg = self.pitch_deg.clamp(-60.0, 60.0);
        self.eye_height = self.eye_height.clamp(1.6, 12.0);
        self.front_yaw_deg = self.front_yaw_deg.clamp(-180.0, 180.0);
        self.back_fov_deg = self.back_fov_deg.clamp(30.0, 110.0);
        self.back_pitch_deg = self.back_pitch_deg.clamp(-60.0, 60.0);
        self.back_eye_height = self.back_eye_height.clamp(1.6, 12.0);
        self.back_gamma = self.back_gamma.clamp(0.0, 1.0);
    }
}

/// **Sodium** mod settings (`sodium.json` v2.5.1+1.16.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SodiumSettings {
    pub enable_vignette: bool,
    pub use_chunk_multidraw: bool,
    pub use_block_face_culling: bool,
    pub use_compact_vertex_format: bool,
    pub use_fog_occlusion: bool,
    pub use_entity_culling: bool,
    pub use_particle_culling: bool,
    pub animate_only_visible_textures: bool,
    pub use_planar_fog: bool,
    pub show_entity_culling: bool,
    pub show_fog_occlusion: bool,
}

impl Default for SodiumSettings {
    fn default() -> Self {
        Self {
            enable_vignette: false,
            use_chunk_multidraw: true,
            use_block_face_culling: true,
            use_compact_vertex_format: true,
            use_fog_occlusion: true,
            use_entity_culling: false,
            use_particle_culling: true,
            animate_only_visible_textures: true,
            use_planar_fog: true,
            show_entity_culling: true,
            show_fog_occlusion: true,
        }
    }
}

/// **Fast Reset** mod settings (`fast_reset.json` v2.4.1+1.16.x).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FastResetSettings {
    pub button_location: String,
    pub always_save_after: u32,
}

impl Default for FastResetSettings {
    fn default() -> Self {
        Self {
            button_location: "BOTTOM_RIGHT".to_string(),
            always_save_after: 150,
        }
    }
}

impl FastResetSettings {
    pub fn clamp(&mut self) {
        self.always_save_after = self.always_save_after.min(10_000);
    }
}

/// **Atum** mod settings (`atum.json` v2.7.2+1.16-1.16.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AtumSettings {
    pub game_mode: String,
    pub structures: bool,
    pub difficulty: String,
    pub seed: String,
    pub bonus_chest: bool,
    pub cheats_enabled: bool,
    pub generator_type: String,
    pub demo_mode: bool,
    pub hotkey_only: bool,
    pub safe_hotkey: bool,
    pub illegal_settings_warning: bool,
}

impl Default for AtumSettings {
    fn default() -> Self {
        Self {
            game_mode: "SURVIVAL".to_string(),
            structures: true,
            difficulty: "EASY".to_string(),
            seed: String::new(),
            bonus_chest: false,
            cheats_enabled: false,
            generator_type: "DEFAULT".to_string(),
            demo_mode: false,
            hotkey_only: false,
            safe_hotkey: true,
            illegal_settings_warning: true,
        }
    }
}

/// **Force Port Mod** settings (`forceport.json` v1.3.0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForcePortSettings {
    pub port: u16,
}

impl Default for ForcePortSettings {
    fn default() -> Self {
        Self { port: 25565 }
    }
}

/// **MCSR Fairplay** mod settings (`mcsrfairplay.json` v1.2.1+1.16.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct McsrFairplaySettings {
    pub save_reversion_mode: bool,
}

/// **SleepBackground** mod settings (`sleepbackground.json` v4.1+1.16.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepBackgroundSettings {
    pub background_enabled: bool,
    pub background_frame_limit: u32,
    pub loading_screen_enabled: bool,
    pub loading_screen_frame_limit: u32,
    pub world_setup_enabled: bool,
    pub world_setup_frame_limit: u32,
    pub world_setup_max_ticks: u32,
    pub locked_instance_enabled: bool,
    pub locked_instance_frame_limit: u32,
    pub locked_instance_tick_interval: u32,
    pub loading_tick_enabled: bool,
    pub loading_tick_interval: u32,
    pub log_enabled: bool,
    pub log_interval: u32,
}

impl Default for SleepBackgroundSettings {
    fn default() -> Self {
        Self {
            background_enabled: true,
            background_frame_limit: 1,
            loading_screen_enabled: true,
            loading_screen_frame_limit: 30,
            world_setup_enabled: true,
            world_setup_frame_limit: 10,
            world_setup_max_ticks: 30,
            locked_instance_enabled: true,
            locked_instance_frame_limit: 1,
            locked_instance_tick_interval: 20,
            loading_tick_enabled: true,
            loading_tick_interval: 1,
            log_enabled: true,
            log_interval: 500,
        }
    }
}

impl SleepBackgroundSettings {
    pub fn clamp(&mut self) {
        self.background_frame_limit = self.background_frame_limit.clamp(1, 260);
        self.loading_screen_frame_limit = self.loading_screen_frame_limit.clamp(1, 260);
        self.world_setup_frame_limit = self.world_setup_frame_limit.clamp(1, 260);
        self.world_setup_max_ticks = self.world_setup_max_ticks.clamp(1, 600);
        self.locked_instance_frame_limit = self.locked_instance_frame_limit.clamp(1, 260);
        self.locked_instance_tick_interval = self.locked_instance_tick_interval.clamp(1, 200);
        self.loading_tick_interval = self.loading_tick_interval.clamp(1, 100);
        self.log_interval = self.log_interval.clamp(50, 10_000);
    }
}

/// **SpeedRunIGT** mod settings (v16.0+1.16.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeedRunIgtSettings {
    pub enabled: bool,
    pub category: String,
    pub show_igt: bool,
    pub show_rta: bool,
    pub show_millis: bool,
    pub hide_until_start: bool,
    pub timer_scale: f32,
    pub igt_x: f32,
    pub igt_y: f32,
    pub rta_x: f32,
    pub rta_y: f32,
    pub lock_timer_on_pause: bool,
}

impl Default for SpeedRunIgtSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            category: "ANY".to_string(),
            show_igt: true,
            show_rta: true,
            show_millis: true,
            hide_until_start: false,
            timer_scale: 1.0,
            igt_x: 0.99,
            igt_y: 0.01,
            rta_x: 0.99,
            rta_y: 0.06,
            lock_timer_on_pause: true,
        }
    }
}

impl SpeedRunIgtSettings {
    pub fn clamp(&mut self) {
        self.timer_scale = self.timer_scale.clamp(0.5, 3.0);
        self.igt_x = self.igt_x.clamp(0.0, 1.0);
        self.igt_y = self.igt_y.clamp(0.0, 1.0);
        self.rta_x = self.rta_x.clamp(0.0, 1.0);
        self.rta_y = self.rta_y.clamp(0.0, 1.0);
    }
}

/// Complete PieQueue application settings persisted as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // All 9 SeedQueue settings categories:
    pub queue: QueueSettings,
    pub wall: WallSettings,
    pub performance: PerformanceSettings,
    pub misc: MiscSettings,
    pub troubleshooting: TroubleshootingSettings,
    pub advanced: AdvancedSettings,
    pub threading: ThreadingSettings,
    pub experimental: ExperimentalSettings,
    pub debug: DebugSettings,

    // MCSR Mod Configs (Minecraft 1.16.1 Options -> Mod Configs):
    pub standard: StandardSettings,
    pub world_preview: WorldPreviewSettings,
    pub sodium: SodiumSettings,
    pub fast_reset: FastResetSettings,
    pub atum: AtumSettings,
    pub force_port: ForcePortSettings,
    pub mcsr_fairplay: McsrFairplaySettings,
    pub sleep_background: SleepBackgroundSettings,
    pub speedrun_igt: SpeedRunIgtSettings,

    // PieChart / Scanner settings:
    pub rd_furnace: i32,
    pub rd_campfire: i32,
    pub rd_monument: i32,
    pub rd_particles: i32,
    pub rd_entities: i32,
    pub fov_deg: f32,
    pub stretched_aspect: f32,
    pub particle_radius: i32,
    pub entity_spike_threshold: f32,
    pub skip_strongholds: bool,
    pub skip_decorations: bool,
    pub ram_cap_mb: u64,
    pub prefer_dx12: bool,
    pub minecraft_jar_path: String,
    pub java_exe_path: String,
    /// `0` = auto-detect available CPU cores.
    pub threads: usize,

    // Scanner loop ergonomics:
    pub sequential_scan: bool,
    pub start_seed: i64,
    pub max_matrix_rows: usize,
    pub auto_scroll_matrix: bool,

    // Preview-only Pie Chart settings (Particles & Entities blockentities spike are FOV + F5 dependent!):
    pub preview_check_front_fov: f32,
    /// `0` = First Person, `1` = Third Person Back (F5), `2` = Third Person Front (F5x2)
    pub preview_check_front_f5: u8,
    pub preview_check_mirror: bool,
    pub preview_check_back_fov: f32,
    pub preview_check_back_f5: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            queue: QueueSettings::default(),
            wall: WallSettings::default(),
            performance: PerformanceSettings::default(),
            misc: MiscSettings::default(),
            troubleshooting: TroubleshootingSettings::default(),
            advanced: AdvancedSettings::default(),
            threading: ThreadingSettings::default(),
            experimental: ExperimentalSettings::default(),
            debug: DebugSettings::default(),

            standard: StandardSettings::default(),
            world_preview: WorldPreviewSettings::default(),
            sodium: SodiumSettings::default(),
            fast_reset: FastResetSettings::default(),
            atum: AtumSettings::default(),
            force_port: ForcePortSettings::default(),
            mcsr_fairplay: McsrFairplaySettings::default(),
            sleep_background: SleepBackgroundSettings::default(),
            speedrun_igt: SpeedRunIgtSettings::default(),

            rd_furnace: 2,
            rd_campfire: 2,
            rd_monument: 8,
            rd_particles: 2,
            rd_entities: 5,
            fov_deg: QUAKE_PRO_FOV_DEG,
            stretched_aspect: DEFAULT_STRETCHED_ASPECT,
            particle_radius: 16,
            entity_spike_threshold: 10.0,
            skip_strongholds: true,
            skip_decorations: true,
            ram_cap_mb: 2048,
            prefer_dx12: true,
            minecraft_jar_path: DEFAULT_MINECRAFT_JAR_PATH.to_string(),
            java_exe_path: DEFAULT_JAVA_EXE_PATH.to_string(),
            threads: 0,

            sequential_scan: false,
            start_seed: 0,
            max_matrix_rows: 5000,
            auto_scroll_matrix: true,

            preview_check_front_fov: QUAKE_PRO_FOV_DEG,
            preview_check_front_f5: 0,
            preview_check_mirror: true,
            preview_check_back_fov: QUAKE_PRO_FOV_DEG,
            preview_check_back_f5: 0,
        }
    }
}

impl AppSettings {
    /// Load settings from a JSON file, returning defaults if missing or invalid.
    pub fn load_or_default(path: impl AsRef<Path>) -> Self {
        Self::load(path).unwrap_or_default()
    }

    /// Load settings from a JSON file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let text = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("failed to read settings {:?}: {e}", path.as_ref()))?;
        let mut settings: Self = serde_json::from_str(&text)
            .map_err(|e| format!("failed to parse settings JSON {:?}: {e}", path.as_ref()))?;
        settings.clamp_all();
        Ok(settings)
    }

    /// Save settings to a JSON file, creating parent directories if needed.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create settings dir {parent:?}: {e}"))?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize settings: {e}"))?;
        fs::write(path, json)
            .map_err(|e| format!("failed to write settings {:?}: {e}", path))
    }

    /// Clamp all numeric settings into documented SeedQueue / PieQueue bounds.
    pub fn clamp_all(&mut self) {
        self.queue.clamp();
        self.wall.clamp();
        self.performance.clamp();
        self.misc.clamp();
        self.threading.clamp();
        self.standard.clamp();
        self.world_preview.clamp();
        self.fast_reset.clamp();
        self.sleep_background.clamp();
        self.speedrun_igt.clamp();
        self.rd_furnace = self.rd_furnace.clamp(1, 32);
        self.rd_campfire = self.rd_campfire.clamp(1, 32);
        self.rd_monument = self.rd_monument.clamp(1, 32);
        self.rd_particles = self.rd_particles.clamp(1, 16);
        self.rd_entities = self.rd_entities.clamp(1, 32);
        self.fov_deg = self.fov_deg.clamp(30.0, 140.0);
        self.stretched_aspect = self.stretched_aspect.clamp(0.1, 8.0);
        self.particle_radius = self.particle_radius.clamp(1, 64);
        self.entity_spike_threshold = self.entity_spike_threshold.clamp(0.0, 100.0);
        self.ram_cap_mb = self.ram_cap_mb.clamp(64, 131_072);
        self.threads = self.threads.min(128);
        self.max_matrix_rows = self.max_matrix_rows.clamp(100, 250_000);
        self.preview_check_front_fov = self.preview_check_front_fov.clamp(30.0, 110.0);
        self.preview_check_front_f5 = self.preview_check_front_f5.min(2);
        self.preview_check_back_fov = self.preview_check_back_fov.clamp(30.0, 110.0);
        self.preview_check_back_f5 = self.preview_check_back_f5.min(2);
    }

    /// Effective scanner worker thread count (`0` -> available CPU parallelism).
    pub fn effective_threads(&self) -> usize {
        if self.threads > 0 {
            self.threads
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
        }
    }

    /// Auto formula for background preparing previews from `docs/seedqueue_spec.md` §1.2.
    pub fn effective_preparing_previews(&self) -> usize {
        if self.performance.preparing_previews >= 0 {
            return self.performance.preparing_previews as usize;
        }
        let main_size = self.wall.grid_size();
        let cap = if self.queue.max_capacity == 0 {
            main_size
        } else {
            self.queue.max_capacity as usize
        };
        let remaining = cap.saturating_sub(main_size);
        main_size.min(remaining)
    }

    /// Effective preview aspect ratio (simulated window size overrides `stretched_aspect`).
    pub fn effective_preview_aspect(&self) -> f32 {
        self.wall
            .simulated_window_size
            .aspect_ratio()
            .unwrap_or(self.stretched_aspect)
    }

    /// Quick preset: Ultra-fast ZRSG scanner profile.
    pub fn apply_zrsg_fast_preset(&mut self) {
        self.rd_furnace = 2;
        self.rd_campfire = 2;
        self.rd_monument = 8;
        self.rd_particles = 2;
        self.rd_entities = 5;
        self.particle_radius = 16;
        self.fov_deg = QUAKE_PRO_FOV_DEG;
        self.skip_strongholds = true;
        self.skip_decorations = true;
        self.performance.lazy_stronghold = true;
        self.performance.fast_reset = true;
        self.performance.ferrite_compact = true;
        self.performance.lighting_mode = LightingMode::Fast;
        self.clamp_all();
    }

    /// Quick preset: Tight 2-RD pie chart inspection profile.
    pub fn apply_2rd_piechart_preset(&mut self) {
        self.rd_furnace = 2;
        self.rd_campfire = 2;
        self.rd_monument = 6;
        self.rd_particles = 2;
        self.rd_entities = 2;
        self.particle_radius = 16;
        self.fov_deg = QUAKE_PRO_FOV_DEG;
        self.clamp_all();
    }

    /// Quick preset: SeedQueue fast chunkmap resetting mode (`<= 90x90`, wait off).
    pub fn apply_chunkmap_mode_preset(&mut self) {
        self.wall.wait_for_preview_setup = false;
        self.wall.simulated_window_size = SimulatedWindowSize::CHUNKMAP;
        self.wall.reset_cooldown_ms = 50;
        self.clamp_all();
    }

    /// Quick preset: apply a named simulated window / stretched aspect preset.
    pub fn apply_aspect_preset(&mut self, size: SimulatedWindowSize) {
        self.wall.simulated_window_size = size;
        if let Some(aspect) = size.aspect_ratio() {
            self.stretched_aspect = aspect.clamp(0.1, 8.0);
        } else {
            self.stretched_aspect = DEFAULT_STRETCHED_ASPECT;
        }
        self.clamp_all();
    }

    /// Maximum scan radius in chunks derived from pie-chart RD settings.
    pub fn max_scan_rd(&self) -> i32 {
        self.rd_furnace
            .max(self.rd_campfire)
            .max(self.rd_monument)
            .max(self.rd_particles)
            .max(self.rd_entities)
    }

    /// Import values from a real MCSR `config/mcsr/` directory (`standardsettings.json`,
    /// `worldpreview.json`, `seedqueue.json`, `sodium.json`, `fast_reset.json`).
    pub fn import_mcsr_dir(&mut self, dir: impl AsRef<Path>) -> Result<Vec<String>, String> {
        let dir = dir.as_ref();
        if !dir.exists() {
            return Err(format!("MCSR config folder not found: {}", dir.display()));
        }
        let mut imported = Vec::new();

        let std_path = dir.join("standardsettings.json");
        if let Ok(txt) = fs::read_to_string(&std_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                let s = &mut self.standard;
                if let Some(n) = v.get("fov").and_then(|x| x.as_f64()) { s.fov = n as f32; self.fov_deg = s.fov; }
                if let Some(n) = v.get("renderDistance").and_then(|x| x.as_f64()) { s.render_distance = n as f32; }
                if let Some(n) = v.get("biomeBlendRadius").and_then(|x| x.as_f64()) { s.biome_blend_radius = n as f32; }
                if let Some(n) = v.get("graphicsMode").and_then(|x| x.as_u64()) { s.graphics_mode = n as u8; }
                if let Some(n) = v.get("ao").and_then(|x| x.as_u64()) { s.ao = n as u8; }
                if let Some(n) = v.get("maxFps").and_then(|x| x.as_f64()) { s.max_fps = n as f32; }
                if let Some(b) = v.get("enableVsync").and_then(|x| x.as_bool()) { s.enable_vsync = b; }
                if let Some(b) = v.get("bobView").and_then(|x| x.as_bool()) { s.bob_view = b; }
                if let Some(n) = v.get("guiScale").and_then(|x| x.as_u64()) { s.gui_scale = n as u8; }
                if let Some(n) = v.get("gamma").and_then(|x| x.as_f64()) { s.gamma = n as f32; }
                if let Some(n) = v.get("renderClouds").and_then(|x| x.as_u64()) { s.render_clouds = n as u8; }
                if let Some(n) = v.get("particles").and_then(|x| x.as_u64()) { s.particles = n as u8; }
                if let Some(b) = v.get("entityCulling").and_then(|x| x.as_bool()) { s.entity_culling = b; }
                if let Some(n) = v.get("mouseSensitivity").and_then(|x| x.as_f64()) { s.mouse_sensitivity = n as f32; }
                if let Some(b) = v.get("autoJump").and_then(|x| x.as_bool()) { s.auto_jump = b; }
                if let Some(b) = v.get("toggleStandardSettings").and_then(|x| x.as_bool()) { s.toggle_standard_settings = b; }
                if let Some(b) = v.get("toggleAll").and_then(|x| x.as_bool()) { s.toggle_all = b; }
                if let Some(b) = v.get("autoF3Esc").and_then(|x| x.as_bool()) { s.auto_f3_esc = b; }
                if let Some(n) = v.get("firstAutoF3EscDelay").and_then(|x| x.as_i64()) { s.first_auto_f3_esc_delay = n as i32; }
                imported.push("standardsettings.json".to_string());
            }
        }

        let wp_path = dir.join("worldpreview.json");
        if let Ok(txt) = fs::read_to_string(&wp_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(n) = v.get("chunkDistance").and_then(|x| x.as_u64()) { self.world_preview.chunk_distance = n as u32; }
                if let Some(n) = v.get("instantRenderDistance").and_then(|x| x.as_u64()) { self.world_preview.instant_render_distance = n as u32; }
                if let Some(n) = v.get("dataLimit").and_then(|x| x.as_u64()) { self.world_preview.data_limit = n as u32; }
                imported.push("worldpreview.json".to_string());
            }
        }

        let sq_path = dir.join("seedqueue.json");
        if let Ok(txt) = fs::read_to_string(&sq_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(n) = v.get("maxCapacity").and_then(|x| x.as_u64()) { self.queue.max_capacity = n as u32; }
                if let Some(n) = v.get("rows").and_then(|x| x.as_u64()) { self.wall.rows = n as u32; }
                if let Some(n) = v.get("columns").and_then(|x| x.as_u64()) { self.wall.columns = n as u32; }
                if let Some(n) = v.get("wallFPS").and_then(|x| x.as_u64()) { self.performance.wall_fps = n as u32; }
                if let Some(n) = v.get("previewFPS").and_then(|x| x.as_u64()) { self.performance.preview_fps = n as u32; }
                imported.push("seedqueue.json".to_string());
            }
        }

        let sod_path = dir.join("sodium.json");
        if let Ok(txt) = fs::read_to_string(&sod_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                let s = &mut self.sodium;
                if let Some(b) = v.get("quality:enableVignette").and_then(|x| x.as_bool()) { s.enable_vignette = b; }
                if let Some(b) = v.get("advanced:useChunkMultidraw").and_then(|x| x.as_bool()) { s.use_chunk_multidraw = b; }
                if let Some(b) = v.get("advanced:useBlockFaceCulling").and_then(|x| x.as_bool()) { s.use_block_face_culling = b; }
                if let Some(b) = v.get("advanced:useCompactVertexFormat").and_then(|x| x.as_bool()) { s.use_compact_vertex_format = b; }
                if let Some(b) = v.get("advanced:useFogOcclusion").and_then(|x| x.as_bool()) { s.use_fog_occlusion = b; }
                if let Some(b) = v.get("advanced:useEntityCulling").and_then(|x| x.as_bool()) { s.use_entity_culling = b; }
                if let Some(b) = v.get("speedrun:usePlanarFog").and_then(|x| x.as_bool()) { s.use_planar_fog = b; }
                imported.push("sodium.json".to_string());
            }
        }

        let fr_path = dir.join("fast_reset.json");
        if let Ok(txt) = fs::read_to_string(&fr_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(s) = v.get("buttonLocation").and_then(|x| x.as_str()) { self.fast_reset.button_location = s.to_string(); }
                if let Some(n) = v.get("alwaysSaveAfter").and_then(|x| x.as_u64()) { self.fast_reset.always_save_after = n as u32; }
                imported.push("fast_reset.json".to_string());
            }
        }

        let atum_path = dir.join("atum.json");
        if let Ok(txt) = fs::read_to_string(&atum_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                let a = &mut self.atum;
                if let Some(s) = v.get("gameMode").and_then(|x| x.as_str()) { a.game_mode = s.to_string(); }
                if let Some(b) = v.get("structures").and_then(|x| x.as_bool()) { a.structures = b; }
                if let Some(s) = v.get("difficulty").and_then(|x| x.as_str()) { a.difficulty = s.to_string(); }
                if let Some(s) = v.get("seed").and_then(|x| x.as_str()) { a.seed = s.to_string(); }
                if let Some(b) = v.get("bonusChest").and_then(|x| x.as_bool()) { a.bonus_chest = b; }
                if let Some(b) = v.get("cheatsEnabled").and_then(|x| x.as_bool()) { a.cheats_enabled = b; }
                if let Some(s) = v.get("generatorType").and_then(|x| x.as_str()) { a.generator_type = s.to_string(); }
                if let Some(b) = v.get("demoMode").and_then(|x| x.as_bool()) { a.demo_mode = b; }
                if let Some(b) = v.get("hotkeyOnly").and_then(|x| x.as_bool()) { a.hotkey_only = b; }
                if let Some(b) = v.get("safeHotkey").and_then(|x| x.as_bool()) { a.safe_hotkey = b; }
                if let Some(b) = v.get("illegalSettingsWarning").and_then(|x| x.as_bool()) { a.illegal_settings_warning = b; }
                imported.push("atum.json".to_string());
            }
        }

        let fp_path = dir.join("forceport.json");
        if let Ok(txt) = fs::read_to_string(&fp_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(n) = v.get("port").and_then(|x| x.as_u64()) { self.force_port.port = n.clamp(1, 65535) as u16; }
                imported.push("forceport.json".to_string());
            }
        }

        let fair_path = dir.join("mcsrfairplay.json");
        if let Ok(txt) = fs::read_to_string(&fair_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(b) = v.get("saveReversionMode").and_then(|x| x.as_bool()) { self.mcsr_fairplay.save_reversion_mode = b; }
                imported.push("mcsrfairplay.json".to_string());
            }
        }

        let sb_path = dir.join("sleepbackground.json");
        if let Ok(txt) = fs::read_to_string(&sb_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                let s = &mut self.sleep_background;
                if let Some(b) = v.get("BACKGROUND_FRAME_RATE:enabled").and_then(|x| x.as_bool()) { s.background_enabled = b; }
                if let Some(n) = v.get("BACKGROUND_FRAME_RATE:frameLimit").and_then(|x| x.as_u64()) { s.background_frame_limit = n as u32; }
                if let Some(b) = v.get("LOADING_SCREEN_FRAME_RATE:enabled").and_then(|x| x.as_bool()) { s.loading_screen_enabled = b; }
                if let Some(n) = v.get("LOADING_SCREEN_FRAME_RATE:frameLimit").and_then(|x| x.as_u64()) { s.loading_screen_frame_limit = n as u32; }
                if let Some(b) = v.get("WORLD_SETUP_FRAME_RATE:enabled").and_then(|x| x.as_bool()) { s.world_setup_enabled = b; }
                if let Some(n) = v.get("WORLD_SETUP_FRAME_RATE:frameLimit").and_then(|x| x.as_u64()) { s.world_setup_frame_limit = n as u32; }
                if let Some(n) = v.get("WORLD_SETUP_FRAME_RATE:maxTicks").and_then(|x| x.as_u64()) { s.world_setup_max_ticks = n as u32; }
                if let Some(b) = v.get("LOCKED_INSTANCE_FRAME_RATE:enabled").and_then(|x| x.as_bool()) { s.locked_instance_enabled = b; }
                if let Some(n) = v.get("LOCKED_INSTANCE_FRAME_RATE:frameLimit").and_then(|x| x.as_u64()) { s.locked_instance_frame_limit = n as u32; }
                if let Some(n) = v.get("LOCKED_INSTANCE_FRAME_RATE:tickInterval").and_then(|x| x.as_u64()) { s.locked_instance_tick_interval = n as u32; }
                if let Some(b) = v.get("LOADING_SCREEN_TICK_INTERVAL:enabled").and_then(|x| x.as_bool()) { s.loading_tick_enabled = b; }
                if let Some(n) = v.get("LOADING_SCREEN_TICK_INTERVAL:tickInterval").and_then(|x| x.as_u64()) { s.loading_tick_interval = n as u32; }
                if let Some(b) = v.get("LOG_INTERVAL:enabled").and_then(|x| x.as_bool()) { s.log_enabled = b; }
                if let Some(n) = v.get("LOG_INTERVAL:logInterval").and_then(|x| x.as_u64()) { s.log_interval = n as u32; }
                imported.push("sleepbackground.json".to_string());
            }
        }

        self.clamp_all();
        if imported.is_empty() {
            Err("No recognized MCSR JSON config files found.".to_string())
        } else {
            Ok(imported)
        }
    }

    /// Convert PieQueue settings into `mc116::ScanConfig` for the seed evaluator.
    /// Stronghold/decoration skipping are always-on default performance optimizations (not exposed settings).
    /// `rd_particles` / `particle_radius` are fixed to vanilla 1.16.1 `ClientWorld.doRandomBlockDisplayTicks`.
    pub fn to_scan_config(&self) -> mc116::ScanConfig {
        mc116::ScanConfig {
            rd_furnace: self.rd_furnace,
            rd_campfire: self.rd_campfire,
            rd_monument: self.rd_monument,
            rd_particles: 2,
            rd_entities: self.rd_entities,
            fov_deg: self.fov_deg,
            stretched_aspect: self.effective_preview_aspect(),
            particle_radius: 32,
            entity_spike_threshold: self.entity_spike_threshold,
            skip_strongholds: true,
            skip_decorations: true,
        }
    }
}
