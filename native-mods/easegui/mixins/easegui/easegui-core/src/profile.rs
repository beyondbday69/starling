//! `AnimationProfile.java`, `PivotPoint.java` and `CascadeDirection.java`.

use crate::easing::EasingType;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Which point of an element it grows from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PivotPoint {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    #[default]
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl PivotPoint {
    fn factors(self) -> (f32, f32) {
        match self {
            PivotPoint::TopLeft => (0.0, 0.0),
            PivotPoint::TopCenter => (0.5, 0.0),
            PivotPoint::TopRight => (1.0, 0.0),
            PivotPoint::CenterLeft => (0.0, 0.5),
            PivotPoint::Center => (0.5, 0.5),
            PivotPoint::CenterRight => (1.0, 0.5),
            PivotPoint::BottomLeft => (0.0, 1.0),
            PivotPoint::BottomCenter => (0.5, 1.0),
            PivotPoint::BottomRight => (1.0, 1.0),
        }
    }

    pub fn x(self, x: f32, width: f32) -> f32 {
        x + width * self.factors().0
    }

    pub fn y(self, y: f32, height: f32) -> f32 {
        y + height * self.factors().1
    }
}

/// The direction the cascade delay grows in across the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CascadeDirection {
    #[default]
    TopToBottom,
    BottomToTop,
    LeftToRight,
    RightToLeft,
}

/// One element's animation: where it starts from and how it gets to rest.
///
/// The builder methods take and return `self`. Where the Java builder throws on a
/// bad value (alpha outside 0..1), this one clamps instead; durations and delays are
/// unsigned so they cannot be negative.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimationProfile {
    pub enabled: bool,
    /// Milliseconds.
    pub duration: u64,
    pub initial_offset: Vec2,
    pub initial_scale: Vec2,
    pub initial_alpha: f32,
    /// Milliseconds per 100 virtual pixels of distance (see `animator::widget_distance`).
    pub cascade_delay: u64,
    pub pivot: PivotPoint,
    pub easing: EasingType,
    pub cascade_direction: CascadeDirection,
}

impl Default for AnimationProfile {
    fn default() -> Self {
        Self {
            enabled: true,
            duration: 400,
            initial_offset: Vec2::new(0.0, 0.0),
            initial_scale: Vec2::new(1.0, 1.0),
            initial_alpha: 0.0,
            cascade_delay: 0,
            pivot: PivotPoint::Center,
            easing: EasingType::EaseOutQuad,
            cascade_direction: CascadeDirection::TopToBottom,
        }
    }
}

impl AnimationProfile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn duration(mut self, ms: u64) -> Self {
        self.duration = ms;
        self
    }

    pub fn initial_offset(mut self, x: f32, y: f32) -> Self {
        self.initial_offset = Vec2::new(x, y);
        self
    }

    pub fn initial_offset_x(mut self, x: f32) -> Self {
        self.initial_offset.x = x;
        self
    }

    pub fn initial_offset_y(mut self, y: f32) -> Self {
        self.initial_offset.y = y;
        self
    }

    pub fn initial_alpha(mut self, alpha: f32) -> Self {
        self.initial_alpha = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn initial_scale(mut self, scale: f32) -> Self {
        self.initial_scale = Vec2::new(scale, scale);
        self
    }

    pub fn initial_scale_xy(mut self, x: f32, y: f32) -> Self {
        self.initial_scale = Vec2::new(x, y);
        self
    }

    pub fn cascade_delay(mut self, ms: u64) -> Self {
        self.cascade_delay = ms;
        self
    }

    pub fn pivot(mut self, pivot: PivotPoint) -> Self {
        self.pivot = pivot;
        self
    }

    pub fn easing(mut self, easing: EasingType) -> Self {
        self.easing = easing;
        self
    }

    pub fn cascade_direction(mut self, direction: CascadeDirection) -> Self {
        self.cascade_direction = direction;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_java_constructor() {
        let p = AnimationProfile::default();
        assert!(p.enabled);
        assert_eq!(p.duration, 400);
        assert_eq!(p.initial_scale, Vec2::new(1.0, 1.0));
        assert_eq!(p.initial_alpha, 0.0);
        assert_eq!(p.pivot, PivotPoint::Center);
        assert_eq!(p.easing, EasingType::EaseOutQuad);
        assert_eq!(p.cascade_direction, CascadeDirection::TopToBottom);
    }

    #[test]
    fn pivot_points() {
        assert_eq!(PivotPoint::TopLeft.x(10.0, 100.0), 10.0);
        assert_eq!(PivotPoint::Center.x(10.0, 100.0), 60.0);
        assert_eq!(PivotPoint::BottomRight.y(20.0, 40.0), 60.0);
        assert_eq!(PivotPoint::CenterLeft.y(20.0, 40.0), 40.0);
    }

    #[test]
    fn alpha_is_clamped() {
        assert_eq!(
            AnimationProfile::new().initial_alpha(2.0).initial_alpha,
            1.0
        );
        assert_eq!(
            AnimationProfile::new().initial_alpha(-1.0).initial_alpha,
            0.0
        );
    }

    #[test]
    fn missing_json_fields_take_the_constructor_defaults() {
        // initial_scale in particular must come back as 1,1 rather than 0,0.
        let p: AnimationProfile = serde_json::from_str(r#"{"duration": 250}"#).unwrap();
        assert_eq!(p.duration, 250);
        assert_eq!(p.initial_scale, Vec2::new(1.0, 1.0));
        assert!(p.enabled);
    }

    #[test]
    fn json_uses_snake_case_names_like_gson() {
        let p = AnimationProfile::new()
            .initial_offset_y(15.0)
            .cascade_direction(CascadeDirection::BottomToTop)
            .pivot(PivotPoint::TopCenter);
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["initial_offset"]["y"], 15.0);
        assert_eq!(v["cascade_direction"], "bottom_to_top");
        assert_eq!(v["pivot"], "top_center");
    }
}
