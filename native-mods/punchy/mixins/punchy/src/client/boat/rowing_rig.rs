//! Port of `punchy.client.boat.RowingRig`: the rowing motion model —
//! per-side drive and amplitude springs, the shared stroke phase
//! (locked to the boat's own paddle phase), the back-rowing spring,
//! the two-oars twist, and the render-time helpers built on them
//! (stroke/rest clip times, the in-hand oar placement from clip
//! extras, and the pitch/head-turn arm corrections).
//!
//! Java's class is all statics; here it is a struct the `BoatDriver`
//! owns. The tick-time half (`steer`, `arms`) is driven by the driver
//! from the snapshot. The render-time half takes the frame partial —
//! and, for the view-dependent turns, a [`BoatViewFrame`] — as
//! parameters, where Java read `ArmPoses.framePartial()` and
//! `Minecraft` at draw time.

use std::rc::Rc;

use super::boats::{BoatViewFrame, clamp_partial};
use super::oar_grip::OarSetup;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};

/// Strokes per phase cycle, forward (`RowingRig.STROKES`).
pub const STROKES: f32 = 1.25;
/// Back-rowing strokes (`BACK_STROKES`) and effort scale (`BACK_EFFORT`).
pub const BACK_STROKES: f32 = 0.55;
pub const BACK_EFFORT: f32 = 0.35;

const PACE_IN: f32 = 0.06;
const PACE_OUT: f32 = 0.3;
const AMP_IN: f32 = 13.0;
const AMP_OUT: f32 = 8.0;
const LOCK: f32 = 0.1;
const SNAP: f32 = 0.03;
const RISE: f32 = 0.08;
const FALL: f32 = 0.26;
const TURN_OVER: f32 = 0.12;
const TICK: f32 = 0.05;
const TWIST_RATE: f32 = 10.0;
const PITCH_TURN: f32 = 1.88;
const PITCH_PIVOT: [f32; 3] = [0.0, -0.188, -0.01];
const PITCH_KNEE: f32 = 24.0;
const PITCH_MOST: f32 = 36.0;

/// Java's `spring(value, speed, target, rate)` helper (it wrote two
/// statics; here it returns `(value, speed)`).
fn spring(value: f32, speed: f32, target: f32, rate: f32) -> (f32, f32) {
    let f = value - target;
    let f1 = speed + rate * f;
    let f2 = (-rate * TICK).exp();
    (
        target + (f + f1 * TICK) * f2,
        (speed - rate * f1 * TICK) * f2,
    )
}

/// Java's `follow(now, target, constant)`: exponential approach with a
/// snap threshold.
fn follow(now: f32, target: f32, constant: f32) -> f32 {
    let f = now + (target - now) * (1.0 - (-TICK / constant).exp());
    if (f - target).abs() < 1.0e-4 {
        target
    } else {
        f
    }
}

fn lerp(t: f32, from: f32, to: f32) -> f32 {
    from + (to - from) * t
}

#[derive(Default)]
pub struct RowingRig {
    way: [i32; 2],
    drive: [f32; 2],
    amp: [f32; 2],
    amp_speed: [f32; 2],
    prev_amp: [f32; 2],
    phase: f64,
    prev_phase: f64,
    pace: f32,
    back: f32,
    back_speed: f32,
    prev_back: f32,
    active: bool,
    carrier: Option<Rc<AnimationClip>>,
    forward: Option<Rc<AnimationClip>>,
    backward: Option<Rc<AnimationClip>>,
    rest: Option<Rc<AnimationClip>>,
    left_alone: Option<Rc<AnimationClip>>,
    right_alone: Option<Rc<AnimationClip>>,
    twist: f32,
    twist_speed: f32,
    prev_twist: f32,
}

impl RowingRig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `reset()` (called when the driver leaves the boat). Note
    /// Java's reset does not clear the clip set or the phase — only
    /// `clips(...)` and `steer` move those.
    pub fn reset(&mut self) {
        self.active = false;
        self.carrier = None;
        for i in 0..2 {
            self.way[i] = 0;
            self.drive[i] = 0.0;
            self.amp[i] = 0.0;
            self.amp_speed[i] = 0.0;
            self.prev_amp[i] = 0.0;
        }
        self.pace = 0.0;
        self.back = 0.0;
        self.back_speed = 0.0;
        self.prev_back = 0.0;
        self.twist = 0.0;
        self.twist_speed = 0.0;
        self.prev_twist = 0.0;
    }

    /// Java's `steer(wayLeft, wayRight, paddleLeft, paddleRight)`: one
    /// tick of phase/pace/drive integration. The paddle arguments are
    /// the boat's rowing phase per side (`rowingTime / 2π`), or NaN
    /// when that side is not paddling.
    pub fn steer(&mut self, way_left: i32, way_right: i32, paddle_left: f32, paddle_right: f32) {
        self.prev_phase = self.phase;
        self.prev_back = self.back;
        self.way = [way_left, way_right];
        self.drive_side(0, way_left);
        self.drive_side(1, way_right);
        let forward = way_left > 0 || way_right > 0;
        let backward = !forward && (way_left < 0 || way_right < 0);
        let target = if forward {
            STROKES
        } else if backward {
            -BACK_STROKES
        } else {
            0.0
        };
        let quicken = self.pace * target >= 0.0 && target.abs() > self.pace.abs();
        self.pace = follow(self.pace, target, if quicken { PACE_IN } else { PACE_OUT });
        self.phase += self.pace as f64 * TICK as f64;
        if forward {
            self.lock(paddle_left, paddle_right);
        }
        if self.phase.abs() > 1_000_000.0 {
            let whole = self.phase.floor();
            self.phase -= whole;
            self.prev_phase -= whole;
        }
        if !forward && !backward {
            self.back_speed = 0.0;
        } else {
            let (value, speed) = spring(
                self.back,
                self.back_speed,
                if backward { 1.0 } else { 0.0 },
                TWIST_RATE,
            );
            self.back = value.clamp(0.0, 1.0);
            self.back_speed = speed;
        }
    }

    /// Java's `lock(paddleLeft, paddleRight)`: pull the phase toward
    /// the boat's own paddle phase — a hard snap while the arms are
    /// still, a capped drift while they row.
    fn lock(&mut self, paddle_left: f32, paddle_right: f32) {
        let f = if paddle_left.is_nan() {
            paddle_right
        } else if paddle_right.is_nan() {
            paddle_left
        } else {
            paddle_left.max(paddle_right)
        };
        if !f.is_nan() {
            let mut d = f as f64 - self.phase;
            d -= (d + 0.5).floor();
            if self.amp[0].max(self.amp[1]) < SNAP {
                self.phase += d;
                self.prev_phase += d;
            } else {
                let cap = 0.01875f64;
                self.phase += (d * LOCK as f64).clamp(-cap, cap);
            }
        }
    }

    /// Java's `arms(holdsLeft, holdsRight)`: one tick of amplitude and
    /// twist integration for the arms' grip on the oars.
    pub fn arms(&mut self, holds_left: bool, holds_right: bool) {
        self.prev_amp = self.amp;
        let reach_left = Self::reach(self.way[0]);
        let reach_right = Self::reach(self.way[1]);
        let single = holds_left != holds_right;
        let most = reach_left.max(reach_right);
        self.amplitude(
            0,
            if holds_left {
                if single { most } else { reach_left }
            } else {
                0.0
            },
        );
        self.amplitude(
            1,
            if holds_right {
                if single { most } else { reach_right }
            } else {
                0.0
            },
        );
        self.prev_twist = self.twist;
        let target =
            if holds_left && holds_right && self.left_alone.is_some() && self.right_alone.is_some()
            {
                1.0
            } else {
                0.0
            };
        let (value, speed) = spring(self.twist, self.twist_speed, target, TWIST_RATE);
        self.twist = value.clamp(0.0, 1.0);
        self.twist_speed = if self.twist <= 0.0 || self.twist >= 1.0 {
            0.0
        } else {
            speed
        };
    }

    /// Java's `clips(...)`: publish the rowing clip set; the rig is
    /// active while a carrier clip is set.
    pub fn clips(
        &mut self,
        carrier: Option<Rc<AnimationClip>>,
        forward: Option<Rc<AnimationClip>>,
        backward: Option<Rc<AnimationClip>>,
        rest: Option<Rc<AnimationClip>>,
        left_alone: Option<Rc<AnimationClip>>,
        right_alone: Option<Rc<AnimationClip>>,
    ) {
        self.active = carrier.is_some();
        self.carrier = carrier;
        self.forward = forward;
        self.backward = backward;
        self.rest = rest;
        self.left_alone = left_alone;
        self.right_alone = right_alone;
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn carrier(&self) -> Option<&Rc<AnimationClip>> {
        self.carrier.as_ref()
    }

    pub fn forward(&self) -> Option<&Rc<AnimationClip>> {
        self.forward.as_ref()
    }

    pub fn backward(&self) -> Option<&Rc<AnimationClip>> {
        self.backward.as_ref()
    }

    pub fn rest(&self) -> Option<&Rc<AnimationClip>> {
        self.rest.as_ref()
    }

    pub fn left_alone(&self) -> Option<&Rc<AnimationClip>> {
        self.left_alone.as_ref()
    }

    pub fn right_alone(&self) -> Option<&Rc<AnimationClip>> {
        self.right_alone.as_ref()
    }

    /// Java's `drive(side)`: the side's signed drive (stroke effort).
    pub fn drive(&self, side: usize) -> f32 {
        self.drive[side]
    }

    /// Java's `effort()`: the larger absolute drive.
    pub fn effort(&self) -> f32 {
        self.drive[0].abs().max(self.drive[1].abs())
    }

    fn reach(way: i32) -> f32 {
        if way > 0 {
            1.0
        } else if way < 0 {
            BACK_EFFORT
        } else {
            0.0
        }
    }

    fn drive_side(&mut self, side: usize, way: i32) {
        let now = self.drive[side];
        let target = if way > 0 {
            1.0
        } else if way < 0 {
            -BACK_EFFORT
        } else {
            0.0
        };
        let constant = if now * target < 0.0 {
            TURN_OVER
        } else if target.abs() > now.abs() {
            RISE
        } else {
            FALL
        };
        self.drive[side] = follow(now, target, constant);
    }

    fn amplitude(&mut self, side: usize, target: f32) {
        let rate = if target > self.amp[side] {
            AMP_IN
        } else {
            AMP_OUT
        };
        let (mut value, mut speed) = spring(self.amp[side], self.amp_speed[side], target, rate);
        if value <= 0.0 || value >= 1.0 {
            value = value.clamp(0.0, 1.0);
            speed = 0.0;
        }
        if (value - target).abs() < 1.0e-4 && speed.abs() < 0.001 {
            value = target;
            speed = 0.0;
        }
        self.amp[side] = value;
        self.amp_speed[side] = speed;
    }

    /// Java's `carries(handler, clip)`: the clip is the rig's carrier
    /// and the handler is the swim handler (the caller passes that —
    /// Java compared against the `SWIM_HANDLER` static).
    pub fn carries(&self, on_swim_handler: bool, clip: Option<&Rc<AnimationClip>>) -> bool {
        self.active
            && on_swim_handler
            && match (clip, &self.carrier) {
                (Some(clip), Some(carrier)) => Rc::ptr_eq(clip, carrier),
                _ => false,
            }
    }

    /// Java's `side(bone)`: which side a bone belongs to (-1 = neither).
    pub fn side_of_bone(bone: &str) -> i32 {
        if bone.ends_with("_left") || bone.starts_with("left") {
            0
        } else if bone.ends_with("_right") || bone.starts_with("right") {
            1
        } else {
            -1
        }
    }

    /// Java's `amplitude(side)`: the interpolated grip amplitude;
    /// `side < 0` takes the larger side.
    pub fn amplitude_at(&self, side: i32, partial: f32) -> f32 {
        let f = clamp_partial(partial);
        if side < 0 {
            lerp(f, self.prev_amp[0], self.amp[0]).max(lerp(f, self.prev_amp[1], self.amp[1]))
        } else {
            lerp(f, self.prev_amp[side as usize], self.amp[side as usize])
        }
    }

    pub fn left_amplitude(&self, partial: f32) -> f32 {
        self.amplitude_at(0, partial)
    }

    pub fn right_amplitude(&self, partial: f32) -> f32 {
        self.amplitude_at(1, partial)
    }

    /// Java's `twist()`: the interpolated two-oars twist.
    pub fn twist_at(&self, partial: f32) -> f32 {
        lerp(clamp_partial(partial), self.prev_twist, self.twist)
    }

    /// Java's `backness()`: the interpolated back-rowing amount.
    pub fn backness(&self, partial: f32) -> f32 {
        lerp(clamp_partial(partial), self.prev_back, self.back)
    }

    /// Java's `strokeTime(clip, backClip)`: the clip time the shared
    /// phase maps to (reversed for the back-stroke clip).
    pub fn stroke_time(&self, clip: Option<&AnimationClip>, back_clip: bool, partial: f32) -> f32 {
        let Some(clip) = clip else {
            return 0.0;
        };
        let f = clamp_partial(partial);
        let d = self.prev_phase + (self.phase - self.prev_phase) * f as f64;
        let mut frac = d - d.floor();
        if back_clip {
            frac = 1.0 - frac;
        }
        (frac * clip.length() as f64) as f32
    }

    /// Java's `restTime(clip, carrierTime)`: the rest clip's looping
    /// time for a carrier time.
    pub fn rest_time(clip: Option<&AnimationClip>, carrier_time: f32) -> f32 {
        let length = clip.map_or(0.0, |c| c.length());
        if length <= 0.0 {
            return 0.0;
        }
        let t = carrier_time % length;
        if t < 0.0 { t + length } else { t }
    }

    /// Java's `oarPlacement(side, oar, out)`: the in-hand oar's local
    /// placement matrix at the current phase, blending the extras'
    /// stroke keyframes by the side's grip amplitude toward the rest
    /// pose. Returns false (and leaves `out`) when the oar is not an
    /// in-hand oar.
    pub fn oar_placement(&self, side: usize, oar: &OarSetup, partial: f32, out: &mut Mat4) -> bool {
        if !oar.in_hand {
            return false;
        }
        let f_partial = clamp_partial(partial);
        let d = self.prev_phase + (self.phase - self.prev_phase) * f_partial as f64;
        let phase = (d - d.floor()) as f32;
        let at = &oar.stroke_at;
        let count = at.len();
        if count == 0 || oar.stroke.len() != count {
            return false;
        }
        let mut j = 0;
        while j < count && at[j] <= phase {
            j += 1;
        }
        let k = if j == 0 { count - 1 } else { j - 1 };
        let l = if j == count { 0 } else { j };
        let f1 = if j == 0 { at[k] - 1.0 } else { at[k] };
        let f2 = if j == count { at[l] + 1.0 } else { at[l] };
        let blend = if count > 1 && f2 - f1 > 1.0e-6 {
            ((phase - f1) / (f2 - f1)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let from = Self::pose_rotation(&oar.stroke[k]);
        let to = Self::pose_rotation(&oar.stroke[l]);
        let stroke_rot = from.slerp(to, blend);
        let stroke_pos = Vec3::new(
            oar.stroke[k][3] + (oar.stroke[l][3] - oar.stroke[k][3]) * blend,
            oar.stroke[k][4] + (oar.stroke[l][4] - oar.stroke[k][4]) * blend,
            oar.stroke[k][5] + (oar.stroke[l][5] - oar.stroke[k][5]) * blend,
        );
        let rest_rot = Self::pose_rotation(&oar.rest);
        let amplitude = self.amplitude_at(side as i32, f_partial);
        let rotation = rest_rot.slerp(stroke_rot, amplitude);
        let position = Vec3::new(oar.rest[3], oar.rest[4], oar.rest[5]).lerp(stroke_pos, amplitude);
        *out = Mat4::from_trs(position, rotation, Vec3::ONE);
        if side == 0 {
            *out = out
                .scale_local(Vec3::new(-1.0, 1.0, 1.0))
                .mul(Mat4::scaling(Vec3::new(-1.0, 1.0, 1.0)));
        }
        true
    }

    /// Java's `rotation(p, q)`: a pose row `[rx, ry, rz, ...]` in
    /// degrees to a ZYX quaternion.
    fn pose_rotation(p: &[f32; 6]) -> Quat {
        Quat::rotation_zyx(p[2].to_radians(), p[1].to_radians(), p[0].to_radians())
    }

    /// Java's `softPitch`: pitch past the knee is tanh-compressed
    /// toward the cap.
    fn soft_pitch(pitch: f32) -> f32 {
        let f = pitch.abs();
        if f <= PITCH_KNEE {
            return pitch;
        }
        let cap = PITCH_MOST - PITCH_KNEE;
        (PITCH_KNEE + cap * ((f - PITCH_KNEE) / cap).tanh()).copysign(pitch)
    }

    /// Java's `turnWithPitch(arm, partialTick)`: pitch the arm matrix
    /// with the view pitch (about the shoulder pivot) and yaw it into
    /// the head's view. Java read the view rotation from `Minecraft`;
    /// here it comes from the [`BoatViewFrame`].
    pub fn turn_with_pitch(&self, arm: &mut Mat4, frame: &BoatViewFrame) -> bool {
        let pitch = PITCH_TURN * Self::soft_pitch(frame.view_x_rot);
        let mut changed = false;
        if pitch.abs() >= 0.001 {
            let pivot = Vec3::new(PITCH_PIVOT[0], PITCH_PIVOT[1], PITCH_PIVOT[2]);
            *arm = arm
                .translate_local(pivot.scale(-1.0))
                .rotate_local_x(pitch.to_radians())
                .translate_local(pivot);
            changed = true;
        }
        self.to_head_view_mat(arm, frame) || changed
    }

    /// Java's `toHeadView(Matrix4f, partial)`: rotate the matrix from
    /// the boat's heading into the head's heading, about the view
    /// pitch axis.
    pub fn to_head_view_mat(&self, m: &mut Mat4, frame: &BoatViewFrame) -> bool {
        let off = frame.head_off_boat();
        if off.abs() < 0.001 {
            return false;
        }
        let pitch = frame.view_x_rot.to_radians();
        *m = m
            .rotate_local_x(-pitch)
            .rotate_local_y(off.to_radians())
            .rotate_local_x(pitch);
        true
    }

    /// Java's `toHeadView(Vector3f, partial)`: the same heading change
    /// applied to a point/direction.
    pub fn to_head_view_vec(&self, p: Vec3, frame: &BoatViewFrame) -> Vec3 {
        let off = frame.head_off_boat();
        if off.abs() < 0.001 {
            return p;
        }
        let pitch = frame.view_x_rot.to_radians();
        p.rotate_x(-pitch)
            .rotate_y(off.to_radians())
            .rotate_x(pitch)
    }
}
