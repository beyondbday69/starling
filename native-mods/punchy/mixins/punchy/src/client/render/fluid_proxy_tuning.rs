//! Port of `punchy.client.render.FluidProxyTuning`: the fluid
//! surface inside a held bucket — the surface tilts against the
//! bucket's motion (the pendulum's output, damped) and sits at
//! a fill height per bucket kind.

/// The bucket fluid proxy's constants.
pub struct FluidProxyTuning;

impl FluidProxyTuning {
    /// How much of the pendulum tilt the surface counter-tilts
    /// (a real surface stays level: factor 1; Java damps it).
    pub const SURFACE_DAMPING: f32 = 0.7;
    /// Fill height in the bucket, in Bedrock units from its base.
    pub const FILL_HEIGHT: f32 = 11.0;
    /// The milk bucket's fill (a touch lower in the model).
    pub const FILL_HEIGHT_MILK: f32 = 10.5;
}
