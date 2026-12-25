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
            hotbar: [BlockId::Air; 9], // Survival Easy starts with an empty hotbar!
            selected_slot: 0,
        }
    }

    pub fn cycle_perspective(&mut self) {
        self.perspective = self.perspective.next();
    }

    /// Exact Vanilla 1.16.1 `Camera.java:34-55` position & look direction with `clipToSpace(4.0)`.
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
                let steps = 24;
                for i in 1..=steps {
                    let t = (i as f32 / steps as f32) * max_dist;
                    let p = eye + back * t;
                    if is_solid(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32) {
                        dist = (t - 0.18).max(0.25);
                        break;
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

    pub fn proj_matrix(&self, fov_deg: f32, aspect: f32, far: f32) -> Mat4 {
        let effective_fov = if self.sprinting {
            (fov_deg + 8.0).min(130.0)
        } else {
            fov_deg
        };
        perspective_rh(effective_fov.to_radians(), aspect.max(0.25), 0.1, far.max(32.0))
    }

    /// Advance player physics with separate-axis AABB collision and smooth wall sliding.
    pub fn tick<F>(&mut self, dt: f32, input: MoveInput, is_solid: F)
    where
        F: Fn(i32, i32, i32) -> bool,
    {
        let dt = dt.clamp(0.0, 0.05);
        self.sneaking = input.sneak;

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
