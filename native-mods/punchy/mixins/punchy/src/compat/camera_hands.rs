//! Port of `punchy.compat.CameraHands`: when the camera is
//! looking through another entity (a spectator-style view, a
//! replay of someone else), the *viewed* player's hands are the
//! ones Punchy poses (the replay path), and the local player's
//! own hands are left to the host.
//!
//! Java reads the camera entity / local player / first-person
//! flag through `GameFacts` at query time. The snapshot model
//! has no camera-entity identity to compare against the local
//! player (the comparison Java makes), so the integrator feeds
//! those facts once per frame with [`set_camera_facts`]; the
//! viewed-pass counter is the class's own state, as in Java
//! (the replay renderer brackets its pass with
//! [`viewed_pass`]).

use std::cell::Cell;
use std::rc::Rc;

use crate::client::api::api_registry;

pub const ID: &str = "punchy/camera";

/// The camera facts the integrator feeds per frame (Java's
/// `GameFacts.cameraEntity` / `localPlayer` / `firstPerson`,
/// plus the invisibility flags `InvisibleArms` reads).
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraFacts {
    /// A camera entity exists.
    pub has_camera_entity: bool,
    /// The camera entity is the local player.
    pub camera_is_local_player: bool,
    /// The camera is in first person.
    pub first_person: bool,
    /// The camera entity is invisible.
    pub camera_invisible: bool,
    /// The local player is invisible.
    pub local_invisible: bool,
}

thread_local! {
    static VIEWED_PASSES: Cell<i32> = const { Cell::new(0) };
    static FACTS: Cell<CameraFacts> = const {
        Cell::new(CameraFacts {
            has_camera_entity: false,
            camera_is_local_player: false,
            first_person: false,
            camera_invisible: false,
            local_invisible: false,
        })
    };
}

/// Feed this frame's camera facts.
pub fn set_camera_facts(facts: CameraFacts) {
    FACTS.with(|stored| stored.set(facts));
}

/// The facts last fed (all-false before the first feed).
pub fn camera_facts() -> CameraFacts {
    FACTS.with(|stored| stored.get())
}

/// Java's `CameraHands.register` (a `KnownMods` entry with an
/// always-true presence check; `KnownMods` owns the gating).
pub fn register() {
    api_registry::leave_hands_to_minecraft(ID, Rc::new(|_snap, _main_hand| elsewhere()));
}

/// Java's `CameraHands.viewedPass`: bracket a pass that draws
/// the viewed player (`start` on entry, `false` on exit); the
/// counter never goes below zero.
pub fn viewed_pass(start: bool) {
    VIEWED_PASSES.with(|passes| {
        passes.set((passes.get() + if start { 1 } else { -1 }).max(0));
    });
}

/// Java's `CameraHands.elsewhere`, for the local player: the
/// camera is somewhere else (another entity, first person), so
/// the local hands are not Punchy's to pose. Inside a viewed
/// pass this is always false.
pub fn elsewhere() -> bool {
    if VIEWED_PASSES.with(|passes| passes.get()) > 0 {
        return false;
    }
    let facts = camera_facts();
    facts.has_camera_entity && !facts.camera_is_local_player && facts.first_person
}

/// Java's `CameraHands.viewing`: the given player is the one
/// being viewed — not the local player, but the camera entity,
/// in first person.
pub fn viewing(is_local_player: bool, is_camera_entity: bool) -> bool {
    !is_local_player && is_camera_entity && camera_facts().first_person
}
