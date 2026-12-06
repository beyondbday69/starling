//! Port of `punchy.client.boat.BoatHands`: the shared per-tick state
//! the boat driver writes and the paddle/arm posing reads — which arms
//! hold the oars, which are busy with an action, which are left to
//! Minecraft, which are reaching through a handoff dip, the rowing
//! pattern per side, and the paddle rest rotations captured while an
//! arm rests.
//!
//! Java's class is all statics; here it is a struct the `BoatDriver`
//! owns and passes to the posing code.

/// Side indices, as Java's `BoatHands.LEFT` / `RIGHT` (and the driver's
/// `side(arm)`).
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

/// Row patterns, as Java's `ROW_*` constants (`rows()` returns these,
/// negated for back-rowing via `set_rows`' sign).
pub const ROW_NONE: i32 = 0;
pub const ROW_LEFT: i32 = 1;
pub const ROW_RIGHT: i32 = 2;
pub const ROW_BOTH: i32 = 3;

#[derive(Clone, Debug, Default)]
pub struct BoatHands {
    active: bool,
    holds: [bool; 2],
    busy: [bool; 2],
    minecrafts: [bool; 2],
    reaching: [bool; 2],
    rows: [i32; 2],
    rest: [Option<[f32; 3]>; 2],
}

impl BoatHands {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Java's `holds(side)`: active and the arm holds its oar.
    pub fn holds(&self, side: usize) -> bool {
        self.active && self.holds[side]
    }

    /// Java's `rests(side)`: active, not holding, and not left to
    /// Minecraft — the arm rests on the gunwale.
    pub fn rests(&self, side: usize) -> bool {
        self.active && !self.holds[side] && !self.minecrafts[side]
    }

    /// Java's `set(...)`: publish the driver's per-tick arm states.
    /// Sides that hold (or are Minecraft's, or the whole system went
    /// inactive) forget their captured rest rotation.
    pub fn set(
        &mut self,
        now_active: bool,
        holds_left: bool,
        holds_right: bool,
        minecraft_left: bool,
        minecraft_right: bool,
    ) {
        self.active = now_active;
        self.holds = [now_active && holds_left, now_active && holds_right];
        self.minecrafts = [minecraft_left, minecraft_right];
        for i in 0..2 {
            if !now_active || self.holds[i] || self.minecrafts[i] {
                self.rest[i] = None;
            }
        }
    }

    pub fn reaching(&self, side: usize) -> bool {
        self.active && self.reaching[side]
    }

    pub fn set_reaching(&mut self, left: bool, right: bool) {
        self.reaching = [left, right];
    }

    pub fn busy(&self, side: usize) -> bool {
        self.active && self.busy[side]
    }

    pub fn set_busy(&mut self, left: bool, right: bool) {
        self.busy = [left, right];
    }

    /// Java's `rows(side)`: the signed row pattern for one side (0 when
    /// inactive).
    pub fn rows(&self, side: usize) -> i32 {
        if self.active { self.rows[side] } else { 0 }
    }

    /// Java's `setRows(arms, back)`: `arms` is a `ROW_*` pattern;
    /// back-rowing negates the per-side values.
    pub fn set_rows(&mut self, arms: i32, back: bool) {
        let sign = if back { -1 } else { 1 };
        self.rows[0] = if arms == ROW_LEFT || arms == ROW_BOTH {
            sign
        } else {
            0
        };
        self.rows[1] = if arms == ROW_RIGHT || arms == ROW_BOTH {
            sign
        } else {
            0
        };
    }

    /// Java's `rest(side)`: the captured paddle rest rotation
    /// `[xRot, yRot, zRot]`, if one was kept.
    pub fn rest(&self, side: usize) -> Option<[f32; 3]> {
        self.rest[side]
    }

    /// Java's `keepRest(side, ...)`: capture the paddle's current
    /// rotation as its rest pose.
    pub fn keep_rest(&mut self, side: usize, x_rot: f32, y_rot: f32, z_rot: f32) {
        self.rest[side] = Some([x_rot, y_rot, z_rot]);
    }
}
