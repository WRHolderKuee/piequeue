//! First-person player controller with AABB collision + slide, gravity, sprint,
//! sneak, creative flight toggle (`F`), hotbar (`1–9`), and Amanatides-Woo voxel DDA raycast.

use glam::{Mat4, Vec3};
use mc116::blocks::{BlockId, Face};

pub const PLAYER_HALF_W: f32 = 0.30;
pub const PLAYER_HEIGHT: f32 = 1.80;
pub const EYE_HEIGHT_STAND: f32 = 1.62;
pub const EYE_HEIGHT_SNEAK: f32 = 1.27;
pub const GRAVITY: f32 = 28.0;
pub const JUMP_VELOCITY: f32 = 8.9;
pub const WALK_SPEED: f32 = 4.32;
pub const SPRINT_SPEED: f32 = 5.61;
pub const SNEAK_SPEED: f32 = 1.45;
pub const FLY_SPEED: f32 = 14.0;
pub const FLY_SPRINT_SPEED: f32 = 28.0;
pub const REACH_DISTANCE: f32 = 5.5;
/// Vanilla 1.16.1 `LivingEntity.getHandSwingDuration()` baseline duration in ticks (6 ticks @ 20 TPS = 0.30 s).
pub const HAND_SWING_DURATION_SECS: f32 = 6.0 / 20.0;
/// Vanilla 1.16.1 `GameRenderer.java:299-304` FOV multiplier clamp bounds.
pub const FOV_MULT_MIN: f32 = 0.1;
pub const FOV_MULT_MAX: f32 = 1.5;
/// Vanilla 1.16.1 `AbstractClientPlayerEntity.getSpeed()` flying FOV multiplier (`1.1F`).
pub const FOV_MULT_FLYING: f32 = 1.1;
/// Vanilla 1.16.1 `PlayerEntity.isSprinting()` speed attribute modifier (`+30%` walk speed -> `((1.3 + 1.0) / 2.0) = 1.15`).
pub const FOV_MULT_SPRINT: f32 = 1.15;

/// Input state sampled per frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

/// Result of voxel targeting raycast (break LMB / place RMB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockHit {
    pub pos: [i32; 3],
    pub prev_pos: [i32; 3],
    pub face: Face,
    pub block: BlockId,
    pub distance: f32,
}

/// Camera perspective mode matching Vanilla 1.16.1 F5 cycling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Perspective {
    #[default]
    FirstPerson,
    ThirdPersonBack,
    ThirdPersonFront,
}

impl Perspective {
    pub fn next(self) -> Self {
        match self {
            Self::FirstPerson => Self::ThirdPersonBack,
            Self::ThirdPersonBack => Self::ThirdPersonFront,
            Self::ThirdPersonFront => Self::FirstPerson,
        }
    }
}

/// Complete first-person / third-person player state.
pub struct Player {
    /// Feet center position in world coordinates.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Yaw in degrees (`0°` = +Z south, `90°` = -X west, `180°` = -Z north, `270°` = +X east).
    pub yaw_deg: f32,
    /// Pitch in degrees (`-89..89`).
    pub pitch_deg: f32,
    pub perspective: Perspective,
    pub on_ground: bool,
    pub flying: bool,
    pub sneaking: bool,
    pub sprinting: bool,
    /// Vanilla 1.16.1 `GameOptions.bobView` toggle (Horizon #11884 / #25559).
    pub bob_view: bool,
    /// Vanilla 1.16.1 `PlayerEntity.strideDistance` smoothed horizontal walk bob amplitude (`0..=0.1`).
    pub stride_distance: f32,
    pub prev_stride_distance: f32,
    /// Vanilla 1.16.1 `Entity.horizontalSpeed` accumulated horizontal distance walked (radians / PI).
    pub horizontal_speed: f32,
    pub prev_horizontal_speed: f32,
    /// Vanilla 1.16.1 `GameRenderer.movementFovMultiplier` smoothed sprint/fly FOV factor.
    pub fov_multiplier: f32,
    pub prev_fov_multiplier: f32,
    /// Vanilla 1.16.1 `LivingEntity.handSwinging` / `handSwingProgress` (0..1 over 6 ticks = 0.30s).
    pub hand_swinging: bool,
    pub hand_swing_progress: f32,
    pub prev_hand_swing_progress: f32,
    /// Vanilla 1.16.1 `ClientPlayerEntity.renderYaw` / `renderPitch` hand sway inertia (Horizon #66 / #6708).
    pub render_yaw_deg: f32,
    pub render_pitch_deg: f32,
    pub hotbar: [BlockId; 9],
    pub selected_slot: usize,
}

impl Player {
    pub fn new(spawn_x: i32, spawn_y: i32, spawn_z: i32) -> Self {
        Self {
            pos: Vec3::new(spawn_x as f32 + 0.5, spawn_y as f32 + 0.05, spawn_z as f32 + 0.5),
            vel: Vec3::ZERO,
            yaw_deg: 0.0,
            pitch_deg: -6.0,
            perspective: Perspective::FirstPerson,
            on_ground: false,
            flying: false,
            sneaking: false,
            sprinting: false,
            bob_view: true,
            stride_distance: 0.0,
            prev_stride_distance: 0.0,
            horizontal_speed: 0.0,
            prev_horizontal_speed: 0.0,
            fov_multiplier: 1.0,
            prev_fov_multiplier: 1.0,
            hand_swinging: false,
            hand_swing_progress: 0.0,
            prev_hand_swing_progress: 0.0,
            render_yaw_deg: 0.0,
            render_pitch_deg: -6.0,
            hotbar: [BlockId::Air; 9], // Survival Easy starts with an empty hotbar!
            selected_slot: 0,
        }
    }

    pub fn cycle_perspective(&mut self) {
        self.perspective = self.perspective.next();
    }

    /// Vanilla 1.16.1 `LivingEntity.swingHand()` (re-triggers if not swinging or past halfway).
    pub fn trigger_hand_swing(&mut self) {
        if !self.hand_swinging || self.hand_swing_progress >= 0.5 {
            self.hand_swinging = true;
            self.hand_swing_progress = 0.0;
            self.prev_hand_swing_progress = 0.0;
        }
    }

    /// Vanilla 1.16.1 `GameOptions.bobView` toggle helper (Horizon #11884 / #25559).
    pub fn toggle_bob_view(&mut self) {
        self.bob_view = !self.bob_view;
    }

    /// Vanilla 1.16.1 `Camera.java:66-91` `clipToSpace(4.0)` using the exact 8-corner `±0.1m`
    /// frustum safety box so F5 Back & Front cameras never clip through solid block edges or corners.
    pub fn camera_state<F>(&self, is_solid: F) -> (Vec3, Vec3)
    where
        F: Fn(i32, i32, i32) -> bool,
    {
        let eye = self.eye_pos();
        let look = self.forward();
        match self.perspective {
            Perspective::FirstPerson => (eye, look),
            Perspective::ThirdPersonBack | Perspective::ThirdPersonFront => {
                let cam_dir = if self.perspective == Perspective::ThirdPersonFront {
                    -look
                } else {
                    look
                };
                let max_dist = 4.0f32;
                let back = -cam_dir;
                let mut dist = max_dist;
                // Sample all 8 corner rays of the ±0.1m cube around `eye` (Camera.java:67-88).
                for i in 0..8 {
                    let ox = if (i & 1) != 0 { 0.1 } else { -0.1 };
                    let oy = if (i & 2) != 0 { 0.1 } else { -0.1 };
                    let oz = if (i & 4) != 0 { 0.1 } else { -0.1 };
                    let start = eye + Vec3::new(ox, oy, oz);
                    // Preserve exact `Camera.java:76` edge offset (+f+h) behavior without exceeding max_dist.
                    let steps = 32;
                    for s in 1..=steps {
                        let t = (s as f32 / steps as f32) * dist;
                        let p = start + back * t;
                        if is_solid(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32) {
                            let hit_dist = (t - 0.12).max(0.20);
                            if hit_dist < dist {
                                dist = hit_dist;
                            }
                            break;
                        }
                    }
                }
                (eye + back * dist, cam_dir)
            }
        }
    }

    pub fn teleport(&mut self, x: f32, y: f32, z: f32) {
        self.pos = Vec3::new(x, y, z);
        self.vel = Vec3::ZERO;
        self.on_ground = false;
        self.render_yaw_deg = self.yaw_deg;
        self.render_pitch_deg = self.pitch_deg;
    }

    /// Vanilla 1.16.1 `GameRenderer.bobView()` offsets `(tx, ty, roll_rad, pitch_rad)` for view & hand bobbing.
    #[inline]
    pub fn view_bob_offsets(&self) -> (f32, f32, f32, f32) {
        if !self.bob_view {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let h = -self.horizontal_speed;
        let i = self.stride_distance;
        let phase = h * std::f32::consts::PI;
        let tx = phase.sin() * i * 0.5;
        let ty = -(phase.cos() * i).abs();
        let roll_rad = (phase.sin() * i * 3.0).to_radians();
        let pitch_rad = (((phase - 0.2).cos() * i).abs() * 5.0).to_radians();
        (tx, ty, roll_rad, pitch_rad)
    }

    /// Vanilla 1.16.1 `HeldItemRenderer.java:247-250` hand inertia lag `(d_yaw_deg, d_pitch_deg)`
    /// scaled by `0.1F` (Horizon #66 / #6708).
    #[inline]
    pub fn hand_sway_deg(&self) -> (f32, f32) {
        let mut dyaw = self.yaw_deg - self.render_yaw_deg;
        // Shortest-angle wrap so crossing 0°/360° never snaps the hand across the screen.
        if dyaw > 180.0 {
            dyaw -= 360.0;
        } else if dyaw < -180.0 {
            dyaw += 360.0;
        }
        let dpitch = self.pitch_deg - self.render_pitch_deg;
        (dyaw * 0.1, dpitch * 0.1)
    }

    #[inline]
    pub fn eye_pos(&self) -> Vec3 {
        let eh = if self.sneaking && !self.flying {
            EYE_HEIGHT_SNEAK
        } else {
            EYE_HEIGHT_STAND
        };
        Vec3::new(self.pos.x, self.pos.y + eh, self.pos.z)
    }

    #[inline]
    pub fn forward(&self) -> Vec3 {
        let yaw = self.yaw_deg.to_radians();
        let pitch = self.pitch_deg.to_radians();
        Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()).normalize()
    }

    #[inline]
    pub fn forward_flat(&self) -> Vec3 {
        let yaw = self.yaw_deg.to_radians();
        Vec3::new(-yaw.sin(), 0.0, yaw.cos()).normalize()
    }

    #[inline]
    pub fn right_flat(&self) -> Vec3 {
        self.forward_flat().cross(Vec3::Y).normalize()
    }

    pub fn look(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        self.yaw_deg = (self.yaw_deg + delta_x * sensitivity).rem_euclid(360.0);
        self.pitch_deg = (self.pitch_deg - delta_y * sensitivity).clamp(-89.0, 89.0);
    }

    pub fn select_slot(&mut self, slot: usize) {
        if slot < 9 {
            self.selected_slot = slot;
        }
    }

    pub fn scroll_slot(&mut self, delta: i32) {
        let s = (self.selected_slot as i32 + delta).rem_euclid(9);
        self.selected_slot = s as usize;
    }

    #[inline]
    pub fn active_block(&self) -> BlockId {
        self.hotbar[self.selected_slot]
    }

    pub fn toggle_flight(&mut self) {
        self.flying = !self.flying;
        self.vel.y = 0.0;
    }

    pub fn view_matrix(&self) -> Mat4 {
        look_to_rh(self.eye_pos(), self.forward(), Vec3::Y)
    }

    pub fn view_matrix_from(&self, cam_pos: Vec3, cam_dir: Vec3) -> Mat4 {
        look_to_rh(cam_pos, cam_dir, Vec3::Y)
    }

    /// Vanilla 1.16.1 `AbstractClientPlayerEntity.getSpeed()` target FOV multiplier.
    #[inline]
    pub fn target_fov_multiplier(&self) -> f32 {
        let mut f = 1.0f32;
        if self.flying {
            f *= FOV_MULT_FLYING;
        }
        if self.sprinting {
            f *= FOV_MULT_SPRINT;
        }
        f.clamp(FOV_MULT_MIN, FOV_MULT_MAX)
    }

    /// Vanilla 1.16.1 `GameRenderer.getFov()` effective vertical FOV in degrees using
    /// the smoothed `movementFovMultiplier` lerp (clamped to `[0.1, 1.5]` and `<= 130°`).
    #[inline]
    pub fn effective_fov_deg(&self, fov_deg: f32) -> f32 {
        let mult = self.fov_multiplier.clamp(FOV_MULT_MIN, FOV_MULT_MAX);
        (fov_deg * mult).clamp(10.0, 130.0)
    }

    pub fn proj_matrix(&self, fov_deg: f32, aspect: f32, far: f32) -> Mat4 {
        let effective_fov = self.effective_fov_deg(fov_deg);
        perspective_rh(effective_fov.to_radians(), aspect.max(0.25), 0.1, far.max(32.0))
    }

    /// Advance player physics with separate-axis AABB collision and smooth wall sliding.
    pub fn tick<F>(&mut self, dt: f32, input: MoveInput, is_solid: F)
    where
        F: Fn(i32, i32, i32) -> bool,
    {
        let dt = dt.clamp(0.0, 0.05);
        self.sneaking = input.sneak;
        let prev_x = self.pos.x;
        let prev_z = self.pos.z;

        let mut move_dir = Vec3::ZERO;
        if input.forward {
            move_dir += self.forward_flat();
        }
        if input.backward {
            move_dir -= self.forward_flat();
        }
        if input.right {
            move_dir += self.right_flat();
        }
        if input.left {
            move_dir -= self.right_flat();
        }
        if move_dir.length_squared() > 1e-4 {
            move_dir = move_dir.normalize();
        }

        self.sprinting = input.sprint && input.forward && !input.sneak;

        let speed = if self.flying {
            if self.sprinting {
                FLY_SPRINT_SPEED
            } else {
                FLY_SPEED
            }
        } else if self.sneaking {
            SNEAK_SPEED
        } else if self.sprinting {
            SPRINT_SPEED
        } else {
            WALK_SPEED
        };

        self.vel.x = move_dir.x * speed;
        self.vel.z = move_dir.z * speed;

        if self.flying {
            let mut vy = 0.0;
            if input.jump {
                vy += FLY_SPEED * 0.8;
            }
            if input.sneak {
                vy -= FLY_SPEED * 0.8;
            }
            self.vel.y = vy;
            self.on_ground = false;
        } else {
            if input.jump && self.on_ground {
                self.vel.y = JUMP_VELOCITY;
                self.on_ground = false;
            }
            self.vel.y = (self.vel.y - GRAVITY * dt).max(-55.0);
        }

        // Separate-axis sweep & slide: X -> Z -> Y.
        let dx = self.vel.x * dt;
        let new_x = self.pos.x + dx;
        if !aabb_collides(new_x, self.pos.y, self.pos.z, &is_solid) {
            self.pos.x = new_x;
        } else {
            self.vel.x = 0.0;
        }

        let dz = self.vel.z * dt;
        let new_z = self.pos.z + dz;
        if !aabb_collides(self.pos.x, self.pos.y, new_z, &is_solid) {
            self.pos.z = new_z;
        } else {
            self.vel.z = 0.0;
        }

        let dy = self.vel.y * dt;
        let new_y = self.pos.y + dy;
        if !aabb_collides(self.pos.x, new_y, self.pos.z, &is_solid) {
            self.pos.y = new_y;
            self.on_ground = false;
        } else {
            if dy < 0.0 {
                // Snap feet cleanly onto top of supporting block.
                self.pos.y = (new_y.floor()) + 1.0;
                self.on_ground = true;
            }
            self.vel.y = 0.0;
        }

        // Void safety bounce so players never fall endlessly into unloaded chunks.
        if self.pos.y < -12.0 {
            self.pos.y = 96.0;
            self.vel.y = 0.0;
        }

        // Convert frame `dt` to Vanilla 20 TPS tick fraction for exact exponential smoothing curves.
        let tick_frac = (dt * 20.0).clamp(0.0, 1.0);

        // 1. Walk bobbing stride & distance (PlayerEntity.java:500-515 + Entity.horizontalSpeed).
        let horiz_moved = ((self.pos.x - prev_x).powi(2) + (self.pos.z - prev_z).powi(2)).sqrt();
        self.prev_horizontal_speed = self.horizontal_speed;
        self.horizontal_speed += horiz_moved * 0.6;
        self.prev_stride_distance = self.stride_distance;
        let horiz_speed_per_tick = (self.vel.x * self.vel.x + self.vel.z * self.vel.z).sqrt() / 20.0;
        let target_stride = if self.on_ground {
            horiz_speed_per_tick.min(0.1)
        } else {
            0.0
        };
        self.stride_distance += (target_stride - self.stride_distance) * (0.4 * tick_frac).min(1.0);

        // 2. Smooth FOV multiplier (GameRenderer.java:297-305: lerp toward target by 0.5 per tick).
        self.prev_fov_multiplier = self.fov_multiplier;
        let target_fov = self.target_fov_multiplier();
        self.fov_multiplier = (self.fov_multiplier
            + (target_fov - self.fov_multiplier) * (0.5 * tick_frac).min(1.0))
        .clamp(FOV_MULT_MIN, FOV_MULT_MAX);

        // 3. Hand swing animation progress (LivingEntity.java:1723-1736: 6 ticks = 0.30s).
        self.prev_hand_swing_progress = self.hand_swing_progress;
        if self.hand_swinging {
            self.hand_swing_progress += dt / HAND_SWING_DURATION_SECS;
            if self.hand_swing_progress >= 1.0 {
                self.hand_swing_progress = 0.0;
                self.hand_swinging = false;
            }
        } else {
            self.hand_swing_progress = 0.0;
        }

        // 4. First-person hand sway inertia (ClientPlayerEntity.java:632-635, Horizon #66 / #6708).
        let mut yaw_diff = self.yaw_deg - self.render_yaw_deg;
        if yaw_diff > 180.0 {
            yaw_diff -= 360.0;
        } else if yaw_diff < -180.0 {
            yaw_diff += 360.0;
        }
        let sway_alpha = (0.5 * tick_frac).min(1.0);
        self.render_yaw_deg = (self.render_yaw_deg + yaw_diff * sway_alpha).rem_euclid(360.0);
        self.render_pitch_deg += (self.pitch_deg - self.render_pitch_deg) * sway_alpha;
    }

    /// Returns `true` if placing a solid block at `(bx, by, bz)` would overlap the player AABB.
    pub fn overlaps_block(&self, bx: i32, by: i32, bz: i32) -> bool {
        let p_min_x = self.pos.x - PLAYER_HALF_W;
        let p_max_x = self.pos.x + PLAYER_HALF_W;
        let p_min_y = self.pos.y;
        let p_max_y = self.pos.y + PLAYER_HEIGHT;
        let p_min_z = self.pos.z - PLAYER_HALF_W;
        let p_max_z = self.pos.z + PLAYER_HALF_W;

        let b_min_x = bx as f32;
        let b_max_x = b_min_x + 1.0;
        let b_min_y = by as f32;
        let b_max_y = b_min_y + 1.0;
        let b_min_z = bz as f32;
        let b_max_z = b_min_z + 1.0;

        p_min_x < b_max_x
            && p_max_x > b_min_x
            && p_min_y < b_max_y
            && p_max_y > b_min_y
            && p_min_z < b_max_z
            && p_max_z > b_min_z
    }
}

/// Right-handed `look_to` view matrix (version-independent helper for `glam`).
pub fn look_to_rh(eye: Vec3, dir: Vec3, up: Vec3) -> Mat4 {
    let f = dir.normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        glam::Vec4::new(s.x, u.x, -f.x, 0.0),
        glam::Vec4::new(s.y, u.y, -f.y, 0.0),
        glam::Vec4::new(s.z, u.z, -f.z, 0.0),
        glam::Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed perspective projection matrix mapping depth to `[0, 1]` (wgpu convention).
pub fn perspective_rh(fov_y_rad: f32, aspect: f32, z_near: f32, z_far: f32) -> Mat4 {
    let (sin_fov, cos_fov) = (0.5 * fov_y_rad).sin_cos();
    let h = cos_fov / sin_fov;
    let w = h / aspect;
    let r = z_far / (z_near - z_far);
    Mat4::from_cols(
        glam::Vec4::new(w, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, h, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, r, -1.0),
        glam::Vec4::new(0.0, 0.0, r * z_near, 0.0),
    )
}

/// Check if player AABB centered at feet `(x, y, z)` overlaps any solid block.
pub fn aabb_collides<F>(x: f32, y: f32, z: f32, is_solid: &F) -> bool
where
    F: Fn(i32, i32, i32) -> bool,
{
    let eps = 0.001;
    let min_x = (x - PLAYER_HALF_W + eps).floor() as i32;
    let max_x = (x + PLAYER_HALF_W - eps).floor() as i32;
    let min_y = (y + eps).floor() as i32;
    let max_y = (y + PLAYER_HEIGHT - eps).floor() as i32;
    let min_z = (z - PLAYER_HALF_W + eps).floor() as i32;
    let max_z = (z + PLAYER_HALF_W - eps).floor() as i32;

    for by in min_y..=max_y {
        for bz in min_z..=max_z {
            for bx in min_x..=max_x {
                if is_solid(bx, by, bz) {
                    return true;
                }
            }
        }
    }
    false
}

/// Amanatides-Woo exact 3D voxel DDA raycast from `origin` along `dir` up to `max_dist`.
pub fn raycast_block<F>(origin: Vec3, dir: Vec3, max_dist: f32, get_block: F) -> Option<BlockHit>
where
    F: Fn(i32, i32, i32) -> BlockId,
{
    let dir = dir.normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }

    let mut vx = origin.x.floor() as i32;
    let mut vy = origin.y.floor() as i32;
    let mut vz = origin.z.floor() as i32;

    let step_x = if dir.x >= 0.0 { 1 } else { -1 };
    let step_y = if dir.y >= 0.0 { 1 } else { -1 };
    let step_z = if dir.z >= 0.0 { 1 } else { -1 };

    let t_delta_x = if dir.x.abs() > 1e-6 { (1.0 / dir.x).abs() } else { f32::INFINITY };
    let t_delta_y = if dir.y.abs() > 1e-6 { (1.0 / dir.y).abs() } else { f32::INFINITY };
    let t_delta_z = if dir.z.abs() > 1e-6 { (1.0 / dir.z).abs() } else { f32::INFINITY };

    let mut t_max_x = if dir.x >= 0.0 {
        ((vx + 1) as f32 - origin.x) * t_delta_x
    } else {
        (origin.x - vx as f32) * t_delta_x
    };
    let mut t_max_y = if dir.y >= 0.0 {
        ((vy + 1) as f32 - origin.y) * t_delta_y
    } else {
        (origin.y - vy as f32) * t_delta_y
    };
    let mut t_max_z = if dir.z >= 0.0 {
        ((vz + 1) as f32 - origin.z) * t_delta_z
    } else {
        (origin.z - vz as f32) * t_delta_z
    };

    let mut dist = 0.0f32;
    let mut prev = [vx, vy, vz];
    let mut face = Face::Top;

    while dist <= max_dist {
        let block = get_block(vx, vy, vz);
        if block != BlockId::Air && !block.is_liquid() {
            return Some(BlockHit {
                pos: [vx, vy, vz],
                prev_pos: prev,
                face,
                block,
                distance: dist,
            });
        }

        prev = [vx, vy, vz];
        if t_max_x < t_max_y {
            if t_max_x < t_max_z {
                dist = t_max_x;
                t_max_x += t_delta_x;
                vx += step_x;
                face = if step_x > 0 { Face::West } else { Face::East };
            } else {
                dist = t_max_z;
                t_max_z += t_delta_z;
                vz += step_z;
                face = if step_z > 0 { Face::North } else { Face::South };
            }
        } else if t_max_y < t_max_z {
            dist = t_max_y;
            t_max_y += t_delta_y;
            vy += step_y;
            face = if step_y > 0 { Face::Bottom } else { Face::Top };
        } else {
            dist = t_max_z;
            t_max_z += t_delta_z;
            vz += step_z;
            face = if step_z > 0 { Face::North } else { Face::South };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_bob_toggle_and_curve() {
        let mut p = Player::new(0, 65, 0);
        assert!(p.bob_view);
        let is_solid = |_x: i32, y: i32, _z: i32| y <= 64;
        for _ in 0..30 {
            p.tick(
                0.05,
                MoveInput {
                    forward: true,
                    ..Default::default()
                },
                is_solid,
            );
        }
        assert!(p.on_ground);
        assert!(p.stride_distance > 0.05, "stride should ramp up while walking on ground");
        let (tx, ty, roll, pitch) = p.view_bob_offsets();
        assert!(tx.abs() > 0.0 || ty.abs() > 0.0 || roll.abs() > 0.0 || pitch.abs() > 0.0);

        p.toggle_bob_view();
        assert!(!p.bob_view);
        assert_eq!(p.view_bob_offsets(), (0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn test_hand_swing_lifecycle() {
        let mut p = Player::new(0, 65, 0);
        let is_solid = |_x: i32, y: i32, _z: i32| y <= 64;
        p.trigger_hand_swing();
        assert!(p.hand_swinging);
        assert_eq!(p.hand_swing_progress, 0.0);

        // Advance ~0.10s (1/3 through 0.30s swing): re-trigger must be ignored per LivingEntity.java:1560.
        p.tick(0.05, MoveInput::default(), is_solid);
        p.tick(0.05, MoveInput::default(), is_solid);
        let mid = p.hand_swing_progress;
        assert!(mid > 0.25 && mid < 0.45, "unexpected mid-swing progress {mid}");
        p.trigger_hand_swing();
        assert!((p.hand_swing_progress - mid).abs() < 1e-5);

        // Advance past halfway: re-trigger should restart.
        p.tick(0.05, MoveInput::default(), is_solid);
        p.tick(0.05, MoveInput::default(), is_solid);
        assert!(p.hand_swing_progress >= 0.5);
        p.trigger_hand_swing();
        assert_eq!(p.hand_swing_progress, 0.0);

        // Complete full 0.30s swing -> clears hand_swinging.
        for _ in 0..7 {
            p.tick(0.05, MoveInput::default(), is_solid);
        }
        assert!(!p.hand_swinging);
        assert_eq!(p.hand_swing_progress, 0.0);
    }

    #[test]
    fn test_sprint_and_fly_fov_lerp() {
        let mut p = Player::new(0, 65, 0);
        let is_solid = |_x: i32, y: i32, _z: i32| y <= 64;
        assert!((p.effective_fov_deg(70.0) - 70.0).abs() < 1e-4);

        // Sprint ramps smoothly toward 1.15x (capped <= 130 deg).
        for _ in 0..10 {
            p.tick(
                0.05,
                MoveInput {
                    forward: true,
                    sprint: true,
                    ..Default::default()
                },
                is_solid,
            );
        }
        assert!(p.sprinting);
        assert!((p.fov_multiplier - FOV_MULT_SPRINT).abs() < 0.01);
        assert!((p.effective_fov_deg(70.0) - 70.0 * FOV_MULT_SPRINT).abs() < 0.8);
        assert!(p.effective_fov_deg(125.0) <= 130.0);

        // Flying adds 1.1x multiplier (1.1 * 1.15 = 1.265).
        p.toggle_flight();
        for _ in 0..10 {
            p.tick(
                0.05,
                MoveInput {
                    forward: true,
                    sprint: true,
                    ..Default::default()
                },
                is_solid,
            );
        }
        assert!((p.fov_multiplier - (FOV_MULT_FLYING * FOV_MULT_SPRINT)).abs() < 0.01);
    }

    #[test]
    fn test_hand_sway_shortest_angle_wrap() {
        let mut p = Player::new(0, 65, 0);
        let is_solid = |_x: i32, y: i32, _z: i32| y <= 64;
        p.yaw_deg = 355.0;
        p.render_yaw_deg = 355.0;
        p.look(10.0, 0.0, 1.0); // wraps across 0/360 to 5.0
        assert!((p.yaw_deg - 5.0).abs() < 1e-3);
        let (syaw, _spitch) = p.hand_sway_deg();
        assert!((syaw - 1.0).abs() < 1e-3, "expected +1.0 deg sway, got {syaw}");
        p.tick(0.05, MoveInput::default(), is_solid);
        assert!((p.render_yaw_deg - 0.0).abs() < 1e-2);
    }

    #[test]
    fn test_f5_clip_to_space_prevents_wall_clip() {
        let mut p = Player::new(0, 65, 0);
        p.yaw_deg = 0.0; // looking +Z
        p.pitch_deg = 0.0;
        p.perspective = Perspective::ThirdPersonBack;
        // Solid wall right behind player at z = -2 (block coord z == -2 spans [-2, -1]).
        let wall = |_x: i32, _y: i32, z: i32| z <= -2;
        let (cam_pos, cam_dir) = p.camera_state(wall);
        assert!(cam_dir.z > 0.99);
        assert!(cam_pos.z > -1.0, "F5 Back camera clipped into wall at z=-1: {cam_pos:?}");

        // F5 Front camera looks back (-Z), pulling away toward +Z; wall at z = 2.
        p.perspective = Perspective::ThirdPersonFront;
        let front_wall = |_x: i32, _y: i32, z: i32| z >= 2;
        let (fcam_pos, fcam_dir) = p.camera_state(front_wall);
        assert!(fcam_dir.z < -0.99);
        assert!(fcam_pos.z < 2.0, "F5 Front camera clipped into wall at z=2: {fcam_pos:?}");
    }

    #[test]
    fn test_eye_height_stand_and_sneak() {
        let mut p = Player::new(0, 65, 0);
        let stand_eh = p.eye_pos().y - p.pos.y;
        assert!((stand_eh - EYE_HEIGHT_STAND).abs() < 1e-4);
        p.sneaking = true;
        let sneak_eh = p.eye_pos().y - p.pos.y;
        assert!((sneak_eh - EYE_HEIGHT_SNEAK).abs() < 1e-4);
        // Creative flying with sneak keeps standing eye height (PlayerEntity.java:362).
        p.flying = true;
        let fly_eh = p.eye_pos().y - p.pos.y;
        assert!((fly_eh - EYE_HEIGHT_STAND).abs() < 1e-4);
    }
}
