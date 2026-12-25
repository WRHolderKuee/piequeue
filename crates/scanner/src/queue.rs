//! SeedQueue-style queue state machine: `main` wall grid, `locked` group,
//! `preparing` slots, `seed_bank`, front/back view swap flags, audio events, and benchmark RPS tracker.

use crate::settings::{MainFillOrder, WallSettings};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Lifecycle state of a single SeedQueue slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SlotState {
    #[default]
    Empty,
    Scanning,
    Preparing,
    Main,
    Locked,
    Scheduled,
    Playing,
    Discarded,
}

/// All 13 upstream SeedQueue audio event cues (`SeedQueueSounds.java`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundEvent {
    PlayInstance,
    LockInstance,
    ResetInstance,
    ResetAll,
    ResetColumn,
    ResetRow,
    ScheduleJoin,
    ScheduleAll,
    ScheduledJoinWarning,
    StartBenchmark,
    FinishBenchmark,
    OpenWall,
    BypassWall,
}

/// Lightweight metadata stored in a queue slot or seed bank entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedSummary {
    pub seed: i64,
    pub preset_tag: String,
    pub biome_name: String,
    pub spawn_xyz: [i32; 3],
    pub feature_bits: u32,
    pub positive_count: u8,
    pub key_distances: String,
}

impl SeedSummary {
    pub fn from_seed(seed: i64) -> Self {
        Self {
            seed,
            preset_tag: String::new(),
            biome_name: "Unknown".to_string(),
            spawn_xyz: [0, 64, 0],
            feature_bits: 0,
            positive_count: 0,
            key_distances: String::new(),
        }
    }

    /// Build a compact queue/bank summary from a full `mc116::SeedReport`.
    pub fn from_report(report: &mc116::SeedReport, preset_tag: impl Into<String>) -> Self {
        let feature_bits = crate::filters::row_bits(report);
        let positive_count = crate::filters::count_positive_hits(feature_bits);
        let mut dists = Vec::new();
        if let Some(d) = report.closest_village_dist {
            dists.push(format!("Vil {:.0}m", d));
        }
        if let Some(d) = report.closest_monument_dist {
            dists.push(format!("Mon {:.0}m", d));
        }
        if let Some(d) = report.closest_bt_dist {
            dists.push(format!("BT {:.0}m", d));
        }
        if let Some(d) = report.closest_portal_dist {
            dists.push(format!("RP {:.0}m", d));
        }
        Self {
            seed: report.seed,
            preset_tag: preset_tag.into(),
            biome_name: report.spawn_biome_name.clone(),
            spawn_xyz: [
                report.spawn.spawn_x,
                report.spawn.spawn_y,
                report.spawn.spawn_z,
            ],
            feature_bits,
            positive_count,
            key_distances: dists.join(" · "),
        }
    }
}

/// A slot inside the `main`, `locked`, or `preparing` SeedQueue groups.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WallSlot {
    pub seed: i64,
    pub summary: SeedSummary,
    pub state: SlotState,
    pub locked: bool,
    pub scheduled: bool,
    pub scheduled_warned: bool,
    pub generation_pct: u8,
    pub ready: bool,
    pub frozen_preview: bool,
    /// Per-slot toggle flipping Front and Back views on Screen 2.
    pub swap_front_back: bool,
    #[serde(skip)]
    pub first_rendered_at: Option<Instant>,
}

impl WallSlot {
    pub fn new(summary: SeedSummary, state: SlotState, ready: bool) -> Self {
        let seed = summary.seed;
        Self {
            seed,
            summary,
            state,
            locked: state == SlotState::Locked,
            scheduled: state == SlotState::Scheduled,
            scheduled_warned: false,
            generation_pct: if ready { 100 } else { 0 },
            ready,
            frozen_preview: false,
            swap_front_back: false,
            first_rendered_at: Some(Instant::now()),
        }
    }

    pub fn mark_rendered_now(&mut self) {
        if self.first_rendered_at.is_none() {
            self.first_rendered_at = Some(Instant::now());
        }
    }

    pub fn past_cooldown(&self, cooldown_ms: u32) -> bool {
        if cooldown_ms == 0 {
            return true;
        }
        match self.first_rendered_at {
            Some(t) => t.elapsed() >= Duration::from_millis(cooldown_ms as u64),
            None => false,
        }
    }

    pub fn can_reset(&self, ignore_lock: bool, ignore_cooldown: bool, cooldown_ms: u32) -> bool {
        if !ignore_lock && self.locked {
            return false;
        }
        if !ignore_cooldown && !self.past_cooldown(cooldown_ms) {
            return false;
        }
        true
    }
}

/// Persistent entry saved in the Seed Bank (`seed_bank.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BankEntry {
    pub seed: i64,
    pub timestamp_unix: u64,
    pub preset_tag: String,
    pub biome_name: String,
    pub spawn_xyz: [i32; 3],
    pub feature_bits: u32,
    pub positive_count: u8,
    pub key_distances: String,
    pub notes: String,
}

impl BankEntry {
    pub fn from_summary(summary: &SeedSummary, notes: impl Into<String>) -> Self {
        let timestamp_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            seed: summary.seed,
            timestamp_unix,
            preset_tag: summary.preset_tag.clone(),
            biome_name: summary.biome_name.clone(),
            spawn_xyz: summary.spawn_xyz,
            feature_bits: summary.feature_bits,
            positive_count: summary.positive_count,
            key_distances: summary.key_distances.clone(),
            notes: notes.into(),
        }
    }
}

/// Benchmark state tracking resets per second (RPS) on the Wall.
#[derive(Clone, Debug, Default)]
pub struct BenchmarkState {
    pub active: bool,
    pub goal: u32,
    pub completed: u32,
    pub started_at: Option<Instant>,
    pub last_result_toast: Option<String>,
}

impl BenchmarkState {
    pub fn elapsed_secs(&self) -> f64 {
        self.started_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn rps(&self) -> f64 {
        let secs = self.elapsed_secs();
        if secs <= 1e-6 {
            0.0
        } else {
            self.completed as f64 / secs
        }
    }

    pub fn finish_toast(&self) -> String {
        let secs = self.elapsed_secs();
        let rps = self.rps();
        format!(
            "{} resets in {:.2}s ({:.1} RPS)",
            self.completed, secs, rps
        )
    }
}

/// Outcome returned by queue actions so the UI can emit audio, switch screens, or show toasts.
#[derive(Clone, Debug, Default)]
pub struct QueueActionOutcome {
    pub sounds: Vec<SoundEvent>,
    pub play_seed: Option<i64>,
    pub discarded_seeds: Vec<i64>,
    pub toast: Option<String>,
}

/// Full SeedQueue state managing `main`, `locked`, `preparing`, `seed_bank`, and benchmark state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeedQueueState {
    pub main: Vec<Option<WallSlot>>,
    pub locked: Vec<WallSlot>,
    pub preparing: Vec<WallSlot>,
    pub seed_bank: Vec<BankEntry>,
    pub active_index: Option<usize>,
    pub focused_index: Option<usize>,
    /// Global default toggle flipping Front/Back views across tiles.
    pub swap_front_back: bool,
    pub last_locked_seed: Option<i64>,
    pub blocked_main_positions: HashSet<usize>,
    pub rows: u32,
    pub columns: u32,
    pub total_resets: u64,
    #[serde(skip)]
    pub benchmark: BenchmarkState,
    #[serde(skip)]
    fill_cursor: u64,
}

impl Default for SeedQueueState {
    fn default() -> Self {
        Self::new(2, 2)
    }
}

impl SeedQueueState {
    pub fn new(rows: u32, columns: u32) -> Self {
        let rows = rows.clamp(1, 10);
        let columns = columns.clamp(1, 10);
        let size = (rows as usize) * (columns as usize);
        Self {
            main: vec![None; size],
            locked: Vec::new(),
            preparing: Vec::new(),
            seed_bank: Vec::new(),
            active_index: None,
            focused_index: None,
            swap_front_back: false,
            last_locked_seed: None,
            blocked_main_positions: HashSet::new(),
            rows,
            columns,
            total_resets: 0,
            benchmark: BenchmarkState::default(),
            fill_cursor: 0,
        }
    }

    /// Resize the `main` wall grid while preserving existing occupied slots in order.
    pub fn resize_grid(&mut self, rows: u32, columns: u32) {
        let rows = rows.clamp(1, 10);
        let columns = columns.clamp(1, 10);
        if self.rows == rows && self.columns == columns {
            return;
        }
        let new_len = (rows as usize) * (columns as usize);
        let mut kept: Vec<WallSlot> = self.main.drain(..).flatten().collect();
        self.rows = rows;
        self.columns = columns;
        self.main = vec![None; new_len];
        self.blocked_main_positions.clear();
        for (i, mut slot) in kept.drain(..).enumerate() {
            if i < new_len {
                self.main[i] = Some(slot);
            } else if slot.locked {
                slot.state = SlotState::Locked;
                self.locked.push(slot);
            } else {
                slot.state = SlotState::Preparing;
                slot.scheduled = false;
                self.preparing.push(slot);
            }
        }
        if self.active_index.is_some_and(|i| i >= new_len) {
            self.active_index = None;
        }
        if self.focused_index.is_some_and(|i| i >= new_len) {
            self.focused_index = None;
        }
    }

    pub fn grid_size(&self) -> usize {
        (self.rows as usize) * (self.columns as usize)
    }

    pub fn is_seed_locked_or_banked(&self, seed: i64) -> bool {
        self.locked.iter().any(|s| s.seed == seed)
            || self.seed_bank.iter().any(|b| b.seed == seed)
            || self
                .main
                .iter()
                .flatten()
                .any(|s| s.seed == seed && s.locked)
    }

    pub fn has_seed(&self, seed: i64) -> bool {
        self.main.iter().flatten().any(|s| s.seed == seed)
            || self.locked.iter().any(|s| s.seed == seed)
            || self.preparing.iter().any(|s| s.seed == seed)
    }

    pub fn scheduled_count(&self) -> usize {
        self.locked.iter().filter(|s| s.scheduled).count()
            + self.main.iter().flatten().filter(|s| s.scheduled).count()
    }

    pub fn total_queued(&self) -> usize {
        self.main.iter().flatten().count() + self.locked.len() + self.preparing.len()
    }

    /// Push a seed onto the `main` wall grid (honoring `main_fill_order` & `blocked_main_positions`),
    /// or into `preparing` if all unblocked main slots are full.
    /// Returns `Some(main_index)` if placed on `main`, else `None` (placed in `preparing` or deduplicated).
    pub fn push_to_wall(
        &mut self,
        summary: SeedSummary,
        ready: bool,
        fill_order: MainFillOrder,
        max_preparing: usize,
    ) -> Option<usize> {
        if self.has_seed(summary.seed) {
            return None;
        }
        if let Some(idx) = self.find_empty_main_slot(fill_order) {
            let mut slot = WallSlot::new(summary, SlotState::Main, ready);
            slot.swap_front_back = self.swap_front_back;
            self.main[idx] = Some(slot);
            if self.active_index.is_none() {
                self.active_index = Some(idx);
            }
            return Some(idx);
        }
        if self.preparing.len() < max_preparing.max(1) {
            let mut slot = WallSlot::new(summary, SlotState::Preparing, ready);
            slot.swap_front_back = self.swap_front_back;
            self.preparing.push(slot);
        }
        None
    }

    /// Promote seeds from `preparing` into any empty unblocked `main` slots.
    pub fn promote_preparing(&mut self, fill_order: MainFillOrder) -> usize {
        let mut promoted = 0;
        while !self.preparing.is_empty() {
            let Some(idx) = self.find_empty_main_slot(fill_order) else {
                break;
            };
            let mut slot = self.preparing.remove(0);
            slot.state = SlotState::Main;
            slot.first_rendered_at = Some(Instant::now());
            self.main[idx] = Some(slot);
            promoted += 1;
        }
        promoted
    }

    fn find_empty_main_slot(&mut self, order: MainFillOrder) -> Option<usize> {
        let len = self.main.len();
        if len == 0 {
            return None;
        }
        match order {
            MainFillOrder::Forward => (0..len)
                .find(|&i| self.main[i].is_none() && !self.blocked_main_positions.contains(&i)),
            MainFillOrder::Backward => (0..len)
                .rev()
                .find(|&i| self.main[i].is_none() && !self.blocked_main_positions.contains(&i)),
            MainFillOrder::Random => {
                let empty: Vec<usize> = (0..len)
                    .filter(|&i| self.main[i].is_none() && !self.blocked_main_positions.contains(&i))
                    .collect();
                if empty.is_empty() {
                    return None;
                }
                // Deterministic lightweight mixing to avoid extra crate dependency.
                self.fill_cursor = self
                    .fill_cursor
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let pick = ((self.fill_cursor >> 32) as usize) % empty.len();
                Some(empty[pick])
            }
        }
    }

    /// Reset a single `main` slot (returns outcome with discarded seed).
    pub fn reset_slot(
        &mut self,
        index: usize,
        ignore_lock: bool,
        ignore_cooldown: bool,
        wall: &WallSettings,
    ) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if index >= self.main.len() {
            return out;
        }
        let can_reset = self.main[index]
            .as_ref()
            .is_some_and(|s| s.can_reset(ignore_lock, ignore_cooldown, wall.reset_cooldown_ms));
        if !can_reset {
            return out;
        }
        if let Some(mut slot) = self.main[index].take() {
            slot.state = SlotState::Discarded;
            if self.last_locked_seed == Some(slot.seed) {
                self.last_locked_seed = None;
            }
            out.discarded_seeds.push(slot.seed);
            out.sounds.push(SoundEvent::ResetInstance);
            self.total_resets += 1;
            self.tick_benchmark(&mut out);
            self.promote_preparing(wall.main_fill_order);
        }
        out
    }

    /// Reset all unlocked slots in a given wall row (`0..rows`).
    pub fn reset_row(&mut self, row: u32, wall: &WallSettings) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if row >= self.rows {
            return out;
        }
        let start = (row as usize) * (self.columns as usize);
        let end = (start + self.columns as usize).min(self.main.len());
        let mut any = false;
        for idx in start..end {
            let can = self.main[idx]
                .as_ref()
                .is_some_and(|s| s.can_reset(false, false, wall.reset_cooldown_ms));
            if can {
                if let Some(slot) = self.main[idx].take() {
                    if self.last_locked_seed == Some(slot.seed) {
                        self.last_locked_seed = None;
                    }
                    out.discarded_seeds.push(slot.seed);
                    self.total_resets += 1;
                    any = true;
                }
            }
        }
        if any {
            out.sounds.push(SoundEvent::ResetRow);
            self.promote_preparing(wall.main_fill_order);
        }
        out
    }

    /// Reset all unlocked slots in a given wall column (`0..columns`).
    pub fn reset_col(&mut self, col: u32, wall: &WallSettings) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if col >= self.columns {
            return out;
        }
        let mut any = false;
        let stride = self.columns as usize;
        let mut idx = col as usize;
        while idx < self.main.len() {
            let can = self.main[idx]
                .as_ref()
                .is_some_and(|s| s.can_reset(false, false, wall.reset_cooldown_ms));
            if can {
                if let Some(slot) = self.main[idx].take() {
                    if self.last_locked_seed == Some(slot.seed) {
                        self.last_locked_seed = None;
                    }
                    out.discarded_seeds.push(slot.seed);
                    self.total_resets += 1;
                    any = true;
                }
            }
            idx += stride;
        }
        if any {
            out.sounds.push(SoundEvent::ResetColumn);
            self.promote_preparing(wall.main_fill_order);
        }
        out
    }

    /// Reset all unlocked `main` slots past cooldown and clear `blocked_main_positions`.
    pub fn reset_all(&mut self, wall: &WallSettings) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        self.blocked_main_positions.clear();
        let mut any = false;
        for slot_opt in &mut self.main {
            let can = slot_opt
                .as_ref()
                .is_some_and(|s| s.can_reset(false, false, wall.reset_cooldown_ms));
            if can {
                if let Some(slot) = slot_opt.take() {
                    if self.last_locked_seed == Some(slot.seed) {
                        self.last_locked_seed = None;
                    }
                    out.discarded_seeds.push(slot.seed);
                    self.total_resets += 1;
                    any = true;
                }
            }
        }
        if any {
            out.sounds.push(SoundEvent::ResetAll);
            self.promote_preparing(wall.main_fill_order);
        }
        out
    }

    /// Focus Reset (`F`): play hovered/selected slot AND reset all unlocked main slots.
    pub fn focus_reset(
        &mut self,
        index: usize,
        wall: &WallSettings,
        freeze_locked: bool,
    ) -> QueueActionOutcome {
        let mut out = self.play_instance(index, wall, freeze_locked);
        let reset_out = self.reset_all(wall);
        out.sounds.extend(reset_out.sounds);
        out.discarded_seeds.extend(reset_out.discarded_seeds);
        out
    }

    /// Play instance (`R`): enter if ready, else lock it (or smart-switch to next locked ready seed).
    pub fn play_instance(
        &mut self,
        index: usize,
        wall: &WallSettings,
        freeze_locked: bool,
    ) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if index >= self.main.len() {
            return out;
        }
        let is_ready = self.main[index].as_ref().is_some_and(|s| s.ready);
        if is_ready {
            if let Some(mut slot) = self.main[index].take() {
                slot.state = SlotState::Playing;
                out.play_seed = Some(slot.seed);
                out.sounds.push(SoundEvent::PlayInstance);
                self.promote_preparing(wall.main_fill_order);
            }
            return out;
        }
        if self.main[index].is_some() {
            let lock_out = self.toggle_lock(index, wall, freeze_locked);
            out.sounds.extend(lock_out.sounds);
            if wall.smart_switch {
                let next = self.play_next_lock();
                if next.play_seed.is_some() {
                    out.play_seed = next.play_seed;
                    out.sounds.extend(next.sounds);
                }
            }
        }
        out
    }

    /// Toggle lock on a `main` slot. Locking moves it into `self.locked` (respecting
    /// `replace_locked_instances` and `freeze_locked_previews`).
    pub fn toggle_lock(
        &mut self,
        index: usize,
        wall: &WallSettings,
        freeze_locked: bool,
    ) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if index >= self.main.len() {
            return out;
        }
        let Some(mut slot) = self.main[index].take() else {
            return out;
        };
        if slot.locked {
            slot.locked = false;
            slot.scheduled = false;
            slot.state = SlotState::Main;
            slot.frozen_preview = false;
            self.main[index] = Some(slot);
        } else {
            slot.locked = true;
            slot.state = SlotState::Locked;
            slot.frozen_preview = freeze_locked;
            self.last_locked_seed = Some(slot.seed);
            self.locked.push(slot);
            if !wall.replace_locked_instances {
                self.blocked_main_positions.insert(index);
            } else {
                self.promote_preparing(wall.main_fill_order);
            }
            out.sounds.push(SoundEvent::LockInstance);
        }
        out
    }

    /// Play the first locked & ready seed in queue order.
    pub fn play_next_lock(&mut self) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if let Some(pos) = self.locked.iter().position(|s| s.ready) {
            let mut slot = self.locked.remove(pos);
            if self.last_locked_seed == Some(slot.seed) {
                self.last_locked_seed = self.locked.last().map(|s| s.seed);
            }
            slot.state = SlotState::Playing;
            out.play_seed = Some(slot.seed);
            out.sounds.push(SoundEvent::PlayInstance);
        }
        out
    }

    /// Discard `last_locked_seed` (ignoring both lock and cooldown per SeedQueue spec).
    pub fn reset_last_lock(&mut self) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        let Some(target_seed) = self.last_locked_seed else {
            if let Some(slot) = self.locked.pop() {
                out.discarded_seeds.push(slot.seed);
                out.sounds.push(SoundEvent::ResetInstance);
                self.total_resets += 1;
                self.last_locked_seed = self.locked.last().map(|s| s.seed);
            }
            return out;
        };
        if let Some(pos) = self.locked.iter().position(|s| s.seed == target_seed) {
            let slot = self.locked.remove(pos);
            out.discarded_seeds.push(slot.seed);
            out.sounds.push(SoundEvent::ResetInstance);
            self.total_resets += 1;
            self.last_locked_seed = self.locked.last().map(|s| s.seed);
            return out;
        }
        if let Some(slot_opt) = self
            .main
            .iter_mut()
            .find(|s| s.as_ref().is_some_and(|x| x.seed == target_seed))
        {
            if let Some(slot) = slot_opt.take() {
                out.discarded_seeds.push(slot.seed);
                out.sounds.push(SoundEvent::ResetInstance);
                self.total_resets += 1;
            }
        }
        self.last_locked_seed = self.locked.last().map(|s| s.seed);
        out
    }

    /// Schedule join on a `main` slot (locks it and sets `scheduled = true`).
    pub fn schedule_join(
        &mut self,
        index: usize,
        wall: &WallSettings,
        freeze_locked: bool,
    ) -> QueueActionOutcome {
        let Some(target_seed) = self.main.get(index).and_then(|s| s.as_ref()).map(|s| s.seed)
        else {
            return QueueActionOutcome::default();
        };
        let mut out = self.toggle_lock(index, wall, freeze_locked);
        if let Some(slot) = self.locked.last_mut() {
            if slot.seed == target_seed {
                slot.scheduled = true;
                slot.state = SlotState::Scheduled;
                out.sounds.push(SoundEvent::ScheduleJoin);
            }
        }
        out
    }

    /// Schedule all currently locked entries in order.
    pub fn schedule_all(&mut self) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if self.locked.is_empty() {
            return out;
        }
        for slot in &mut self.locked {
            slot.scheduled = true;
            slot.state = SlotState::Scheduled;
        }
        out.sounds.push(SoundEvent::ScheduleAll);
        out
    }

    /// Check scheduled entries for 95% warning chime and auto-join when ready.
    pub fn poll_scheduled(&mut self) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        for slot in &mut self.locked {
            if slot.scheduled && !slot.scheduled_warned && slot.generation_pct >= 95 {
                slot.scheduled_warned = true;
                out.sounds.push(SoundEvent::ScheduledJoinWarning);
            }
        }
        if let Some(pos) = self.locked.iter().position(|s| s.scheduled && s.ready) {
            let slot = self.locked.remove(pos);
            out.play_seed = Some(slot.seed);
            out.sounds.push(SoundEvent::PlayInstance);
        }
        out
    }

    /// Start a SeedQueue Wall benchmark loop.
    pub fn start_benchmark(&mut self, goal: u32) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        self.main.fill(None);
        self.preparing.clear();
        self.blocked_main_positions.clear();
        self.benchmark = BenchmarkState {
            active: true,
            goal: goal.max(1),
            completed: 0,
            started_at: Some(Instant::now()),
            last_result_toast: None,
        };
        out.sounds.push(SoundEvent::StartBenchmark);
        out
    }

    /// Cancel an active benchmark and return the summary toast.
    pub fn cancel_benchmark(&mut self) -> QueueActionOutcome {
        let mut out = QueueActionOutcome::default();
        if self.benchmark.active {
            let toast = self.benchmark.finish_toast();
            self.benchmark.active = false;
            self.benchmark.last_result_toast = Some(toast.clone());
            out.toast = Some(toast);
            out.sounds.push(SoundEvent::FinishBenchmark);
        }
        out
    }

    fn tick_benchmark(&mut self, out: &mut QueueActionOutcome) {
        if !self.benchmark.active {
            return;
        }
        self.benchmark.completed += 1;
        if self.benchmark.completed >= self.benchmark.goal {
            let toast = self.benchmark.finish_toast();
            self.benchmark.active = false;
            self.benchmark.last_result_toast = Some(toast.clone());
            out.toast = Some(toast);
            out.sounds.push(SoundEvent::FinishBenchmark);
        }
    }

    /// Add a seed summary to the persistent Seed Bank (deduplicating by seed ID).
    pub fn move_to_bank(&mut self, summary: &SeedSummary, notes: impl Into<String>) -> bool {
        if self.seed_bank.iter().any(|e| e.seed == summary.seed) {
            return false;
        }
        self.seed_bank.push(BankEntry::from_summary(summary, notes));
        true
    }

    /// Remove a seed from the Seed Bank by seed ID.
    pub fn remove_from_bank(&mut self, seed: i64) -> bool {
        let before = self.seed_bank.len();
        self.seed_bank.retain(|e| e.seed != seed);
        self.seed_bank.len() != before
    }

    /// Export Seed Bank to a plain newline-separated `.txt` file of numeric seeds.
    pub fn export_bank_txt(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let mut text = String::new();
        for entry in &self.seed_bank {
            text.push_str(&entry.seed.to_string());
            text.push('\n');
        }
        atomic_write_bytes(path, text.as_bytes())
            .map_err(|e| format!("failed to export bank txt {path:?}: {e}"))
    }

    /// Export Seed Bank to CSV.
    pub fn export_bank_csv(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let mut out = String::from(
            "seed,timestamp_unix,preset_tag,biome,spawn_x,spawn_y,spawn_z,positive_count,feature_bits,key_distances,notes\n",
        );
        for e in &self.seed_bank {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},0x{:05x},{},{}\n",
                e.seed,
                e.timestamp_unix,
                csv_escape(&e.preset_tag),
                csv_escape(&e.biome_name),
                e.spawn_xyz[0],
                e.spawn_xyz[1],
                e.spawn_xyz[2],
                e.positive_count,
                e.feature_bits,
                csv_escape(&e.key_distances),
                csv_escape(&e.notes),
            ));
        }
        atomic_write_bytes(path, out.as_bytes())
            .map_err(|e| format!("failed to export bank csv {path:?}: {e}"))
    }

    /// Save Seed Bank entries to JSON atomically (unique temp file + sync + rename).
    pub fn save_bank_json(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let json = serde_json::to_string_pretty(&self.seed_bank)
            .map_err(|e| format!("failed to serialize seed bank: {e}"))?;
        atomic_write_bytes(path, json.as_bytes())
            .map_err(|e| format!("failed to write seed bank {path:?}: {e}"))
    }

    /// Load Seed Bank entries from JSON (replacing current bank and deduplicating by seed ID).
    pub fn load_bank_json(&mut self, path: impl AsRef<Path>) -> Result<usize, String> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read seed bank {path:?}: {e}"))?;
        let entries: Vec<BankEntry> = serde_json::from_str(&text)
            .map_err(|e| format!("failed to parse seed bank JSON {path:?}: {e}"))?;
        let mut seen = HashSet::with_capacity(entries.len());
        let deduped: Vec<BankEntry> = entries
            .into_iter()
            .filter(|e| seen.insert(e.seed))
            .collect();
        let count = deduped.len();
        self.seed_bank = deduped;
        Ok(count)
    }

    /// Toggle Front/Back swap for a specific `main` slot (or globally if `index` is `None`).
    pub fn toggle_swap_front_back(&mut self, index: Option<usize>) {
        match index {
            Some(i) => {
                if let Some(Some(slot)) = self.main.get_mut(i) {
                    slot.swap_front_back = !slot.swap_front_back;
                }
            }
            None => {
                self.swap_front_back = !self.swap_front_back;
                for slot in self.main.iter_mut().flatten() {
                    slot.swap_front_back = self.swap_front_back;
                }
            }
        }
    }
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create dir {parent:?}: {e}"))?;
        }
    }
    Ok(())
}

/// Write `bytes` via a unique sibling temp file, fsync, and atomic rename (#23119, #23698, #23886).
fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("piequeue");
    let tmp_name = format!(".{file_name}.{}.{nanos}.{seq}.tmp", std::process::id());
    let tmp_path = path.with_file_name(tmp_name);

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp_path, path)
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_grid_updates_overflow_states_and_preserves_locked() {
        let mut q = SeedQueueState::new(2, 2);
        let wall = WallSettings::default();
        for s in [1, 2, 3, 4] {
            q.push_to_wall(SeedSummary::from_seed(s), true, wall.main_fill_order, 4);
        }
        // Simulate a locked slot sitting in main[3].
        q.main[3].as_mut().unwrap().locked = true;
        q.main[3].as_mut().unwrap().state = SlotState::Locked;

        q.resize_grid(1, 2);
        assert_eq!(q.main.len(), 2);
        assert_eq!(q.preparing.len(), 1);
        assert_eq!(q.preparing[0].state, SlotState::Preparing);
        assert_eq!(q.locked.len(), 1);
        assert_eq!(q.locked[0].seed, 4);
        assert_eq!(q.locked[0].state, SlotState::Locked);
    }

    #[test]
    fn load_bank_json_deduplicates_entries_and_writes_atomically() {
        let mut q = SeedQueueState::new(1, 1);
        q.move_to_bank(&SeedSummary::from_seed(11), "first");
        q.seed_bank.push(BankEntry::from_summary(&SeedSummary::from_seed(11), "dup"));
        q.move_to_bank(&SeedSummary::from_seed(22), "second");

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("piequeue_bank_atomic_{nanos}.json"));
        q.save_bank_json(&path).expect("atomic save");

        let mut loaded = SeedQueueState::new(1, 1);
        let count = loaded.load_bank_json(&path).expect("load");
        let _ = fs::remove_file(&path);
        assert_eq!(count, 2);
        assert_eq!(loaded.seed_bank[0].seed, 11);
        assert_eq!(loaded.seed_bank[0].notes, "first");
        assert_eq!(loaded.seed_bank[1].seed, 22);
    }

    #[test]
    fn schedule_join_does_not_schedule_unrelated_locked_slot() {
        let mut wall = WallSettings::default();
        wall.replace_locked_instances = false;
        let mut q = SeedQueueState::new(1, 2);
        q.push_to_wall(SeedSummary::from_seed(100), false, wall.main_fill_order, 2);
        q.push_to_wall(SeedSummary::from_seed(200), false, wall.main_fill_order, 2);
        // Lock slot 0 -> moves 100 into locked.
        q.toggle_lock(0, &wall, false);
        // Put a pre-locked slot into main[1] and call schedule_join -> must not touch seed 100.
        q.main[1].as_mut().unwrap().locked = true;
        let out = q.schedule_join(1, &wall, false);
        assert!(out.sounds.is_empty());
        assert!(!q.locked[0].scheduled);
    }
}
