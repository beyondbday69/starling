//! Port of `punchy.client.api.EngineBridge`: the seam between the
//! API package and the animation engine. Java declares it as an
//! interface the Minecraft-facing `McEngineBridge` implements and
//! the API's `Engine` drives; the port keeps that shape as a trait,
//! with the port's data types in place of Java's `Object`s:
//!
//! - a clip reference (`Object` holding an `AnimationClip`) is
//!   `Option<&AnimationClip>` / `Rc<AnimationClip>`;
//! - an item stack is the port's `ItemSnapshot`;
//! - the camera-animation out-parameters (`Quaternionf`,
//!   `Vector3f`) are `&mut Quat` / `&mut Vec3`;
//! - Java's `NavigableMap<Float, Set<String>>` marker map is a
//!   sorted `Vec<(f32, BTreeSet<String>)>`.
//!
//! Methods Java gives a default body keep one here; the rest are
//! the implementor's contract. All methods take `&self`: the
//! bridge is a shared singleton, and implementations keep their
//! mutable state behind interior mutability, as the port's engine
//! data already does.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::api::punchy_api::ClipRequest;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::math::{Quat, Vec3};
use crate::client::state::snapshot::ItemSnapshot;

use super::clip_data::ClipData;
use super::clip_sounds;
use super::moments;

/// Java's `EngineBridge.Layer`: one playback layer's state, as
/// sampled for clip events.
#[derive(Clone, Debug)]
pub struct Layer {
    pub playing: bool,
    pub clip: Option<String>,
    pub playback: i64,
    pub time: f32,
    pub length: f32,
    pub entry_time: f32,
    pub looping: bool,
    pub holding: bool,
    pub finished_naturally: bool,
    /// Which arms the clip drives: 1 left, 2 right, 3 both, 0 none.
    pub arms: i32,
    /// The clip itself (Java's `ref`).
    pub clip_ref: Option<Rc<AnimationClip>>,
}

impl Default for Layer {
    fn default() -> Self {
        Self::new()
    }
}

impl Layer {
    pub fn new() -> Self {
        Self {
            playing: false,
            clip: None,
            playback: 0,
            time: 0.0,
            length: 0.0,
            entry_time: 0.0,
            looping: false,
            holding: false,
            finished_naturally: false,
            arms: 0,
            clip_ref: None,
        }
    }

    /// Java's `Layer.clear`.
    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// Java's `EngineBridge.Sample`: the per-tick sample of both
/// layers plus the hand/equip facts clip events are derived from.
#[derive(Clone, Debug)]
pub struct Sample {
    pub action: Layer,
    pub overlay: Layer,
    pub left_handed: bool,
    pub first_person: bool,
    /// Per hand (0 main, 1 off): `idle`, `in` or `out`.
    pub equip_phase: [String; 2],
    /// Per hand: the held item's kind name, if any.
    pub kind: [Option<String>; 2],
}

impl Default for Sample {
    fn default() -> Self {
        Self::new()
    }
}

impl Sample {
    pub fn new() -> Self {
        Self {
            action: Layer::new(),
            overlay: Layer::new(),
            left_handed: false,
            first_person: false,
            equip_phase: ["idle".to_string(), "idle".to_string()],
            kind: [None, None],
        }
    }

    /// Java's `Sample.clear`.
    pub fn clear(&mut self) {
        self.action.clear();
        self.overlay.clear();
        self.equip_phase = ["idle".to_string(), "idle".to_string()];
        self.kind = [None, None];
    }
}

/// The engine seam (Java's `EngineBridge` interface).
pub trait EngineBridge {
    /// Java's default `movementScales`: apply movement-scale
    /// factors to the movement machine's bases. Default: nothing.
    fn movement_scales(&self, _factors: &[f32]) {}

    /// Fill a per-tick sample.
    fn sample(&self, out: &mut Sample);

    /// Whether the clip's timeline token is active at `time`.
    fn token_active(&self, clip: Option<&AnimationClip>, token: &str, time: f32) -> bool;

    /// The token's last trigger time at or before `time`
    /// (-1 when never).
    fn token_time(&self, clip: Option<&AnimationClip>, token: &str, time: f32) -> f32;

    /// The clip's markers (timeline tokens that are `key:value`
    /// pairs, minus the item-switch tokens), by time.
    fn markers(&self, clip: Option<&AnimationClip>) -> Vec<(f32, BTreeSet<String>)>;

    fn clip_exists(&self, clip: &str) -> bool;

    fn clip_names(&self) -> Vec<String>;

    fn clip_data(&self, clip: &str) -> Option<ClipData>;

    /// Sample one bone of a clip at `seconds` into `out`
    /// (position xyz, rotation degrees xyz, scale xyz).
    fn sample_clip(&self, clip: &str, bone: &str, seconds: f32, out: &mut [f32]) -> bool;

    /// The stack's tool kind name.
    fn kind_of(&self, stack: &ItemSnapshot) -> Option<String>;

    /// The stack's arm-model kind name.
    fn arm_kind_of(&self, stack: &ItemSnapshot) -> Option<String>;

    /// The stack's item pose profile (10 floats), if it has one.
    fn item_pose_of(&self, stack: &ItemSnapshot, left_arm: bool) -> Option<[f32; 10]>;

    /// The clip an entry type resolves to for this stack/hand.
    fn clip_for(&self, stack: &ItemSnapshot, main_hand: bool, type_: &str) -> Option<String>;

    /// Who draws this hand: `punchy`, `minecraft`, `hidden` or
    /// `off`.
    fn hand_owner(&self, main_hand: bool) -> String;

    fn play_clip(&self, request: &ClipRequest, ticket: i64, reason: &str) -> bool;

    fn drive_clip(&self, request: &ClipRequest, ticket: i64, reason: &str) -> bool;

    fn stop_clip(&self, ticket: i64);

    fn attack(&self, main_hand: bool, critical: bool);

    fn use_item(&self, main_hand: bool);

    fn inspect(&self);

    fn trigger(&self, trigger_id: &str, main_hand: bool);

    fn equip_cycle(&self, main_hand: bool, immediate: bool);

    fn react(&self, left_arm: bool, kind: &str);

    fn item_rig(&self, main_hand: bool, type_: &str, persistent: bool);

    fn clear_item_rig(&self, main_hand: bool, type_: &str);

    fn play_third_person_clip(&self, clip: &str);

    /// The moment bindings a moment fires, for a hand
    /// (0 none, 1 main, 2 off) and value.
    fn bindings(&self, moment: &str, hand: i32, value: f64) -> Vec<moments::Binding>;

    fn bound(&self, moment: &str) -> bool;

    fn any_bindings(&self) -> bool;

    fn play_binding(&self, main_hand: bool, binding_id: &str);

    /// Java's default `cameraAnimation`: read the active camera
    /// animation into the out-parameters. Default: none active.
    fn camera_animation(&self, _rotation: &mut Quat, _offset: &mut Vec3) -> bool {
        false
    }

    /// Java's default `requestTuningReload`.
    fn request_tuning_reload(&self) {}

    /// Java's default `momentDelivered`.
    fn moment_delivered(&self, _name: &str, _hand: i32) {}

    /// Java's default `wantsMoments`.
    fn wants_moments(&self) -> bool {
        false
    }

    /// Java's default `playSound`.
    fn play_sound(&self, _play: &clip_sounds::Play) {}

    /// Java's default `loaded`: clips (re)loaded.
    fn loaded(&self) {}

    /// Java's default `drainMixReload`.
    fn drain_mix_reload(&self) {}

    /// Java's default `afterMachines`: run after the state
    /// machines each tick.
    fn after_machines(&self) {}
}
