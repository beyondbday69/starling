//! CPU particle emission, billboards, and projected item lights. World and preview
//! renderers supply the model geometry, coordinate space, and drawing sinks.

mod alpha_mask;
mod emitters;
mod light_field;
pub mod light_splats;
mod random;
mod sim;
mod surface;
mod texture;

pub use alpha_mask::{AlphaMask, OPAQUE_MASK};
pub use emitters::{EmissionFrame, Emitters, VanillaParticle, VanillaSpawner};
pub use light_field::{LightEmission, LightField, LightSource};
pub use light_splats::LightQuad;
pub use sim::{ParticleCamera, ParticleQuad, ParticleSim, ParticleSink, ParticleSpawn};
pub use surface::{EmissionMesh, QuadKind, QuadSurface, ToWorld};
pub use texture::{ParticleKind, ParticleShape, ParticleSheet, ParticleTexture};

fn distance_squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}

#[cfg(test)]
mod tests;
