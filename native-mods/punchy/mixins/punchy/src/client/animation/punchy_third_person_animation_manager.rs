//! Port of `punchy.client.animation.PunchyThirdPersonAnimationManager`
//! (Stage 4a): the third-person clip set and the handler that plays it.
//!
//! Java keeps this as statics: a clip map loaded only from
//! `player_3_p.animation.json` (Stage 1's
//! `PunchyThirdPersonAnimationLoader`, whose output is the engine's
//! `third_person` registry) and one `PoseHandler`. Behaviour, per tick:
//!
//! - Unless a manual clip is playing (see `play_manual`), the handler
//!   *syncs with first person*: it takes the first-person handler's
//!   current clip name and plays the third-person clip of the same
//!   name, with the first-person handler's active arm, its force-looping
//!   flag, the speed multiplier of the *first-person* clip, and the
//!   third-person clip's own hold-on-last-frame. A first-person clip
//!   with no third-person namesake stops the third-person handler with
//!   a blend-out. (The shipped third-person set has exactly one clip,
//!   `say_hi`, which the first-person set never plays — so in practice
//!   the sync path idles until a resource pack adds namesakes, exactly
//!   as in Java.)
//! - The handler ticks at the fixed 0.05 step with the shared animation
//!   speed, like Java's `POSE_HANDLER.tick(0.05F, ANIMATION_SPEED)`.
//!
//! The matrices this handler produces are computed per frame by the
//! engine (`third_person_frame`) and stored for the debug surface; the
//! pose-*application* boundary is Stage 4b (no host render-pose hook
//! exists yet — see STAGE4_NOTES.md).

use std::collections::HashMap;
use std::rc::Rc;

use super::data::animation_clip::AnimationClip;
use super::pose_handler::PoseHandler;
use super::punchy_animation_manager::{ClipRegistry, clip_speed_multiplier};

/// The third-person animation manager: Java's statics as one struct the
/// engine owns.
pub struct PunchyThirdPersonAnimationManager {
    /// Java's `POSE_HANDLER`.
    pub pose_handler: PoseHandler,
    /// Java's `ALL_CLIPS`, as the shared registry type.
    registry: ClipRegistry,
    /// Java's `lastSourceClip`.
    last_source_clip: Option<String>,
    /// Java's `manualClipName`.
    manual_clip_name: Option<String>,
}

impl PunchyThirdPersonAnimationManager {
    pub fn new(registry: ClipRegistry) -> Self {
        let mut pose_handler = PoseHandler::new();
        pose_handler.set_layer("third_person");
        Self {
            pose_handler,
            registry,
            last_source_clip: None,
            manual_clip_name: None,
        }
    }

    /// Java's `loadAnimations`: replace the clip set and stop the
    /// handler with a blend-out.
    pub fn load_animations(&mut self, registry: ClipRegistry) {
        self.registry = registry;
        self.pose_handler.stop_with_blend_out();
        self.last_source_clip = None;
        self.manual_clip_name = None;
    }

    pub fn clips(&self) -> &HashMap<String, Rc<AnimationClip>> {
        self.registry.clips()
    }

    /// Java's `resolveClip`: the exact third-person clip of this name.
    pub fn resolve_clip(&self, name: &str) -> Option<Rc<AnimationClip>> {
        self.registry.resolve_custom_clip(name)
    }

    /// Java's `playManual`: play a third-person clip by name at speed
    /// 1.0, no active arm, looping per the clip. While it plays, the
    /// per-tick sync with first person is suspended.
    pub fn play_manual(&mut self, name: &str) {
        if let Some(clip) = self.resolve_clip(name) {
            self.manual_clip_name = Some(clip.name().to_string());
            self.pose_handler.set_active_arm(None);
            let looping = clip.is_loop();
            self.pose_handler.set_looping(looping);
            let hold = clip.is_hold_on_last_frame();
            self.pose_handler.play_with(clip, 1.0, true, hold);
        }
    }

    /// Whether a manual clip is currently the playing clip (Java's
    /// `isManualPlaying`).
    pub fn is_manual_playing(&self) -> bool {
        match &self.manual_clip_name {
            None => false,
            Some(name) => {
                self.pose_handler.is_playing()
                    && self.pose_handler.current_clip_name() == Some(name.as_str())
            }
        }
    }

    pub fn manual_clip_name(&self) -> Option<&str> {
        self.manual_clip_name.as_deref()
    }

    pub fn last_source_clip(&self) -> Option<&str> {
        self.last_source_clip.as_deref()
    }

    /// Java's `tick`: sync (unless manual), advance the handler at the
    /// fixed step, and clear a finished manual clip's name.
    ///
    /// `first_person` is the first-person manager's primary handler
    /// (Java reads the `PunchyAnimationManager.POSE_HANDLER` static) and
    /// `animation_speed` is Java's `PunchyAnimationManager.ANIMATION_SPEED`.
    pub fn tick(&mut self, first_person: &PoseHandler, animation_speed: f32) {
        if !self.is_manual_playing() {
            self.sync_with_first_person(first_person, animation_speed);
        }
        self.pose_handler.tick(0.05, animation_speed);
        if self.manual_clip_name.is_some() && !self.is_manual_playing() {
            self.manual_clip_name = None;
        }
    }

    /// Java's `syncWithFirstPerson`.
    fn sync_with_first_person(&mut self, first_person: &PoseHandler, animation_speed: f32) {
        let fp_clip = if first_person.is_playing() {
            first_person.current_clip()
        } else {
            None
        };
        match fp_clip {
            Some(fp_clip) => {
                let name = fp_clip.name().to_string();
                match self.resolve_clip(&name) {
                    None => {
                        if self.pose_handler.is_playing() {
                            self.pose_handler.stop_with_blend_out();
                        }
                        self.last_source_clip = None;
                    }
                    Some(tp_clip) => {
                        let stale = self.last_source_clip.as_deref() != Some(name.as_str())
                            || self.pose_handler.current_clip_name() != Some(tp_clip.name())
                            || !self.pose_handler.is_playing();
                        if stale {
                            let arm = first_person.active_arm();
                            self.pose_handler.set_active_arm(arm);
                            let looping = first_person.is_force_looping();
                            self.pose_handler.set_looping(looping);
                            let speed = clip_speed_multiplier(fp_clip, animation_speed);
                            let hold = tp_clip.is_hold_on_last_frame();
                            self.pose_handler.play_with(tp_clip, speed, true, hold);
                            self.last_source_clip = Some(name);
                        }
                    }
                }
            }
            None => {
                if self.pose_handler.is_playing() {
                    self.pose_handler.stop_with_blend_out();
                }
                self.last_source_clip = None;
            }
        }
    }

    /// The per-frame pose matrices of the third-person handler (the
    /// data Stage 4b's render-pose hook will apply to the player
    /// model).
    pub fn pose_matrices(&self, partial_ticks: f32) -> HashMap<String, super::data::mat4::Mat4> {
        self.pose_handler.pose_matrices(partial_ticks)
    }
}
