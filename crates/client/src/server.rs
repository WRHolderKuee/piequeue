//! Lightweight integrated Rust 1.16.1 server thread.
//!
//! - Manages `Arc<mc116::WorldGen>` and an in-memory block-edit delta map (no disk writes).
//! - Radial chunk generation queue prioritized by distance from the player chunk.
//! - Dispatches parallel chunk generation + Starlight-inspired lighting onto `rayon` workers.
//! - Sends immutable `Arc<Chunk>` + `Arc<ChunkLight>` snapshots over `crossbeam-channel`.
//! - Supports instant zero-cost `reset_to_seed(new_seed)` by bumping the generation sequence counter.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use mc116::blocks::BlockId;
use mc116::spawn::SpawnResult;
use mc116::terrain::{Chunk, WorldGen};
use rayon::prelude::*;

use crate::light::{apply_light_to_chunk, compute_block_light_reuse_sky, compute_chunk_light, ChunkLight};

/// Commands sent from the client/render thread to the integrated server thread.
pub enum ServerCommand {
    UpdatePlayer { cx: i32, cz: i32, render_distance: i32 },
    EditBlock { wx: i32, wy: i32, wz: i32, block: BlockId },
    ResetSeed(i64),
    Shutdown,
}

/// Immutable snapshots streamed from the integrated server thread to the client.
pub enum ServerSnapshot {
    SeedReady {
        generation: u64,
        seed: i64,
        spawn: SpawnResult,
    },
    ChunkReady {
        generation: u64,
        cx: i32,
        cz: i32,
        chunk: Arc<Chunk>,
        light: Arc<ChunkLight>,
    },
}

/// Handle owned by the native client engine.
pub struct IntegratedServer {
    cmd_tx: Sender<ServerCommand>,
    snap_rx: Receiver<ServerSnapshot>,
    generation: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl IntegratedServer {
    /// Start the integrated server thread immediately for `initial_seed`.
    pub fn spawn(initial_seed: i64, initial_rd: i32) -> Self {
        let (cmd_tx, cmd_rx) = unbounded::<ServerCommand>();
        let (snap_tx, snap_rx) = bounded::<ServerSnapshot>(256);
        let generation = Arc::new(AtomicU64::new(1));
        let gen_thread = Arc::clone(&generation);

        let handle = thread::Builder::new()
            .name("piequeue-integrated-server".into())
            .spawn(move || server_loop(initial_seed, initial_rd, gen_thread, cmd_rx, snap_tx))
            .expect("failed to spawn integrated server thread");

        Self {
            cmd_tx,
            snap_rx,
            generation,
            thread: Some(handle),
        }
    }

    #[inline]
    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn update_player(&self, cx: i32, cz: i32, render_distance: i32) {
        let _ = self.cmd_tx.send(ServerCommand::UpdatePlayer {
            cx,
            cz,
            render_distance,
        });
    }

    pub fn edit_block(&self, wx: i32, wy: i32, wz: i32, block: BlockId) {
        let _ = self
            .cmd_tx
            .send(ServerCommand::EditBlock { wx, wy, wz, block });
    }

    /// Zero-cost instant reset to a new seed (bumps generation immediately so stale work drops).
    pub fn reset_to_seed(&self, new_seed: i64) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let _ = self.cmd_tx.send(ServerCommand::ResetSeed(new_seed));
    }

    /// Non-blocking drain of snapshots waiting from the server thread.
    pub fn try_recv(&self) -> Option<ServerSnapshot> {
        self.snap_rx.try_recv().ok()
    }
}

impl Drop for IntegratedServer {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(ServerCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn server_loop(
    initial_seed: i64,
    initial_rd: i32,
    gen_counter: Arc<AtomicU64>,
    cmd_rx: Receiver<ServerCommand>,
    snap_tx: Sender<ServerSnapshot>,
) {
    let mut world = Arc::new(WorldGen::new(initial_seed));
    let mut spawn = *world.spawn();
    let mut player_cx = spawn.chunk_x;
    let mut player_cz = spawn.chunk_z;
    let mut rd = initial_rd.clamp(2, 16);
    let mut active_gen = gen_counter.load(Ordering::Acquire);

    let mut generated: HashSet<(i32, i32)> = HashSet::new();
    let mut chunk_store: HashMap<(i32, i32), Chunk> = HashMap::new();
    let mut edit_deltas: HashMap<(i32, i32), Vec<(usize, usize, usize, BlockId)>> = HashMap::new();

    let _ = snap_tx.send(ServerSnapshot::SeedReady {
        generation: active_gen,
        seed: initial_seed,
        spawn,
    });

    let mut pending_order: Vec<(i32, i32)> = rebuild_radial_queue(player_cx, player_cz, rd, &generated);

    loop {
        // Drain all queued commands first so resets/edits feel instantaneous.
        let mut should_exit = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ServerCommand::UpdatePlayer {
                    cx,
                    cz,
                    render_distance,
                } => {
                    let new_rd = render_distance.clamp(2, 16);
                    if cx != player_cx || cz != player_cz || new_rd != rd {
                        player_cx = cx;
                        player_cz = cz;
                        rd = new_rd;
                        pending_order = rebuild_radial_queue(player_cx, player_cz, rd, &generated);
                    }
                }
                ServerCommand::EditBlock { wx, wy, wz, block } => {
                    if !(0..256).contains(&wy) {
                        continue;
                    }
                    let cx = wx.div_euclid(16);
                    let cz = wz.div_euclid(16);
                    let lx = wx.rem_euclid(16) as usize;
                    let ly = wy as usize;
                    let lz = wz.rem_euclid(16) as usize;
                    edit_deltas
                        .entry((cx, cz))
                        .or_default()
                        .push((lx, ly, lz, block));
                    if let Some(chunk) = chunk_store.get_mut(&(cx, cz)) {
                        chunk.set_block(lx, ly, lz, block);
                        let light = compute_chunk_light(chunk);
                        apply_light_to_chunk(chunk, &light);
                        let _ = snap_tx.send(ServerSnapshot::ChunkReady {
                            generation: active_gen,
                            cx,
                            cz,
                            chunk: Arc::new(chunk.clone()),
                            light: Arc::new(light),
                        });
                    }
                }
                ServerCommand::ResetSeed(new_seed) => {
                    active_gen = gen_counter.load(Ordering::Acquire);
                    world = Arc::new(WorldGen::new(new_seed));
                    spawn = *world.spawn();
                    player_cx = spawn.chunk_x;
                    player_cz = spawn.chunk_z;
                    generated.clear();
                    chunk_store.clear();
                    edit_deltas.clear();
                    let _ = snap_tx.send(ServerSnapshot::SeedReady {
                        generation: active_gen,
                        seed: new_seed,
                        spawn,
                    });
                    pending_order = rebuild_radial_queue(player_cx, player_cz, rd, &generated);
                }
                ServerCommand::Shutdown => {
                    should_exit = true;
                    break;
                }
            }
        }
        if should_exit {
            break;
        }

        // Check if client already bumped generation asynchronously before we processed ResetSeed.
        if gen_counter.load(Ordering::Acquire) != active_gen {
            thread::sleep(Duration::from_millis(1));
            continue;
        }

        // Pop a small batch of closest ungenerated chunks and process in parallel on rayon.
        let mut batch = Vec::with_capacity(8);
        while batch.len() < 8 {
            if let Some(coord) = pending_order.pop() {
                if !generated.contains(&coord) {
                    batch.push(coord);
                }
            } else {
                break;
            }
        }

        if batch.is_empty() {
            thread::sleep(Duration::from_millis(4));
            continue;
        }

        let w_ref = Arc::clone(&world);
        let results: Vec<((i32, i32), Chunk, ChunkLight)> = batch
            .into_par_iter()
            .map(|(cx, cz)| {
                let mut chunk = w_ref.generate_chunk(cx, cz);
                let light = compute_block_light_reuse_sky(&chunk);
                for sy in 0..chunk.sections.len().min(light.block.len()) {
                    chunk.sections[sy].block_light.copy_from_slice(&light.block[sy]);
                }
                ((cx, cz), chunk, light)
            })
            .collect();

        // Discard batch immediately if seed was reset mid-flight.
        if gen_counter.load(Ordering::Acquire) != active_gen {
            continue;
        }

        for ((cx, cz), mut chunk, mut light) in results {
            if let Some(deltas) = edit_deltas.get(&(cx, cz)) {
                for &(lx, ly, lz, block) in deltas {
                    chunk.set_block(lx, ly, lz, block);
                }
                light = compute_chunk_light(&chunk);
                apply_light_to_chunk(&mut chunk, &light);
            }
            generated.insert((cx, cz));
            let arc_chunk = Arc::new(chunk.clone());
            chunk_store.insert((cx, cz), chunk);
            let _ = snap_tx.send(ServerSnapshot::ChunkReady {
                generation: active_gen,
                cx,
                cz,
                chunk: arc_chunk,
                light: Arc::new(light),
            });
        }
    }
}

/// Build a LIFO-ordered radial queue (closest chunks at the END for O(1) `pop()`).
fn rebuild_radial_queue(pcx: i32, pcz: i32, rd: i32, already: &HashSet<(i32, i32)>) -> Vec<(i32, i32)> {
    let mut coords = Vec::with_capacity(((2 * rd + 1) * (2 * rd + 1)) as usize);
    for dz in -rd..=rd {
        for dx in -rd..=rd {
            let cx = pcx + dx;
            let cz = pcz + dz;
            if !already.contains(&(cx, cz)) {
                coords.push((cx, cz));
            }
        }
    }
    // Sort farthest-first so `pop()` always yields the closest chunk to the player!
    coords.sort_by_key(|&(cx, cz)| {
        let dx = cx - pcx;
        let dz = cz - pcz;
        -(dx * dx + dz * dz)
    });
    coords
}
