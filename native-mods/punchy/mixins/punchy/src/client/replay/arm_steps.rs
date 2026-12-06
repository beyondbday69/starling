//! `punchy.client.replay.ArmSteps` — **not ported; reflection into
//! the vanilla first-person renderer.**
//!
//! Java's class reflectively resolves ~20 private methods/fields of
//! Minecraft's `ItemInHandRenderer` / player model (first-person
//! model selection, arm rendering, grip matrices, tool tuning
//! pivots, spear stack handling, …) and reports `ready()` when they
//! all resolved; `ReplayHands` only replays when it is ready, and
//! `ViewedArms` invokes the steps to draw each arm piece by piece.
//!
//! The host has no vanilla first-person renderer internals to
//! reflect into — its hand pass is the Stage 3 vertex hook — so
//! there is nothing to resolve. In the port, `ReplayHands` takes
//! `steps_ready` as an input; a Stage 4b render-pose hook makes the
//! question moot (the hook *is* the arm-drawing surface) and this
//! module can be deleted then.
