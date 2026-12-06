//! Port of `punchy.client.render.PaddleProxyTuning`: the boat
//! paddle proxy's constants — a held boat renders with its
//! paddles out, and the paddle bones row with the boat state
//! machine's phase while the item is held (the in-hand echo of
//! the rowing animation).

/// The paddle proxy's constants.
pub struct PaddleProxyTuning;

impl PaddleProxyTuning {
    pub const LEFT_PADDLE_BONE: &str = "paddle_left";
    pub const RIGHT_PADDLE_BONE: &str = "paddle_right";
    /// Paddle swing amplitude in hand, degrees.
    pub const SWING_DEGREES: f32 = 18.0;
}
