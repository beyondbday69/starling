//! The animators of `client/animator/`: widgets, list entries, containers, the menu
//! background, the title splash and the title logo. Each decides what [`Transform`] (or
//! opacity) an element gets right now; the bundle applies it.

use crate::category::WidgetCategory;
use crate::config::{EaseGuiConfig, LogoSettings};
use crate::easing::EasingType;
use crate::math::{clamp, lerp};
use crate::profile::{AnimationProfile, CascadeDirection};
use crate::state::{ScreenTracker, WidgetAnimationState};
use crate::transform::{Rect, Transform};

/// The virtual screen the cascade distances are measured in, so the cascade runs at the
/// same speed at any GUI scale and monitor resolution.
const BASELINE_WIDTH: f32 = 960.0;
const BASELINE_HEIGHT: f32 = 540.0;

/// `WidgetAnimator.getDistance`: how far an element is from where its cascade starts.
pub fn widget_distance(
    profile: &AnimationProfile,
    x: i32,
    y: i32,
    screen_w: i32,
    screen_h: i32,
) -> f32 {
    let (sw, sh) = (screen_w as f32, screen_h as f32);
    match profile.cascade_direction {
        CascadeDirection::TopToBottom => (y.max(0) as f32 / sh) * BASELINE_HEIGHT,
        CascadeDirection::BottomToTop => ((sh - y as f32).max(0.0) / sh) * BASELINE_HEIGHT,
        CascadeDirection::LeftToRight => (x.max(0) as f32 / sw) * BASELINE_WIDTH,
        CascadeDirection::RightToLeft => ((sw - x as f32).max(0.0) / sw) * BASELINE_WIDTH,
    }
}

/// Everything `WidgetAnimator.beginWidget` reads about the element and the screen.
#[derive(Clone, Copy, Debug)]
pub struct WidgetContext<'a> {
    pub screen_id: &'a str,
    pub category: WidgetCategory,
    pub rect: Rect,
    /// The widget's own alpha (`AbstractWidget.getAlpha`), usually 1.
    pub base_alpha: f32,
    /// GUI-scaled window size.
    pub screen_size: (i32, i32),
    /// A container screen is open: its widgets are animated as part of the container.
    pub in_container_screen: bool,
    /// An enclosing element is already animating (a container panel).
    pub parent_animation: bool,
}

/// `WidgetAnimator.beginWidget`. Updates the widget's clock and returns its transform.
pub fn begin_widget(
    config: &EaseGuiConfig,
    ctx: &WidgetContext<'_>,
    state: &mut WidgetAnimationState,
    tracker: &ScreenTracker,
    now: i64,
) -> Option<Transform> {
    if ctx.in_container_screen {
        return None;
    }
    let profile = config.profile_for(ctx.screen_id, ctx.category)?;

    update_state(ctx, profile, state, tracker, now);
    if tracker.is_resize_frame() || ctx.parent_animation {
        state.start_time = now - profile.duration as i64 - state.delay;
    }
    Transform::from_start(
        config,
        Some(profile),
        ctx.rect,
        state.start_time,
        state.delay,
        now,
        ctx.base_alpha,
    )
}

fn update_state(
    ctx: &WidgetContext<'_>,
    profile: &AnimationProfile,
    state: &mut WidgetAnimationState,
    tracker: &ScreenTracker,
    now: i64,
) {
    let frame = tracker.frame_id();
    // Not drawn last frame: it appeared again, so it animates again.
    if state.init && frame > state.last_render_frame + 1 {
        state.init = false;
    }
    if !state.init {
        state.init = true;
        state.start_time = now;
        let distance = widget_distance(
            profile,
            ctx.rect.x as i32,
            ctx.rect.y as i32,
            ctx.screen_size.0,
            ctx.screen_size.1,
        );
        state.delay = (distance * (profile.cascade_delay as f32 / 100.0)) as i64;
    }
    state.last_render_frame = frame;
}

/// `ListItemAnimator.beginListItems`: one transform for a list's rows, delayed by where
/// the list sits on the screen.
pub fn begin_list_items(
    config: &EaseGuiConfig,
    screen_id: &str,
    tracker: &mut ScreenTracker,
    rect: Rect,
    screen_size: (i32, i32),
    now: i64,
) -> Option<Transform> {
    let profile = config.profile_for(screen_id, WidgetCategory::ListEntry);
    let delay = profile
        .map(|p| list_delay(p, rect.y as i32, rect.x as i32, screen_size))
        .unwrap_or(0);
    let start = tracker.screen_open_time(now);
    Transform::from_start(config, profile, rect, start, delay, now, 1.0)
}

fn list_delay(profile: &AnimationProfile, top: i32, left: i32, (sw, sh): (i32, i32)) -> i64 {
    let distance = match profile.cascade_direction {
        CascadeDirection::TopToBottom => top as f32,
        CascadeDirection::BottomToTop => (sh as f32 - top as f32).max(0.0),
        CascadeDirection::LeftToRight => left as f32,
        CascadeDirection::RightToLeft => (sw as f32 - left as f32).max(0.0),
    };
    (distance * (profile.cascade_delay as f32 / 100.0)) as i64
}

/// `ContainerAnimator.beginContainer`: the panel of a container screen (with the recipe
/// book's, when it is open, folded into `bounds`).
pub fn begin_container(
    config: &EaseGuiConfig,
    screen_id: &str,
    tracker: &mut ScreenTracker,
    bounds: Rect,
    now: i64,
) -> Option<Transform> {
    if tracker.should_skip_container_animation() {
        return None;
    }
    let profile = config.profile_for(screen_id, WidgetCategory::Containers);
    let start = tracker.screen_open_time(now);
    Transform::from_start(config, profile, bounds, start, 0, now, 1.0)
}

/// `BackgroundAnimationTracker.getProgress`: how far the menu background (dimming and
/// blur) has faded in, eased.
pub fn background_progress(
    config: &EaseGuiConfig,
    tracker: &mut ScreenTracker,
    now: i64,
    skipped: bool,
) -> f32 {
    let duration = config.global.background_animation_duration;
    if duration == 0 || skipped {
        return 1.0;
    }
    let elapsed = tracker.screen_elapsed(now);
    let t = clamp(elapsed as f32 / duration as f32, 0.0, 1.0);
    config.global.background_animation_easing.ease(t)
}

/// `BackgroundAnimator.getAnimatedColor` on the alpha channel: the dimming alpha scaled
/// by the background's progress.
pub fn animated_alpha(original_alpha: u8, progress: f32) -> u8 {
    (original_alpha as f32 * progress).round().clamp(0.0, 255.0) as u8
}

/// `ScreenMixin.easegui$applyDimmingIntensity`: the alpha the player's dimming setting
/// asks for (`0.0..=1.0`).
pub fn dimming_alpha(intensity: f32) -> u8 {
    (intensity * 255.0).round().clamp(0.0, 255.0) as u8
}

/// What the title splash text does this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplashFrame {
    /// Not yet (the delay has not passed): draw nothing.
    Hidden,
    /// Draw as the game does, at this opacity (the enclosing scopes' alpha).
    Normal { opacity: f32 },
    /// Growing in: draw at this opacity and scale.
    Animating { opacity: f32, scale: f32 },
}

/// `SplashAnimator.getAnimatedParameters`.
pub fn splash_frame(
    config: &EaseGuiConfig,
    tracker: &mut ScreenTracker,
    now: i64,
    overlay_over_title: bool,
    parent_alpha: f32,
) -> SplashFrame {
    let splash = (config.global.enabled)
        .then(|| config.screens.get("title"))
        .flatten()
        .filter(|s| s.enabled)
        .and_then(|s| s.splash.as_ref())
        .filter(|s| s.enabled);
    let Some(splash) = splash else {
        return SplashFrame::Normal {
            opacity: parent_alpha,
        };
    };

    let start = tracker.title_actual_start_time(now, overlay_over_title);
    let elapsed = now - start - splash.splash_delay as i64;
    if elapsed <= 0 {
        return SplashFrame::Hidden;
    }
    if elapsed >= splash.splash_duration as i64 {
        return SplashFrame::Normal {
            opacity: parent_alpha,
        };
    }
    let raw = elapsed as f32 / splash.splash_duration as f32;
    let spatial = splash.splash_easing.map_or(raw, |e| e.ease(raw));
    let alpha_progress = EasingType::EaseOutCubic.ease(raw);
    SplashFrame::Animating {
        opacity: clamp(alpha_progress * parent_alpha, 0.0, 1.0),
        scale: spatial,
    }
}

/// The title logo is nine letter textures (`assets/easegui/textures/gui/title/letters`),
/// in this order.
pub const LOGO_LETTERS: [char; 9] = ['m', 'i', 'n', 'e', 't', 'f', 'a', 'r', 'c'];

/// The order the letters cascade in, M I N E C R A F T: `LOGICAL_INDICES[i]` is the
/// cascade position of `LOGO_LETTERS[i]`.
pub const LOGICAL_INDICES: [usize; 9] = [0, 1, 2, 3, 8, 7, 6, 5, 4];

/// `LogoAnimator.calculateCascadeDelay`.
pub fn logo_cascade_delay(profile: Option<&AnimationProfile>, logical_index: usize) -> i64 {
    let Some(p) = profile else { return 0 };
    let n = LOGO_LETTERS.len();
    match p.cascade_direction {
        CascadeDirection::LeftToRight => logical_index as i64 * p.cascade_delay as i64,
        CascadeDirection::RightToLeft => (n - 1 - logical_index) as i64 * p.cascade_delay as i64,
        CascadeDirection::TopToBottom | CascadeDirection::BottomToTop => 0,
    }
}

/// Milliseconds a letter has been animating: `elapsed` of the whole title less its own delay.
pub fn logo_letter_elapsed(
    profile: Option<&AnimationProfile>,
    letter: usize,
    title_start: i64,
    now: i64,
) -> i64 {
    now - title_start - logo_cascade_delay(profile, LOGICAL_INDICES[letter])
}

/// `LogoAnimator.getEditionElapsed`: the edition text waits for the last letter.
pub fn edition_elapsed(logo: &LogoSettings, title_start: i64, now: i64) -> i64 {
    let max_logo_delay = match (&logo.logo_profile, logo.animate_whole_text) {
        (Some(p), false) => match p.cascade_direction {
            CascadeDirection::LeftToRight | CascadeDirection::RightToLeft => {
                (LOGO_LETTERS.len() as i64 - 1) * p.cascade_delay as i64
            }
            CascadeDirection::TopToBottom | CascadeDirection::BottomToTop => 0,
        },
        _ => 0,
    };
    now - title_start - max_logo_delay
}

/// The logo is drawn only when animations and the title screen are on and it has settings.
pub fn logo_settings(config: &EaseGuiConfig) -> Option<&LogoSettings> {
    if !config.global.enabled {
        return None;
    }
    let title = config.screens.get("title")?;
    if !title.enabled {
        return None;
    }
    title.logo.as_ref()
}

/// Linear blend, re-exported so the bundle needs only this module for its frame maths.
pub fn blend(a: f32, b: f32, t: f32) -> f32 {
    lerp(a, b, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> EaseGuiConfig {
        EaseGuiConfig::default()
    }

    fn ctx<'a>(screen: &'a str, category: WidgetCategory, y: f32) -> WidgetContext<'a> {
        WidgetContext {
            screen_id: screen,
            category,
            rect: Rect::new(100.0, y, 200.0, 20.0),
            base_alpha: 1.0,
            screen_size: (480, 270),
            in_container_screen: false,
            parent_animation: false,
        }
    }

    #[test]
    fn distance_is_measured_in_the_virtual_960_by_540_screen() {
        let top_down = AnimationProfile::new().cascade_direction(CascadeDirection::TopToBottom);
        // Half way down a 270-high GUI is half of 540.
        assert!((widget_distance(&top_down, 0, 135, 480, 270) - 270.0).abs() < 1e-3);
        let bottom_up = AnimationProfile::new().cascade_direction(CascadeDirection::BottomToTop);
        assert!((widget_distance(&bottom_up, 0, 270, 480, 270) - 0.0).abs() < 1e-3);
        assert!((widget_distance(&bottom_up, 0, 0, 480, 270) - 540.0).abs() < 1e-3);
        let l2r = AnimationProfile::new().cascade_direction(CascadeDirection::LeftToRight);
        assert!((widget_distance(&l2r, 240, 0, 480, 270) - 480.0).abs() < 1e-3);
        let r2l = AnimationProfile::new().cascade_direction(CascadeDirection::RightToLeft);
        assert!((widget_distance(&r2l, 480, 0, 480, 270) - 0.0).abs() < 1e-3);
        // Off the top of the screen counts as the start.
        assert_eq!(widget_distance(&top_down, 0, -50, 480, 270), 0.0);
    }

    #[test]
    fn a_widget_starts_on_its_first_frame_and_is_at_rest_after_the_duration() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        tracker.increment_frame(480, 270);
        let mut state = WidgetAnimationState::default();
        let c = ctx("options", WidgetCategory::ButtonLike, 270.0); // bottom: BottomToTop distance 0

        let first = begin_widget(&config, &c, &mut state, &tracker, 10_000).unwrap();
        assert_eq!(state.start_time, 10_000);
        assert_eq!(state.delay, 0);
        assert!(first.alpha < 0.01); // invisible at the start
        assert!(first.offset[1] > 14.0); // still 15 px low

        tracker.increment_frame(480, 270);
        let mid = begin_widget(&config, &c, &mut state, &tracker, 10_200).unwrap();
        assert!(mid.alpha > first.alpha);

        tracker.increment_frame(480, 270);
        assert!(begin_widget(&config, &c, &mut state, &tracker, 10_400).is_none());
    }

    #[test]
    fn higher_buttons_wait_longer_in_the_default_bottom_to_top_cascade() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        tracker.increment_frame(480, 270);
        let (mut low, mut high) = (
            WidgetAnimationState::default(),
            WidgetAnimationState::default(),
        );
        begin_widget(
            &config,
            &ctx("options", WidgetCategory::ButtonLike, 250.0),
            &mut low,
            &tracker,
            0,
        );
        begin_widget(
            &config,
            &ctx("options", WidgetCategory::ButtonLike, 50.0),
            &mut high,
            &tracker,
            0,
        );
        assert!(high.delay > low.delay);
        // 45 ms per 100 virtual px: y=50 of 270 -> (220/270)*540 = 440 px -> 198 ms.
        assert_eq!(high.delay, 198);
    }

    #[test]
    fn a_widget_that_was_not_drawn_last_frame_animates_again() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        let mut state = WidgetAnimationState::default();
        let c = ctx("options", WidgetCategory::ButtonLike, 270.0);

        tracker.increment_frame(480, 270);
        begin_widget(&config, &c, &mut state, &tracker, 1000);
        // Three frames pass without it.
        for _ in 0..3 {
            tracker.increment_frame(480, 270);
        }
        begin_widget(&config, &c, &mut state, &tracker, 9000);
        assert_eq!(state.start_time, 9000);
    }

    #[test]
    fn resize_and_parent_animation_skip_straight_to_rest() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        tracker.increment_frame(480, 270);
        tracker.increment_frame(400, 225); // a resize
        let mut state = WidgetAnimationState::default();
        let c = ctx("options", WidgetCategory::ButtonLike, 100.0);
        assert!(begin_widget(&config, &c, &mut state, &tracker, 5000).is_none());

        let mut quiet = ScreenTracker::new();
        quiet.increment_frame(480, 270);
        let mut state = WidgetAnimationState::default();
        let mut under_container = c;
        under_container.parent_animation = true;
        assert!(begin_widget(&config, &under_container, &mut state, &quiet, 5000).is_none());
    }

    #[test]
    fn container_screens_and_excluded_widgets_are_left_alone() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        tracker.increment_frame(480, 270);
        let mut state = WidgetAnimationState::default();

        let mut c = ctx("anvil", WidgetCategory::ButtonLike, 100.0);
        c.in_container_screen = true;
        assert!(begin_widget(&config, &c, &mut state, &tracker, 0).is_none());

        let c = ctx("options", WidgetCategory::Excluded, 100.0);
        assert!(begin_widget(&config, &c, &mut state, &tracker, 0).is_none());
    }

    #[test]
    fn list_rows_cascade_by_the_lists_position() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        // ListEntry default direction is top to bottom, 45 ms per 100 px of GUI height.
        let at = begin_list_items(
            &config,
            "world_selection",
            &mut tracker,
            Rect::new(0.0, 100.0, 200.0, 100.0),
            (480, 270),
            1000,
        )
        .unwrap();
        assert!(at.alpha < 0.01); // 45 ms delay, so still at the start pose at the open instant
                                  // After duration + delay it is done: 350 + (100 * 45 / 100 = 45).
        assert!(begin_list_items(
            &config,
            "world_selection",
            &mut tracker,
            Rect::new(0.0, 100.0, 200.0, 100.0),
            (480, 270),
            1000 + 395
        )
        .is_none());
    }

    #[test]
    fn containers_animate_once_unless_moving_between_containers() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        tracker.on_screen_opened(false, true);
        let bounds = Rect::new(100.0, 50.0, 176.0, 166.0);
        assert!(begin_container(&config, "anvil", &mut tracker, bounds, 1000).is_some());
        assert!(begin_container(&config, "anvil", &mut tracker, bounds, 1250).is_none());

        tracker.on_screen_opened(true, true);
        assert!(begin_container(&config, "anvil", &mut tracker, bounds, 2000).is_none());
    }

    #[test]
    fn background_fades_in_over_its_duration() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        assert_eq!(background_progress(&config, &mut tracker, 1000, false), 0.0);
        let mid = background_progress(&config, &mut tracker, 1150, false);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(background_progress(&config, &mut tracker, 1300, false), 1.0);
        assert_eq!(background_progress(&config, &mut tracker, 1000, true), 1.0);

        let mut instant = cfg();
        instant.global.background_animation_duration = 0;
        assert_eq!(
            background_progress(&instant, &mut ScreenTracker::new(), 0, false),
            1.0
        );
    }

    #[test]
    fn dimming_and_background_alpha() {
        assert_eq!(dimming_alpha(0.20), 51);
        assert_eq!(dimming_alpha(0.0), 0);
        assert_eq!(dimming_alpha(1.5), 255);
        assert_eq!(animated_alpha(200, 0.5), 100);
        assert_eq!(animated_alpha(200, 1.0), 200);
        assert_eq!(animated_alpha(200, 0.0), 0);
    }

    #[test]
    fn splash_hides_grows_then_settles() {
        let config = cfg();
        let mut tracker = ScreenTracker::new();
        // Title opened at 1000: 500 ms delay, 500 ms duration.
        assert_eq!(
            splash_frame(&config, &mut tracker, 1000, false, 1.0),
            SplashFrame::Hidden
        );
        assert_eq!(
            splash_frame(&config, &mut tracker, 1500, false, 1.0),
            SplashFrame::Hidden
        );
        match splash_frame(&config, &mut tracker, 1750, false, 1.0) {
            SplashFrame::Animating { opacity, scale } => {
                assert!(opacity > 0.0 && opacity < 1.0);
                assert!(scale > 0.0);
            }
            other => panic!("expected Animating, got {other:?}"),
        }
        assert_eq!(
            splash_frame(&config, &mut tracker, 2000, false, 0.8),
            SplashFrame::Normal { opacity: 0.8 }
        );
    }

    #[test]
    fn splash_is_plain_when_off() {
        let mut config = cfg();
        config
            .screens
            .get_mut("title")
            .unwrap()
            .splash
            .as_mut()
            .unwrap()
            .enabled = false;
        let mut tracker = ScreenTracker::new();
        assert_eq!(
            splash_frame(&config, &mut tracker, 1000, false, 1.0),
            SplashFrame::Normal { opacity: 1.0 }
        );
        let mut config = cfg();
        config.global.enabled = false;
        assert_eq!(
            splash_frame(&config, &mut ScreenTracker::new(), 1000, false, 1.0),
            SplashFrame::Normal { opacity: 1.0 }
        );
    }

    #[test]
    fn logo_letters_cascade_in_minecraft_order() {
        let profile = cfg().screens["title"]
            .logo
            .as_ref()
            .unwrap()
            .logo_profile
            .clone();
        let p = profile.as_ref();
        // Texture order m i n e t f a r c; cascade order M I N E C R A F T.
        let delays: Vec<i64> = (0..9).map(|i| logo_letter_elapsed(p, i, 0, 1000)).collect();
        // 60 ms per letter, left to right: m is first, t (texture index 4) is last.
        assert_eq!(delays[0], 1000); // m: logical 0
        assert_eq!(delays[1], 940); // i: logical 1
        assert_eq!(delays[4], 1000 - 8 * 60); // t: logical 8
        assert_eq!(delays[8], 1000 - 4 * 60); // c: logical 4
    }

    #[test]
    fn right_to_left_and_vertical_cascades() {
        let rtl = AnimationProfile::new()
            .cascade_direction(CascadeDirection::RightToLeft)
            .cascade_delay(10);
        assert_eq!(logo_cascade_delay(Some(&rtl), 0), 80);
        assert_eq!(logo_cascade_delay(Some(&rtl), 8), 0);
        let vertical = AnimationProfile::new()
            .cascade_direction(CascadeDirection::TopToBottom)
            .cascade_delay(10);
        assert_eq!(logo_cascade_delay(Some(&vertical), 5), 0);
        assert_eq!(logo_cascade_delay(None, 5), 0);
    }

    #[test]
    fn edition_text_waits_for_the_last_letter() {
        let config = cfg();
        let logo = config.screens["title"].logo.as_ref().unwrap();
        // 8 gaps x 60 ms.
        assert_eq!(edition_elapsed(logo, 0, 1000), 1000 - 480);
        let mut whole = logo.clone();
        whole.animate_whole_text = true;
        assert_eq!(edition_elapsed(&whole, 0, 1000), 1000);
    }

    #[test]
    fn logo_needs_animations_and_the_title_screen_on() {
        let mut config = cfg();
        assert!(logo_settings(&config).is_some());
        config.screens.get_mut("title").unwrap().enabled = false;
        assert!(logo_settings(&config).is_none());
        let mut config = cfg();
        config.global.enabled = false;
        assert!(logo_settings(&config).is_none());
    }
}
