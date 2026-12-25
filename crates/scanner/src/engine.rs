//! Multi-threaded `rayon` + `crossbeam_channel` SeedQueue/ZRSG scanning engine.
//!
//! Runs continuously in background worker threads without stalling the UI,
//! tracks live throughput/match/RAM telemetry, supports hot config updates,
//! single-seed inspection, and RAM-capped row eviction protecting locked/banked seeds.

use crate::filters::{count_positive_hits, row_bits, SeedFilter};
use crate::settings::AppSettings;
use crossbeam_channel::{bounded, Receiver, Sender, TryRecvError, TrySendError};
use mc116::{evaluate_seed, ScanConfig, SeedReport};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Result emitted by the background scanner for each matched (or sampled) seed.
#[derive(Clone, Debug)]
pub struct ScanResult {
    pub seed: i64,
    pub feature_bits: u32,
    pub positive_count: u8,
    pub report: SeedReport,
    pub matched: bool,
    pub seq: u64,
}

impl ScanResult {
    pub fn from_report(report: SeedReport, matched: bool, seq: u64) -> Self {
        let feature_bits = row_bits(&report);
        let positive_count = count_positive_hits(feature_bits);
        Self {
            seed: report.seed,
            feature_bits,
            positive_count,
            report,
            matched,
            seq,
        }
    }
}

/// Live scanner telemetry snapshot for the UI stats bar.
#[derive(Clone, Debug, Default)]
pub struct ScanTelemetry {
    pub seeds_scanned: u64,
    pub seeds_matched: u64,
    pub seeds_per_sec: f64,
    pub elapsed_secs: f64,
    pub ram_mb: f64,
    pub ram_cap_mb: u64,
    pub is_running: bool,
    pub is_paused: bool,
    pub active_threads: usize,
    pub match_rate_1_in_k: f64,
    pub evicted_rows: u64,
    pub queue_depth: usize,
}

struct SharedState {
    stop: AtomicBool,
    paused: AtomicBool,
    seeds_scanned: AtomicU64,
    seeds_matched: AtomicU64,
    next_seq: AtomicU64,
    next_seed_cursor: AtomicI64,
    evicted_rows: AtomicU64,
    config: RwLock<EngineConfig>,
    started_at: Mutex<Option<Instant>>,
    total_paused_secs: Mutex<f64>,
    pause_started_at: Mutex<Option<Instant>>,
    wake_mu: Mutex<()>,
    wake_cv: Condvar,
    active_threads: AtomicU64,
}

#[derive(Clone)]
struct EngineConfig {
    scan_cfg: ScanConfig,
    filter: SeedFilter,
    sequential_scan: bool,
    start_seed: i64,
    threads: usize,
    ram_cap_mb: u64,
    emit_unmatched_sample_every: u64,
}

impl EngineConfig {
    fn from_settings(settings: &AppSettings, filter: SeedFilter) -> Self {
        let emit_unmatched_sample_every = if filter.only_matches { 0 } else { 1 };
        Self {
            scan_cfg: settings.to_scan_config(),
            filter,
            sequential_scan: settings.sequential_scan,
            start_seed: settings.start_seed,
            threads: settings.effective_threads(),
            ram_cap_mb: settings.ram_cap_mb,
            emit_unmatched_sample_every,
        }
    }
}

/// Fast non-blocking multi-threaded background seed scanner.
pub struct ScannerEngine {
    shared: Arc<SharedState>,
    tx: Sender<ScanResult>,
    rx: Receiver<ScanResult>,
    coordinator: Option<JoinHandle<()>>,
    channel_cap: usize,
}

impl ScannerEngine {
    /// Default bounded result channel capacity to prevent runaway RAM if UI slows down.
    pub const DEFAULT_CHANNEL_CAP: usize = 4096;

    pub fn new(settings: AppSettings, filter: SeedFilter) -> Self {
        let channel_cap = Self::DEFAULT_CHANNEL_CAP;
        let (tx, rx) = bounded(channel_cap);
        let cfg = EngineConfig::from_settings(&settings, filter);
        let start_seed = cfg.start_seed;
        let threads = cfg.threads;
        let shared = Arc::new(SharedState {
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            seeds_scanned: AtomicU64::new(0),
            seeds_matched: AtomicU64::new(0),
            next_seq: AtomicU64::new(0),
            next_seed_cursor: AtomicI64::new(start_seed),
            evicted_rows: AtomicU64::new(0),
            config: RwLock::new(cfg),
            started_at: Mutex::new(None),
            total_paused_secs: Mutex::new(0.0),
            pause_started_at: Mutex::new(None),
            wake_mu: Mutex::new(()),
            wake_cv: Condvar::new(),
            active_threads: AtomicU64::new(threads as u64),
        });
        Self {
            shared,
            tx,
            rx,
            coordinator: None,
            channel_cap,
        }
    }

    /// Start scanning in the background (or resume if already running and paused).
    pub fn start(&mut self) {
        if self.coordinator.is_some() {
            self.resume();
            return;
        }
        self.start_internal(false);
    }

    fn start_internal(&mut self, start_paused: bool) {
        self.shared.stop.store(false, Ordering::SeqCst);
        self.shared.paused.store(start_paused, Ordering::SeqCst);
        if let Ok(mut started) = self.shared.started_at.lock() {
            if started.is_none() {
                *started = Some(Instant::now());
            }
        }
        if let Ok(mut ps) = self.shared.pause_started_at.lock() {
            *ps = if start_paused {
                Some(Instant::now())
            } else {
                None
            };
        }

        let shared = Arc::clone(&self.shared);
        let tx = self.tx.clone();

        let handle = thread::Builder::new()
            .name("piequeue-scanner".to_string())
            .spawn(move || {
                let threads = shared
                    .config
                    .read()
                    .map(|c| c.threads.max(1))
                    .unwrap_or(4);
                shared
                    .active_threads
                    .store(threads as u64, Ordering::Relaxed);

                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .thread_name(|i| format!("piequeue-scan-{i}"))
                    .build()
                    .unwrap_or_else(|_| {
                        rayon::ThreadPoolBuilder::new()
                            .build()
                            .expect("failed to build fallback rayon pool")
                    });

                let base_entropy = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0x9E37_79B9_7F4A_7C15);

                let batch_size: usize = 512;
                let mut round: u64 = 0;

                while !shared.stop.load(Ordering::Relaxed) {
                    if shared.paused.load(Ordering::Relaxed) {
                        if let Ok(guard) = shared.wake_mu.lock() {
                            if shared.paused.load(Ordering::Relaxed)
                                && !shared.stop.load(Ordering::Relaxed)
                            {
                                let _ = shared.wake_cv.wait_timeout(guard, Duration::from_millis(50));
                            }
                        }
                        continue;
                    }

                    // Backpressure: if the UI hasn't drained the channel yet, yield briefly.
                    if tx.is_full() {
                        if let Ok(guard) = shared.wake_mu.lock() {
                            if !shared.stop.load(Ordering::Relaxed)
                                && !shared.paused.load(Ordering::Relaxed)
                            {
                                let _ = shared.wake_cv.wait_timeout(guard, Duration::from_millis(5));
                            }
                        }
                        continue;
                    }

                    let cfg = match shared.config.read() {
                        Ok(g) => g.clone(),
                        Err(e) => e.into_inner().clone(),
                    };

                    let seeds: Vec<i64> = if cfg.sequential_scan {
                        let start = shared
                            .next_seed_cursor
                            .fetch_add(batch_size as i64, Ordering::Relaxed);
                        (0..batch_size)
                            .map(|i| start.wrapping_add(i as i64))
                            .collect()
                    } else {
                        let r = round;
                        round = round.wrapping_add(1);
                        (0..batch_size)
                            .map(|i| {
                                let z = base_entropy
                                    .wrapping_add(r.wrapping_mul(0xD6E8_FEB8_6659_FD93))
                                    .wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                                splitmix64(z) as i64
                            })
                            .collect()
                    };

                    let (req_mask, exc_mask) = cfg.filter.masks();
                    let min_pos = cfg.filter.min_positive_hits;
                    let emit_unmatched = cfg.emit_unmatched_sample_every > 0;
                    let scan_cfg = &cfg.scan_cfg;

                    pool.install(|| {
                        seeds.par_iter().for_each(|&seed| {
                            if shared.stop.load(Ordering::Relaxed)
                                || shared.paused.load(Ordering::Relaxed)
                            {
                                return;
                            }
                            let report = evaluate_seed(seed, scan_cfg);
                            let feature_bits = row_bits(&report);
                            let positive_count = count_positive_hits(feature_bits);
                            let matched = (feature_bits & req_mask) == req_mask
                                && (feature_bits & exc_mask) == 0
                                && (min_pos == 0 || positive_count as u32 >= min_pos);
                            // Increment scanned before matched so Acquire/Release readers never see matched > scanned.
                            shared.seeds_scanned.fetch_add(1, Ordering::Release);
                            if matched {
                                shared.seeds_matched.fetch_add(1, Ordering::Release);
                            }
                            if matched || emit_unmatched {
                                let seq = shared.next_seq.fetch_add(1, Ordering::Relaxed);
                                let res = ScanResult {
                                    seed: report.seed,
                                    feature_bits,
                                    positive_count,
                                    report,
                                    matched,
                                    seq,
                                };
                                match tx.try_send(res) {
                                    Ok(()) | Err(TrySendError::Full(_)) => {}
                                    Err(TrySendError::Disconnected(_)) => {
                                        shared.stop.store(true, Ordering::Relaxed);
                                    }
                                }
                            }
                        });
                    });
                }
            })
            .expect("failed to spawn piequeue-scanner coordinator thread");

        self.coordinator = Some(handle);
    }

    /// Pause scanning without tearing down worker threads.
    pub fn pause(&self) {
        if !self.shared.paused.swap(true, Ordering::SeqCst) {
            if let Ok(mut ps) = self.shared.pause_started_at.lock() {
                *ps = Some(Instant::now());
            }
        }
    }

    /// Resume scanning after a pause.
    pub fn resume(&self) {
        if self.shared.paused.swap(false, Ordering::SeqCst) {
            if let (Ok(mut ps), Ok(mut paused_total)) = (
                self.shared.pause_started_at.lock(),
                self.shared.total_paused_secs.lock(),
            ) {
                if let Some(p_start) = ps.take() {
                    *paused_total += p_start.elapsed().as_secs_f64();
                }
            }
            self.shared.wake_cv.notify_all();
        }
    }

    /// Toggle pause state; returns the new `is_paused` value.
    pub fn toggle_pause(&self) -> bool {
        if self.is_paused() {
            self.resume();
            false
        } else {
            self.pause();
            true
        }
    }

    /// Stop background coordinator thread cleanly.
    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake_cv.notify_all();
        if let Some(handle) = self.coordinator.take() {
            let _ = handle.join();
        }
    }

    /// Reset all counters, elapsed timer, sequential cursor, and drain buffered results.
    pub fn reset(&mut self) {
        let was_running = self.coordinator.is_some();
        let was_paused = self.is_paused();
        self.stop();

        self.shared.seeds_scanned.store(0, Ordering::SeqCst);
        self.shared.seeds_matched.store(0, Ordering::SeqCst);
        self.shared.next_seq.store(0, Ordering::SeqCst);
        self.shared.evicted_rows.store(0, Ordering::SeqCst);
        let start_seed = self
            .shared
            .config
            .read()
            .map(|c| c.start_seed)
            .unwrap_or(0);
        self.shared
            .next_seed_cursor
            .store(start_seed, Ordering::SeqCst);
        if let Ok(mut started) = self.shared.started_at.lock() {
            *started = None;
        }
        if let Ok(mut paused_total) = self.shared.total_paused_secs.lock() {
            *paused_total = 0.0;
        }
        if let Ok(mut ps) = self.shared.pause_started_at.lock() {
            *ps = None;
        }

        // Drain stale results from channel.
        while self.rx.try_recv().is_ok() {}

        if was_running {
            self.start_internal(was_paused);
        }
    }

    /// Hot-update scanner settings and filter rules.
    /// If thread count changed while running, restarts the pool smoothly.
    pub fn update_config(&mut self, settings: AppSettings, filter: SeedFilter) {
        let new_cfg = EngineConfig::from_settings(&settings, filter);
        let old_threads = self
            .shared
            .config
            .read()
            .map(|c| c.threads)
            .unwrap_or(new_cfg.threads);
        let threads_changed = old_threads != new_cfg.threads;

        if let Ok(mut guard) = self.shared.config.write() {
            *guard = new_cfg;
        }

        if threads_changed && self.coordinator.is_some() {
            let was_paused = self.is_paused();
            self.stop();
            self.start_internal(was_paused);
        }
    }

    /// Synchronously evaluate a single specific seed using the current settings.
    pub fn scan_specific_seed(&self, seed: i64) -> SeedReport {
        let scan_cfg = self
            .shared
            .config
            .read()
            .map(|c| c.scan_cfg.clone())
            .unwrap_or_default();
        evaluate_seed(seed, &scan_cfg)
    }

    /// Synchronously evaluate a specific seed and wrap it as a `ScanResult`.
    pub fn evaluate_specific_seed(&self, seed: i64) -> ScanResult {
        let (scan_cfg, filter) = self
            .shared
            .config
            .read()
            .map(|c| (c.scan_cfg.clone(), c.filter.clone()))
            .unwrap_or_default();
        let report = evaluate_seed(seed, &scan_cfg);
        let matched = filter.matches(&report);
        let seq = self.shared.next_seq.fetch_add(1, Ordering::Relaxed);
        ScanResult::from_report(report, matched, seq)
    }

    /// Drain up to `max_count` buffered results without blocking the UI thread.
    pub fn drain_results(&self, max_count: usize) -> Vec<ScanResult> {
        let mut out = Vec::with_capacity(max_count.min(self.rx.len()));
        for _ in 0..max_count {
            match self.rx.try_recv() {
                Ok(r) => out.push(r),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        out
    }

    pub fn is_running(&self) -> bool {
        self.coordinator.is_some()
    }

    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }

    pub fn channel_capacity(&self) -> usize {
        self.channel_cap
    }

    /// Record additional evicted rows (e.g., when UI calls `enforce_ram_cap`).
    pub fn record_evicted(&self, count: usize) {
        if count > 0 {
            self.shared
                .evicted_rows
                .fetch_add(count as u64, Ordering::Relaxed);
        }
    }

    /// Snapshot live telemetry for display.
    pub fn telemetry(&self) -> ScanTelemetry {
        // Load matched BEFORE scanned with Acquire ordering to match worker Release ordering
        // so callers never observe seeds_matched > seeds_scanned.
        let seeds_matched = self.shared.seeds_matched.load(Ordering::Acquire);
        let seeds_scanned = self
            .shared
            .seeds_scanned
            .load(Ordering::Acquire)
            .max(seeds_matched);
        let is_running = self.is_running();
        let is_paused = self.is_paused();
        let ram_cap_mb = self
            .shared
            .config
            .read()
            .map(|c| c.ram_cap_mb)
            .unwrap_or(2048);
        let active_threads = self.shared.active_threads.load(Ordering::Relaxed) as usize;
        let evicted_rows = self.shared.evicted_rows.load(Ordering::Relaxed);
        let queue_depth = self.rx.len();

        let mut elapsed_secs = 0.0;
        if let Ok(started) = self.shared.started_at.lock() {
            if let Some(t0) = *started {
                let raw = t0.elapsed().as_secs_f64();
                let paused_total = self
                    .shared
                    .total_paused_secs
                    .lock()
                    .map(|g| *g)
                    .unwrap_or(0.0);
                let current_pause = self
                    .shared
                    .pause_started_at
                    .lock()
                    .ok()
                    .and_then(|g| g.map(|p| p.elapsed().as_secs_f64()))
                    .unwrap_or(0.0);
                elapsed_secs = (raw - paused_total - current_pause).max(0.0);
            }
        }

        let seeds_per_sec = if elapsed_secs > 1e-4 {
            seeds_scanned as f64 / elapsed_secs
        } else {
            0.0
        };
        let match_rate_1_in_k = if seeds_matched > 0 {
            seeds_scanned as f64 / seeds_matched as f64
        } else {
            0.0
        };

        let ram_mb = measure_process_ram_mb()
            .unwrap_or_else(|| (queue_depth * std::mem::size_of::<ScanResult>()) as f64 / 1_048_576.0);

        ScanTelemetry {
            seeds_scanned,
            seeds_matched,
            seeds_per_sec,
            elapsed_secs,
            ram_mb,
            ram_cap_mb,
            is_running,
            is_paused,
            active_threads,
            match_rate_1_in_k,
            evicted_rows,
            queue_depth,
        }
    }
}

impl Drop for ScannerEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Enforce `ram_cap_mb` and `max_rows` on a row buffer by evicting the oldest
/// **unprotected** rows (never evicts rows where `is_protected(row)` is true,
/// e.g. locked or banked seeds). Returns the number of evicted rows.
pub fn enforce_ram_cap<T, F>(
    rows: &mut Vec<T>,
    ram_cap_mb: u64,
    max_rows: usize,
    approx_bytes_per_row: usize,
    current_process_ram_mb: f64,
    is_protected: F,
) -> usize
where
    F: Fn(&T) -> bool,
{
    let cap_bytes = ram_cap_mb.saturating_mul(1_048_576) as usize;
    let est_bytes = rows.len().saturating_mul(approx_bytes_per_row.max(1));
    let over_row_limit = rows.len() > max_rows;
    let over_est_cap = ram_cap_mb > 0 && est_bytes > cap_bytes;
    let over_mem_limit =
        over_est_cap || (ram_cap_mb > 0 && current_process_ram_mb > ram_cap_mb as f64);

    if !over_row_limit && !over_mem_limit {
        return 0;
    }

    let target_rows = if over_est_cap {
        (cap_bytes / approx_bytes_per_row.max(1)).min(max_rows)
    } else if over_mem_limit {
        // Process RAM exceeded cap: shed ~20% of unprotected rows (keep protected rows!).
        rows.len().saturating_mul(4) / 5
    } else {
        max_rows
    };

    if rows.len() <= target_rows {
        return 0;
    }

    let mut to_evict = rows.len() - target_rows;
    let mut evicted = 0usize;
    rows.retain(|row| {
        if to_evict > 0 && !is_protected(row) {
            to_evict -= 1;
            evicted += 1;
            false
        } else {
            true
        }
    });
    evicted
}

/// Fast SplitMix64 hash for lock-free per-seed randomization.
#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Lightweight process RSS / Working Set measurement in MiB (zero external crates).
#[cfg(target_os = "windows")]
pub fn measure_process_ram_mb() -> Option<f64> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }

    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(
            process: isize,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };

    let ok = unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb)
    };
    if ok != 0 {
        Some(counters.WorkingSetSize as f64 / 1_048_576.0)
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn measure_process_ram_mb() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforce_ram_cap_zero_disables_memory_eviction() {
        let mut rows = vec![1, 2, 3, 4];
        let evicted = enforce_ram_cap(&mut rows, 0, 10, 1_000_000, 9999.0, |_| false);
        assert_eq!(evicted, 0);
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn pause_resume_subtracts_paused_duration_accurately() {
        let mut settings = AppSettings::default();
        settings.threads = 1;
        let mut engine = ScannerEngine::new(settings, SeedFilter::default());
        engine.start();
        thread::sleep(Duration::from_millis(60));
        engine.pause();
        let at_pause = engine.telemetry().elapsed_secs;
        thread::sleep(Duration::from_millis(120));
        let while_paused = engine.telemetry().elapsed_secs;
        assert!(
            (while_paused - at_pause).abs() < 0.05,
            "elapsed should freeze while paused: at_pause={at_pause}, while_paused={while_paused}"
        );
        engine.resume();
        let after_resume = engine.telemetry().elapsed_secs;
        assert!(
            after_resume < at_pause + 0.08,
            "paused duration must not jump into elapsed after resume: at_pause={at_pause}, after_resume={after_resume}"
        );
        assert!(engine.telemetry().seeds_matched <= engine.telemetry().seeds_scanned);
        engine.stop();
    }
}
