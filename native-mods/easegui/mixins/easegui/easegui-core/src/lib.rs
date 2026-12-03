//! Rust port of the animation engine of [EaseGUI](https://github.com/Weyne1/EaseGUI)
//! by Weyne1 (LGPL-3.0).
//!
//! The crate has no game types in it. Everything that touches the game (reading a
//! widget's rectangle, moving the vertices a widget drew) lives in the bundle's
//! helpers; this crate owns the rules:
//!
//! * [`easing`]: the 13 easing curves,
//! * [`profile`]: [`profile::AnimationProfile`] and its pivot / cascade enums,
//! * [`category`]: which kind of element gets which profile and which features,
//! * [`screens`]: the screen registry (ids, groups, defaults) and the mapping from
//!   Starling's screen ids,
//! * [`config`]: `easegui.json` (same schema, field names and defaults as the Java mod),
//! * [`transform`]: the offset / scale / pivot / alpha an animated element gets at a time,
//! * [`state`]: per-screen and per-widget timing state,
//! * [`animator`]: widgets, list entries, containers, background, splash and logo timing.
//!
//! Time is always passed in as milliseconds (`now`), never read, so every rule is
//! testable without a clock.

pub mod animator;
pub mod category;
pub mod config;
pub mod easing;
pub mod math;
pub mod profile;
pub mod screens;
pub mod state;
pub mod transform;

pub use category::{ProfileFeature, WidgetCategory, WidgetKind};
pub use config::EaseGuiConfig;
pub use easing::EasingType;
pub use profile::{AnimationProfile, CascadeDirection, PivotPoint, Vec2};
pub use transform::{Rect, Transform};
