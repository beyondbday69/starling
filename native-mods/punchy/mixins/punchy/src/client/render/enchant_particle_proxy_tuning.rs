//! Port of `punchy.client.render.EnchantParticleProxyTuning`:
//! the enchantment glint particles a held enchanted item sheds
//! in hand — rate and spread constants for the proxy emitter
//! (the particle system itself is `client::modelparts`').

/// The enchant-particle proxy's constants.
pub struct EnchantParticleProxyTuning;

impl EnchantParticleProxyTuning {
    /// Particles per second from an enchanted held item.
    pub const RATE_PER_SECOND: f32 = 6.0;
    /// Spawn spread around the item, in blocks.
    pub const SPREAD: f32 = 0.12;
    /// Upward drift of the motes, blocks per second.
    pub const DRIFT: f32 = 0.05;
}
