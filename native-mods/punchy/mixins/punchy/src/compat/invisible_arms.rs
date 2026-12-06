//! Port of `punchy.compat.InvisibleArms`: while the player
//! whose arms would be drawn is invisible, the arms are hidden
//! entirely (an invisible player's floating arms are a vanilla
//! bug Punchy does not reproduce).
//!
//! The player in question is the camera entity when the camera
//! is viewing through it (Java asks `CameraHands.viewing`),
//! otherwise the local player; the invisibility flags arrive
//! through [`super::camera_hands::set_camera_facts`].

use std::rc::Rc;

use super::camera_hands;
use crate::client::api::api_registry;

pub const ID: &str = "punchy/invisibility";

/// Java's `InvisibleArms.register` (a `KnownMods` entry with
/// an always-true presence check; `KnownMods` owns the
/// gating).
pub fn register() {
    api_registry::hide_arms(ID, Rc::new(|| invisible()));
}

/// Java's `InvisibleArms.invisible`.
pub fn invisible() -> bool {
    let facts = camera_hands::camera_facts();
    let viewing_camera =
        facts.has_camera_entity && camera_hands::viewing(facts.camera_is_local_player, true);
    if viewing_camera {
        facts.camera_invisible
    } else {
        facts.local_invisible
    }
}
