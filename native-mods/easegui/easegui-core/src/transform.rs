//! `AnimationSystem.java` and `AnimationScope.java`.
//!
//! The Java mod animates by pushing a translate / scale / translate onto the GUI's pose
//! stack around a draw call. Starling's menus are batches of vertices, so the same
//! result is a [`Transform`] applied to the vertices the draw call added: the bundle
//! notes the batch length before the call and maps `vertices[start..]` after it.
//! Nested scopes compose the way pose-stack pushes do, innermost applied first.

use crate::config::EaseGuiConfig;
use crate::easing::EasingType;
use crate::math::{calculate_current_offset, clamp, lerp};
use crate::profile::AnimationProfile;

/// An element's rectangle in GUI pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// What an animated element looks like at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub pivot: [f32; 2],
    /// Multiplies the alpha of everything drawn inside.
    pub alpha: f32,
}

/// `AnimationScope.MIN_SCALE`: a scale of 0 would collapse the element to a point.
pub const MIN_SCALE: f32 = 0.001;

impl Transform {
    pub const IDENTITY: Transform = Transform {
        offset: [0.0, 0.0],
        scale: [1.0, 1.0],
        pivot: [0.0, 0.0],
        alpha: 1.0,
    };

    /// `AnimationScope.pushTransforms`: translate(offset + pivot), scale, translate(-pivot).
    pub fn new(offset: [f32; 2], scale: [f32; 2], pivot: [f32; 2], alpha: f32) -> Self {
        Transform {
            offset,
            scale: [clamp_scale(scale[0]), clamp_scale(scale[1])],
            pivot,
            alpha,
        }
    }

    /// Where a point drawn at `p` ends up.
    pub fn map_point(&self, p: [f32; 2]) -> [f32; 2] {
        [
            self.offset[0] + self.pivot[0] + self.scale[0] * (p[0] - self.pivot[0]),
            self.offset[1] + self.pivot[1] + self.scale[1] * (p[1] - self.pivot[1]),
        ]
    }

    pub fn is_identity(&self) -> bool {
        self.offset == [0.0, 0.0] && self.scale == [1.0, 1.0] && self.alpha == 1.0
    }

    /// `AnimationSystem.begin` from linear progress (`0..=1`, not yet eased):
    /// spatial changes follow the profile's easing, alpha always follows ease-out-cubic.
    ///
    /// `None` when the profile is missing or off, or animations are off globally: the
    /// element draws as it is (`AnimationScope.NO_OP`).
    pub fn from_progress(
        config: &EaseGuiConfig,
        profile: Option<&AnimationProfile>,
        rect: Rect,
        raw_progress: f32,
        base_alpha: f32,
    ) -> Option<Transform> {
        let profile = profile?;
        if !config.global.enabled || !profile.enabled {
            return None;
        }
        let raw = clamp(raw_progress, 0.0, 1.0);
        let spatial = profile.easing.ease(raw);
        let alpha_progress = EasingType::EaseOutCubic.ease(raw);
        let alpha = clamp(
            base_alpha * lerp(profile.initial_alpha, 1.0, alpha_progress),
            0.0,
            1.0,
        );
        Some(Transform::new(
            [
                calculate_current_offset(profile.initial_offset.x, spatial),
                calculate_current_offset(profile.initial_offset.y, spatial),
            ],
            [
                lerp(profile.initial_scale.x, 1.0, spatial),
                lerp(profile.initial_scale.y, 1.0, spatial),
            ],
            [
                profile.pivot.x(rect.x, rect.width),
                profile.pivot.y(rect.y, rect.height),
            ],
            alpha,
        ))
    }

    /// `AnimationSystem.begin` from elapsed milliseconds: `None` once `elapsed` has
    /// reached the profile's duration (the element is at rest).
    pub fn from_elapsed(
        config: &EaseGuiConfig,
        profile: Option<&AnimationProfile>,
        rect: Rect,
        elapsed: i64,
        base_alpha: f32,
    ) -> Option<Transform> {
        let p = profile?;
        if elapsed >= p.duration as i64 {
            return None;
        }
        let raw = if elapsed <= 0 {
            0.0
        } else {
            (elapsed as f32 / p.duration as f32).min(1.0)
        };
        Transform::from_progress(config, Some(p), rect, raw, base_alpha)
    }

    /// `AnimationSystem.begin` from a start time and a delay.
    pub fn from_start(
        config: &EaseGuiConfig,
        profile: Option<&AnimationProfile>,
        rect: Rect,
        start_time: i64,
        delay: i64,
        now: i64,
        base_alpha: f32,
    ) -> Option<Transform> {
        Transform::from_elapsed(config, profile, rect, now - start_time - delay, base_alpha)
    }

    /// `AnimationSystem.beginPivotScale`.
    pub fn pivot_scale(pivot: [f32; 2], scale: f32, alpha: f32) -> Transform {
        Transform::new([0.0, 0.0], [scale, scale], pivot, alpha)
    }

    /// `AnimationSystem.beginAlphaOnly`.
    pub fn alpha_only(alpha: f32) -> Transform {
        Transform {
            alpha,
            ..Transform::IDENTITY
        }
    }
}

fn clamp_scale(scale: f32) -> f32 {
    scale.abs().max(MIN_SCALE)
}

/// Multiply the alpha of a packed colour by `alpha` (`0.0..=1.0`). Horizon's HUD packs
/// colours as `a << 24 | b << 16 | g << 8 | r`.
pub fn scale_alpha_abgr(color: u32, alpha: f32) -> u32 {
    let a = (color >> 24) as f32;
    let scaled = (a * alpha.clamp(0.0, 1.0)).round() as u32;
    (color & 0x00FF_FFFF) | (scaled << 24)
}

/// `AnimationContext.getCurrentAlpha` over a stack of scopes: the product of their alphas.
pub fn combined_alpha(stack: &[Transform]) -> f32 {
    stack.iter().map(|t| t.alpha).product()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::PivotPoint;

    fn cfg() -> EaseGuiConfig {
        EaseGuiConfig::default()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn identity_leaves_points_alone() {
        assert_eq!(Transform::IDENTITY.map_point([12.0, 34.0]), [12.0, 34.0]);
        assert!(Transform::IDENTITY.is_identity());
    }

    #[test]
    fn scaling_about_a_pivot_keeps_the_pivot_fixed() {
        let t = Transform::new([0.0, 0.0], [0.5, 0.5], [100.0, 50.0], 1.0);
        assert_eq!(t.map_point([100.0, 50.0]), [100.0, 50.0]);
        // A corner 40 px right of the pivot lands 20 px right of it.
        assert_eq!(t.map_point([140.0, 50.0]), [120.0, 50.0]);
    }

    #[test]
    fn offset_moves_everything() {
        let t = Transform::new([0.0, 15.0], [1.0, 1.0], [0.0, 0.0], 1.0);
        assert_eq!(t.map_point([10.0, 10.0]), [10.0, 25.0]);
    }

    #[test]
    fn scale_never_collapses_to_zero() {
        let t = Transform::new([0.0, 0.0], [0.0, -2.0], [0.0, 0.0], 1.0);
        assert_eq!(t.scale, [MIN_SCALE, 2.0]);
    }

    #[test]
    fn progress_endpoints_follow_the_profile() {
        let profile = AnimationProfile::new()
            .initial_offset_y(15.0)
            .initial_scale(0.8)
            .initial_alpha(0.25)
            .easing(EasingType::Linear)
            .pivot(PivotPoint::TopLeft);
        let rect = Rect::new(10.0, 20.0, 200.0, 20.0);

        let start = Transform::from_progress(&cfg(), Some(&profile), rect, 0.0, 1.0).unwrap();
        assert!(close(start.offset[1], 15.0));
        assert!(close(start.scale[0], 0.8));
        assert!(close(start.alpha, 0.25));
        assert_eq!(start.pivot, [10.0, 20.0]);

        let end = Transform::from_progress(&cfg(), Some(&profile), rect, 1.0, 1.0).unwrap();
        assert!(close(end.offset[1], 0.0));
        assert!(close(end.scale[0], 1.0));
        assert!(close(end.alpha, 1.0));
    }

    #[test]
    fn alpha_always_uses_ease_out_cubic_whatever_the_easing() {
        let profile = AnimationProfile::new()
            .initial_alpha(0.0)
            .easing(EasingType::Linear);
        let t = Transform::from_progress(
            &cfg(),
            Some(&profile),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            0.5,
            1.0,
        )
        .unwrap();
        assert!(close(t.alpha, 0.875)); // 1 - (1 - 0.5)^3
    }

    #[test]
    fn base_alpha_scales_the_result() {
        let profile = AnimationProfile::new().initial_alpha(0.0);
        let t = Transform::from_progress(
            &cfg(),
            Some(&profile),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            1.0,
            0.5,
        )
        .unwrap();
        assert!(close(t.alpha, 0.5));
    }

    #[test]
    fn no_animation_when_off_missing_or_over() {
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        let profile = AnimationProfile::new().duration(400);
        assert!(Transform::from_progress(&cfg(), None, rect, 0.5, 1.0).is_none());

        let off = AnimationProfile::new().enabled(false);
        assert!(Transform::from_progress(&cfg(), Some(&off), rect, 0.5, 1.0).is_none());

        let mut disabled = cfg();
        disabled.global.enabled = false;
        assert!(Transform::from_progress(&disabled, Some(&profile), rect, 0.5, 1.0).is_none());

        // elapsed == duration: at rest.
        assert!(Transform::from_elapsed(&cfg(), Some(&profile), rect, 400, 1.0).is_none());
        assert!(Transform::from_elapsed(&cfg(), Some(&profile), rect, 399, 1.0).is_some());
    }

    #[test]
    fn waiting_for_a_delay_holds_the_start_pose() {
        let profile = AnimationProfile::new().duration(400).initial_alpha(0.0);
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        // 1000 ms start, 200 ms delay, now 1100: still 100 ms early.
        let t = Transform::from_start(&cfg(), Some(&profile), rect, 1000, 200, 1100, 1.0).unwrap();
        assert!(close(t.alpha, 0.0));
        // 200 ms into it.
        let mid =
            Transform::from_start(&cfg(), Some(&profile), rect, 1000, 200, 1400, 1.0).unwrap();
        assert!(mid.alpha > 0.0 && mid.alpha < 1.0);
    }

    #[test]
    fn alpha_scaling_touches_only_the_alpha_byte() {
        // 0xAABBGGRR with alpha 200 (0xC8).
        let color = 0xC8_11_22_33;
        assert_eq!(scale_alpha_abgr(color, 0.5), 0x64_11_22_33);
        assert_eq!(scale_alpha_abgr(color, 1.0), color);
        assert_eq!(scale_alpha_abgr(color, 0.0), 0x00_11_22_33);
        assert_eq!(scale_alpha_abgr(color, 2.0), color);
        assert_eq!(scale_alpha_abgr(u32::MAX, 0.25), 0x40_FF_FF_FF);
    }

    #[test]
    fn nested_scopes_multiply_alpha() {
        let stack = [Transform::alpha_only(0.5), Transform::alpha_only(0.5)];
        assert!(close(combined_alpha(&stack), 0.25));
        assert!(close(combined_alpha(&[]), 1.0));
    }
}
