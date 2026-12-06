//! Port of `punchy.client.boat.OarRig`: the *procedural* oar rig —
//! per-side stroke time integration and the arm matrix that reaches
//! from the shoulder to the oar lock — plus posing the boat model's
//! paddle parts from the stroke time.
//!
//! **The rig is disabled upstream**: Java's `ON` is `false` and
//! `active()` returns `false` unconditionally, so in the shipped mod
//! the paddle parts are posed by `BoatPaddles`' rest/hide logic and
//! the arms by the `RowingRig`. The tick integration and the math are
//! ported in full (the driver ticks it exactly as Java does), and
//! `active()` keeps Java's hardcoded `false`.
//!
//! Java's class is statics plus a `WeakHashMap` of paddle-part home
//! positions; here it is a struct, and the home map is keyed by a
//! caller-chosen part id (the model parts themselves are Stage 4b's
//! render-pose surface — see [`super::boats::PaddlePart`]).

use std::collections::HashMap;

use super::boat_hands::BoatHands;
use super::boats::{BoatViewFrame, PaddlePart, clamp_partial};
use super::oar_clearance::OarClearance;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};

/// Java's `ON`: the master switch for the procedural rig, false in
/// the shipped mod.
pub const ON: bool = false;

/// Java's lock offsets (`LOCK_OUT`, `LOCK_UP`, `LOCK_Z`) and reach
/// constants (`PIVOT`, `GRIP`, shoulder and gain) — kept for parity;
/// the arm math uses the per-side `LOCKS` table like Java.
pub const LOCK_OUT: f32 = 0.1375;
pub const LOCK_UP: f32 = 0.0625;
pub const LOCK_Z: f32 = 0.45;
pub const PIVOT: f32 = 1.0;
pub const GRIP: f32 = -1.0;
pub const SHOULDER_X: f32 = 0.8;
pub const SHOULDER_Y: f32 = -0.35;
pub const SHOULDER_Z: f32 = 0.05;
pub const SIDE_GAIN: f32 = 2.5;
/// Java's `FORWARD` / `BACK` stroke rates and `RAMP`.
pub const FORWARD: f32 = std::f32::consts::PI / 8.0;
pub const BACK: f32 = std::f32::consts::PI / 16.0;
pub const RAMP: f32 = 0.1308997;

const STRETCH_MOST: f32 = 1.4;
const FAR: f32 = 0.625;
const OUT_MARGIN: f32 = 0.04;
const NEAR: f32 = 0.05;
const ROLL: f32 = std::f32::consts::PI / 16.0;
const TURN_TIME: f64 = std::f64::consts::TAU;

fn clamp(v: f32, least: f32, most: f32) -> f32 {
    v.clamp(least, most)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * clamp(t, 0.0, 1.0)
}

#[derive(Default)]
pub struct OarRig {
    time: [f32; 2],
    before: [f32; 2],
    pace: [f32; 2],
    locks: [[f32; 3]; 2],
    home: HashMap<u64, [f32; 3]>,
}

impl OarRig {
    pub fn new() -> Self {
        Self {
            locks: [[0.7, 0.75, 0.45], [0.7, 0.75, 0.45]],
            ..Self::default()
        }
    }

    /// Java's `active()`: hardcoded false upstream (see the module
    /// note).
    pub fn active(&self) -> bool {
        false
    }

    /// Java's `tick(wayLeft, wayRight)`: advance each side's stroke
    /// time, gated on the side holding its oar.
    pub fn tick(&mut self, way_left: i32, way_right: i32, hands: &BoatHands) {
        self.step(0, if hands.holds(0) { way_left } else { 0 });
        self.step(1, if hands.holds(1) { way_right } else { 0 });
    }

    pub fn reset(&mut self) {
        self.time = [0.0, 0.0];
        self.before = [0.0, 0.0];
        self.pace = [0.0, 0.0];
    }

    fn step(&mut self, side: usize, way: i32) {
        let mut time = self.time[side];
        let mut pace = self.pace[side];
        self.before[side] = time;
        if way != 0 {
            let target = if way > 0 { FORWARD } else { -BACK };
            pace += clamp(target - pace, -RAMP, RAMP);
            time += pace;
        } else {
            let sign = if pace < 0.0 { -1.0 } else { 1.0 };
            let rest = Self::to_rest(time, sign);
            if rest <= 1.0e-4 {
                pace = 0.0;
            } else {
                let cap = if sign > 0.0 { FORWARD } else { BACK };
                let goal = sign * cap.min((std::f32::consts::PI / 12.0 * rest).sqrt());
                pace += clamp(goal - pace, -RAMP, RAMP);
                if pace * sign < RAMP * 0.25 {
                    pace = sign * RAMP * 0.25;
                }
                let step = pace.abs().min(rest);
                time += sign * step;
                if step >= rest {
                    time = (time / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                    pace = 0.0;
                }
            }
        }
        if time.abs() > 1000.0 {
            let whole = std::f32::consts::TAU * (time / std::f32::consts::TAU).floor();
            time -= whole;
            self.before[side] -= whole;
        }
        self.time[side] = time;
        self.pace[side] = pace;
    }

    /// Java's `toRest(time, way)`: distance in phase to the nearest
    /// whole stroke in the given direction.
    fn to_rest(time: f32, way: f32) -> f32 {
        let cycles = time as f64 / TURN_TIME;
        if ((cycles.round() * TURN_TIME) - time as f64).abs() < 0.001 {
            return 0.0;
        }
        let whole = if way > 0.0 {
            cycles.ceil()
        } else {
            cycles.floor()
        };
        (whole * TURN_TIME - time as f64).abs() as f32
    }

    /// Java's `time(side, partial)`: the interpolated stroke time.
    pub fn time_at(&self, side: usize, partial: f32) -> f32 {
        let f = clamp_partial(partial);
        self.before[side] + (self.time[side] - self.before[side]) * f
    }

    /// Java's `angles(time, side, out)`: the paddle part rotations
    /// `[xRot, yRot]` for a stroke time.
    pub fn angles(time: f32, side: usize) -> [f32; 2] {
        let f = (-time).sin() * 0.5 + 0.5;
        let f1 = (-time + 1.0).sin() * 0.5 + 0.5;
        let x = lerp(-std::f32::consts::PI / 3.0, -std::f32::consts::PI / 12.0, f);
        let sweep = lerp(-std::f32::consts::PI / 4.0, std::f32::consts::PI / 4.0, f1);
        let y = if side == 1 {
            std::f32::consts::PI - sweep
        } else {
            sweep
        };
        [x, y]
    }

    /// Java's `pose(paddle, side)`: write the stroke pose into a
    /// paddle part, remembering its home position the first time.
    /// `part_id` keys the home map (Java keyed by part identity).
    pub fn pose(&mut self, part_id: u64, paddle: &mut PaddlePart, side: usize, partial: f32) {
        let home = *self
            .home
            .entry(part_id)
            .or_insert([paddle.x, paddle.y, paddle.z]);
        let lock = &mut self.locks[side];
        lock[0] = home[2].abs() / 16.0 + LOCK_OUT;
        lock[1] = 0.375 - home[1] / 16.0 + LOCK_UP;
        lock[2] = LOCK_Z;
        let lock = self.locks[side];
        let angles = Self::angles(self.time_at(side, partial), side);
        paddle.x_rot = angles[0];
        paddle.y_rot = angles[1];
        paddle.z_rot = ROLL;
        let turn = Mat4::from_trs(
            Vec3::ZERO,
            Quat::rotation_zyx(ROLL, angles[1], angles[0]),
            Vec3::ONE,
        );
        let point = turn.transform_position(Vec3::new(0.0, 1.0, 1.0));
        let sign = if side == 1 { 1.0 } else { -1.0 };
        paddle.x = lock[2] * 16.0 - point.x;
        paddle.y = (0.375 - lock[1]) * 16.0 - point.y;
        paddle.z = -sign * lock[0] * 16.0 - point.z;
    }

    /// Java's `home(paddle)`: restore a part's remembered home
    /// position (no-op when never posed).
    pub fn home(&self, part_id: u64, paddle: &mut PaddlePart) {
        if let Some(home) = self.home.get(&part_id) {
            paddle.x = home[0];
            paddle.y = home[1];
            paddle.z = home[2];
        }
    }

    /// Java's `arm(side, out)`: the arm matrix reaching from the
    /// shoulder to the side's oar lock, in view space. Needs the
    /// clearance frame begun for this frame (Java called
    /// `OarClearance.beginFrame()` itself) and the window aspect —
    /// both arrive via the [`BoatViewFrame`]. Dead in practice
    /// (`active()` is false), ported for parity.
    pub fn arm(
        &self,
        side: usize,
        clearance: &mut OarClearance,
        frame: &BoatViewFrame,
        out: &mut Mat4,
    ) -> bool {
        if !clearance.begin_frame(frame) {
            return false;
        }
        let angles = Self::angles(self.time_at(side, frame.partial), side);
        let sign = if side == 1 { 1.0 } else { -1.0 };
        let lock = self.locks[side];
        let turn = Mat4::from_trs(
            Vec3::ZERO,
            Quat::rotation_zyx(ROLL, angles[1], angles[0]),
            Vec3::ONE,
        );
        let hand_local = turn.transform_position(Vec3::new(0.0, 0.0, -0.125));
        // Java: HAND = (-f3, 0.375 - f2, f1) where f1 = lock.z +
        // off.x, f2 = 0.375 - lock.y + off.y, f3 = -sign*lock.x +
        // off.z — unfolded:
        let hand = Vec3::new(
            sign * lock[0] - hand_local.z,
            lock[1] - hand_local.y,
            lock[2] + hand_local.x,
        );
        let lock_point = Vec3::new(sign * lock[0], lock[1], lock[2]);
        let hand_view = clearance.boat_to_view(hand);
        let lock_view = clearance.boat_to_view(lock_point);
        let aspect = frame.aspect;
        let hand_tan = 35.0f32.to_radians().tan();
        let slope = if hand_view.z < -0.001 {
            hand_view.x / (-hand_view.z * hand_tan * aspect)
        } else {
            sign
        };
        let body = Vec3::new(
            SHOULDER_X * clamp(SIDE_GAIN * slope, -1.0, 1.0),
            SHOULDER_Y,
            SHOULDER_Z,
        );
        let mut up = body.sub(hand_view);
        if up.length_squared() < 1.0e-8 {
            return false;
        }
        up = up.normalize();
        let stretch = Self::stretch(&hand_view, up, aspect);
        let lock_distance = lock_view.sub(hand_view).length().max(1.0e-6);
        let mut across = lock_view.sub(hand_view);
        across = across.sub(up.scale(across.dot(up)));
        let ratio = across.length() / lock_distance;
        let sin10 = 10.0f32.to_radians().sin();
        let sin25 = 25.0f32.to_radians().sin();
        if ratio < sin25 {
            let mut point = Vec3::new(sign * (lock[0] + 1.0), lock[1], lock[2]);
            point = clearance.boat_to_view(point);
            point = point.sub(lock_view);
            point = point.sub(up.scale(point.dot(up)));
            let blend = clamp((ratio - sin10) / (sin25 - sin10), 0.0, 1.0);
            if across.length_squared() > 1.0e-12 {
                across = across.normalize().scale(blend);
            }
            if point.length_squared() > 1.0e-12 {
                across = across.add(point.normalize().scale(1.0 - blend));
            }
        }
        if across.length_squared() < 1.0e-8 {
            return false;
        }
        across = across.normalize().scale(-sign);
        let out_axis = across.cross(up);
        // JOML `Matrix4f.set(...)` takes row-major arguments; the
        // columns below are that matrix's columns.
        let mut matrix = Mat4::from_columns(
            Vec3::new(across.x, up.x * stretch, out_axis.x),
            Vec3::new(across.y, up.y * stretch, out_axis.y),
            Vec3::new(across.z, up.z * stretch, out_axis.z),
            hand_view,
        );
        matrix = matrix.translate_local(Vec3::new(0.0, 0.56, 0.0));
        let t = matrix.get_translation();
        if t.is_finite() {
            *out = matrix;
            true
        } else {
            false
        }
    }

    /// Java's `stretch(aspect)`: bisect the forearm stretch that keeps
    /// the oar end in view.
    fn stretch(hand: &Vec3, up: Vec3, aspect: f32) -> f32 {
        if !Self::end_in_view(hand, up, 1.0, aspect) {
            return 1.0;
        }
        if Self::end_in_view(hand, up, STRETCH_MOST, aspect) {
            return STRETCH_MOST;
        }
        let mut low = 1.0f32;
        let mut high = STRETCH_MOST;
        for _ in 0..14 {
            let mid = (low + high) * 0.5;
            if Self::end_in_view(hand, up, mid, aspect) {
                low = mid;
            } else {
                high = mid;
            }
        }
        high
    }

    /// Java's `endInView(up, length, aspect)` over the static HAND.
    fn end_in_view(hand: &Vec3, up: Vec3, length: f32, aspect: f32) -> bool {
        let hand_tan = 35.0f32.to_radians().tan();
        let end = Vec3::new(
            hand.x + up.x * FAR * length,
            hand.y + up.y * FAR * length,
            hand.z + up.z * FAR * length,
        );
        if end.z > -NEAR {
            return false;
        }
        let depth = -end.z;
        end.y.abs() < depth * hand_tan + OUT_MARGIN
            && end.x.abs() < depth * hand_tan * aspect + OUT_MARGIN
    }
}
