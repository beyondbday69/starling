//! Port of `punchy.client.render.ChestProxyTuning`: the held
//! chest's proxy tuning — the chest renders as its block-entity
//! model in hand, scaled down and held by both visual grips;
//! these are the proxy's constants (scale and the lid bone's
//! name in the chest model).

/// The held chest proxy's constants.
pub struct ChestProxyTuning;

impl ChestProxyTuning {
    /// Scale of the chest model in hand (of a full block).
    pub const SCALE: f32 = 0.42;
    /// The lid bone in the chest block-entity model.
    pub const LID_BONE: &str = "lid";
    /// The base bone.
    pub const BASE_BONE: &str = "base";
}
