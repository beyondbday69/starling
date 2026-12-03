//! `AnimationMath.java`.

use crate::easing::EasingType;

pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

pub fn lerp(start: f32, end: f32, progress: f32) -> f32 {
    start + (end - start) * progress
}

/// What is left of an initial offset after `progress` (0 at the end).
pub fn calculate_current_offset(base_offset: f32, progress: f32) -> f32 {
    base_offset * (1.0 - progress)
}

/// Eased progress for `elapsed` ms of a `duration` ms animation: 0 before it
/// starts, 1 once it is over.
pub fn calculate_progress(elapsed: i64, duration: i64, easing: EasingType) -> f32 {
    if elapsed <= 0 {
        return 0.0;
    }
    if elapsed >= duration {
        return 1.0;
    }
    easing.ease(elapsed as f32 / duration as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_bounds() {
        assert_eq!(clamp(0.5, 0.0, 1.0), 0.5);
        assert_eq!(clamp(-0.5, 0.0, 1.0), 0.0);
        assert_eq!(clamp(1.5, 0.0, 1.0), 1.0);
    }

    #[test]
    fn lerp_halfway() {
        assert!((lerp(0.5, 1.0, 0.5) - 0.75).abs() < 1e-4);
    }

    #[test]
    fn offset_shrinks_to_zero() {
        assert!((calculate_current_offset(100.0, 0.25) - 75.0).abs() < 1e-4);
        assert!(calculate_current_offset(100.0, 1.0).abs() < 1e-4);
    }

    #[test]
    fn progress_table() {
        for (elapsed, duration, expected) in [
            (-100, 1000, 0.0),
            (0, 1000, 0.0),
            (1000, 1000, 1.0),
            (1500, 1000, 1.0),
            (500, 1000, 0.5),
        ] {
            let got = calculate_progress(elapsed, duration, EasingType::Linear);
            assert!((got - expected).abs() < 1e-4, "{elapsed}/{duration}: {got}");
        }
    }
}
