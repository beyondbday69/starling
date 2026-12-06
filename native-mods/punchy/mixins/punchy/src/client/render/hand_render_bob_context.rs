//! Port of `punchy.client.render.HandRenderBobContext`: the
//! hand bob/sway context of one frame — the host already bobs
//! the hand pass with the view bob; Punchy's poses are authored
//! against the unbobbed hand, so the context records the bob
//! the pass must counter-rotate while a pose plays (and restore
//! after). The context is the bob's rotation/translation pair
//! plus the partial tick it belongs to.

use crate::client::animation::data::mat4::Mat4;

/// One frame's hand-bob context.
#[derive(Clone, Copy, Debug, Default)]
pub struct HandRenderBobContext {
    pub partial: f32,
    /// The bob matrix the host applied to the hand pass.
    pub bob: Mat4,
    /// Its inverse, precomputed for the pose pass.
    pub bob_inverse: Mat4,
}

impl HandRenderBobContext {
    pub fn new(partial: f32, bob: Mat4) -> Self {
        Self {
            partial,
            bob,
            bob_inverse: bob.invert(),
        }
    }

    /// Re-express a view-space delta (authored unbobbed) in the
    /// bobbed pass: `bob · delta · bob⁻¹`.
    pub fn rebase(&self, delta: Mat4) -> Mat4 {
        self.bob.mul(delta).mul(self.bob_inverse)
    }
}
