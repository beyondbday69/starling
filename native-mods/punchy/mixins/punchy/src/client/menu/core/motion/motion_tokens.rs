//! Port of `punchy.client.menu.core.motion.MotionTokens`: the
//! menu's standard motion durations.

//! Standard durations (seconds).
pub struct MotionTokens;

impl MotionTokens {
    pub const FAST: f32 = 0.12;
    pub const NORMAL: f32 = 0.22;
    pub const SLOW: f32 = 0.4;
    pub const STAGGER_STEP: f32 = 0.03;
}
