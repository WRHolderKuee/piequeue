//! Lightweight integrated Rust 1.16.1 server thread.
//!
//! - Manages `Arc<mc116::WorldGen>` and an in-memory block-edit delta map (no disk writes).
//! - Radial chunk generation queue prioritized by distance from the player chunk.
//! - Dispatches parallel chunk generation + Starlight-inspired lighting onto `rayon` workers.
//! - Re-lights chunk borders via `compute_chunk_light_with_neighbors` for seamless cross-chunk seams (#2786, #4294).
//! - Stores `Arc<Chunk>` + `Arc<ChunkLight>` and uses `Arc::make_mut` on edits for zero-copy snapshots.
//! - Evicts far chunks (`> rd + 2` Chebyshev, matching Vanilla 1.16.1 `ThreadedAnvilChunkStorage`).
//! - Uses non-blocking backpressure with `pending_dirty_resends` and generation coalescing so `reset_to_seed` never stalls.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossbeam_channel::{bounded, unbounded, Receiver, RecvTimeoutError, Sender, TrySendError};
use mc116::blocks::BlockId;
use mc116::spawn::SpawnResult;
use mc116::terrain::{Chunk, WorldGen};
use rayon::prelude::*;

use crate::light::{
    apply_light_to_chunk, compute_block_light_reuse_sky, compute_chunk_light_with_neighbors,
    ChunkLight, NeighborLight,
};

/// Extra chunk ring retained beyond render distance (Vanilla 1.16.1 `watchDistance = rd + 1` + 1 border).
const EVICT_MARGIN_CHUNKS: i32 = 2;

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

/// Action returned when flushing a command or waiting on backpressure.
enum ControlFlow {
    Continue,
    Full,
    Reset,
    Shutdown,
}

/// Deduplicated FIFO queue of edited/re-lit chunks awaiting redelivery after a full snapshot channel.
#[derive(Default)]
struct DirtyResendQueue {
    order: VecDeque<(i32, i32)>,
    set: HashSet<(i32, i32)>,
}

impl DirtyResendQueue {
    fn push(&mut self, coord: (i32, i32)) {
        if self.set.insert(coord) {
            self.order.push_back(coord);
        }
    }

    fn pop(&mut self) -> Option<(i32, i32)> {
        let coord = self.order.pop_front()?;
        self.set.remove(&coord);
        Some(coord)
    }

    fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn clear(&mut self) {
        self.order.clear();
        self.set.clear();
    }

    fn retain_within(&mut self, player_cx: i32, player_cz: i32, rd: i32) {
        self.order
            .retain(|&c| is_within_evict_radius(c, player_cx, player_cz, rd));
        self.set
            .retain(|&c| is_within_evict_radius(c, player_cx, player_cz, rd));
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
    let mut chunk_store: HashMap<(i32, i32), Arc<Chunk>> = HashMap::new();
    let mut light_store: HashMap<(i32, i32), Arc<ChunkLight>> = HashMap::new();
    // Deduplicated per-block edit deltas so repeated edits on the same coordinate never grow unboundedly.
    let mut edit_deltas: HashMap<(i32, i32), HashMap<(usize, usize, usize), BlockId>> =
        HashMap::new();
    let mut pending_dirty_resends = DirtyResendQueue::default();
    let mut deferred_cmd: Option<ServerCommand> = None;

    if !send_seed_ready_responsive(
        &snap_tx,
        &cmd_rx,
        &gen_counter,
        active_gen,
        initial_seed,
        spawn,
        &mut deferred_cmd,
    ) {
        return;
    }

    let mut pending_order: Vec<(i32, i32)> =
        rebuild_radial_queue(player_cx, player_cz, rd, &generated);

    loop {
        // Drain all queued commands first so resets/edits feel instantaneous.
        let mut pending_reset: Option<i64> = None;
        let mut should_exit = false;
        let mut need_rebuild_queue = false;
        let mut dirty_edits: Vec<(i32, i32)> = Vec::new();
        let gen_mismatch_before = gen_counter.load(Ordering::Acquire) != active_gen;

        loop {
            let cmd = if let Some(c) = deferred_cmd.take() {
                c
            } else if let Ok(c) = cmd_rx.try_recv() {
                c
            } else {
                break;
            };
            match cmd {
                ServerCommand::UpdatePlayer {
                    cx,
                    cz,
                    render_distance,
                } => {
                    // Ignore player updates belonging to an older seed while a reset is in flight.
                    if gen_mismatch_before && pending_reset.is_none() {
                        continue;
                    }
                    let new_rd = render_distance.clamp(2, 16);
                    if cx != player_cx || cz != player_cz || new_rd != rd {
                        player_cx = cx;
                        player_cz = cz;
                        rd = new_rd;
                        evict_far_chunks(
                            player_cx,
                            player_cz,
                            rd,
                            &mut generated,
                            &mut chunk_store,
                            &mut light_store,
                        );
                        pending_dirty_resends.retain_within(player_cx, player_cz, rd);
                        need_rebuild_queue = true;
                    }
                }
                ServerCommand::EditBlock { wx, wy, wz, block } => {
                    // Never leak edits from a superseded generation into the next seed's edit_deltas.
                    if gen_mismatch_before && pending_reset.is_none() {
                        continue;
                    }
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
                        .insert((lx, ly, lz), block);
                    if let Some(arc_chunk) = chunk_store.get_mut(&(cx, cz)) {
                        // Zero-copy CoW edit: mutates in place if client already dropped its clone.
                        Arc::make_mut(arc_chunk).set_block(lx, ly, lz, block);
                        if !dirty_edits.contains(&(cx, cz)) {
                            dirty_edits.push((cx, cz));
                        }
                    }
                }
                ServerCommand::ResetSeed(new_seed) => {
                    // Coalesce rapid resets: drop any stale edits queued prior to this reset.
                    dirty_edits.clear();
                    edit_deltas.clear();
                    pending_reset = Some(new_seed);
                    need_rebuild_queue = false;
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

        if let Some(new_seed) = pending_reset {
            active_gen = gen_counter.load(Ordering::Acquire);
            world = Arc::new(WorldGen::new(new_seed));
            spawn = *world.spawn();
            player_cx = spawn.chunk_x;
            player_cz = spawn.chunk_z;
            generated.clear();
            chunk_store.clear();
            light_store.clear();
            pending_dirty_resends.clear();
            pending_order.clear();
            if generated.capacity() > 1024 {
                generated.shrink_to_fit();
            }
            if chunk_store.capacity() > 1024 {
                chunk_store.shrink_to_fit();
            }
            if light_store.capacity() > 1024 {
                light_store.shrink_to_fit();
            }
            if !send_seed_ready_responsive(
                &snap_tx,
                &cmd_rx,
                &gen_counter,
                active_gen,
                new_seed,
                spawn,
                &mut deferred_cmd,
            ) {
                break;
            }
            pending_order = rebuild_radial_queue(player_cx, player_cz, rd, &generated);
            continue;
        }

        // Re-light edited chunks with cardinal neighbors and enqueue both them and affected neighbors.
        if gen_counter.load(Ordering::Acquire) == active_gen {
            for (cx, cz) in dirty_edits {
                if let Some((new_light, affected_neighbors)) =
                    relight_chunk_with_neighbors(cx, cz, &mut chunk_store, &mut light_store)
                {
                    let _ = new_light;
                    pending_dirty_resends.push((cx, cz));
                    for nb in affected_neighbors {
                        if relight_chunk_with_neighbors(nb.0, nb.1, &mut chunk_store, &mut light_store)
                            .is_some()
                        {
                            pending_dirty_resends.push(nb);
                        }
                    }
                }
            }

            // Flush pending dirty edit / cross-chunk relight snapshots without stalling urgent commands.
            let mut flush_budget = pending_dirty_resends.order.len();
            while flush_budget > 0 && !snap_tx.is_full() {
                flush_budget -= 1;
                let Some((cx, cz)) = pending_dirty_resends.pop() else {
                    break;
                };
                if let (Some(arc_chunk), Some(arc_light)) =
                    (chunk_store.get(&(cx, cz)), light_store.get(&(cx, cz)))
                {
                    let snap = ServerSnapshot::ChunkReady {
                        generation: active_gen,
                        cx,
                        cz,
                        chunk: Arc::clone(arc_chunk),
                        light: Arc::clone(arc_light),
                    };
                    match try_send_chunk_responsive(
                        &snap_tx,
                        &cmd_rx,
                        &gen_counter,
                        active_gen,
                        snap,
                        &mut deferred_cmd,
                    ) {
                        ControlFlow::Continue => {}
                        ControlFlow::Full => {
                            pending_dirty_resends.push((cx, cz));
                            break;
                        }
                        ControlFlow::Reset => break,
                        ControlFlow::Shutdown => return,
                    }
                }
            }
        }

        if need_rebuild_queue {
            pending_order = rebuild_radial_queue(player_cx, player_cz, rd, &generated);
        }

        // If the client bumped generation before its ResetSeed command arrived, block briefly for it.
        if gen_counter.load(Ordering::Acquire) != active_gen {
            match cmd_rx.recv_timeout(Duration::from_millis(2)) {
                Ok(cmd) => deferred_cmd = Some(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        // Pop a small batch of closest ungenerated chunks and process in parallel on rayon.
        let mut batch = Vec::with_capacity(8);
        while batch.len() < 8 {
            if let Some(coord) = pending_order.pop() {
                if !generated.contains(&coord) && is_within_evict_radius(coord, player_cx, player_cz, rd)
                {
                    batch.push(coord);
                }
            } else {
                break;
            }
        }

        // Idle fast path (#25339): block on cmd_rx instead of busy-sleeping when nothing is pending.
        if batch.is_empty() && pending_dirty_resends.is_empty() {
            match cmd_rx.recv_timeout(Duration::from_millis(16)) {
                Ok(cmd) => deferred_cmd = Some(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        // Backpressure check (#25267): if snapshot channel is full, wait briefly for a command or drain
        // rather than churning CPU generating chunks that cannot be delivered yet.
        if snap_tx.is_full() {
            // Re-push unstarted coords so they are kept in radial order.
            for coord in batch.into_iter().rev() {
                pending_order.push(coord);
            }
            match cmd_rx.recv_timeout(Duration::from_millis(2)) {
                Ok(cmd) => deferred_cmd = Some(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        if batch.is_empty() {
            continue;
        }

        let w_ref = Arc::clone(&world);
        let results: Vec<((i32, i32), Chunk, ChunkLight)> = batch
            .into_par_iter()
            .map(|(cx, cz)| {
                let mut chunk = w_ref.generate_chunk(cx, cz);
                let light = compute_block_light_reuse_sky(&chunk);
                for sy in 0..chunk.sections.len().min(light.block.len()) {
                    chunk.sections[sy]
                        .block_light
                        .copy_from_slice(&light.block[sy]);
                }
                ((cx, cz), chunk, light)
            })
            .collect();

        // Discard batch immediately if seed was reset mid-flight (#25012).
        if gen_counter.load(Ordering::Acquire) != active_gen {
            continue;
        }

        for ((cx, cz), mut chunk, mut light) in results {
            if gen_counter.load(Ordering::Acquire) != active_gen {
                break;
            }
            // Skip storing if the player walked far away while this batch was in flight.
            if !is_within_evict_radius((cx, cz), player_cx, player_cz, rd) {
                continue;
            }
            let has_deltas = if let Some(deltas) = edit_deltas.get(&(cx, cz)) {
                for (&(lx, ly, lz), &block) in deltas {
                    chunk.set_block(lx, ly, lz, block);
                }
                true
            } else {
                false
            };
            // Recompute with any already-loaded cardinal neighbors for seamless cross-chunk seams (#2786, #4294).
            let neighbors = build_neighbor_light(cx, cz, &chunk_store, &light_store);
            let has_neighbor = neighbors.pos_x.is_some()
                || neighbors.neg_x.is_some()
                || neighbors.pos_z.is_some()
                || neighbors.neg_z.is_some();
            if has_deltas || has_neighbor {
                light = compute_chunk_light_with_neighbors(&chunk, &neighbors);
                apply_light_to_chunk(&mut chunk, &light);
            }
            // Zero-copy snapshot: wrap once in Arc<Chunk> + Arc<ChunkLight> and share with client.
            let arc_chunk = Arc::new(chunk);
            let arc_light = Arc::new(light);
            let snap = ServerSnapshot::ChunkReady {
                generation: active_gen,
                cx,
                cz,
                chunk: Arc::clone(&arc_chunk),
                light: Arc::clone(&arc_light),
            };
            match try_send_chunk_responsive(
                &snap_tx,
                &cmd_rx,
                &gen_counter,
                active_gen,
                snap,
                &mut deferred_cmd,
            ) {
                ControlFlow::Continue => {
                    let nb_to_relight =
                        neighbors_needing_relight(cx, cz, &arc_light, &chunk_store);
                    generated.insert((cx, cz));
                    chunk_store.insert((cx, cz), arc_chunk);
                    light_store.insert((cx, cz), arc_light);
                    for nb in nb_to_relight {
                        if relight_chunk_with_neighbors(nb.0, nb.1, &mut chunk_store, &mut light_store)
                            .is_some()
                        {
                            pending_dirty_resends.push(nb);
                        }
                    }
                }
                ControlFlow::Full => {
                    // Snapshot channel filled mid-batch; push coord back so it will be sent once drained.
                    pending_order.push((cx, cz));
                    break;
                }
                ControlFlow::Reset => {
                    break;
                }
                ControlFlow::Shutdown => return,
            }
        }
    }
}

/// Send `SeedReady` without deadlocking if the bounded snapshot channel is full.
/// Returns `false` if the server should shut down.
fn send_seed_ready_responsive(
    snap_tx: &Sender<ServerSnapshot>,
    cmd_rx: &Receiver<ServerCommand>,
    gen_counter: &AtomicU64,
    active_gen: u64,
    seed: i64,
    spawn: SpawnResult,
    deferred_cmd: &mut Option<ServerCommand>,
) -> bool {
    let mut pending = Some(ServerSnapshot::SeedReady {
        generation: active_gen,
        seed,
        spawn,
    });
    while let Some(snap) = pending.take() {
        if gen_counter.load(Ordering::Acquire) != active_gen {
            return true;
        }
        match snap_tx.try_send(snap) {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(returned)) => {
                pending = Some(returned);
                if deferred_cmd.is_none() {
                    match cmd_rx.recv_timeout(Duration::from_millis(2)) {
                        Ok(cmd) => {
                            let is_urgent =
                                matches!(cmd, ServerCommand::ResetSeed(_) | ServerCommand::Shutdown);
                            *deferred_cmd = Some(cmd);
                            if is_urgent {
                                return true;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return false,
                    }
                } else {
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    true
}

/// Send a `ChunkReady` snapshot without ever stalling `ResetSeed` or `Shutdown`.
fn try_send_chunk_responsive(
    snap_tx: &Sender<ServerSnapshot>,
    cmd_rx: &Receiver<ServerCommand>,
    gen_counter: &AtomicU64,
    active_gen: u64,
    snap: ServerSnapshot,
    deferred_cmd: &mut Option<ServerCommand>,
) -> ControlFlow {
    if gen_counter.load(Ordering::Acquire) != active_gen {
        return ControlFlow::Reset;
    }
    match snap_tx.try_send(snap) {
        Ok(()) => ControlFlow::Continue,
        Err(TrySendError::Disconnected(_)) => ControlFlow::Shutdown,
        Err(TrySendError::Full(_)) => {
            // Return Full instead of blocking so ResetSeed/Shutdown stay responsive and edits get re-queued.
            if deferred_cmd.is_none() {
                if let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        ServerCommand::Shutdown => return ControlFlow::Shutdown,
                        ServerCommand::ResetSeed(seed) => {
                            *deferred_cmd = Some(ServerCommand::ResetSeed(seed));
                            return ControlFlow::Reset;
                        }
                        other => *deferred_cmd = Some(other),
                    }
                }
            }
            ControlFlow::Full
        }
    }
}

#[inline]
fn is_within_evict_radius(coord: (i32, i32), player_cx: i32, player_cz: i32, rd: i32) -> bool {
    let limit = rd + EVICT_MARGIN_CHUNKS;
    (coord.0 - player_cx).abs() <= limit && (coord.1 - player_cz).abs() <= limit
}

fn build_neighbor_light<'a>(
    cx: i32,
    cz: i32,
    chunk_store: &'a HashMap<(i32, i32), Arc<Chunk>>,
    light_store: &'a HashMap<(i32, i32), Arc<ChunkLight>>,
) -> NeighborLight<'a> {
    let get = |x: i32, z: i32| -> Option<(&'a Chunk, &'a ChunkLight)> {
        Some((chunk_store.get(&(x, z))?.as_ref(), light_store.get(&(x, z))?.as_ref()))
    };
    NeighborLight {
        pos_x: get(cx + 1, cz),
        neg_x: get(cx - 1, cz),
        pos_z: get(cx, cz + 1),
        neg_z: get(cx, cz - 1),
    }
}

/// Cardinal neighbor sides where a chunk's border carries light > 1 capable of bleeding across.
fn neighbors_needing_relight(
    cx: i32,
    cz: i32,
    light: &ChunkLight,
    chunk_store: &HashMap<(i32, i32), Arc<Chunk>>,
) -> Vec<(i32, i32)> {
    let sides = [
        ((cx + 1, cz), true, 15usize),
        ((cx - 1, cz), true, 0usize),
        ((cx, cz + 1), false, 15usize),
        ((cx, cz - 1), false, 0usize),
    ];
    let mut out = Vec::new();
    for (nb, axis_x, edge) in sides {
        if !chunk_store.contains_key(&nb) {
            continue;
        }
        let mut active = false;
        'scan: for y in 0..256usize {
            for t in 0..16usize {
                let (x, z) = if axis_x { (edge, t) } else { (t, edge) };
                if light.get_sky(x, y, z) > 1 || light.get_block(x, y, z) > 1 {
                    active = true;
                    break 'scan;
                }
            }
        }
        if active {
            out.push(nb);
        }
    }
    out
}

/// Returns which cardinal sides differ between `old` and `new` light maps.
fn changed_border_neighbors(cx: i32, cz: i32, old: &ChunkLight, new: &ChunkLight) -> Vec<(i32, i32)> {
    let sides = [
        ((cx + 1, cz), true, 15usize),
        ((cx - 1, cz), true, 0usize),
        ((cx, cz + 1), false, 15usize),
        ((cx, cz - 1), false, 0usize),
    ];
    let mut out = Vec::new();
    for (nb, axis_x, edge) in sides {
        let mut differs = false;
        'scan: for y in 0..256usize {
            for t in 0..16usize {
                let (x, z) = if axis_x { (edge, t) } else { (t, edge) };
                if old.get_sky(x, y, z) != new.get_sky(x, y, z)
                    || old.get_block(x, y, z) != new.get_block(x, y, z)
                {
                    differs = true;
                    break 'scan;
                }
            }
        }
        if differs {
            out.push(nb);
        }
    }
    out
}

/// Recompute lighting for `(cx, cz)` using any loaded cardinal neighbors, updating both stores.
/// Returns `Some((new_light, changed_neighbors))` if the chunk is resident in `chunk_store`.
fn relight_chunk_with_neighbors(
    cx: i32,
    cz: i32,
    chunk_store: &mut HashMap<(i32, i32), Arc<Chunk>>,
    light_store: &mut HashMap<(i32, i32), Arc<ChunkLight>>,
) -> Option<(Arc<ChunkLight>, Vec<(i32, i32)>)> {
    if !chunk_store.contains_key(&(cx, cz)) {
        return None;
    }
    let new_light = {
        let chunk = chunk_store.get(&(cx, cz))?;
        let neighbors = build_neighbor_light(cx, cz, chunk_store, light_store);
        compute_chunk_light_with_neighbors(chunk, &neighbors)
    };
    let changed_neighbors = match light_store.get(&(cx, cz)) {
        Some(old_light) => changed_border_neighbors(cx, cz, old_light, &new_light),
        None => neighbors_needing_relight(cx, cz, &new_light, chunk_store),
    };
    if let Some(arc_chunk) = chunk_store.get_mut(&(cx, cz)) {
        apply_light_to_chunk(Arc::make_mut(arc_chunk), &new_light);
    }
    let arc_light = Arc::new(new_light);
    light_store.insert((cx, cz), Arc::clone(&arc_light));
    Some((arc_light, changed_neighbors))
}

/// Evict chunks farther than `rd + EVICT_MARGIN_CHUNKS` (Chebyshev distance) from the player.
/// Mirrors Vanilla 1.16.1 `ThreadedAnvilChunkStorage` watch-distance unloading with a 1-chunk margin
/// so neighbor meshing stays complete while preventing unbounded memory growth (#25831, #9949).
fn evict_far_chunks(
    player_cx: i32,
    player_cz: i32,
    rd: i32,
    generated: &mut HashSet<(i32, i32)>,
    chunk_store: &mut HashMap<(i32, i32), Arc<Chunk>>,
    light_store: &mut HashMap<(i32, i32), Arc<ChunkLight>>,
) -> usize {
    let before = chunk_store.len();
    generated.retain(|&coord| is_within_evict_radius(coord, player_cx, player_cz, rd));
    chunk_store.retain(|&coord, _| is_within_evict_radius(coord, player_cx, player_cz, rd));
    light_store.retain(|&coord, _| is_within_evict_radius(coord, player_cx, player_cz, rd));
    let evicted = before.saturating_sub(chunk_store.len());
    if evicted > 0 && chunk_store.capacity() > (chunk_store.len() + 64).saturating_mul(2) {
        chunk_store.shrink_to_fit();
        light_store.shrink_to_fit();
        generated.shrink_to_fit();
    }
    evicted
}

/// Build a LIFO-ordered radial queue (closest chunks at the END for O(1) `pop()`).
fn rebuild_radial_queue(
    pcx: i32,
    pcz: i32,
    rd: i32,
    already: &HashSet<(i32, i32)>,
) -> Vec<(i32, i32)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evict_far_chunks_uses_chebyshev_rd_plus_two() {
        let mut generated = HashSet::new();
        let mut store = HashMap::new();
        let mut lights = HashMap::new();
        let rd = 3; // keep |dx| <= 5 && |dz| <= 5
        for coord in [(0, 0), (5, 0), (0, -5), (5, 5), (6, 0), (0, -6), (10, 10)] {
            generated.insert(coord);
            store.insert(coord, Arc::new(Chunk::empty(coord.0, coord.1)));
            lights.insert(coord, Arc::new(ChunkLight::new()));
        }
        let evicted = evict_far_chunks(0, 0, rd, &mut generated, &mut store, &mut lights);
        assert_eq!(evicted, 3);
        assert!(store.contains_key(&(5, 5)));
        assert!(lights.contains_key(&(5, 5)));
        assert!(!store.contains_key(&(6, 0)));
        assert!(!lights.contains_key(&(6, 0)));
        assert!(!generated.contains(&(0, -6)));
        assert!(!generated.contains(&(10, 10)));
    }

    #[test]
    fn cross_chunk_relight_propagates_border_torch_and_dedups_resend_queue() {
        let mut store = HashMap::new();
        let mut lights = HashMap::new();
        let mut c0 = Chunk::empty(0, 0);
        c0.set_block(15, 64, 8, BlockId::Torch);
        let c1 = Chunk::empty(1, 0);
        store.insert((0, 0), Arc::new(c0));
        store.insert((1, 0), Arc::new(c1));
        lights.insert((0, 0), Arc::new(ChunkLight::new()));
        lights.insert((1, 0), Arc::new(ChunkLight::new()));

        let (_, changed) = relight_chunk_with_neighbors(0, 0, &mut store, &mut lights).unwrap();
        assert!(changed.contains(&(1, 0)), "torch on x=15 must flag +X neighbor");
        let (nb_light, _) = relight_chunk_with_neighbors(1, 0, &mut store, &mut lights).unwrap();
        assert_eq!(
            nb_light.get_block(0, 64, 8),
            13,
            "neighbor x=0 should receive torch light 14 - 1 = 13"
        );

        let mut q = DirtyResendQueue::default();
        q.push((1, 0));
        q.push((1, 0));
        q.push((2, 0));
        assert_eq!(q.pop(), Some((1, 0)));
        assert_eq!(q.pop(), Some((2, 0)));
        assert!(q.is_empty());
    }

    #[test]
    fn arc_make_mut_cow_edit_isolates_previous_snapshot() {
        let mut chunk = Chunk::empty(0, 0);
        chunk.set_block(1, 60, 1, BlockId::Stone);
        let original = Arc::new(chunk);
        let client_ref = Arc::clone(&original);

        let mut server_ref = original;
        Arc::make_mut(&mut server_ref).set_block(1, 60, 1, BlockId::Dirt);

        assert_eq!(client_ref.get_block(1, 60, 1), BlockId::Stone);
        assert_eq!(server_ref.get_block(1, 60, 1), BlockId::Dirt);

        // Once the client drops its snapshot, Arc::make_mut mutates in place (same pointer).
        let ptr_before = Arc::as_ptr(&server_ref);
        drop(client_ref);
        Arc::make_mut(&mut server_ref).set_block(2, 60, 2, BlockId::Stone);
        assert_eq!(Arc::as_ptr(&server_ref), ptr_before);
    }

    #[test]
    fn rapid_reset_and_backpressure_never_stall_shutdown() {
        let server = IntegratedServer::spawn(1, 2);
        // Flood rapid resets and edits without draining snapshots — must not deadlock or hang Drop.
        server.edit_block(0, 64, 0, BlockId::Stone);
        server.reset_to_seed(2);
        server.edit_block(1, 64, 1, BlockId::Dirt);
        server.reset_to_seed(3);
        let expected_gen = server.current_generation();
        assert!(expected_gen >= 3);

        // Wait briefly for the final SeedReady (stale generations may exist in queue).
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut saw_final_seed = false;
        while std::time::Instant::now() < deadline {
            if let Some(ServerSnapshot::SeedReady {
                generation, seed, ..
            }) = server.try_recv()
            {
                if generation == expected_gen && seed == 3 {
                    saw_final_seed = true;
                    break;
                }
            } else {
                thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(saw_final_seed, "expected coalesced SeedReady for seed 3");
        // Drop triggers Shutdown and joins cleanly.
        drop(server);
    }
}
