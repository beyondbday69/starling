//! Port of `punchy.client.state.MudStateMachine`: walking through
//! mud slows and weighs the steps — Java drives this into the
//! locomotion pose (heavier phase, slower cycle). The engine-core
//! port keeps the state: whether the player is in mud and the
//! locomotion drag factor the Stage 3 pose pass applies.

use super::{EngineCtx, Intent, PlayerSnapshot};
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The mud machine: in-mud flag and the drag it applies.
#[derive(Clone, Debug, Default)]
pub struct MudStateMachine {
    in_mud: bool,
    /// Locomotion speed multiplier while in mud (Java's mud drag).
    drag: f32,
}

impl MudStateMachine {
    pub fn new() -> Self {
        Self {
            in_mud: false,
            drag: 1.0,
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        _ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        _out: &mut Vec<Intent>,
    ) {
        self.in_mud = snap.in_mud;
        self.drag = if snap.in_mud { 0.55 } else { 1.0 };
    }

    pub fn in_mud(&self) -> bool {
        self.in_mud
    }

    pub fn drag(&self) -> f32 {
        self.drag
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}
