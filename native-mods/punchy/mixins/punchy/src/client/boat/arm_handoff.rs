//! Port of `punchy.client.boat.ArmHandoff`: the transitions between
//! an arm's own pose and its oar pose — timed eases from the last
//! rendered arm matrix, and "dips" (the arm drops below the gunwale
//! and comes back up on the other side of the swap).
//!
//! Java installs `pose` as the `BuiltInArmPose` callback (the API's
//! built-in arm pose hook — Stage 7) and ticks the transition clocks
//! from `BoatDriver.tick`. Here the state machine (`begin`, `dip`,
//! `tick`, `dipping`, `swapped`, `near_oar`, `dip_offset`) is the
//! struct the driver owns, and [`ArmHandoff::pose`] is the same
//! callback as a pure function: the caller supplies the arm's base
//! matrix and the oar pose for this frame (from `OarRig::arm` or
//! `RowingRig::turn_with_pitch`, which need view data) and gets the
//! blended matrix plus the pose weight Java's callback returns. The
//! installation into the arm-pose chain is the Stage 4b/7 boundary.

use super::boat_hands::BoatHands;
use crate::client::animation::animation_pose_matrices;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

/// Transition lengths in ticks (`TO_OAR` / `FROM_OAR`) and the dip
/// segment lengths (`DIP_DOWN` / `DIP_UP`) and depth (`DIP`).
pub const TO_OAR: f32 = 6.0;
pub const FROM_OAR: f32 = 2.0;
pub const DIP_DOWN: f32 = 3.0;
pub const DIP_UP: f32 = 4.0;
pub const DIP: f32 = 0.85;

const NEAR: f32 = 0.25;
const STALE: f32 = 10.0;

const NONE: i32 = 0;
const EASE: i32 = 1;
const DIP_TO: i32 = 2;
const DIP_FROM: i32 = 3;

/// The fist offset below the arm origin (Java's literal in `pose` /
/// `nearOar`).
const FIST_DROP: f32 = -0.56;

#[derive(Clone, Debug)]
pub struct ArmHandoff {
    last: [Mat4; 2],
    start: [Mat4; 2],
    last_at: [f32; 2],
    start_at: [f32; 2],
    length: [f32; 2],
    kind: [i32; 2],
    offset: [f32; 2],
    oar_fist: [Vec3; 2],
    oar_known: [bool; 2],
    ticks: i64,
}

impl Default for ArmHandoff {
    fn default() -> Self {
        Self {
            last: [Mat4::IDENTITY, Mat4::IDENTITY],
            start: [Mat4::IDENTITY, Mat4::IDENTITY],
            last_at: [-1.0e9, -1.0e9],
            start_at: [0.0, 0.0],
            length: [0.0, 0.0],
            kind: [NONE, NONE],
            offset: [0.0, 0.0],
            oar_fist: [Vec3::ZERO, Vec3::ZERO],
            oar_known: [false, false],
            ticks: 0,
        }
    }
}

impl ArmHandoff {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `tick()`: age the transitions (called once per driver
    /// tick, before the driver's own work).
    pub fn tick(&mut self) {
        self.ticks += 1;
        for i in 0..2 {
            if self.kind[i] != NONE && self.ticks as f32 - self.start_at[i] >= self.length[i] {
                self.kind[i] = NONE;
            }
        }
    }

    /// Java's `reset()` (on leaving the boat): forget the oar fist
    /// positions. (Java does not clear in-flight transitions here —
    /// `leave` starts new ones.)
    pub fn reset(&mut self) {
        self.oar_known = [false, false];
    }

    /// Java's `begin(side, length)`: start an ease from the last
    /// rendered arm matrix — unless that matrix is stale, in which
    /// case there is nothing to ease from and no transition starts.
    pub fn begin(&mut self, side: usize, length: f32) {
        if self.ticks as f32 - self.last_at[side] > STALE {
            self.kind[side] = NONE;
        } else {
            self.start[side] = self.last[side];
            self.start_at[side] = self.ticks as f32;
            self.length[side] = length;
            self.kind[side] = EASE;
        }
    }

    /// Java's `dip(side, toOar)`: start a dip transition (down 3
    /// ticks, up 4). A stale last matrix starts the dip already past
    /// its down segment.
    pub fn dip(&mut self, side: usize, to_oar: bool) {
        let now = self.ticks as f32;
        let fresh = now - self.last_at[side] <= STALE;
        self.start_at[side] = if fresh { now } else { now - DIP_DOWN };
        self.length[side] = DIP_DOWN + DIP_UP;
        self.kind[side] = if to_oar { DIP_TO } else { DIP_FROM };
    }

    pub fn dipping(&self, side: usize) -> bool {
        self.kind[side] == DIP_TO || self.kind[side] == DIP_FROM
    }

    pub fn dipping_to_oar(&self, side: usize) -> bool {
        self.kind[side] == DIP_TO
    }

    /// Java's `swapped(side)`: a dip past its down segment — the arm
    /// has crossed to the other pose.
    pub fn swapped(&self, side: usize) -> bool {
        self.dipping(side) && self.ticks as f32 - self.start_at[side] >= DIP_DOWN
    }

    /// Java's `nearOar(side)`: the last rendered fist is within
    /// `NEAR` of the remembered oar fist (so an ease, not a dip, can
    /// bridge the gap).
    pub fn near_oar(&self, side: usize) -> bool {
        if self.oar_known[side] && !(self.ticks as f32 - self.last_at[side] > STALE) {
            let fist = self.last[side].transform_position(Vec3::new(0.0, FIST_DROP, 0.0));
            fist.sub(self.oar_fist[side]).length_squared() <= NEAR * NEAR
        } else {
            false
        }
    }

    /// Java's `dipOffset(side)`: the current dip depth for the side
    /// (written by `pose`).
    pub fn dip_offset(&self, side: usize) -> f32 {
        self.offset[side]
    }

    /// Java's `pose(player, leftArm, partialTick, out)` — the
    /// built-in arm pose callback. `out` starts as the arm's base
    /// matrix for this frame; when the side holds its oar, the caller
    /// first writes the oar pose into it and passes `oar_pose = true`
    /// (Java called `OarRig.arm` / `RowingRig.turnWithPitch` inline —
    /// both need view data the caller has). Returns the pose weight
    /// (1.0 when this callback posed the arm, else 0.0), and updates
    /// the last-rendered matrix / oar fist memory exactly as Java did.
    pub fn pose(
        &mut self,
        side: usize,
        partial_tick: f32,
        out: &mut Mat4,
        holds: bool,
        oar_pose: bool,
    ) -> f32 {
        let now = self.ticks as f32 + partial_tick.clamp(0.0, 1.0);
        self.offset[side] = 0.0;
        let mut weight = 0.0;
        if holds && oar_pose {
            weight = 1.0;
        }
        let kind = self.kind[side];
        if kind != NONE {
            let elapsed = now - self.start_at[side];
            if !(elapsed >= 0.0) || elapsed >= self.length[side] {
                self.kind[side] = NONE;
            } else if kind == EASE {
                let t = elapsed / self.length[side];
                *out = animation_pose_matrices::blend(self.start[side], *out, ease_out(t));
                weight = 1.0;
            } else if elapsed < DIP_DOWN {
                let t = elapsed / DIP_DOWN;
                self.offset[side] = DIP * t * t;
                *out = out.translate_local(Vec3::new(0.0, -self.offset[side], 0.0));
                weight = 1.0;
            } else {
                let t = (elapsed - DIP_DOWN) / DIP_UP;
                self.offset[side] = DIP * (1.0 - ease_out(t));
                *out = out.translate_local(Vec3::new(0.0, -self.offset[side], 0.0));
                weight = 1.0;
            }
        }
        if self.kind[side] == NONE && holds {
            self.oar_fist[side] = out.transform_position(Vec3::new(0.0, FIST_DROP, 0.0));
            self.oar_known[side] = true;
        }
        self.last[side] = *out;
        self.last_at[side] = now;
        weight
    }

    /// The driver's view of `pose`'s inputs: Java checked
    /// `BoatHands.holds(side) && BoatPaddles.inHands()` before trying
    /// the oar pose.
    pub fn wants_oar_pose(hands: &BoatHands, in_hands: bool, side: usize) -> bool {
        hands.holds(side) && in_hands
    }
}

fn ease_out(u: f32) -> f32 {
    let f = 1.0 - u.clamp(0.0, 1.0);
    1.0 - f * f * f
}
