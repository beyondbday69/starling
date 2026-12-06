//! Port of `punchy.client.render.PunchyThirdPersonAnimator`:
//! the third-person animator — it poses the player's model from
//! the third-person clip set (the Stage 1 loader's
//! `player_3_p.animation.json`). Stage 3 lands its pose
//! computation (the same per-bone sampling the FP path uses,
//! over the third-person geo); applying it to the avatar needs
//! the render-pose host hook that does not exist yet, so the
//! host side is Stage 4 — this module is exercised by tests and
//! ready to wire.

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::pose_handler::PoseHandler;
use std::collections::HashMap;
use std::rc::Rc;

/// The third-person pose computation.
#[derive(Default)]
pub struct PunchyThirdPersonAnimator {
    handler: PoseHandler,
}

impl PunchyThirdPersonAnimator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Play a third-person clip from its start.
    pub fn play(&mut self, clip: Rc<AnimationClip>) {
        self.handler.play(clip);
    }

    pub fn tick(&mut self, dt_seconds: f32) {
        self.handler.tick(dt_seconds, 1.0);
    }

    /// The current per-bone pose matrices.
    pub fn pose_matrices(&self) -> HashMap<String, Mat4> {
        self.handler.pose_matrices(0.0)
    }
}
