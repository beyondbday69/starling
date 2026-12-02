//! CPU item geometry, retained effects, and swing trails.

pub mod cache;
mod frame;
mod item_fx;
mod long_set;
mod math;
mod mesh;
pub mod poses;
pub mod rand;
mod rim;
mod shapes;
mod sink;
mod swing_trails;
mod trail_particles;
mod trail_textures;
pub mod workers;

pub use cache::FxCache;
pub use frame::{FxFrame, Where, WorldMap};
pub use item_fx::{FxParts, GlyphReach, GlyphView, ItemFx};
pub use mesh::{Mesh, Quad};
pub use shapes::HaloKey;
pub use sink::{FxQuad, FxSink, FxTexture, Material, OutlineTone};
pub use swing_trails::{SwingTrails, TrailQuad, TrailSink};
pub use trail_particles::{TrailParticles, TrailShed};
pub use trail_textures::{TrailPicture, TrailTexture};
