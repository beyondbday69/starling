//! Port of `punchy.client.render.PunchyPlayerRenderer`: the
//! first-person player renderer as one frame computation — from
//! the engine's merged pose matrices it builds both sides' posed
//! arms and the camera pose, i.e. everything the host's hand pass
//! and camera shake consume this frame. An engine frame with no
//! clip playing yields identity deltas and an inactive camera,
//! which the glue treats as "render vanilla, untouched".

use super::camera_animation_state::CameraPose;
use super::punchy_arm_renderer::{PosedArm, pose_arm};
use crate::client::animation::data::mat4::Mat4;
use crate::client::model::simple_bedrock_geo::SimpleBedrockGeo;
use crate::client::state::{Arm, Hand};
use std::collections::HashMap;

/// One frame's first-person pose output.
#[derive(Clone, Debug)]
pub struct FramePose {
    /// Posed arm for the main hand's side.
    pub main: PosedArm,
    /// Posed arm for the off hand's side.
    pub off: PosedArm,
    /// The camera bone's converted pose.
    pub camera: CameraPose,
}

impl FramePose {
    /// Build the frame pose from the engine's pose matrices and
    /// the player's main arm (which decides which side is main).
    pub fn build(geo: &SimpleBedrockGeo, poses: &HashMap<String, Mat4>, main_arm: Arm) -> Self {
        let main = pose_arm(geo, poses, main_arm);
        let off = pose_arm(geo, poses, main_arm.opposite());
        let camera = poses
            .get("camera")
            .map(|matrix| CameraPose::from_pose_matrix(*matrix))
            .unwrap_or_default();
        Self { main, off, camera }
    }

    /// The posed arm rendering a hand.
    pub fn for_hand(&self, hand: Hand) -> &PosedArm {
        match hand {
            Hand::Main => &self.main,
            Hand::Off => &self.off,
        }
    }

    /// Whether any part of this frame is posed (the glue's early
    /// out: false means the vanilla pass runs byte-identical).
    pub fn any_posed(&self) -> bool {
        self.main.is_posed() || self.off.is_posed() || self.camera.active
    }
}
