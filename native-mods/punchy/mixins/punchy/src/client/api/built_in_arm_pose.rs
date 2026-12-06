//! Port of `punchy.client.api.BuiltInArmPose`: the single slot for
//! Punchy's *own* external arm pose — the callback the boat
//! module's `ArmHandoff` installs in Java, which the arm-pose
//! chain (`arm_poses::final_stage`) consults before any registered
//! `externalArmPose` callbacks. Java held it in a
//! `static volatile` field; the port holds it in a thread-local
//! (all arm posing runs on the game thread).
//!
//! Consumer surface: the boat driver installs its handoff with
//! [`set`] (wrapping `ArmHandoff::pose` in an
//! `ExternalArmPose` closure), `arm_poses` reads it back with
//! [`current`] on every final-stage call and drops it with
//! [`clear`] when the callback throws, exactly as Java nulled the
//! field.

use std::cell::RefCell;

use crate::api::punchy_api::ExternalArmPose;

thread_local! {
    static SOURCE: RefCell<Option<ExternalArmPose>> = const { RefCell::new(None) };
}

/// Java's `BuiltInArmPose.set`: install (or replace) the built-in
/// arm pose callback.
pub fn set(pose: ExternalArmPose) {
    SOURCE.with(|source| *source.borrow_mut() = Some(pose));
}

/// The installed callback, if any (Java read the field directly).
pub fn current() -> Option<ExternalArmPose> {
    SOURCE.with(|source| source.borrow().clone())
}

/// Drop the installed callback (Java's failure path nulls the
/// field so a throwing built-in pose is never called again).
pub fn clear() {
    SOURCE.with(|source| *source.borrow_mut() = None);
}

/// True while a built-in pose is installed.
pub fn is_set() -> bool {
    SOURCE.with(|source| source.borrow().is_some())
}
