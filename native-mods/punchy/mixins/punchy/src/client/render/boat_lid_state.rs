//! Port of `punchy.client.render.BoatLidState`: the shared
//! state interface of things in hand that have a lid — the
//! gift's lid, a chest's lid, a boat's paddle locker — one hinge
//! the lid physics drives. In the port it is the trait the
//! in-hand renderers implement over `InHandLidPhysics`.

use super::in_hand_lid_physics::InHandLidPhysics;

/// A held thing with a lid.
pub trait BoatLidState {
    fn lid(&self) -> &InHandLidPhysics;
    fn lid_mut(&mut self) -> &mut InHandLidPhysics;

    /// The lid's current angle in degrees.
    fn lid_angle(&self) -> f32 {
        self.lid().angle
    }
}
