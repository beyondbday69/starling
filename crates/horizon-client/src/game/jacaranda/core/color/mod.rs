//! Packed color, interpolation and glint tinting.

mod argb;
mod color_json;
pub mod glint_tint;
mod gradient;
pub mod oklab;

pub use argb::Argb;
pub(super) use argb::round;
pub use gradient::{Blend, Gradient, Stop};
