//! Mirrors the Java package `punchy.client.replay` (Stage 4a): the
//! first-person hands of the *viewed* player (the player the camera
//! follows), re-simulated from observable state so a spectated or
//! camera-followed player gets Punchy hands too.
//!
//! Ported: the frame clock (`viewed_clock`), swing detection
//! (`swing_watch`), the procedural gait (`gait`), the item stack
//! cache (`viewed_items`), the clip resolver the viewed hands use
//! (`viewed_clips`, Java's `state.ViewedClips`), the re-simulation
//! itself (`viewed_hands`) and the entry-point decision logic
//! (`replay_hands`). Not ported — render submission and reflection
//! with no host surface yet: `viewed_arms`, `held_item`, `arm_steps`
//! (documented stubs; Stage 4b).

pub mod arm_steps;
pub mod gait;
pub mod held_item;
pub mod replay_hands;
pub mod swing_watch;
pub mod viewed_arms;
pub mod viewed_clips;
pub mod viewed_clock;
pub mod viewed_hands;
pub mod viewed_items;

pub use replay_hands::ReplayHands;
pub use viewed_clock::ViewedClock;
pub use viewed_hands::{ViewedHands, ViewedSnapshot};
