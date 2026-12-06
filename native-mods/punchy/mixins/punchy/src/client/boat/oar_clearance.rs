//! Port of `punchy.client.boat.OarClearance`: keep the in-hand oar
//! from clipping through the boat — given the oar's view-space matrix,
//! bend its blade end out of the hull (past the gunwale, the hull ends
//! and the shaft samples) by rotating the oar about its grip point.
//!
//! Java computes a per-frame boat frame from `Minecraft` (eye, boat
//! position/heading/bounds, FOV) into statics; here [`OarClearance`]
//! is a struct whose frame is begun from a [`BoatViewFrame`] — the
//! same data, supplied by the caller at render time. All of the
//! clearance math (`clear`, the aim iterations, the boat↔view
//! transforms) is ported unchanged.

use super::boats::{BoatViewFrame, clamp_partial};
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};

/// Hull half-length the blade must clear (`HULL_END`).
pub const HULL_END: f32 = 1.0;
/// Where the outward push fades in (`PUSH_END` / `PUSH_FADE`).
pub const PUSH_END: f32 = 1.25;
pub const PUSH_FADE: f32 = 0.25;
/// Blade-out target (`BLADE_OUT`), soft-knee (`KNEE`), blade low
/// point (`BLADE_LOW`) and gunwale clearance (`GUNWALE_CLEAR`).
pub const BLADE_OUT: f32 = 0.95;
pub const KNEE: f32 = 0.08;
pub const BLADE_LOW: f32 = 0.1;
pub const GUNWALE_CLEAR: f32 = 0.04;

const SHAFT_SAMPLES: i32 = 10;
const EDGE: f32 = 0.06;
const HAND_FOV: f32 = 70.0;
const BLADE_X: f32 = -0.03125;
const BLADE_Z: f32 = 0.71875;
const AIM_ROUNDS: i32 = 4;

/// A 3×3 rotation, column-major — the slice of JOML's `Matrix3f` the
/// clearance frame uses (`rotationX`/`rotateY`, `transform`,
/// `transformTranspose`).
#[derive(Clone, Copy, Debug)]
struct Mat3 {
    m: [f32; 9],
}

impl Mat3 {
    fn rotation_x(angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            m: [1.0, 0.0, 0.0, 0.0, c, s, 0.0, -s, c],
        }
    }

    /// JOML `rotateY`: post-multiply by a Y rotation.
    fn rotate_y(self, angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        let rot = Self {
            m: [c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c],
        };
        self.mul(rot)
    }

    fn mul(self, other: Self) -> Self {
        let mut out = [0.0f32; 9];
        for col in 0..3 {
            for row in 0..3 {
                let mut sum = 0.0;
                for k in 0..3 {
                    sum += self.m[k * 3 + row] * other.m[col * 3 + k];
                }
                out[col * 3 + row] = sum;
            }
        }
        Self { m: out }
    }

    fn transform(&self, v: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3::new(
            m[0] * v.x + m[3] * v.y + m[6] * v.z,
            m[1] * v.x + m[4] * v.y + m[7] * v.z,
            m[2] * v.x + m[5] * v.y + m[8] * v.z,
        )
    }

    fn transform_transpose(&self, v: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3::new(
            m[0] * v.x + m[1] * v.y + m[2] * v.z,
            m[3] * v.x + m[4] * v.y + m[5] * v.z,
            m[6] * v.x + m[7] * v.y + m[8] * v.z,
        )
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Java's `above(value, least)`: a soft (log-sum-exp) maximum with the
/// `KNEE` smoothing.
fn above(value: f32, least: f32) -> f32 {
    let f = (value - least) / KNEE;
    if f > 30.0 {
        value
    } else {
        least + KNEE * f.exp().ln_1p()
    }
}

#[derive(Default)]
pub struct OarClearance {
    framed: bool,
    turn: Option<Mat3>,
    base: Vec3,
    heading: Vec3,
    sideways: Vec3,
    eye: Vec3,
    narrow: f32,
    half_width: f32,
    gunwale: f32,
}

impl OarClearance {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `frame()` / `beginFrame()`: compute the boat frame from
    /// the view data. Returns false (and clears the frame) when the
    /// FOV narrowing is unusable.
    pub fn begin_frame(&mut self, frame: &BoatViewFrame) -> bool {
        let partial = clamp_partial(frame.partial);
        let _ = partial;
        self.base = frame.base;
        self.turn = Some(
            Mat3::rotation_x(frame.view_x_rot.to_radians())
                .rotate_y((frame.view_y_rot + 180.0).to_radians()),
        );
        let yaw = frame.vehicle_y_rot.to_radians();
        self.heading = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        self.sideways = Vec3::new(-yaw.cos(), 0.0, -yaw.sin());
        let fov = frame.fov_degrees.clamp(10.0, 170.0);
        self.narrow = (HAND_FOV.to_radians() / 2.0).tan() / (fov.to_radians() / 2.0).tan();
        self.half_width = frame.bb_width / 2.0;
        self.gunwale = frame.bb_height;
        if self.narrow > 0.0 && self.narrow.is_finite() {
            let neg_base = self.base.scale(-1.0);
            self.eye = Vec3::new(
                neg_base.dot(self.sideways),
                neg_base.y,
                neg_base.dot(self.heading),
            );
            self.framed = true;
            true
        } else {
            self.framed = false;
            false
        }
    }

    /// Java's `boatToView`: boat space to view space (Java's public
    /// name for its `fromBoat`).
    pub fn boat_to_view(&self, boat: Vec3) -> Vec3 {
        self.from_boat(boat)
    }

    fn to_boat(&self, view: Vec3) -> Vec3 {
        let scaled = Vec3::new(view.x / self.narrow, view.y / self.narrow, view.z);
        let turned = self
            .turn
            .map(|turn| turn.transform_transpose(scaled))
            .unwrap_or(scaled)
            .sub(self.base);
        Vec3::new(
            turned.dot(self.sideways),
            turned.y,
            turned.dot(self.heading),
        )
    }

    fn from_boat(&self, boat: Vec3) -> Vec3 {
        let mut scratch = self.sideways.scale(boat.x).add(self.heading.scale(boat.z));
        scratch.y += boat.y;
        scratch = scratch.add(self.base);
        let turned = self
            .turn
            .map(|turn| turn.transform(scratch))
            .unwrap_or(scratch);
        Vec3::new(turned.x * self.narrow, turned.y * self.narrow, turned.z)
    }

    /// Java's `clear(grip, blade, out)`: where the blade end must move
    /// to (in boat space) to clear the hull, given the grip point.
    fn clear(&self, grip: Vec3, blade: Vec3, out: &mut Vec3) {
        let sign = if blade.x >= 0.0 { 1.0 } else { -1.0 };
        let abs_x = blade.x.abs();
        let abs_z = blade.z.abs();
        let fade = 1.0 - clamp01((abs_z - PUSH_END) / PUSH_FADE);
        let out_x = abs_x + (above(abs_x, BLADE_OUT) - abs_x) * fade;
        let mut y = above(blade.y, BLADE_LOW);
        let gunwale_top = self.gunwale + GUNWALE_CLEAR;
        let eye_x = sign * self.eye.x;
        let mut raised = y;
        if out_x > self.half_width && out_x - eye_x > 0.001 {
            let t = (self.half_width - eye_x) / (out_x - eye_x);
            let z_at = self.eye.z + (blade.z - self.eye.z) * t;
            if t > 0.001 && z_at.abs() < HULL_END {
                raised = raised.max(self.eye.y + (gunwale_top - self.eye.y) / t);
            }
        }
        let z_sign = if blade.z >= 0.0 { 1.0 } else { -1.0 };
        let eye_z = z_sign * self.eye.z;
        if abs_z > HULL_END && abs_z - eye_z > 0.001 {
            let t = (HULL_END - eye_z) / (abs_z - eye_z);
            let x_at = eye_x + (out_x - eye_x) * t;
            if t > 0.001 && x_at.abs() < self.half_width {
                raised = raised.max(self.eye.y + (gunwale_top - self.eye.y) / t);
            }
        }
        y = above(y, raised);
        let mut shaft_y = y;
        for i in 1..=SHAFT_SAMPLES {
            let t = i as f32 / SHAFT_SAMPLES as f32;
            let sample_x = (grip.x + (sign * out_x - grip.x) * t).abs();
            let sample_z = (grip.z + (blade.z - grip.z) * t).abs();
            let w = clamp01((self.half_width + EDGE - sample_x) / EDGE)
                * clamp01((HULL_END + EDGE - sample_z) / EDGE);
            let sample_y = grip.y + (y - grip.y) * t;
            if w > 0.0 && sample_y < gunwale_top {
                let needed = grip.y + (gunwale_top - grip.y) / t;
                shaft_y = shaft_y.max(y + (needed - y) * w);
            }
        }
        y = y.max(shaft_y.min(y.max(grip.y)));
        *out = Vec3::new(sign * out_x, y, blade.z);
    }

    /// Java's `apply(oar, fist, shaftY)`: rotate the oar matrix about
    /// its grip point so the blade clears the hull. False when there
    /// is no frame or nothing to correct.
    pub fn apply(&mut self, oar: &mut Mat4, fist: Vec3, shaft_y: f32) -> bool {
        if !self.framed {
            return false;
        }
        let origin = oar.transform_position(Vec3::new(0.0, shaft_y, 0.0));
        let along = oar.transform_direction(Vec3::new(0.0, 0.0, 1.0));
        let along_len2 = along.length_squared();
        if along_len2 < 1.0e-8 {
            return false;
        }
        let grip_t = fist.sub(origin).dot(along) / along_len2;
        let grip = along.scale(grip_t).add(origin);
        let blade = oar.transform_position(Vec3::new(BLADE_X, 0.0, BLADE_Z));
        let blade_len = blade.sub(grip).length();
        if blade_len < 1.0e-4 {
            return false;
        }
        let grip_boat = self.to_boat(grip);
        let mut now = blade;
        let mut moved = false;
        let mut aim = Vec3::ZERO;
        for _ in 0..AIM_ROUNDS {
            let blade_boat = self.to_boat(now);
            self.clear(grip_boat, blade_boat, &mut aim);
            if aim.sub(blade_boat).length_squared() < 1.0e-8 {
                break;
            }
            let aim_view = self.from_boat(aim);
            let to = aim_view.sub(grip);
            if to.length_squared() < 1.0e-8 {
                break;
            }
            now = to.normalize().scale(blade_len).add(grip);
            moved = true;
        }
        if !moved {
            return false;
        }
        let from = blade.sub(grip);
        let to = now.sub(grip);
        if from.length_squared() < 1.0e-8 || to.length_squared() < 1.0e-8 {
            return false;
        }
        let turn = Quat::rotation_to(from.normalize(), to.normalize());
        let swing = Mat4::translation(grip)
            .rotate_local(turn)
            .translate_local(grip.scale(-1.0));
        *oar = swing.mul(*oar);
        true
    }
}
