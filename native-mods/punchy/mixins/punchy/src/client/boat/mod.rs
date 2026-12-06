//! Mirrors the Java package `punchy.client.boat` (Stage 4a):
//! first-person boat rowing — the driver that decides which arms
//! hold the oars, the rowing/oar rigs that turn paddle state into
//! arm and paddle poses, and the handoff transitions between them.
//!
//! Java's classes are statics reading `Minecraft` at tick and render
//! time. Here the tick-time half is structs the engine owns, fed by
//! the `PlayerSnapshot`; the render-time half takes the frame's view
//! data ([`boats::BoatViewFrame`]) as parameters and produces the
//! matrices/part states the Stage 4b render-pose hook will apply.

pub mod arm_handoff;
pub mod boat_driver;
pub mod boat_hands;
pub mod boat_paddles;
pub mod boats;
pub mod hands_free;
pub mod oar_clearance;
pub mod oar_grip;
pub mod oar_rig;
pub mod paddle_view;
pub mod rowing_rig;

pub use boat_driver::BoatDriver;
pub use boat_hands::BoatHands;
pub use boats::{BoatViewFrame, PaddlePart};
pub use rowing_rig::RowingRig;
