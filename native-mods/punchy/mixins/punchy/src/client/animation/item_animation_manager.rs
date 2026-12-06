//! Port of `punchy.client.animation.ItemAnimationManager`: the per-arm
//! bookkeeping behind type-based ("tuned") animations — the active
//! clip/type per arm, per-hand forced types and persistent actions, and
//! the idle-clip tracking used by the idle machine.
//!
//! Java resolves a type to a clip through `CustomAnimationResolver` and
//! the user's tuning entries; the resolution policy lives in
//! `crate::client::state::custom_animation_resolver` and the tuning data
//! itself is Stage 5 config, so this manager keeps the state and the
//! play/stop plumbing over the shared `PoseHandler`, exactly where Java
//! keeps it, and the resolver fills in which clip a type means.

use super::data::animation_clip::AnimationClip;
use super::pose_handler::PoseHandler;
use crate::client::state::{Arm, Hand};
use std::collections::HashMap;
use std::rc::Rc;

/// Java's `ActionState` record: the clip/type playing for one arm.
#[derive(Clone, Debug)]
pub struct ActionState {
    pub clip: Rc<AnimationClip>,
    pub clip_type: String,
    pub start_time_nanos: i64,
}

/// Java's `ForcedAction` record: a type forced for the next play.
#[derive(Clone, Debug)]
pub struct ForcedAction {
    pub clip_type: String,
    pub start_time_nanos: i64,
}

/// Java's `PersistentAction` record: an action that replays while its
/// condition holds.
#[derive(Clone, Debug)]
pub struct PersistentAction {
    pub clip_type: String,
    pub priority: i32,
    pub created_at_nanos: i64,
}

/// The per-arm/per-hand animation bookkeeping.
pub struct ItemAnimationManager {
    active_clips: [Option<Rc<AnimationClip>>; 2],
    active_types: [Option<String>; 2],
    action_states: [Option<ActionState>; 2],
    forced_types: [Option<ForcedAction>; 2],
    persistent_actions: [Vec<PersistentAction>; 2],
    idle_clips: [Option<String>; 2],
    idle_start_times: [i64; 2],
    /// Monotonic nanosecond clock; injected so tests are deterministic
    /// (Java reads `System.nanoTime()`).
    now_nanos: i64,
}

fn arm_index(arm: Arm) -> usize {
    match arm {
        Arm::Left => 0,
        Arm::Right => 1,
    }
}

fn hand_index(hand: Hand) -> usize {
    match hand {
        Hand::Main => 0,
        Hand::Off => 1,
    }
}

impl Default for ItemAnimationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemAnimationManager {
    pub fn new() -> Self {
        Self {
            active_clips: Default::default(),
            active_types: Default::default(),
            action_states: Default::default(),
            forced_types: Default::default(),
            persistent_actions: Default::default(),
            idle_clips: Default::default(),
            idle_start_times: [0; 2],
            now_nanos: 0,
        }
    }

    /// Advance the injected clock (host glue passes real time; tests pass
    /// scripted time).
    pub fn set_now_nanos(&mut self, now_nanos: i64) {
        self.now_nanos = now_nanos;
    }

    pub fn now_nanos(&self) -> i64 {
        self.now_nanos
    }

    // -- Active clips / types ------------------------------------------------

    pub fn set_active_clip(&mut self, arm: Arm, clip: Option<Rc<AnimationClip>>) {
        self.active_clips[arm_index(arm)] = clip;
    }

    pub fn active_clip(&self, arm: Arm) -> Option<&Rc<AnimationClip>> {
        self.active_clips[arm_index(arm)].as_ref()
    }

    pub fn set_active_type(&mut self, arm: Arm, clip_type: Option<String>) {
        self.active_types[arm_index(arm)] = clip_type;
    }

    pub fn active_type(&self, arm: Arm) -> Option<&str> {
        self.active_types[arm_index(arm)].as_deref()
    }

    pub fn action_state(&self, arm: Arm) -> Option<&ActionState> {
        self.action_states[arm_index(arm)].as_ref()
    }

    /// Java's `isPlayingTypeForArm`: the arm's action is of this type
    /// (compared normalized, as in `CustomAnimationResolver`).
    pub fn is_playing_type_for_arm(&self, arm: Arm, clip_type: &str) -> bool {
        self.action_state(arm).is_some_and(|state| {
            super::punchy_animation_manager::normalize_type_key(&state.clip_type)
                == super::punchy_animation_manager::normalize_type_key(clip_type)
        })
    }

    // -- Play / stop plumbing -----------------------------------------------------

    /// Java's `playClipForArm` core: record the action and start the clip
    /// on the shared handler at the given speed.
    pub fn play_clip_for_arm(
        &mut self,
        handler: &mut PoseHandler,
        arm: Arm,
        clip: Rc<AnimationClip>,
        clip_type: &str,
        speed: f32,
    ) {
        self.action_states[arm_index(arm)] = Some(ActionState {
            clip: clip.clone(),
            clip_type: clip_type.to_string(),
            start_time_nanos: self.now_nanos,
        });
        self.active_clips[arm_index(arm)] = Some(clip.clone());
        self.active_types[arm_index(arm)] = Some(clip_type.to_string());
        handler.set_active_arm(Some(arm));
        handler.play_with(clip, speed.max(0.01), false, false);
    }

    /// Java's `stopActionForArm`: stop the handler if it is playing this
    /// arm's action, and clear the arm's bookkeeping.
    pub fn stop_action_for_arm(&mut self, handler: &mut PoseHandler, arm: Arm) {
        if handler.active_arm() == Some(arm) {
            handler.stop();
        }
        self.action_states[arm_index(arm)] = None;
        self.active_clips[arm_index(arm)] = None;
        self.active_types[arm_index(arm)] = None;
    }

    // -- Forced types ----------------------------------------------------------------

    /// Java's `forceTypeOnce`: the next play for this hand uses this type.
    pub fn force_type_once(&mut self, hand: Hand, clip_type: &str) {
        self.forced_types[hand_index(hand)] = Some(ForcedAction {
            clip_type: clip_type.to_string(),
            start_time_nanos: self.now_nanos,
        });
    }

    /// Java's `consumeForcedType`: take the forced type for a hand.
    pub fn consume_forced_type(&mut self, hand: Hand) -> Option<String> {
        self.forced_types[hand_index(hand)]
            .take()
            .map(|forced| forced.clip_type)
    }

    pub fn forced_type(&self, hand: Hand) -> Option<&str> {
        self.forced_types[hand_index(hand)]
            .as_ref()
            .map(|forced| forced.clip_type.as_str())
    }

    pub fn clear_forced_type(&mut self, hand: Hand) {
        self.forced_types[hand_index(hand)] = None;
    }

    // -- Persistent actions --------------------------------------------------------------

    /// Java's `registerPersistentAction`: keep at most one action per
    /// type per hand, newest wins.
    pub fn register_persistent_action(&mut self, hand: Hand, clip_type: &str, priority: i32) {
        let actions = &mut self.persistent_actions[hand_index(hand)];
        actions.retain(|action| {
            super::punchy_animation_manager::normalize_type_key(&action.clip_type)
                != super::punchy_animation_manager::normalize_type_key(clip_type)
        });
        actions.push(PersistentAction {
            clip_type: clip_type.to_string(),
            priority,
            created_at_nanos: self.now_nanos,
        });
    }

    pub fn clear_persistent_action(&mut self, hand: Hand, clip_type: &str) {
        self.persistent_actions[hand_index(hand)].retain(|action| {
            super::punchy_animation_manager::normalize_type_key(&action.clip_type)
                != super::punchy_animation_manager::normalize_type_key(clip_type)
        });
    }

    pub fn persistent_actions(&self, hand: Hand) -> &[PersistentAction] {
        &self.persistent_actions[hand_index(hand)]
    }

    /// The highest-priority persistent action for a hand (ties: newest).
    pub fn top_persistent_action(&self, hand: Hand) -> Option<&PersistentAction> {
        self.persistent_actions[hand_index(hand)]
            .iter()
            .max_by(|a, b| {
                a.priority
                    .cmp(&b.priority)
                    .then(a.created_at_nanos.cmp(&b.created_at_nanos))
            })
    }

    // -- Idle tracking -----------------------------------------------------------------------

    /// Java's idle bookkeeping: note which idle clip an arm is showing
    /// and since when.
    pub fn set_idle_clip(&mut self, arm: Arm, clip_name: Option<String>) {
        let index = arm_index(arm);
        if self.idle_clips[index] != clip_name {
            self.idle_clips[index] = clip_name;
            self.idle_start_times[index] = self.now_nanos;
        }
    }

    pub fn idle_clip(&self, arm: Arm) -> Option<&str> {
        self.idle_clips[arm_index(arm)].as_deref()
    }

    pub fn idle_elapsed_seconds(&self, arm: Arm) -> f32 {
        (self.now_nanos - self.idle_start_times[arm_index(arm)]) as f32 / 1.0e9
    }

    /// Java's `clearAll`: drop every per-arm/per-hand record.
    pub fn clear_all(&mut self) {
        self.active_clips = Default::default();
        self.active_types = Default::default();
        self.action_states = Default::default();
        self.forced_types = Default::default();
        self.persistent_actions = Default::default();
        self.idle_clips = Default::default();
        self.idle_start_times = [0; 2];
    }
}

/// Java keeps the manager in statics; the engine owns one instance and
/// hands it to the machines. This map type mirrors Java's per-key tuning
/// entry table shape for the resolver (Stage 5 fills the entries).
pub type TuningEntries = HashMap<String, Vec<String>>;
