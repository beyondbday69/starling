//! Port of `punchy.client.render.CreatureBucketAnimator`: the
//! animator behind the creature buckets — it owns the per-kind
//! physics (axolotl wiggle, pufferfish puff, generic fish flop)
//! and produces the creature bone's extra rotation/scale for the
//! frame. Kinds come from `ToolKindResolver`'s bucket family.

use super::axolotl_physics::AxolotlPhysics;
use crate::client::animation::data::math::Vec3;
use crate::client::bedrockitems::bedrock_puffer_physics_state_machine::BedrockPufferPhysicsStateMachine;
use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;

/// The creature bucket animator (one per rendered bucket).
#[derive(Clone, Copy, Debug)]
pub struct CreatureBucketAnimator {
    axolotl: AxolotlPhysics,
    puffer: BedrockPufferPhysicsStateMachine,
    /// Generic fish flop phase.
    flop_phase: f32,
}

impl Default for CreatureBucketAnimator {
    fn default() -> Self {
        Self {
            axolotl: AxolotlPhysics::new(),
            puffer: BedrockPufferPhysicsStateMachine::new(),
            flop_phase: 0.0,
        }
    }
}

impl CreatureBucketAnimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(
        &mut self,
        kind: ToolKind,
        item_name: &str,
        dt_seconds: f32,
        hand_acceleration: Vec3,
        moving: bool,
    ) {
        self.axolotl.step(dt_seconds, hand_acceleration, moving);
        self.puffer.step(dt_seconds);
        if hand_acceleration.x.abs() + hand_acceleration.z.abs() > 30.0
            && item_name.contains("pufferfish")
        {
            self.puffer.startle();
        }
        self.flop_phase += dt_seconds * if moving { 7.0 } else { 2.0 };
        let _ = kind;
    }

    /// The creature bone's (rotation degrees, uniform scale).
    pub fn creature_transform(&self, item_name: &str) -> (Vec3, f32) {
        if item_name.contains("axolotl") {
            (self.axolotl.rotation_degrees(), 1.0)
        } else if item_name.contains("pufferfish") {
            (Vec3::ZERO, self.puffer.scale())
        } else {
            // Fish: a slow flop on z.
            (Vec3::new(0.0, 0.0, (self.flop_phase).sin() * 6.0), 1.0)
        }
    }
}
