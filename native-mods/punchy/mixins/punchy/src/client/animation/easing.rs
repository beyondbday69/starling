//! Port of `punchy.client.animation.Easing`: the back/smoothstep curves the
//! posing code uses directly (the full named-curve table is `key_easing`).

/// `easeInBack` with Punchy's constants (overshoot 1.9 / 2.9, not the
/// textbook 1.70158 / 2.70158).
pub fn ease_in_back(t: f32) -> f32 {
    2.9 * t * t * t - 1.9 * t * t
}

pub fn ease_out_back(t: f32) -> f32 {
    let f = t - 1.0;
    1.0 + 2.9 * f * f * f + 1.9 * f * f
}

pub fn ease_out_back_strong(t: f32) -> f32 {
    let f = 2.8;
    let f1 = t - 1.0;
    let f2 = f + 1.0;
    1.0 + f2 * f1 * f1 * f1 + f * f1 * f1
}

pub fn smooth_step(t: f32) -> f32 {
    let f = t.clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}
