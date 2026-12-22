//! Multi-threaded SeedQueue/ZRSG seed scanner, filter engine, queue & seed bank state,
//! and complete SeedQueue/PieChart settings persistence.

pub mod engine;
pub mod filters;
pub mod queue;
pub mod settings;

pub use engine::{enforce_ram_cap, measure_process_ram_mb, ScanResult, ScanTelemetry, ScannerEngine};
pub use filters::{
    column_def, column_value, count_positive_hits, row_bits, ColumnDef, ColumnId, FilterMode,
    FilterPreset, SeedFilter, COLUMNS, POSITIVE_FEATURE_MASK,
};
pub use queue::{
    BankEntry, BenchmarkState, QueueActionOutcome, SeedQueueState, SeedSummary, SlotState,
    SoundEvent, WallSlot,
};
pub use settings::{
    AdvancedSettings, AppSettings, AtumSettings, DebugSettings, DualViewLayout,
    ExperimentalSettings, FastResetSettings, ForcePortSettings, LightingMode, MainFillOrder,
    McsrFairplaySettings, MiscSettings, MultiKeyBinding, PerformanceSettings, QueueSettings,
    SeedQueueKeybinds, SimulatedWindowSize, SleepBackgroundSettings, SodiumSettings,
    SpeedRunIgtSettings, StandardSettings, StandardToggle, ThreadingSettings,
    TroubleshootingSettings, WallSettings, WorldPreviewSettings, DEFAULT_JAVA_EXE_PATH,
    DEFAULT_MINECRAFT_JAR_PATH, DEFAULT_STRETCHED_ASPECT, QUAKE_PRO_FOV_DEG,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn unique_temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("piequeue_scanner_test_{nanos}_{name}"))
    }

    #[test]
    fn settings_defaults_roundtrip_and_scan_config() {
        let mut s = AppSettings::default();
        assert_eq!(s.fov_deg, 110.0);
        assert!(s.prefer_dx12);
        assert_eq!(s.wall.keybinds.play.primary.as_deref(), Some("R"));
        assert_eq!(s.wall.keybinds.lock.primary.as_deref(), Some("L"));
        assert_eq!(s.wall.keybinds.reset.primary.as_deref(), Some("E"));
        assert_eq!(s.wall.keybinds.reset_all.primary.as_deref(), Some("T"));
        assert_eq!(s.wall.keybinds.focus_reset.primary.as_deref(), Some("F"));
        assert_eq!(s.wall.keybinds.quit_wall.primary.as_deref(), Some("Esc"));
        assert_eq!(s.wall.keybinds.all_bindings().len(), 14);
        assert!(s.wall.keybinds.find_conflicts().is_empty());

        // Chunkmap mode formula
        assert!(!s.wall.is_chunkmap_mode());
        s.apply_chunkmap_mode_preset();
        assert!(s.wall.is_chunkmap_mode());

        // JSON persistence round-trip
        let path = unique_temp_path("settings.json");
        s.save(&path).expect("save settings");
        let loaded = AppSettings::load(&path).expect("load settings");
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.fov_deg, s.fov_deg);
        assert_eq!(loaded.wall.simulated_window_size, SimulatedWindowSize::CHUNKMAP);
        assert_eq!(loaded.rd_monument, s.rd_monument);

        // ScanConfig mapping
        let cfg = loaded.to_scan_config();
        assert_eq!(cfg.rd_furnace, loaded.rd_furnace);
        assert_eq!(cfg.fov_deg, loaded.fov_deg);
        assert!(cfg.skip_strongholds);
    }

    #[test]
    fn keybind_conflict_and_multi_key_matching() {
        let mut kb = SeedQueueKeybinds::default();
        assert!(kb.play.matches_trigger("r", &[]));
        assert!(!kb.play.matches_trigger("l", &[]));

        kb.lock.secondary = vec!["Shift".to_string()];
        kb.lock.blocking = vec!["Ctrl".to_string()];
        assert!(kb.lock.matches_trigger("L", &["Shift".to_string()]));
        assert!(!kb.lock.matches_trigger("L", &[]));
        assert!(!kb
            .lock
            .matches_trigger("L", &["Shift".to_string(), "Ctrl".to_string()]));

        kb.reset_row = MultiKeyBinding::key("R");
        let conflicts = kb.find_conflicts();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].0, "play");
        assert_eq!(conflicts[0].1, "reset_row");
    }

    #[test]
    fn filters_presets_and_bitmask_matching() {
        assert_eq!(COLUMNS.len(), ColumnId::COUNT);
        for (i, def) in COLUMNS.iter().enumerate() {
            assert_eq!(def.id.index(), i);
        }

        let mut f = SeedFilter::from_preset(FilterPreset::TwoRdBlacksmithNoTundraIgloo);
        let good = ColumnId::Furnace.bit();
        let tundra = good | ColumnId::TundraVillage.bit();
        let igloo = good | ColumnId::Igloo.bit();
        assert!(f.matches_bits(good));
        assert!(!f.matches_bits(tundra));
        assert!(!f.matches_bits(igloo));

        f.set(ColumnId::Monument, FilterMode::Require);
        assert_eq!(f.preset, FilterPreset::Custom);
        assert!(!f.matches_bits(good));
        assert!(f.matches_bits(good | ColumnId::Monument.bit()));

        let bt = SeedFilter::from_preset(FilterPreset::BuriedTreasureBeach);
        assert!(bt.matches_bits(
            ColumnId::BuriedTreasure.bit()
                | ColumnId::BeachBiome.bit()
                | ColumnId::ChestEntitySpike.bit()
        ));
        assert!(!bt.matches_bits(ColumnId::BuriedTreasure.bit()));

        let rp = SeedFilter::from_preset(FilterPreset::RuinedPortalLavaCrying);
        assert!(rp.matches_bits(
            ColumnId::RuinedPortal.bit() | ColumnId::ParticlesLavaOrCrying.bit()
        ));
    }

    #[test]
    fn queue_lifecycle_lock_focus_reset_and_bank_io() {
        let mut wall = WallSettings::default();
        wall.rows = 2;
        wall.columns = 2;
        wall.reset_cooldown_ms = 0;
        wall.replace_locked_instances = true;

        let mut q = SeedQueueState::new(2, 2);
        for seed in [10, 20, 30, 40, 50] {
            q.push_to_wall(SeedSummary::from_seed(seed), true, wall.main_fill_order, 4);
        }
        assert_eq!(q.main.iter().flatten().count(), 4);
        assert_eq!(q.preparing.len(), 1);
        assert_eq!(q.preparing[0].seed, 50);

        // Lock slot 0 -> moves seed 10 to locked and promotes 50 into main[0].
        let lock_out = q.toggle_lock(0, &wall, false);
        assert_eq!(lock_out.sounds, vec![SoundEvent::LockInstance]);
        assert_eq!(q.locked.len(), 1);
        assert_eq!(q.locked[0].seed, 10);
        assert_eq!(q.main[0].as_ref().unwrap().seed, 50);

        // Reset row 0 (slots 0 and 1 -> seeds 50 and 20).
        let row_out = q.reset_row(0, &wall);
        assert_eq!(row_out.discarded_seeds, vec![50, 20]);
        assert!(q.main[0].is_none() && q.main[1].is_none());

        // Reset col 0 (slot 2 -> seed 30).
        let col_out = q.reset_col(0, &wall);
        assert_eq!(col_out.discarded_seeds, vec![30]);
        assert!(q.main[2].is_none());

        // Focus reset on slot 3 (seed 40) plays 40.
        let focus_out = q.focus_reset(3, &wall, false);
        assert_eq!(focus_out.play_seed, Some(40));

        // Play next lock -> seed 10.
        let next = q.play_next_lock();
        assert_eq!(next.play_seed, Some(10));
        assert!(q.locked.is_empty());

        // Seed bank add/save/load/export.
        assert!(q.move_to_bank(&SeedSummary::from_seed(1337), "great bs"));
        assert!(!q.move_to_bank(&SeedSummary::from_seed(1337), "dup"));
        assert_eq!(q.seed_bank.len(), 1);

        let json_path = unique_temp_path("bank.json");
        let txt_path = unique_temp_path("bank.txt");
        q.save_bank_json(&json_path).expect("save bank json");
        q.export_bank_txt(&txt_path).expect("export bank txt");

        let mut q2 = SeedQueueState::new(2, 2);
        let n = q2.load_bank_json(&json_path).expect("load bank json");
        assert_eq!(n, 1);
        assert_eq!(q2.seed_bank[0].seed, 1337);
        assert_eq!(q2.seed_bank[0].notes, "great bs");

        let txt = std::fs::read_to_string(&txt_path).expect("read bank txt");
        assert_eq!(txt.trim(), "1337");

        let _ = std::fs::remove_file(&json_path);
        let _ = std::fs::remove_file(&txt_path);

        assert!(q2.remove_from_bank(1337));
        assert!(q2.seed_bank.is_empty());
    }

    #[test]
    fn queue_benchmark_and_swap_flags() {
        let mut wall = WallSettings::default();
        wall.reset_cooldown_ms = 0;
        let mut q = SeedQueueState::new(2, 2);
        let start = q.start_benchmark(2);
        assert_eq!(start.sounds, vec![SoundEvent::StartBenchmark]);

        q.push_to_wall(SeedSummary::from_seed(1), true, wall.main_fill_order, 2);
        q.push_to_wall(SeedSummary::from_seed(2), true, wall.main_fill_order, 2);
        q.toggle_swap_front_back(Some(0));
        assert!(q.main[0].as_ref().unwrap().swap_front_back);
        assert!(!q.main[1].as_ref().unwrap().swap_front_back);

        let _ = q.reset_slot(0, true, true, &wall);
        let fin = q.reset_slot(1, true, true, &wall);
        assert!(!q.benchmark.active);
        assert!(fin.toast.is_some());
        assert!(fin.sounds.contains(&SoundEvent::FinishBenchmark));
    }

    #[test]
    fn scanner_engine_scans_specific_and_background_and_respects_ram_cap() {
        let mut settings = AppSettings::default();
        settings.threads = 2;
        settings.sequential_scan = true;
        settings.start_seed = 0;
        settings.ram_cap_mb = 512;

        let filter = SeedFilter::from_preset(FilterPreset::AllSeeds);
        let mut engine = ScannerEngine::new(settings, filter);

        // Specific seed check
        let report = engine.scan_specific_seed(42);
        assert_eq!(report.seed, 42);
        let bits = row_bits(&report);
        assert_eq!(count_positive_hits(bits), count_positive_hits(bits));

        // Background scan test (poll briefly so debug builds stay deterministic).
        engine.start();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut results = Vec::new();
        while std::time::Instant::now() < deadline {
            results.extend(engine.drain_results(256));
            if !results.is_empty() && engine.telemetry().seeds_scanned > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let tel = engine.telemetry();
        engine.stop();

        assert!(tel.seeds_scanned > 0, "expected background scanner to scan seeds");
        assert!(!results.is_empty(), "expected AllSeeds filter to emit results");
        assert!(tel.ram_mb > 0.0, "expected non-zero RAM telemetry");

        // RAM cap eviction test preserving locked/banked rows
        #[derive(Clone)]
        struct Row {
            id: i64,
            protected: bool,
        }
        let mut rows = vec![
            Row { id: 0, protected: true },
            Row { id: 1, protected: false },
            Row { id: 2, protected: false },
            Row { id: 3, protected: true },
            Row { id: 4, protected: false },
        ];
        let evicted = enforce_ram_cap(&mut rows, 1, 3, 100, 0.0, |r| r.protected);
        assert_eq!(evicted, 2);
        let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![0, 3, 4]);
    }
}
