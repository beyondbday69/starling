//! Port of `punchy.client.boat.OarGrip`: the current oar setup — the
//! pivot/grip/thickness the rowing clips' extras declare for the
//! in-hand oar (with the built-in defaults), and the paddle direction
//! from the fist toward the pivot.
//!
//! The setup data is Java's `ClipExtras.Oar`. The extras *parsing*
//! belongs to the API package (Stage 7); this module owns the data
//! shape the boat package consumes ([`OarSetup`]) and the driver's
//! `setup(...)` call stores it. Until Stage 7 lands the parsing, the
//! setup stays unset, `in_hand()` is false, and the free-oar path
//! (`PaddleView`'s direction-based pose) is the live one — the same
//! state Java is in for clips whose extras declare no oar.

use super::boat_hands::BoatHands;
use super::boats::BoatViewFrame;
use super::rowing_rig::RowingRig;
use crate::client::animation::data::math::Vec3;

/// Java's built-in `PIVOT` (used when the setup declares none).
pub const DEFAULT_PIVOT: [f32; 3] = [1.2779, -0.74368, -0.80368];
/// Java's built-in `GRIP`.
pub const DEFAULT_GRIP: [f32; 3] = [0.0, 0.0625, -0.03125];
/// Java's built-in `THICK`.
pub const DEFAULT_THICK: f32 = 1.25;
/// Java's `REACH`: the fist offset below the arm origin.
pub const REACH: f32 = 0.56;

const LEAN: f32 = 1.5;

/// The oar data of a clip's extras (Java's `ClipExtras.Oar` as the
/// boat package reads it): a rest pose and a looping stroke, each
/// `[rx, ry, rz (degrees), x, y, z]`, the stroke keyframe times, and
/// the grip geometry. Stage 7's `ClipExtras` will build these from
/// clip data; the fields mirror the Java record's accessors the boat
/// code uses (`pivot`, `grip`, `thickness`, `inHand()`, `strokeAt`,
/// `stroke`, `rest`).
#[derive(Clone, Debug, PartialEq)]
pub struct OarSetup {
    pub pivot: Option<[f32; 3]>,
    pub grip: Option<[f32; 3]>,
    /// NaN when undeclared (Java's `thickness` is a float that may be
    /// NaN).
    pub thickness: f32,
    pub in_hand: bool,
    pub stroke_at: Vec<f32>,
    pub stroke: Vec<[f32; 6]>,
    pub rest: [f32; 6],
}

impl OarSetup {
    pub fn in_hand(&self) -> bool {
        self.in_hand
    }
}

/// Java's `OarGrip` statics as a struct the driver owns.
#[derive(Clone, Debug, Default)]
pub struct OarGrip {
    setup: Option<OarSetup>,
}

impl OarGrip {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `setup(oar)`: publish the rest clip's oar extras (the
    /// driver calls this every tick from `oar_rest`'s extras).
    pub fn setup(&mut self, oar: Option<OarSetup>) {
        self.setup = oar;
    }

    pub fn oar(&self) -> Option<&OarSetup> {
        self.setup.as_ref()
    }

    /// Java's `inHand()`.
    pub fn in_hand(&self) -> bool {
        self.setup.as_ref().is_some_and(|oar| oar.in_hand())
    }

    /// Java's `grip()`: the setup's grip offset, or the default.
    pub fn grip(&self) -> [f32; 3] {
        self.setup
            .as_ref()
            .and_then(|oar| oar.grip)
            .unwrap_or(DEFAULT_GRIP)
    }

    /// Java's `thickness()`: the setup's thickness when declared; 1.0
    /// for an in-hand oar without one; the default otherwise.
    pub fn thickness(&self) -> f32 {
        match &self.setup {
            Some(oar) if !oar.thickness.is_nan() => oar.thickness,
            Some(oar) if oar.in_hand() => 1.0,
            _ => DEFAULT_THICK,
        }
    }

    /// Java's `paddleDirection(side, fist, out)`: the direction from
    /// the fist toward the (head-view-adjusted) oar pivot, written to
    /// `out`. False when the paddles are not in the hands or the side
    /// does not hold. Java read the frame partial from `ArmPoses`;
    /// here the [`BoatViewFrame`] carries it.
    pub fn paddle_direction(
        &self,
        side: usize,
        fist: Vec3,
        in_hands: bool,
        hands: &BoatHands,
        rig: &RowingRig,
        frame: &BoatViewFrame,
        out: &mut Vec3,
    ) -> bool {
        if in_hands && hands.holds(side) {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let pivot = self
                .setup
                .as_ref()
                .and_then(|oar| oar.pivot)
                .unwrap_or(DEFAULT_PIVOT);
            let pivot_now =
                rig.to_head_view_vec(Vec3::new(pivot[0] * sign, pivot[1], pivot[2]), frame);
            *out = pivot_now.sub(fist);
            if out.length_squared() < 1.0e-6 {
                *out = fist.normalize().scale(LEAN).add(Vec3::new(0.0, -1.0, 0.0));
                if out.length_squared() < 1.0e-6 {
                    *out = Vec3::new(0.0, -1.0, 0.0);
                }
            }
            *out = out.normalize();
            true
        } else {
            false
        }
    }
}
