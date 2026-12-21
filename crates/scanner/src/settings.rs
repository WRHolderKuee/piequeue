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

    /// Convert PieQueue settings into `mc116::ScanConfig` for the seed evaluator.
    pub fn to_scan_config(&self) -> mc116::ScanConfig {
        mc116::ScanConfig {
            rd_furnace: self.rd_furnace,
            rd_campfire: self.rd_campfire,
            rd_monument: self.rd_monument,
            rd_particles: self.rd_particles,
            rd_entities: self.rd_entities,
            fov_deg: self.fov_deg,
            stretched_aspect: self.effective_preview_aspect(),
            particle_radius: self.particle_radius,
            entity_spike_threshold: self.entity_spike_threshold,
            skip_strongholds: self.skip_strongholds || self.performance.lazy_stronghold,
            skip_decorations: self.skip_decorations,
        }
    }
}
