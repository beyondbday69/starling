//! Port of `punchy.client.replay.Gait`: the procedural locomotion
//! the viewed hands add under the clip poses — walk/sprint arm swing
//! phases, sneak and fall blends, a landing bounce spring, and the
//! root sway they compose into. Pure math over the viewed player's
//! per-tick movement deltas; `apply_root` / `apply_arm` write into a
//! matrix the caller supplies (Java mutated the pose matrix in
//! place).

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

const DT: f32 = 0.05;
const WALK_SPEED: f32 = 0.2;
const TWO_PI: f32 = std::f32::consts::TAU;

fn clamp(v: f32, min: f32, max: f32) -> f32 {
    v.clamp(min, max)
}

fn lerp(t: f32, from: f32, to: f32) -> f32 {
    from + (to - from) * t
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Java's `approach(value, target, up, down)`: rate-limited approach
/// (the rate is a per-second-ish step over `DT`).
fn approach(value: f32, target: f32, up: f32, down: f32) -> f32 {
    let step = DT / if target > value { up } else { down };
    value + clamp(target - value, -step, step)
}

#[derive(Clone, Debug, Default)]
pub struct Gait {
    walk: f32,
    sprint: f32,
    walk_speed: f32,
    sprint_speed: f32,
    walk_phase: f32,
    sprint_phase: f32,
    walk_rate: f32,
    sprint_rate: f32,
    sneak: f32,
    fall: f32,
    fall_phase: f32,
    idle_time: f32,
    bounce: f32,
    bounce_speed: f32,
    grounded: bool,
    air_ticks: i32,
    lowest_up: f32,
    root: [f32; 4],
    root_before: [f32; 4],
    swing: [[f32; 6]; 2],
    swing_before: [[f32; 6]; 2],
}

impl Gait {
    pub fn new() -> Self {
        Self {
            grounded: true,
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Java's `tick(forward, left, up, onGround, sprinting, sneaking,
    /// onFoot)`: one tick of gait integration from the viewed player's
    /// movement (forward/left are the per-tick deltas in the player's
    /// facing frame, up the vertical delta).
    pub fn tick(
        &mut self,
        forward: f32,
        left: f32,
        up: f32,
        on_ground: bool,
        sprinting: bool,
        sneaking: bool,
        on_foot: bool,
    ) {
        let speed = (forward * forward + left * left).sqrt();
        let moving = on_foot && on_ground && speed > 0.015;
        let speed_norm = clamp(speed / WALK_SPEED, 0.0, 1.0);
        self.walk = approach(
            self.walk,
            if moving && !sprinting { 1.0 } else { 0.0 },
            0.35,
            0.6,
        );
        self.sprint = approach(
            self.sprint,
            if moving && sprinting { 1.0 } else { 0.0 },
            0.07,
            0.35,
        );
        self.walk_speed = lerp(0.3, self.walk_speed, if moving { speed_norm } else { 0.0 });
        self.sprint_speed = lerp(
            0.3,
            self.sprint_speed,
            if moving && sprinting {
                clamp(speed_norm * 1.15, 0.0, 1.0)
            } else {
                0.0
            },
        );
        self.walk_rate = lerp(0.25, self.walk_rate, lerp(self.walk_speed, 5.3, 8.1));
        self.sprint_rate = lerp(0.25, self.sprint_rate, lerp(self.sprint_speed, 6.6, 9.7));
        self.walk_phase = (self.walk_phase + self.walk_rate * DT) % TWO_PI;
        self.sprint_phase = (self.sprint_phase + self.sprint_rate * DT) % TWO_PI;
        if on_foot && self.grounded && !on_ground {
            self.air_ticks = 0;
            self.lowest_up = up;
            if up > 0.08 {
                self.bounce_speed -= 2.8;
            }
        } else if on_foot
            && !self.grounded
            && on_ground
            && (self.air_ticks > 1 || self.lowest_up < -0.1)
        {
            self.bounce_speed += 2.4 * clamp(0.35 - self.lowest_up, 0.35, 1.0);
        }
        if !on_ground {
            self.air_ticks += 1;
            self.lowest_up = self.lowest_up.min(up);
        }
        self.grounded = on_ground;
        let bounce_accel = -75.0 * self.bounce - 16.0 * self.bounce_speed;
        self.bounce_speed += bounce_accel * DT;
        self.bounce += self.bounce_speed * DT;
        if self.bounce.abs() < 1.0e-4 && self.bounce_speed.abs() < 1.0e-4 {
            self.bounce = 0.0;
            self.bounce_speed = 0.0;
        }
        self.sneak = approach(
            self.sneak,
            if sneaking && on_foot { 1.0 } else { 0.0 },
            0.15,
            0.2,
        );
        let falling = on_foot && !on_ground && up < -0.4 && self.air_ticks > 4;
        self.fall = approach(self.fall, if falling { 1.0 } else { 0.0 }, 0.16, 0.2);
        self.fall_phase =
            (self.fall_phase + lerp(clamp(-up / 1.5, 0.0, 1.0), 5.4, 8.8) * DT) % TWO_PI;
        self.idle_time += DT;
        self.root_before = self.root;
        let idle_weight = 1.0 - ease(self.walk).max(ease(self.sprint));
        let strafe = if on_foot {
            -clamp(left / WALK_SPEED, -1.0, 1.0) * 1.5
        } else {
            0.0
        };
        let surge = if on_foot {
            -clamp(forward / WALK_SPEED, -1.0, 1.0) * 1.6
        } else {
            0.0
        };
        self.root[0] = lerp(0.3, self.root[0], strafe);
        self.root[1] = lerp(0.3, self.root[1], surge);
        let sway = (self.idle_time * 2.7).sin() * 0.04 * idle_weight;
        self.root[2] = -self.bounce * 0.85 - ease(self.sneak) * 0.6 + sway;
        self.root[3] = self.bounce * 0.12
            + ease(self.sneak) * 0.035
            + (self.idle_time * 1.5 + 0.5).sin() * 0.012 * idle_weight;
        for i in 0..2 {
            self.swing_before[i] = self.swing[i];
            let mut target = [0.0f32; 6];
            self.arm_target(i == 0, &mut target);
            for j in 0..6 {
                self.swing[i][j] = lerp(0.4, self.swing[i][j], target[j]);
            }
        }
    }

    /// Java's `armTarget(leftArm, out)`: the six swing components
    /// `[x, y, z, tx, ty, tz]` for one arm.
    fn arm_target(&self, left_arm: bool, out: &mut [f32; 6]) {
        let sign = if left_arm { 1.0 } else { -1.0 };
        let phase_offset = if left_arm { 0.0 } else { std::f32::consts::PI };
        let walk_weight = ease(self.walk) * self.walk_speed;
        let walk_phase = self.walk_phase + phase_offset;
        let sin1 = walk_phase.sin();
        let sin2 = (walk_phase * 2.0 + 0.35).sin();
        out[0] += (sin1 * 0.085 + sin2 * 0.019) * walk_weight * 1.22;
        out[1] += ((walk_phase + 1.1).sin() * 0.022 + 0.022) * walk_weight * sign * 1.22;
        out[2] += ((walk_phase + 0.35).cos() * 0.03 + 0.018) * walk_weight * sign * 1.22;
        out[3] += (walk_phase + 0.4).sin() * 1.3 * walk_weight * sign;
        out[5] +=
            (-sin1.abs() * 0.033 + (walk_phase * 2.0 + 0.2).cos() * 0.015 + sin1 * sin1 * 0.0385)
                * walk_weight;
        let sprint_weight = ease(self.sprint) * self.sprint_speed * 0.75;
        let sprint_phase = self.sprint_phase + phase_offset;
        let s1 = sprint_phase.sin();
        let s2 = (sprint_phase * 2.0 + 0.2).sin();
        let pump = (s1.max(0.0) * 3.24 + s2 * 0.7) * sprint_weight;
        out[0] += ((s1 * 0.162 + s2 * 0.054 - s1.abs() * 0.035) * sprint_weight
            - clamp(pump, 0.0, 1.0) * 0.28 * sprint_weight)
            * 1.28;
        out[1] += ((sprint_phase + 1.1).sin() * 0.024 + 0.045) * sprint_weight * sign * 1.28
            + sign * 0.436 * ease(self.sprint) * 0.75;
        out[2] += ((sprint_phase + 0.35).cos() * 0.045 + 0.03) * sprint_weight * sign * 1.28;
        out[4] += pump;
        out[5] += (-s1.abs() * 0.084 + (sprint_phase * 2.0 + 0.3).cos() * 0.03) * sprint_weight;
        let fall_weight = ease(self.fall);
        let fall_phase = self.fall_phase + phase_offset;
        out[0] += ((fall_phase + 0.5).sin() * 0.14 - 0.1) * fall_weight;
        out[2] += fall_phase.cos() * 0.1 * fall_weight * sign;
        out[4] += fall_phase.sin() * 1.17 * fall_weight;
        out[5] += (fall_phase.cos() * 0.68 + 0.9) * fall_weight;
    }

    /// Java's `applyRoot(rootMatrix, partialTicks)`: translate/rotate
    /// the hands' root matrix by the interpolated root sway.
    pub fn apply_root(&self, root_matrix: &mut Mat4, partial_ticks: f32) {
        let x = lerp(partial_ticks, self.root_before[0], self.root[0]);
        let y = lerp(partial_ticks, self.root_before[1], self.root[1]);
        let z = lerp(partial_ticks, self.root_before[2], self.root[2]);
        let pitch = lerp(partial_ticks, self.root_before[3], self.root[3]);
        *root_matrix = root_matrix
            .translate_local(Vec3::new(-x, -z, y))
            .rotate_local_x(pitch);
    }

    /// Java's `applyArm(armMatrix, leftArm, partialTicks)`: apply the
    /// arm's interpolated swing rotations and translation.
    pub fn apply_arm(&self, arm_matrix: &mut Mat4, left_arm: bool, partial_ticks: f32) {
        let index = if left_arm { 0 } else { 1 };
        let now = self.swing[index];
        let before = self.swing_before[index];
        let at = |j: usize| lerp(partial_ticks, before[j], now[j]);
        *arm_matrix = arm_matrix
            .rotate_local_x(at(0))
            .rotate_local_y(at(1))
            .rotate_local_z(at(2))
            .translate_local(Vec3::new(at(3), at(4), at(5)));
    }

    // Read-only state for tests and the debug surface.
    pub fn walk_amount(&self) -> f32 {
        self.walk
    }

    pub fn sprint_amount(&self) -> f32 {
        self.sprint
    }

    pub fn bounce_amount(&self) -> f32 {
        self.bounce
    }
}
