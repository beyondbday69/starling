//! Port of `punchy.client.modelparts.ModelPartsParticleSystem`:
//! the particles a model-parts set emits — emitters come from
//! the definitions' `particles` entries (spawn at a bone when a
//! named animation passes a time), and the system steps them
//! with `ParticleMotion`. Deterministic spread: the jitter is a
//! hash of the spawn index, not an RNG, so tests are stable
//! (Java uses a random source; the visual difference is nil).

use super::particle_motion::ParticleMotion;
use crate::client::animation::data::math::Vec3;
use crate::client::bedrockitems::bedrock_item_definition::ParticleSpec;

/// The live particles of one model-parts set.
#[derive(Clone, Debug, Default)]
pub struct ModelPartsParticleSystem {
    particles: Vec<ParticleMotion>,
    spawned: u32,
}

impl ModelPartsParticleSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fire one spec at an emitter position (the caller resolved
    /// the bone's position through the projection).
    pub fn emit(&mut self, spec: &ParticleSpec, at: Vec3) {
        for i in 0..spec.count {
            let jitter = hash_jitter(self.spawned + i, spec.spread);
            let buoyancy = if spec.kind.contains("flame") {
                0.02
            } else {
                0.005
            };
            self.particles.push(ParticleMotion::new(
                at.add(jitter),
                spec.velocity,
                spec.life,
                buoyancy,
            ));
        }
        self.spawned += spec.count;
    }

    /// Advance all particles, dropping the dead.
    pub fn step(&mut self, dt_seconds: f32) {
        self.particles.retain_mut(|p| p.step(dt_seconds));
    }

    pub fn particles(&self) -> &[ParticleMotion] {
        &self.particles
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }
}

/// A stable pseudo-random offset in `[-spread, spread]` per axis.
fn hash_jitter(seed: u32, spread: Vec3) -> Vec3 {
    let hash = |n: u32| {
        let mut x = seed.wrapping_mul(0x9E37_79B9) ^ n.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 13;
        x = x.wrapping_mul(0xC2B2_AE35);
        x ^= x >> 16;
        (x % 2000) as f32 / 1000.0 - 1.0
    };
    Vec3::new(hash(1) * spread.x, hash(2) * spread.y, hash(3) * spread.z)
}
