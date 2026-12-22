//! Screen 2 — Dual Preview Wall (SeedQueue-inspired, real 1.16.1 Front + Back 3D views).

use crate::theme::{
    self, BG_BLACK, BG_CHARCOAL, BG_STONE, BORDER_STRONG, BORDER_SUBTLE, CYAN_BIOME, EMERALD,
    EMERALD_BRIGHT, EMERALD_DARK, GOLD_LOCK, RED_EXCLUDE, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY,
};
use crossbeam_channel::{bounded, Receiver, Sender};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Key, Margin, PointerButton, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use piequeue_client::{render_dual_preview, AssetPack, DualPreview, PreviewConfig};
use scanner::{
    AppSettings, DualViewLayout, SeedQueueState, SeedSummary, SimulatedWindowSize, WallSlot,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread;

pub struct DualTexture {
    pub front: TextureHandle,
    pub back: TextureHandle,
    pub front_yaw_deg: f32,
    pub render_ms: f32,
    pub config_key: u64,
}

struct PreviewJob {
    seed: i64,
    cfg: PreviewConfig,
    config_key: u64,
}

struct PreviewDone {
    dual: DualPreview,
    config_key: u64,
}

/// Async background Front+Back 3D preview cache backed by `piequeue_client::render_dual_preview`.
pub struct PreviewCache {
    textures: HashMap<i64, DualTexture>,
    inflight: HashSet<(i64, u64)>,
    job_tx: Sender<PreviewJob>,
    done_rx: Receiver<PreviewDone>,
    worker_count: usize,
}

impl PreviewCache {
    pub fn new(assets: Arc<AssetPack>, workers: usize) -> Self {
        let worker_count = workers.clamp(1, 8);
        let (job_tx, job_rx) = bounded::<PreviewJob>(64);
        let (done_tx, done_rx) = bounded::<PreviewDone>(64);

        for i in 0..worker_count {
            let rx = job_rx.clone();
            let tx = done_tx.clone();
            let assets = Arc::clone(&assets);
            let _ = thread::Builder::new()
                .name(format!("piequeue-preview-{i}"))
                .spawn(move || {
                    while let Ok(job) = rx.recv() {
                        let dual = render_dual_preview(job.seed, &assets, &job.cfg);
                        if tx
                            .send(PreviewDone {
                                dual,
                                config_key: job.config_key,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                });
        }

        Self {
            textures: HashMap::new(),
            inflight: HashSet::new(),
            job_tx,
            done_rx,
            worker_count,
        }
    }

    pub fn config_key(settings: &AppSettings) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let wp = &settings.world_preview;
        let fov = if settings.standard.toggle_standard_settings {
            settings.standard.fov
        } else {
            settings.fov_deg
        };
        (fov * 10.0).round().to_bits().hash(&mut h);
        (settings.effective_preview_aspect() * 100.0).round().to_bits().hash(&mut h);
        (settings.standard.gamma * 100.0).round().to_bits().hash(&mut h);
        wp.preview_width.hash(&mut h);
        wp.preview_height.hash(&mut h);
        wp.instant_render_distance.hash(&mut h);
        wp.pitch_deg.to_bits().hash(&mut h);
        wp.eye_height.to_bits().hash(&mut h);
        wp.auto_aim_structure.hash(&mut h);
        wp.front_yaw_deg.to_bits().hash(&mut h);
        wp.fog_enabled.hash(&mut h);
        wp.show_back_preview.hash(&mut h);
        wp.mirror_front_settings.hash(&mut h);
        if !wp.mirror_front_settings {
            wp.back_fov_deg.to_bits().hash(&mut h);
            wp.back_pitch_deg.to_bits().hash(&mut h);
            wp.back_eye_height.to_bits().hash(&mut h);
            wp.back_gamma.to_bits().hash(&mut h);
            wp.back_fog_enabled.hash(&mut h);
        }
        settings.wall.is_chunkmap_mode().hash(&mut h);
        h.finish()
    }

    /// Upload any completed background renders to GPU textures.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut updated = false;
        while let Ok(done) = self.done_rx.try_recv() {
            self.inflight.remove(&(done.dual.seed, done.config_key));
            let f_img = ColorImage::from_rgba_unmultiplied(
                [done.dual.front.width as usize, done.dual.front.height as usize],
                &done.dual.front.rgba,
            );
            let b_img = ColorImage::from_rgba_unmultiplied(
                [done.dual.back.width as usize, done.dual.back.height as usize],
                &done.dual.back.rgba,
            );
            let front = ctx.load_texture(
                format!("preview_front_{}", done.dual.seed),
                f_img,
                TextureOptions::NEAREST,
            );
            let back = ctx.load_texture(
                format!("preview_back_{}", done.dual.seed),
                b_img,
                TextureOptions::NEAREST,
            );
            self.textures.insert(
                done.dual.seed,
                DualTexture {
                    front,
                    back,
                    front_yaw_deg: done.dual.front_yaw_deg,
                    render_ms: done.dual.render_ms,
                    config_key: done.config_key,
                },
            );
            updated = true;
        }
        updated
    }

    pub fn request(&mut self, seed: i64, settings: &AppSettings) {
        let key = Self::config_key(settings);
        if self
            .textures
            .get(&seed)
            .is_some_and(|t| t.config_key == key)
        {
            return;
        }
        if !self.inflight.insert((seed, key)) {
            return;
        }
        let wp = &settings.world_preview;
        let active_fov = if settings.standard.toggle_standard_settings {
            settings.standard.fov
        } else {
            settings.fov_deg
        };
        let chunk_radius = wp.instant_render_distance.clamp(1, 5) as i32;
        let mirror = wp.mirror_front_settings;
        let cfg = PreviewConfig {
            width: wp.preview_width.clamp(64, 1920),
            height: wp.preview_height.clamp(36, 1080),
            fov_deg: active_fov.clamp(30.0, 130.0),
            stretched_aspect: (settings.effective_preview_aspect() / (16.0 / 9.0)).clamp(0.55, 2.2),
            max_dist: (wp.chunk_distance as f32 * 8.0).clamp(24.0, 128.0),
            chunk_radius,
            pitch_deg: wp.pitch_deg.clamp(-60.0, 60.0),
            eye_height: wp.eye_height.clamp(1.6, 12.0),
            front_yaw_deg: if wp.auto_aim_structure {
                None
            } else {
                Some(wp.front_yaw_deg)
            },
            gamma: settings.standard.gamma.clamp(0.0, 1.0),
            fog_enabled: wp.fog_enabled,
            back_fov_deg: if mirror { None } else { Some(wp.back_fov_deg) },
            back_pitch_deg: if mirror { None } else { Some(wp.back_pitch_deg) },
            back_eye_height: if mirror { None } else { Some(wp.back_eye_height) },
            back_gamma: if mirror { None } else { Some(wp.back_gamma) },
            back_fog_enabled: if mirror { None } else { Some(wp.back_fog_enabled) },
        };
        if self
            .job_tx
            .try_send(PreviewJob {
                seed,
                cfg,
                config_key: key,
            })
            .is_err()
        {
            self.inflight.remove(&(seed, key));
        }
    }

    pub fn get(&self, seed: i64) -> Option<&DualTexture> {
        self.textures.get(&seed)
    }

    pub fn has_seed(&self, seed: i64) -> bool {
        self.textures.contains_key(&seed)
    }

    pub fn has_inflight(&self) -> bool {
        !self.inflight.is_empty()
    }

    pub fn worker_count(&self) -> usize {
        self.worker_count
    }

    /// Trim unused texture handles to keep RAM lean.
    pub fn retain_seeds(&mut self, keep: &HashSet<i64>) {
        if self.textures.len() <= 48 {
            return;
        }
        self.textures.retain(|seed, _| keep.contains(seed));
    }
}

pub enum WallAction {
    None,
    ColdPlay(i64),
    FillFromMatrix,
    AddToBank(SeedSummary),
    QuitWall,
    Toast(String),
}

pub fn show_wall(
    ui: &mut Ui,
    queue: &mut SeedQueueState,
    settings: &mut AppSettings,
    preview_cache: &mut PreviewCache,
) -> WallAction {
    let mut action = WallAction::None;

    // Keep queue grid synced to settings
    queue.resize_grid(settings.wall.rows, settings.wall.columns);

    // Request previews for visible slots + preparing strip + locked strip
    for slot in queue.main.iter().flatten() {
        if !(slot.locked && settings.performance.freeze_locked_previews) {
            preview_cache.request(slot.seed, settings);
        }
    }
    for slot in &queue.locked {
        if !settings.performance.freeze_locked_previews {
            preview_cache.request(slot.seed, settings);
        }
    }
    for slot in queue.preparing.iter().take(4) {
        preview_cache.request(slot.seed, settings);
    }

    // Track hovered slot rect info for keyboard actions
    let mut hovered_slot_idx: Option<usize> = None;
    let mut hovered_row: Option<u32> = None;
    let mut hovered_col: Option<u32> = None;

    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG_BLACK)
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| {
            // Top Wall Toolbar
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                ui.label(RichText::new("WALL").size(10.0).strong().color(TEXT_MUTED));

                for (r, c, label) in [(1, 1, "1×1"), (2, 2, "2×2"), (2, 3, "2×3"), (3, 3, "3×3"), (4, 4, "4×4")] {
                    let active = settings.wall.rows == r && settings.wall.columns == c;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .size(11.0)
                                    .color(if active { EMERALD_BRIGHT } else { TEXT_PRIMARY }),
                            )
                            .fill(if active { EMERALD_DARK } else { BG_STONE })
                            .stroke(Stroke::new(1.0, if active { EMERALD } else { BORDER_SUBTLE })),
                        )
                        .clicked()
                    {
                        settings.wall.rows = r;
                        settings.wall.columns = c;
                        queue.resize_grid(r, c);
                    }
                }

                ui.separator();

                // Quake Pro FOV toggle
                let is_quake = settings.fov_deg >= 100.0;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if is_quake { "FOV: 110° QP" } else { "FOV: 70°" })
                                .size(11.0)
                                .color(if is_quake { CYAN_BIOME } else { TEXT_PRIMARY }),
                        )
                        .fill(BG_STONE)
                        .stroke(Stroke::new(1.0, if is_quake { CYAN_BIOME } else { BORDER_SUBTLE })),
                    )
                    .on_hover_text("Toggle Quake Pro (110°) ↔ Normal (70°) FOV")
                    .clicked()
                {
                    let next_fov = if is_quake { 70.0 } else { 110.0 };
                    settings.fov_deg = next_fov;
                    settings.standard.fov = next_fov;
                }

                // Back Preview ON/OFF toggle (mirrors WorldPreview mod setting)
                let back_on = settings.world_preview.show_back_preview;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if back_on { "Back: ON" } else { "Back: OFF" })
                                .size(11.0)
                                .color(if back_on { EMERALD_BRIGHT } else { TEXT_MUTED }),
                        )
                        .fill(BG_STONE)
                        .stroke(Stroke::new(1.0, if back_on { EMERALD } else { BORDER_SUBTLE })),
                    )
                    .on_hover_text("Toggle Back 180° preview on each seed (WorldPreview mod setting)")
                    .clicked()
                {
                    settings.world_preview.show_back_preview = !back_on;
                }

                // Stretched Aspect Ratio toggle
                let aspect = settings.effective_preview_aspect();
                let is_stretched = (aspect - (16.0 / 9.0)).abs() > 0.08;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("Aspect: {:.2}", aspect))
                                .size(11.0)
                                .color(if is_stretched { GOLD_LOCK } else { TEXT_PRIMARY }),
                        )
                        .fill(BG_STONE)
                        .stroke(Stroke::new(1.0, if is_stretched { GOLD_LOCK } else { BORDER_SUBTLE })),
                    )
                    .on_hover_text("Cycle 16:9 → 16:10 → 4:3 → Wide 2.35")
                    .clicked()
                {
                    let next = if (aspect - 16.0 / 9.0).abs() < 0.05 {
                        SimulatedWindowSize::RES_16_10
                    } else if (aspect - 1.6).abs() < 0.05 {
                        SimulatedWindowSize::RES_4_3
                    } else if aspect < 1.5 {
                        SimulatedWindowSize { width: 2100, height: 900 }
                    } else {
                        SimulatedWindowSize::NATIVE
                    };
                    settings.apply_aspect_preset(next);
                }

                // Side-by-Side / Stacked toggle
                let layout_lbl = settings.wall.dual_view_layout.label();
                if ui
                    .button(RichText::new(layout_lbl).size(11.0))
                    .on_hover_text("Toggle Side-by-Side vs Stacked Front+Back views")
                    .clicked()
                {
                    settings.wall.dual_view_layout = match settings.wall.dual_view_layout {
                        DualViewLayout::SideBySide => DualViewLayout::Stacked,
                        DualViewLayout::Stacked => DualViewLayout::SideBySide,
                    };
                }

                // Swap Front / Back globally
                if ui
                    .button(RichText::new("Swap F/B").size(11.0))
                    .on_hover_text("Flip Front and Back views on all tiles")
                    .clicked()
                {
                    queue.toggle_swap_front_back(None);
                }

                ui.separator();

                if ui
                    .button(RichText::new("Fill from Matrix").size(11.0).color(EMERALD_BRIGHT))
                    .clicked()
                {
                    action = WallAction::FillFromMatrix;
                }
                if ui.button(RichText::new("Reset All [T]").size(11.0)).clicked() {
                    let out = queue.reset_all(&settings.wall);
                    if !out.discarded_seeds.is_empty() {
                        action = WallAction::Toast(format!(
                            "Reset {} unlocked wall slots",
                            out.discarded_seeds.len()
                        ));
                    }
                }
                if ui
                    .button(RichText::new("Play Next Lock").size(11.0).color(GOLD_LOCK))
                    .clicked()
                {
                    let out = queue.play_next_lock();
                    if let Some(seed) = out.play_seed {
                        action = WallAction::ColdPlay(seed);
                    }
                }
                if queue.benchmark.active {
                    if ui
                        .button(
                            RichText::new(format!(
                                "Stop Bench ({}/{})",
                                queue.benchmark.completed, queue.benchmark.goal
                            ))
                            .size(11.0)
                            .color(RED_EXCLUDE),
                        )
                        .clicked()
                    {
                        let out = queue.cancel_benchmark();
                        if let Some(t) = out.toast {
                            action = WallAction::Toast(t);
                        }
                    }
                } else if ui.button(RichText::new("Benchmark").size(11.0)).clicked() {
                    let _ = queue.start_benchmark(settings.misc.benchmark_resets);
                    action = WallAction::Toast(format!(
                        "Benchmark started: goal {} resets",
                        settings.misc.benchmark_resets
                    ));
                }
            });

            // Locked strip (gold border, quick access)
            if !queue.locked.is_empty() {
                ui.add_space(4.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgb(24, 20, 6))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(133, 102, 12)))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("LOCKED ({})", queue.locked.len()))
                                    .size(10.0)
                                    .strong()
                                    .color(GOLD_LOCK),
                            );
                            let mut play_locked: Option<usize> = None;
                            let mut bank_locked: Option<SeedSummary> = None;
                            let mut drop_locked: Option<usize> = None;
                            for (li, slot) in queue.locked.iter().enumerate() {
                                egui::Frame::NONE
                                    .fill(BG_CHARCOAL)
                                    .stroke(Stroke::new(1.0, GOLD_LOCK))
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let badge = if slot.scheduled { "SCHED" } else { "LOCK" };
                                            ui.label(RichText::new(badge).size(8.5).strong().color(GOLD_LOCK));
                                            ui.label(RichText::new(format!("{}", slot.seed)).monospace().size(11.0));
                                            if ui.small_button("Play").clicked() {
                                                play_locked = Some(li);
                                            }
                                            if ui.small_button("Bank").clicked() {
                                                bank_locked = Some(slot.summary.clone());
                                            }
                                            if ui.small_button("×").clicked() {
                                                drop_locked = Some(li);
                                            }
                                        });
                                    });
                            }
                            if let Some(li) = play_locked {
                                let seed = queue.locked.remove(li).seed;
                                action = WallAction::ColdPlay(seed);
                            } else if let Some(sum) = bank_locked {
                                action = WallAction::AddToBank(sum);
                            } else if let Some(li) = drop_locked {
                                queue.locked.remove(li);
                            }
                        });
                    });
            }

            ui.add_space(6.0);

            // Focused single-slot view (optional zoom) or Full Main Grid
            let rows = settings.wall.rows as usize;
            let cols = settings.wall.columns as usize;
            let bottom_reserve = 42.0;
            let avail = Vec2::new(
                ui.available_width().max(240.0),
                (ui.available_height() - bottom_reserve).max(160.0),
            );
            let gap = 6.0;
            let tile_w = ((avail.x - gap * (cols as f32 - 1.0)) / cols as f32).max(140.0);
            let tile_h = ((avail.y - gap * (rows as f32 - 1.0)) / rows as f32).max(115.0);

            ScrollArea::vertical()
                .id_salt("wall_grid_scroll")
                .show(ui, |ui| {
                    for r in 0..rows {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for c in 0..cols {
                                let idx = r * cols + c;
                                let tile_action = draw_wall_tile(
                                    ui,
                                    queue,
                                    settings,
                                    preview_cache,
                                    idx,
                                    Vec2::new(tile_w, tile_h),
                                    &mut hovered_slot_idx,
                                    &mut hovered_row,
                                    &mut hovered_col,
                                    r as u32,
                                    c as u32,
                                );
                                if !matches!(tile_action, WallAction::None) {
                                    action = tile_action;
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                });

            // Handle ALL 14 SeedQueue keyboard/mouse keybinds!
            let kb_action = handle_wall_keybinds(
                ui,
                queue,
                settings,
                hovered_slot_idx.or(queue.active_index),
                hovered_row,
                hovered_col,
            );
            if !matches!(kb_action, WallAction::None) {
                action = kb_action;
            }

            // Bottom SeedQueue status strip
            ui.horizontal_wrapped(|ui| {
                let preparing_n = queue.preparing.len();
                let locked_n = queue.locked.len();
                let sched_n = queue.scheduled_count();
                ui.label(
                    RichText::new(format!(
                        "Main: {}/{} · Locked: {} · Preparing: {} · Scheduled: {} · Resets: {} · Preview Workers: {}{}",
                        queue.main.iter().flatten().count(),
                        queue.grid_size(),
                        locked_n,
                        preparing_n,
                        sched_n,
                        queue.total_resets,
                        preview_cache.worker_count(),
                        if settings.wall.is_chunkmap_mode() { " · [CHUNKMAP MODE]" } else { "" }
                    ))
                    .size(10.0)
                    .color(TEXT_MUTED),
                );
                if queue.benchmark.active {
                    ui.label(
                        RichText::new(format!(
                            "· BENCH {}/{} ({:.1} RPS)",
                            queue.benchmark.completed,
                            queue.benchmark.goal,
                            queue.benchmark.rps()
                        ))
                        .size(10.0)
                        .strong()
                        .color(GOLD_LOCK),
                    );
                }
            });
        });

    // Poll scheduled auto-joins (95% warning / auto-enter)
    let sched_out = queue.poll_scheduled();
    if let Some(seed) = sched_out.play_seed {
        return WallAction::ColdPlay(seed);
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn draw_wall_tile(
    ui: &mut Ui,
    queue: &mut SeedQueueState,
    settings: &AppSettings,
    preview_cache: &PreviewCache,
    idx: usize,
    size: Vec2,
    hovered_slot_idx: &mut Option<usize>,
    hovered_row: &mut Option<u32>,
    hovered_col: &mut Option<u32>,
    row: u32,
    col: u32,
) -> WallAction {
    let mut action = WallAction::None;
    let is_active = queue.active_index == Some(idx);
    let is_blocked = queue.blocked_main_positions.contains(&idx);

    let (tile_rect, tile_resp) = ui.allocate_exact_size(size, Sense::click());
    if tile_resp.hovered() || ui.rect_contains_pointer(tile_rect) {
        *hovered_slot_idx = Some(idx);
        *hovered_row = Some(row);
        *hovered_col = Some(col);
    }
    if tile_resp.clicked() {
        queue.active_index = Some(idx);
    }

    let slot_opt: Option<WallSlot> = queue.main.get(idx).and_then(|s| s.clone());
    let painter = ui.painter();

    let Some(slot) = slot_opt else {
        painter.rect_filled(tile_rect, CornerRadius::same(2), Color32::from_rgb(8, 8, 10));
        painter.rect_stroke(
            tile_rect,
            CornerRadius::same(2),
            Stroke::new(1.0, if is_blocked { Color32::from_rgb(90, 70, 20) } else { BORDER_SUBTLE }),
            StrokeKind::Inside,
        );
        painter.text(
            tile_rect.center(),
            Align2::CENTER_CENTER,
            if is_blocked { "LOCKED SLOT" } else { "EMPTY SLOT" },
            FontId::monospace(11.0),
            TEXT_DIM,
        );
        return action;
    };

    let border_color = if slot.locked {
        GOLD_LOCK
    } else if is_active || ui.rect_contains_pointer(tile_rect) {
        EMERALD
    } else {
        BORDER_STRONG
    };
    let border_w = if slot.locked || is_active { 2.0 } else { 1.0 };

    painter.rect_filled(tile_rect, CornerRadius::same(2), BG_CHARCOAL);
    painter.rect_stroke(
        tile_rect,
        CornerRadius::same(2),
        Stroke::new(border_w, border_color),
        StrokeKind::Inside,
    );

    // Header bar
    let header_h = 20.0;
    let footer_h = 38.0;
    let inner = tile_rect.shrink(3.0);
    let view_rect = Rect::from_min_max(
        Pos2::new(inner.min.x, inner.min.y + header_h),
        Pos2::new(inner.max.x, (inner.max.y - footer_h).max(inner.min.y + header_h + 24.0)),
    );

    painter.text(
        Pos2::new(inner.min.x + 4.0, inner.min.y + 9.0),
        Align2::LEFT_CENTER,
        format!("#{}  {}", idx + 1, slot.seed),
        FontId::monospace(11.0),
        if slot.locked { GOLD_LOCK } else { EMERALD_BRIGHT },
    );
    painter.text(
        Pos2::new(inner.max.x - 4.0, inner.min.y + 9.0),
        Align2::RIGHT_CENTER,
        format!("{} ({},{})", slot.summary.biome_name, slot.summary.spawn_xyz[0], slot.summary.spawn_xyz[2]),
        FontId::proportional(9.5),
        TEXT_MUTED,
    );

    // Dual Front + Back 3D views (or Front-only when Back Preview is OFF, or chunkmap mode!)
    if settings.wall.is_chunkmap_mode() {
        draw_chunkmap_placeholder(painter, view_rect, &slot);
    } else if !settings.world_preview.show_back_preview {
        if let Some(tex) = preview_cache.get(slot.seed) {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(tex.front.id(), view_rect, uv, Color32::WHITE);
            draw_view_badge(painter, view_rect, &format!("FRONT (yaw {:.0}°)", tex.front_yaw_deg));
        } else {
            painter.rect_filled(view_rect, CornerRadius::ZERO, BG_BLACK);
            painter.text(
                view_rect.center(),
                Align2::CENTER_CENTER,
                "Rendering FRONT…",
                FontId::monospace(10.0),
                TEXT_MUTED,
            );
        }
        if settings.wall.show_pause_menu {
            painter.rect_filled(
                view_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
            painter.text(
                view_rect.center(),
                Align2::CENTER_CENTER,
                "GAME MENU (No F3)",
                FontId::monospace(11.0),
                Color32::WHITE,
            );
        }
    } else {
        let (rect_a, rect_b) = match settings.wall.dual_view_layout {
            DualViewLayout::SideBySide => {
                let half_w = (view_rect.width() - 3.0) * 0.5;
                (
                    Rect::from_min_size(view_rect.min, Vec2::new(half_w, view_rect.height())),
                    Rect::from_min_size(
                        Pos2::new(view_rect.min.x + half_w + 3.0, view_rect.min.y),
                        Vec2::new(half_w, view_rect.height()),
                    ),
                )
            }
            DualViewLayout::Stacked => {
                let half_h = (view_rect.height() - 3.0) * 0.5;
                (
                    Rect::from_min_size(view_rect.min, Vec2::new(view_rect.width(), half_h)),
                    Rect::from_min_size(
                        Pos2::new(view_rect.min.x, view_rect.min.y + half_h + 3.0),
                        Vec2::new(view_rect.width(), half_h),
                    ),
                )
            }
        };

        if let Some(tex) = preview_cache.get(slot.seed) {
            let (tex_a, lbl_a, yaw_a, tex_b, lbl_b, yaw_b) = if slot.swap_front_back {
                (
                    &tex.back,
                    "BACK",
                    (tex.front_yaw_deg + 180.0).rem_euclid(360.0),
                    &tex.front,
                    "FRONT",
                    tex.front_yaw_deg,
                )
            } else {
                (
                    &tex.front,
                    "FRONT",
                    tex.front_yaw_deg,
                    &tex.back,
                    "BACK",
                    (tex.front_yaw_deg + 180.0).rem_euclid(360.0),
                )
            };

            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(tex_a.id(), rect_a, uv, Color32::WHITE);
            painter.image(tex_b.id(), rect_b, uv, Color32::WHITE);

            draw_view_badge(painter, rect_a, &format!("{lbl_a} (yaw {yaw_a:.0}°)"));
            draw_view_badge(painter, rect_b, &format!("{lbl_b} (yaw {yaw_b:.0}°)"));

            if settings.debug.show_debug_menu {
                painter.text(
                    Pos2::new(rect_a.max.x - 4.0, rect_a.min.y + 4.0),
                    Align2::RIGHT_TOP,
                    format!("{:.0}ms", tex.render_ms),
                    FontId::monospace(8.5),
                    GOLD_LOCK,
                );
            }
        } else {
            for (r, lbl) in [(rect_a, "FRONT"), (rect_b, "BACK")] {
                painter.rect_filled(r, CornerRadius::ZERO, BG_BLACK);
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("Rendering {lbl}…"),
                    FontId::monospace(10.0),
                    TEXT_MUTED,
                );
            }
        }

        // Optional SeedQueue pause menu overlay
        if settings.wall.show_pause_menu {
            painter.rect_filled(
                view_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
            painter.text(
                view_rect.center(),
                Align2::CENTER_CENTER,
                "GAME MENU (No F3)",
                FontId::monospace(11.0),
                Color32::WHITE,
            );
        }
    }

    // Lock corner emblem
    if slot.locked {
        painter.text(
            Pos2::new(view_rect.max.x - 6.0, view_rect.max.y - 6.0),
            Align2::RIGHT_BOTTOM,
            "LOCKED",
            FontId::monospace(9.5),
            GOLD_LOCK,
        );
    }

    // Footer: Feature mini-boxes strip + action buttons
    let footer_rect = Rect::from_min_max(
        Pos2::new(inner.min.x + 2.0, inner.max.y - footer_h + 2.0),
        Pos2::new(inner.max.x - 2.0, inner.max.y),
    );
    let mut footer_ui = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
    footer_ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
        theme::draw_feature_mini_strip(ui, slot.summary.feature_bits, 9.0, 1.5);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Play [R]")
                            .size(9.5)
                            .strong()
                            .color(Color32::from_rgb(4, 24, 12)),
                    )
                    .fill(EMERALD_BRIGHT)
                    .min_size(Vec2::new(50.0, 18.0)),
                )
                .clicked()
            {
                let out = queue.play_instance(idx, &settings.wall, settings.performance.freeze_locked_previews);
                if let Some(seed) = out.play_seed {
                    action = WallAction::ColdPlay(seed);
                }
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Lock [L]").size(9.5).color(GOLD_LOCK))
                        .min_size(Vec2::new(48.0, 18.0)),
                )
                .clicked()
            {
                let _ = queue.toggle_lock(idx, &settings.wall, settings.performance.freeze_locked_previews);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Reset [E]").size(9.5))
                        .min_size(Vec2::new(52.0, 18.0)),
                )
                .clicked()
            {
                let _ = queue.reset_slot(idx, true, false, &settings.wall);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("F/B").size(9.5))
                        .min_size(Vec2::new(28.0, 18.0)),
                )
                .on_hover_text("Flip Front & Back views")
                .clicked()
            {
                queue.toggle_swap_front_back(Some(idx));
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Bank").size(9.5))
                        .min_size(Vec2::new(34.0, 18.0)),
                )
                .clicked()
            {
                action = WallAction::AddToBank(slot.summary.clone());
            }
        });
    });

    action
}

fn draw_view_badge(painter: &egui::Painter, rect: Rect, text: &str) {
    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 3.0, rect.min.y + 3.0),
        Vec2::new((text.len() as f32 * 5.8 + 8.0).min(rect.width() - 6.0), 14.0),
    );
    painter.rect_filled(badge_rect, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0, 0, 0, 175));
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(8.5),
        Color32::WHITE,
    );
}

fn draw_chunkmap_placeholder(painter: &egui::Painter, rect: Rect, slot: &WallSlot) {
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(6, 10, 8));
    let n = 7;
    let cell = (rect.height() / n as f32).min(rect.width() / n as f32) * 0.85;
    let total = cell * n as f32;
    let origin = Pos2::new(rect.center().x - total * 0.5, rect.center().y - total * 0.5);
    for gy in 0..n {
        for gx in 0..n {
            let d = ((gx as i32 - 3).abs().max((gy as i32 - 3).abs())) as f32;
            let fill = if d <= 1.0 {
                EMERALD
            } else if d <= 2.0 {
                Color32::from_rgb(20, 83, 45)
            } else {
                Color32::from_rgb(22, 26, 24)
            };
            let r = Rect::from_min_size(
                Pos2::new(origin.x + gx as f32 * cell, origin.y + gy as f32 * cell),
                Vec2::splat(cell - 1.0),
            );
            painter.rect_filled(r, CornerRadius::ZERO, fill);
        }
    }
    painter.text(
        Pos2::new(rect.min.x + 6.0, rect.min.y + 8.0),
        Align2::LEFT_TOP,
        format!("CHUNKMAP {}%", slot.generation_pct),
        FontId::monospace(9.5),
        EMERALD_BRIGHT,
    );
}

/// Evaluate all 14 SeedQueue multi-key bindings against egui's input state.
fn handle_wall_keybinds(
    ui: &Ui,
    queue: &mut SeedQueueState,
    settings: &AppSettings,
    target_idx: Option<usize>,
    target_row: Option<u32>,
    target_col: Option<u32>,
) -> WallAction {
    if ui.ctx().egui_wants_keyboard_input() {
        return WallAction::None;
    }

    let (pressed, held) = ui.input(|i| {
        let mut pressed = Vec::new();
        let mut held = Vec::new();
        for ev in &i.events {
            match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => {
                    pressed.push(key_to_name(*key));
                }
                egui::Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => {
                    if *button == PointerButton::Middle {
                        pressed.push("MouseMiddle".to_string());
                    } else if *button == PointerButton::Extra1 {
                        pressed.push("Mouse4".to_string());
                    } else if *button == PointerButton::Extra2 {
                        pressed.push("Mouse5".to_string());
                    }
                }
                _ => {}
            }
        }
        if i.modifiers.shift {
            held.push("Shift".to_string());
        }
        if i.modifiers.ctrl {
            held.push("Ctrl".to_string());
        }
        if i.modifiers.alt {
            held.push("Alt".to_string());
        }
        (pressed, held)
    });

    if pressed.is_empty() {
        return WallAction::None;
    }

    let kb = &settings.wall.keybinds;
    let freeze = settings.performance.freeze_locked_previews;

    for trig in &pressed {
        if kb.quit_wall.matches_trigger(trig, &held) {
            return WallAction::QuitWall;
        }
        if kb.play.matches_trigger(trig, &held) {
            if let Some(idx) = target_idx {
                let out = queue.play_instance(idx, &settings.wall, freeze);
                if let Some(seed) = out.play_seed {
                    return WallAction::ColdPlay(seed);
                }
            }
        } else if kb.lock.matches_trigger(trig, &held) {
            if let Some(idx) = target_idx {
                let _ = queue.toggle_lock(idx, &settings.wall, freeze);
            }
        } else if kb.reset.matches_trigger(trig, &held) {
            if let Some(idx) = target_idx {
                let _ = queue.reset_slot(idx, true, false, &settings.wall);
            }
        } else if kb.reset_all.matches_trigger(trig, &held) {
            let out = queue.reset_all(&settings.wall);
            if !out.discarded_seeds.is_empty() {
                return WallAction::Toast(format!("Reset All ({} slots)", out.discarded_seeds.len()));
            }
        } else if kb.focus_reset.matches_trigger(trig, &held) {
            if let Some(idx) = target_idx {
                let out = queue.focus_reset(idx, &settings.wall, freeze);
                if let Some(seed) = out.play_seed {
                    return WallAction::ColdPlay(seed);
                }
            }
        } else if kb.reset_row.matches_trigger(trig, &held) {
            if let Some(r) = target_row {
                let _ = queue.reset_row(r, &settings.wall);
            }
        } else if kb.reset_column.matches_trigger(trig, &held) {
            if let Some(c) = target_col {
                let _ = queue.reset_col(c, &settings.wall);
            }
        } else if kb.play_next_lock.matches_trigger(trig, &held) {
            let out = queue.play_next_lock();
            if let Some(seed) = out.play_seed {
                return WallAction::ColdPlay(seed);
            }
        } else if kb.reset_last_lock.matches_trigger(trig, &held) {
            let _ = queue.reset_last_lock();
        } else if kb.schedule_join.matches_trigger(trig, &held) {
            if let Some(idx) = target_idx {
                let _ = queue.schedule_join(idx, &settings.wall, freeze);
            }
        } else if kb.schedule_all.matches_trigger(trig, &held) {
            let _ = queue.schedule_all();
        } else if kb.start_benchmark.matches_trigger(trig, &held) {
            let _ = queue.start_benchmark(settings.misc.benchmark_resets);
            return WallAction::Toast("Benchmark started".to_string());
        } else if kb.cancel_benchmark.matches_trigger(trig, &held) {
            let out = queue.cancel_benchmark();
            if let Some(t) = out.toast {
                return WallAction::Toast(t);
            }
        }
    }

    WallAction::None
}

pub fn key_to_name(key: Key) -> String {
    match key {
        Key::Escape => "Esc".to_string(),
        Key::Space => "Space".to_string(),
        Key::Enter => "Enter".to_string(),
        Key::Tab => "Tab".to_string(),
        Key::Backspace => "Backspace".to_string(),
        other => format!("{other:?}"),
    }
}
