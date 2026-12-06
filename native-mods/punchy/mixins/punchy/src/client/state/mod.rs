//! Mirrors the Java package `punchy.client.state`: the per-action state
//! machines the animation engine reads, plus the snapshot they read from
//! and the intent type they write to.
//!
//! In Java the machines are statics/singletons that read `Minecraft`
//! directly and request plays through `AnimationIntentCoordinator`. Here
//! each machine is a struct owned by the engine (`StateMachines`), its
//! input is a `PlayerSnapshot` built by the host glue, and its output is a
//! list of `Intent`s the coordinator arbitrates exactly as in Java.

pub mod api_entries;
pub mod attack_action_tracker;
pub mod attack_state_machine;
pub mod boat_paddle_state_machine;
pub mod boat_rowing_state_machine;
pub mod bow_state_machine;
pub mod charged_throw;
pub mod charged_throw_state_machine;
pub mod climb_state_machine;
pub mod consume_state_machine;
pub mod container_close_animation_state;
pub mod crawl_state_machine;
pub mod crossbow_state_machine;
pub mod crossbow_time;
pub mod custom_animation_resolver;
pub mod dry_out_state_machine;
pub mod falling_state_machine;
pub mod fire_state_machine;
pub mod hand_equip_state_machine;
pub mod horse_riding_state_machine;
pub mod idle_pose_state_machine;
pub mod inspect_action_tracker;
pub mod inspect_state_machine;
pub mod interface_delay_state;
pub mod keyframe_locomotion_state_machine;
pub mod mining_action_tracker;
pub mod mining_state_machine;
pub mod movement_state_machine;
pub mod mud_state_machine;
pub mod offhand_visual_state;
pub mod shield_state_machine;
pub mod snapshot;
pub mod spear_state_machine;
pub mod stack_diff;
pub mod swimming_state_machine;
pub mod throw_use;
pub mod trident_state_machine;
pub mod triggerable_action_tracker;
pub mod triggerable_key_resolver;
pub mod triggerable_keybinds;
pub mod triggerable_state_machine;
pub mod use_action_tracker;
pub mod use_item_state_machine;
pub mod viewed_clips;
pub mod wake_up_state_machine;
pub mod walk_on_water_state_machine;

use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::punchy_animation_manager::ClipRegistry;

pub use snapshot::{Arm, Hand, ItemSnapshot, PlayerSnapshot, RideKind};

/// A request to play a clip, as the machines build them: a clip *name*
/// (resolved to a loaded clip by the manager when the intent is applied),
/// the hand/arm context, and the `PoseHandler.play` arguments.
#[derive(Clone, Debug)]
pub struct PlayRequest {
    pub clip: String,
    pub hand: Option<Hand>,
    pub arm: Option<Arm>,
    pub speed: f32,
    pub skip_blend_in: bool,
    pub hold_on_last_frame: bool,
    /// `Some` forces the handler's looping flag (Java's `setLooping`
    /// before play); `None` leaves it.
    pub looping: Option<bool>,
    pub start_time: f32,
    /// Play as the secondary (overlap) clip instead of the primary.
    pub secondary: bool,
    /// Route the play to the swim handler (Java's `SWIM_HANDLER` plays).
    pub swim: bool,
    /// Set the manager's source hand when the play applies (Java's
    /// `PunchyAnimationManager.setSourceHand` before a play).
    pub source_hand: Option<Hand>,
    /// Cue the inspect sound when the play applies (Java's
    /// `InspectSound.requested()` before an inspect play).
    pub cue_inspect_sound: bool,
}

impl PlayRequest {
    pub fn new(clip: impl Into<String>) -> Self {
        Self {
            clip: clip.into(),
            hand: None,
            arm: None,
            speed: 1.0,
            skip_blend_in: false,
            hold_on_last_frame: false,
            looping: None,
            start_time: 0.0,
            secondary: false,
            swim: false,
            source_hand: None,
            cue_inspect_sound: false,
        }
    }

    pub fn hand(mut self, hand: Hand) -> Self {
        self.hand = Some(hand);
        self
    }

    pub fn arm(mut self, arm: Option<Arm>) -> Self {
        self.arm = arm;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn skip_blend_in(mut self, skip: bool) -> Self {
        self.skip_blend_in = skip;
        self
    }

    pub fn hold_on_last_frame(mut self, hold: bool) -> Self {
        self.hold_on_last_frame = hold;
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = Some(looping);
        self
    }

    pub fn start_time(mut self, start_time: f32) -> Self {
        self.start_time = start_time;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    pub fn swim(mut self) -> Self {
        self.swim = true;
        self
    }

    pub fn source_hand(mut self, hand: Hand) -> Self {
        self.source_hand = Some(hand);
        self
    }

    pub fn cue_inspect_sound(mut self) -> Self {
        self.cue_inspect_sound = true;
        self
    }
}

/// What an intent asks the engine to do when it wins arbitration.
#[derive(Clone, Debug)]
pub enum IntentAction {
    Play(PlayRequest),
    /// Stop the primary clip (Java's `stopImmediateWithBlendOut` when
    /// `blend_out`, else the plain stop).
    Stop {
        blend_out: bool,
    },
    /// Clear the secondary (overlap) clip, with the Java blend-out.
    ClearSecondary,
    /// Set the primary handler's speed multiplier mid-play (Java's
    /// direct `POSE_HANDLER.setSpeedMultiplier` calls, e.g. the crossbow
    /// charge fit).
    SetSpeed {
        speed: f32,
    },
    /// Set or clear an arm's equip override. Java sets these directly
    /// on the manager (not through the coordinator), so the engine
    /// applies these before arbitration rather than letting them
    /// compete with plays.
    EquipOverride {
        arm: Arm,
        /// `Some(id)` forces that item id onto the arm; `None` clears.
        item_id: Option<String>,
    },
}

/// One arbitrated request: a Java `AnimationIntentCoordinator.request`
/// call, with the `Runnable` replaced by its effect.
#[derive(Clone, Debug)]
pub struct Intent {
    pub source: Source,
    pub action: IntentAction,
}

impl Intent {
    pub fn play(source: Source, request: PlayRequest) -> Self {
        Self {
            source,
            action: IntentAction::Play(request),
        }
    }

    pub fn stop(source: Source, blend_out: bool) -> Self {
        Self {
            source,
            action: IntentAction::Stop { blend_out },
        }
    }
}

/// Read-only engine context a machine's tick runs against: the clip
/// registry (for resolution/existence, as the Java machines query
/// `PunchyAnimationManager`) and what the pose handler is doing now (the
/// `isCurrentClipOwnedBy` checks).
pub struct EngineCtx<'a> {
    pub registry: &'a ClipRegistry,
    pub current_clip: Option<&'a str>,
    pub current_arm: Option<Arm>,
    pub playing: bool,
    pub secondary_clip: Option<&'a str>,
    /// The swim handler's current clip (Java's `SWIM_HANDLER` reads in
    /// the swimming machine).
    pub swim_clip: Option<&'a str>,
    /// The current clip's playback time in seconds (Java's
    /// `POSE_HANDLER.getCurrentTime()` reads in machines).
    pub current_time: f32,
    /// The manager's `ANIMATION_SPEED` setting.
    pub animation_speed: f32,
    /// Stage 5: the live tuning data, for the resolver's custom-entry
    /// step (Java reads the tuning config the same way). `None` in
    /// tests that drive machines without an engine.
    pub tuning: Option<&'a crate::config::punchy_tuning_config::TuningData>,
}

impl EngineCtx<'_> {
    pub fn has_clip(&self, name: &str) -> bool {
        self.registry.get(name).is_some()
    }

    /// True when the handler is playing exactly this clip for this arm
    /// (Java's `PoseHandler.isCurrentClipOwnedBy`, name-based).
    pub fn owns_current(&self, clip_name: &str, arm: Option<Arm>) -> bool {
        self.playing && self.current_clip == Some(clip_name) && self.current_arm == arm
    }
}

/// The clip name a handed play of `base` would resolve to for `hand`
/// (arm-suffixed when that clip exists, else the base name), or `None`
/// when neither exists. Mirrors `PunchyAnimationManager.resolveHandedClip`
/// at the name level the intents carry.
pub fn handed_name(ctx: &EngineCtx, base: &str, hand: Hand, main_arm: Arm) -> Option<String> {
    let arm = hand.arm(main_arm);
    let handed = format!("{base}{}", arm.suffix());
    if ctx.has_clip(&handed) {
        Some(handed)
    } else if ctx.has_clip(base) {
        Some(base.to_string())
    } else {
        None
    }
}

/// The first name from `candidates` that exists as a clip (each tried
/// handed first when `hand` is given, then plain).
pub fn first_existing(
    ctx: &EngineCtx,
    candidates: &[&str],
    hand: Option<Hand>,
    main_arm: Arm,
) -> Option<String> {
    for candidate in candidates {
        if let Some(hand) = hand {
            if let Some(name) = handed_name(ctx, candidate, hand, main_arm) {
                return Some(name);
            }
        } else if ctx.has_clip(candidate) {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Java's `clipSpeedMultiplier` for the clip `name` would resolve to, or
/// 1.0 when it does not resolve.
pub fn speed_for(ctx: &EngineCtx, name: &str) -> f32 {
    match ctx.registry.get(name) {
        Some(clip) => crate::client::animation::punchy_animation_manager::clip_speed_multiplier(
            &clip,
            ctx.animation_speed,
        ),
        None => 1.0,
    }
}

/// Shorthand for the common intent shape: play `clip` for `hand` at
/// `speed` from `source`.
pub fn play_intent(source: Source, clip: String, hand: Hand, speed: f32) -> Intent {
    Intent::play(source, PlayRequest::new(clip).hand(hand).speed(speed))
}
