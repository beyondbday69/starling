//! The easing curves of `EasingType.java`. Each maps `t` in `0..=1` to a progress that
//! is 0 at 0 and 1 at 1 (it may leave `0..=1` in between: back and elastic overshoot).

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EasingType {
    Linear,
    EaseInQuad,
    #[default]
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseOutQuint,
    EaseOutExpo,
    EaseInBack,
    EaseOutBack,
    EaseOutElastic,
    EaseOutBounce,
}

impl EasingType {
    pub const ALL: [EasingType; 13] = [
        EasingType::Linear,
        EasingType::EaseInQuad,
        EasingType::EaseOutQuad,
        EasingType::EaseInOutQuad,
        EasingType::EaseInCubic,
        EasingType::EaseOutCubic,
        EasingType::EaseInOutCubic,
        EasingType::EaseOutQuint,
        EasingType::EaseOutExpo,
        EasingType::EaseInBack,
        EasingType::EaseOutBack,
        EasingType::EaseOutElastic,
        EasingType::EaseOutBounce,
    ];

    pub fn ease(self, t: f32) -> f32 {
        match self {
            EasingType::Linear => t,
            EasingType::EaseInQuad => t * t,
            EasingType::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            EasingType::EaseInOutQuad => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
            EasingType::EaseInCubic => t * t * t,
            EasingType::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            EasingType::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            EasingType::EaseOutQuint => 1.0 - (1.0 - t).powi(5),
            EasingType::EaseOutExpo => {
                if t == 1.0 {
                    1.0
                } else {
                    1.0 - 2f32.powf(-10.0 * t)
                }
            }
            EasingType::EaseInBack => {
                let c1 = 1.70158f32;
                let c3 = c1 + 1.0;
                c3 * t * t * t - c1 * t * t
            }
            EasingType::EaseOutBack => {
                let c1 = 1.70158f32;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            EasingType::EaseOutElastic => {
                if t == 0.0 {
                    return 0.0;
                }
                if t == 1.0 {
                    return 1.0;
                }
                let c4 = (2.0 * PI) / 3.0;
                2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
            }
            EasingType::EaseOutBounce => {
                let n1 = 7.5625f32;
                let d1 = 2.75f32;
                if t < 1.0 / d1 {
                    n1 * t * t
                } else if t < 2.0 / d1 {
                    let t2 = t - 1.5 / d1;
                    n1 * t2 * t2 + 0.75
                } else if t < 2.5 / d1 {
                    let t2 = t - 2.25 / d1;
                    n1 * t2 * t2 + 0.9375
                } else {
                    let t2 = t - 2.625 / d1;
                    n1 * t2 * t2 + 0.984375
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_easing_starts_at_zero() {
        for e in EasingType::ALL {
            assert!(e.ease(0.0).abs() < 1e-4, "{e:?} at 0 = {}", e.ease(0.0));
        }
    }

    #[test]
    fn every_easing_ends_at_one() {
        for e in EasingType::ALL {
            assert!(
                (e.ease(1.0) - 1.0).abs() < 1e-4,
                "{e:?} at 1 = {}",
                e.ease(1.0)
            );
        }
    }

    #[test]
    fn known_midpoints() {
        // Values worked out by hand from the formulas, not from this code.
        assert!((EasingType::Linear.ease(0.5) - 0.5).abs() < 1e-6);
        assert!((EasingType::EaseInQuad.ease(0.5) - 0.25).abs() < 1e-6);
        assert!((EasingType::EaseOutQuad.ease(0.5) - 0.75).abs() < 1e-6);
        assert!((EasingType::EaseInOutQuad.ease(0.5) - 0.5).abs() < 1e-6);
        assert!((EasingType::EaseInCubic.ease(0.5) - 0.125).abs() < 1e-6);
        assert!((EasingType::EaseOutCubic.ease(0.5) - 0.875).abs() < 1e-6);
        assert!((EasingType::EaseOutQuint.ease(0.5) - 0.96875).abs() < 1e-6);
        assert!((EasingType::EaseOutExpo.ease(0.5) - (1.0 - 1.0 / 32.0)).abs() < 1e-6);
    }

    #[test]
    fn back_overshoots_and_bounce_does_not() {
        assert!(EasingType::EaseOutBack.ease(0.7) > 1.0);
        assert!(EasingType::EaseInBack.ease(0.2) < 0.0);
        for i in 0..=100 {
            let v = EasingType::EaseOutBounce.ease(i as f32 / 100.0);
            assert!((0.0..=1.0 + 1e-4).contains(&v));
        }
    }

    #[test]
    fn serde_names_are_lowercase_snake() {
        assert_eq!(
            serde_json::to_string(&EasingType::EaseOutBack).unwrap(),
            "\"ease_out_back\""
        );
        assert_eq!(
            serde_json::to_string(&EasingType::EaseInOutQuad).unwrap(),
            "\"ease_in_out_quad\""
        );
        let e: EasingType = serde_json::from_str("\"linear\"").unwrap();
        assert_eq!(e, EasingType::Linear);
    }
}
