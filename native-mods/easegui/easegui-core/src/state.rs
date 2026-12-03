//! `ScreenStateTracker.java`, `BackgroundAnimationTracker.java` and
//! `WidgetAnimationState.java`.
//!
//! The Java mod keeps these in statics and on each widget object. Here the screen state
//! is a value the bundle owns, and a widget is identified by a [`WidgetKey`] because
//! Starling draws menus with functions, not widget objects.

use std::collections::HashMap;

/// Frames a resize keeps widgets from replaying their animation.
const RESIZE_GRACE_FRAMES: u32 = 3;

#[derive(Clone, Debug)]
pub struct ScreenTracker {
    screen_open_time: Option<i64>,
    last_tracked_session_time: i64,
    title_actual_start_time: i64,
    frame_id: i64,
    resize_grace_frames: u32,
    last_size: Option<(i32, i32)>,
    skip_container_animation: bool,
}

impl Default for ScreenTracker {
    fn default() -> Self {
        Self {
            screen_open_time: None,
            last_tracked_session_time: -1,
            title_actual_start_time: -1,
            frame_id: 0,
            resize_grace_frames: 0,
            last_size: None,
            skip_container_animation: false,
        }
    }
}

impl ScreenTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// `onScreenTransition` for a screen that opened. `previous_was_container_drawn` is
    /// true when the screen it replaces was a container screen that had been drawn: going
    /// from one container to another does not replay the container animation.
    pub fn on_screen_opened(&mut self, previous_was_container_drawn: bool, new_is_container: bool) {
        self.skip_container_animation = previous_was_container_drawn && new_is_container;
        self.screen_open_time = None;
        self.resize_grace_frames = 0;
    }

    /// The moment the current screen first drew (set lazily, as in Java).
    pub fn screen_open_time(&mut self, now: i64) -> i64 {
        *self.screen_open_time.get_or_insert(now)
    }

    pub fn screen_elapsed(&mut self, now: i64) -> i64 {
        now - self.screen_open_time(now)
    }

    /// Call once a frame with the GUI-scaled window size.
    pub fn increment_frame(&mut self, width: i32, height: i32) {
        self.frame_id += 1;
        if let Some(last) = self.last_size {
            if last != (width, height) {
                self.resize_grace_frames = RESIZE_GRACE_FRAMES;
            }
        }
        self.last_size = Some((width, height));
        if self.resize_grace_frames > 0 {
            self.resize_grace_frames -= 1;
        }
    }

    pub fn frame_id(&self) -> i64 {
        self.frame_id
    }

    pub fn is_resize_frame(&self) -> bool {
        self.resize_grace_frames > 0
    }

    pub fn should_skip_container_animation(&self) -> bool {
        self.skip_container_animation
    }

    /// `getTitleActualStartTime`: when the title screen's animation began. Opening the
    /// friends overlay over the title (`overlay_over_title`) does not restart it.
    pub fn title_actual_start_time(&mut self, now: i64, overlay_over_title: bool) -> i64 {
        let open = self.screen_open_time(now);
        if !overlay_over_title && self.last_tracked_session_time != open {
            self.last_tracked_session_time = open;
            self.title_actual_start_time = now;
        }
        self.title_actual_start_time
    }
}

/// One widget's animation clock (`WidgetAnimationState`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetAnimationState {
    pub start_time: i64,
    pub delay: i64,
    pub init: bool,
    pub last_render_frame: i64,
}

impl Default for WidgetAnimationState {
    fn default() -> Self {
        Self {
            start_time: -1,
            delay: 0,
            init: false,
            last_render_frame: -1,
        }
    }
}

/// What identifies a widget between frames: the screen it is on and its rectangle.
/// A widget that moves starts again, which the resize grace period covers for a window
/// resize.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetKey {
    pub screen: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Every widget's state, with the ones no longer drawn dropped.
#[derive(Default)]
pub struct WidgetStates {
    map: HashMap<WidgetKey, WidgetAnimationState>,
}

impl WidgetStates {
    pub fn get_mut(&mut self, key: WidgetKey) -> &mut WidgetAnimationState {
        self.map.entry(key).or_default()
    }

    /// Drop the states of widgets not drawn for `older_than` frames.
    pub fn prune(&mut self, current_frame: i64, older_than: i64) {
        self.map
            .retain(|_, s| current_frame - s.last_render_frame <= older_than);
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_time_is_set_on_first_use_and_reset_per_screen() {
        let mut t = ScreenTracker::new();
        assert_eq!(t.screen_open_time(1000), 1000);
        assert_eq!(t.screen_open_time(2000), 1000);
        assert_eq!(t.screen_elapsed(2500), 1500);
        t.on_screen_opened(false, false);
        assert_eq!(t.screen_open_time(3000), 3000);
    }

    #[test]
    fn resize_grace_lasts_three_frames_after_a_size_change() {
        let mut t = ScreenTracker::new();
        t.increment_frame(960, 540);
        assert!(!t.is_resize_frame());
        t.increment_frame(800, 450); // changed: grace 3, then this frame uses one
        assert!(t.is_resize_frame());
        t.increment_frame(800, 450);
        assert!(t.is_resize_frame());
        t.increment_frame(800, 450);
        assert!(!t.is_resize_frame());
    }

    #[test]
    fn frame_ids_count_up() {
        let mut t = ScreenTracker::new();
        t.increment_frame(1, 1);
        t.increment_frame(1, 1);
        assert_eq!(t.frame_id(), 2);
    }

    #[test]
    fn container_to_container_skips_the_animation() {
        let mut t = ScreenTracker::new();
        t.on_screen_opened(true, true);
        assert!(t.should_skip_container_animation());
        t.on_screen_opened(false, true);
        assert!(!t.should_skip_container_animation());
        t.on_screen_opened(true, false);
        assert!(!t.should_skip_container_animation());
    }

    #[test]
    fn title_start_restarts_with_each_session_but_not_for_an_overlay() {
        let mut t = ScreenTracker::new();
        assert_eq!(t.title_actual_start_time(1000, false), 1000);
        assert_eq!(t.title_actual_start_time(1500, false), 1000);
        t.on_screen_opened(false, false);
        // A new session, but the friends overlay is what is drawing: keep the old start.
        assert_eq!(t.title_actual_start_time(2000, true), 1000);
        assert_eq!(t.title_actual_start_time(2100, false), 2100);
    }

    #[test]
    fn widget_states_are_pruned_when_not_drawn() {
        let mut s = WidgetStates::default();
        let a = WidgetKey {
            screen: 1,
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let b = WidgetKey {
            screen: 1,
            x: 0,
            y: 20,
            width: 10,
            height: 10,
        };
        s.get_mut(a).last_render_frame = 100;
        s.get_mut(b).last_render_frame = 10;
        s.prune(101, 30);
        assert_eq!(s.len(), 1);
        assert_eq!(s.get_mut(a).last_render_frame, 100);
    }
}
