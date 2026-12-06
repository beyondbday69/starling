//! Port of `punchy.client.boat.Boats`: the boat entity helpers, plus
//! the two data shapes the rest of the package needs in place of
//! Minecraft types.
//!
//! Java reads the vehicle entity directly (`AbstractBoat`:
//! `getPaddleState`, `getRowingTime`). In the port those reads are the
//! snapshot's job — the host glue fills `PlayerSnapshot`'s
//! `boat_paddle_left/right`, `boat_rowing_time` and `boat_input` from
//! the host's own boat entity, which exposes the same surface — so
//! `is_boat` here is a `RideKind` test and the paddle accessors live on
//! the snapshot.
//!
//! The render-time helpers (`framePartial`, `push`, `posed`) split:
//! `push` (telling the paddle-in-hand renderer which arms hold) is
//! pose-application state Stage 4b consumes — the driver records the
//! holds in `BoatHands`, which is what Java's `push` forwards; `posed`
//! (posing the boat model's paddle parts) is `BoatPaddles::posed` over
//! [`PaddlePart`], the model-part state a host render-pose hook would
//! hand over. `framePartial` becomes an explicit parameter everywhere
//! Java read it from the frame clock.

use crate::client::animation::data::math::Vec3;
use crate::client::state::{Arm, RideKind};

/// Java's `Boats.isBoat(entity)`: the vehicle is a boat. (The snapshot
/// only carries `RideKind::Boat` when the glue found the player riding
/// the host's boat entity.)
pub fn is_boat(riding: RideKind) -> bool {
    riding == RideKind::Boat
}

/// The driver's `side(arm)`: left = 0, right = 1 — the index used by
/// every per-side array in this package.
pub fn side_of(arm: Arm) -> usize {
    match arm {
        Arm::Left => 0,
        Arm::Right => 1,
    }
}

/// Java's clamp of `Boats.framePartial()` results (and
/// `RowingRig.partial()`): a frame partial tick in `0..=1`.
pub fn clamp_partial(partial: f32) -> f32 {
    partial.clamp(0.0, 1.0)
}

/// The render-time view/boat frame the boat posing math reads from
/// `Minecraft` in Java at draw time: the player's view rotation, the
/// boat's heading and bounds, the eye position, the FOV and the frame
/// partial. Kept out of the per-tick snapshot on purpose — Java reads
/// all of it at render time, and the functions that need it here take
/// it as a parameter (Stage 4b's render-pose hook supplies it).
#[derive(Clone, Copy, Debug)]
pub struct BoatViewFrame {
    /// Frame partial tick, 0..=1.
    pub partial: f32,
    /// `player.getViewXRot(partial)` in degrees.
    pub view_x_rot: f32,
    /// `player.getViewYRot(partial)` in degrees.
    pub view_y_rot: f32,
    /// `boat.getViewYRot(partial)` in degrees.
    pub vehicle_y_rot: f32,
    /// `boat.getPosition(partial) - player.getEyePosition(partial)`
    /// (Java's `BASE` in `OarClearance`).
    pub base: Vec3,
    /// `boat.getBbWidth()`.
    pub bb_width: f32,
    /// `boat.getBbHeight()`.
    pub bb_height: f32,
    /// The FOV option in degrees (Java clamps it to 10..=170).
    pub fov_degrees: f32,
    /// Window aspect ratio (Java's `OarRig.aspect`: GUI width / height,
    /// defaulting to 16/9).
    pub aspect: f32,
}

impl BoatViewFrame {
    /// Java's `RowingRig.headOffBoat(partial)`: the view yaw minus the
    /// boat's yaw, wrapped to -180..=180 degrees.
    pub fn head_off_boat(&self) -> f32 {
        let f = self.view_y_rot - self.vehicle_y_rot;
        (f % 360.0 + 540.0) % 360.0 - 180.0
    }
}

/// The state of one boat-model paddle part the posing code writes —
/// the fields of Minecraft's `ModelPart` that `BoatPaddles` and
/// `OarRig` touch (`x/y/z`, `xRot/yRot/zRot`, `visible`, `skipDraw`).
/// A host render-pose hook (Stage 4b) maps these onto the real model
/// parts named `left_paddle` / `right_paddle` (Java's `Boats.posed`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaddlePart {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub z_rot: f32,
    pub visible: bool,
    pub skip_draw: bool,
}

impl Default for PaddlePart {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            visible: true,
            skip_draw: false,
        }
    }
}
