//! Port of `punchy.client.menu.core.motion.Stagger`: staggered
//! start delays for list items.

//! The delay for item `index` in a staggered reveal.
pub fn delay(index: usize) -> f32 {
    index as f32 * super::motion_tokens::MotionTokens::STAGGER_STEP
}

/// Item `index`'s reveal progress at time `t` (after its delay).
pub fn progress(index: usize, t: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }
    ((t - delay(index)) / duration).clamp(0.0, 1.0)
}
