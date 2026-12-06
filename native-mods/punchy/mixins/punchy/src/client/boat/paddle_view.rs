//! Port of `punchy.client.boat.PaddleView`: pose the free oar (and
//! the in-hand oar) in the hand at render time — build the oar's
//! view-space matrix from the fist position and the paddle direction,
//! run it through hull clearance, and hand it back as a pose-space
//! matrix.
//!
//! Java read the current arm matrix from `ArmPoses.currentArm` and
//! converted view→pose space with `ArmPoses.viewToPose` (the API
//! package, Stage 7). Here the caller supplies the arm matrix, and
//! `view_to_pose` is the one seam left as the identity-with-a-note:
//! everything up to it — placement, thickness scaling, grip offset,
//! clearance — is ported in full, and Stage 7's `ArmPoses` will
//! supply the real conversion at the same call site.

use super::arm_handoff::ArmHandoff;
use super::boat_hands::BoatHands;
use super::boats::BoatViewFrame;
use super::oar_clearance::OarClearance;
use super::oar_grip::OarGrip;
use super::rowing_rig::RowingRig;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

const SHAFT_Y: f32 = 0.0625;
const FIST_DROP: f32 = -0.56;

/// Java's `finite(m)` test on the result matrix.
fn finite(m: &Mat4) -> bool {
    m.is_finite()
}

/// The Stage 7 seam: Java's `ArmPoses.viewToPose(view, out)`.
/// Until the API package lands, the view-space matrix is returned
/// unchanged (the pose-application boundary is Stage 4b in any case —
/// nothing consumes pose-space oar matrices yet).
fn view_to_pose(view: Mat4, out: &mut Mat4) -> bool {
    *out = view;
    true
}

/// Java's `pose(leftArm, out)`: compute the oar's pose matrix for one
/// arm. `arm_matrix` is the arm's current matrix (Java's
/// `ArmPoses.currentArm`). Returns false when the arm has no oar
/// pose this frame (rig active, not holding, no direction).
#[allow(clippy::too_many_arguments)]
pub fn pose(
    left_arm: bool,
    arm_matrix: Mat4,
    rig: &RowingRig,
    grip: &OarGrip,
    hands: &BoatHands,
    handoff: &ArmHandoff,
    clearance: &mut OarClearance,
    frame: &BoatViewFrame,
    in_hands: bool,
    out: &mut Mat4,
) -> bool {
    let side = if left_arm { 0 } else { 1 };
    if clearance_arm_blocked() {
        return false;
    }
    if grip.in_hand() {
        if in_hands && hands.holds(side) {
            let mut place = Mat4::IDENTITY;
            let setup = grip.oar().expect("in_hand implies a setup");
            if !rig.oar_placement(side, setup, frame.partial, &mut place) {
                return false;
            }
            let thickness = grip.thickness();
            let mut view = arm_matrix
                .mul(place)
                .translate_local(Vec3::new(0.0, SHAFT_Y, 0.0))
                .scale_local(Vec3::new(thickness, thickness, 1.0))
                .translate_local(Vec3::new(0.0, -SHAFT_Y, 0.0));
            let fist = arm_matrix.transform_position(Vec3::new(0.0, FIST_DROP, 0.0));
            clearance.apply(&mut view, fist, SHAFT_Y);
            return view_to_pose(view, out) && finite(out);
        }
        false
    } else {
        let fist = arm_matrix.transform_position(Vec3::new(0.0, FIST_DROP, 0.0));
        let dip = handoff.dip_offset(side);
        let aim = Vec3::new(fist.x, fist.y + dip, fist.z);
        let mut along = Vec3::ZERO;
        if !grip.paddle_direction(side, aim, in_hands, hands, rig, frame, &mut along) {
            return false;
        }
        // DOWN = (0,-1,0) projected away from ALONG (Java's fma form:
        // (0,-1,0) + ALONG.y * ALONG, falling back to the Z axis form).
        let mut down = Vec3::new(0.0, -1.0, 0.0).add(along.scale(along.y));
        if down.length_squared() < 1.0e-6 {
            down = Vec3::new(0.0, 0.0, 1.0).add(along.scale(-along.z));
        }
        down = down.normalize();
        let across = down.cross(along).normalize();
        let thickness = grip.thickness();
        let grip_offset = grip.grip();
        // JOML `Matrix4f.set(...)` takes row-major arguments (rows:
        // ACROSS, DOWN, ALONG, FIST); the columns are assembled here.
        let mut view = Mat4::from_columns(
            Vec3::new(across.x, down.x, along.x),
            Vec3::new(across.y, down.y, along.y),
            Vec3::new(across.z, down.z, along.z),
            fist,
        )
        .scale_local(Vec3::new(thickness, thickness, 1.0))
        .translate_local(Vec3::new(-grip_offset[0], -grip_offset[1], -grip_offset[2]));
        clearance.apply(&mut view, fist, SHAFT_Y);
        view_to_pose(view, out) && finite(out)
    }
}

/// Java's first test in `pose`: `OarRig.active()` — hardcoded false
/// upstream, so this never blocks; kept as the named seam.
fn clearance_arm_blocked() -> bool {
    false
}

/// Java's `correction(leftArm, current, after, out)`: the delta
/// between the oar pose before and after a pose change, for callers
/// that re-pose an arm mid-chain.
#[allow(clippy::too_many_arguments)]
pub fn correction(
    left_arm: bool,
    current: Mat4,
    after: Mat4,
    rig: &RowingRig,
    grip: &OarGrip,
    hands: &BoatHands,
    handoff: &ArmHandoff,
    clearance: &mut OarClearance,
    frame: &BoatViewFrame,
    in_hands: bool,
    arm_matrix: Mat4,
    out: &mut Mat4,
) -> bool {
    if pose(
        left_arm, arm_matrix, rig, grip, hands, handoff, clearance, frame, in_hands, out,
    ) {
        *out = current.invert().mul(*out).mul(after.invert());
        finite(out)
    } else {
        false
    }
}
