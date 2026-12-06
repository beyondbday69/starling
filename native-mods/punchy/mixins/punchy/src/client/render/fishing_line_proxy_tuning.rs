//! Port of `punchy.client.render.FishingLineProxyTuning`: the
//! fishing line proxy's constants — segment count of the drawn
//! line and the sag factor the projection uses.

/// The fishing line proxy's constants.
pub struct FishingLineProxyTuning;

impl FishingLineProxyTuning {
    /// Segments the line is drawn with.
    pub const SEGMENTS: usize = 16;
    /// Extra sag per block of horizontal span.
    pub const SAG_PER_BLOCK: f32 = 0.08;
}
