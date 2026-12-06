//! Port of `punchy.api.PunchyApi` (1221 lines): the public vocabulary
//! every other Punchy consumer uses — constants, functional-interface
//! type aliases, the multi-method traits, the live/render view traits,
//! the data structs, and the static delegates.
//!
//! Divergences (Java -> Horizon, host-independent crate):
//! - Java `Object` player/stack parameters become the port's snapshots
//!   (`PlayerSnapshot` / `ItemSnapshot`); there is no live game object
//!   in this crate. `NO_STACK` was a sentinel `Object`; here
//!   `no_stack()` returns the empty `ItemSnapshot` (the snapshot type's
//!   own empty value, `ItemSnapshot::default()`).
//! - Java functional interfaces become `Rc<dyn Fn ...>` aliases, so a
//!   registration can be stored and called from the single game thread.
//! - Java `BooleanSupplier`/`DoubleSupplier`/`Supplier<String>`/
//!   `Runnable`/`Predicate<Object>` become the `BoolFn`/`F64Fn`/
//!   `StringFn`/`ActionFn`/`ItemPredicate` aliases below.
//! - JOML `Matrix4f` is the port's `Mat4`; JOML `Quaternionf`/`Vector3f`
//!   are the data model's `Quat`/`Vec3`.
//! - Every static delegate forwards to `crate::client::api::api_registry`
//!   or `crate::client::api::api_v3`, exactly where the Java delegate
//!   forwards (`ApiRegistry` / `ApiV3`), under the same (snake_case) name.
//! - `ArmDraw`/`ItemDraw` host-object accessors (`poseStack`, `sink`,
//!   `playerModel`, parts) have no host-independent type: they are
//!   modelled over Stage 3's `TransformablePart`. A real draw can only
//!   happen inside the Stage 4b render boundary; see the trait docs.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::client::access::transformable_part::TransformablePart;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use crate::client::api::{api_registry, api_v3};
use crate::client::menu::api::content_builder::ContentBuilder;
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

pub const VERSION: i32 = 3;
pub const PRIORITY_PUNCHY: i32 = -100;
pub const PRIORITY_RULES: i32 = -50;
pub const NO_HAND: i32 = 0;
pub const MAIN_HAND: i32 = 1;
pub const OFF_HAND: i32 = 2;
pub const LEFT_ARM: i32 = 1;
pub const RIGHT_ARM: i32 = 2;
pub const CLIP_VARIATION: i32 = 10;
pub const CLIP_MINING: i32 = 60;
pub const CLIP_ACTION: i32 = 70;
pub const CLIP_USE: i32 = 80;
pub const CLIP_TWO_HANDED: i32 = 90;
pub const ARM_POSE_MAX_MOVE: f32 = 0.25;
pub const ARM_POSE_MAX_TURN: f32 = 30.0;
pub const LAYER_SKIN: i32 = 1;
pub const LAYER_SLEEVE: i32 = 2;
pub const LAYER_ARMOR: i32 = 4;
pub const LAYER_BURN: i32 = 8;
pub const LAYER_FROST: i32 = 16;
pub const LAYER_MUD: i32 = 32;
pub const LAYER_SWEAT: i32 = 64;
pub const LAYER_FLAMES: i32 = 128;
pub const LAYER_ITEM: i32 = 256;
pub const LAYER_OVERLAYS: i32 = 512;
pub const LAYER_ARM: i32 = 767;

/// Java's `NO_STACK` sentinel, as the snapshot type's empty value.
pub fn no_stack() -> ItemSnapshot {
    ItemSnapshot::default()
}

// --- supplier / predicate aliases (Java's java.util.function types) ---
pub type BoolFn = Rc<dyn Fn() -> bool>;
pub type F64Fn = Rc<dyn Fn() -> f64>;
pub type StringFn = Rc<dyn Fn() -> String>;
pub type ActionFn = Rc<dyn Fn()>;
pub type ItemPredicate = Rc<dyn Fn(&ItemSnapshot) -> bool>;

// --- functional interfaces (Java @FunctionalInterface) ---
pub type AnimationFilter = Rc<dyn Fn(&str, bool) -> bool>;
pub type ArmCondition = Rc<dyn Fn(&PlayerSnapshot, bool) -> bool>;
pub type HandCondition = Rc<dyn Fn(&PlayerSnapshot, bool) -> bool>;
pub type FlameLook = Rc<dyn Fn(&PlayerSnapshot) -> Option<Flames>>;
pub type ClipListener = Rc<dyn Fn(ClipEvent)>;
pub type MomentListener = Rc<dyn Fn(Moment)>;
pub type ReloadListener = Rc<dyn Fn(&str)>;
pub type FrameListener = Rc<dyn Fn(f32, i64)>;
pub type ClipDriver = Rc<dyn Fn(&PlayerSnapshot) -> Option<ClipRequest>>;
pub type ClipFilter = Rc<dyn Fn(&ClipQuery) -> bool>;
pub type ClipRemap = Rc<dyn Fn(&str, bool) -> Option<String>>;
pub type SoundRoute = Rc<dyn Fn(&str, &str, bool) -> Option<ClipSound>>;
pub type ItemKindLook = Rc<dyn Fn(&ItemSnapshot) -> Option<String>>;
pub type ItemRoleLook = Rc<dyn Fn(&ItemSnapshot, &str) -> Option<bool>>;
pub type ItemPoseModifier = Rc<dyn Fn(&ItemSnapshot, bool, &mut [f32])>;
pub type MovementStateLook = Rc<dyn Fn(&PlayerSnapshot, &str) -> Option<bool>>;
pub type OffArmLook = Rc<dyn Fn(&PlayerSnapshot) -> Option<bool>>;
pub type ItemValue = Rc<dyn Fn(&ItemSnapshot) -> f64>;
pub type HeldItemLook = Rc<dyn Fn(&PlayerSnapshot, bool, &ItemSnapshot) -> Option<ItemSnapshot>>;
pub type ArmStateLook = Rc<dyn Fn(&PlayerSnapshot, bool, &mut ArmStates)>;
pub type LayerLook = Rc<dyn Fn(&PlayerSnapshot, bool) -> i32>;
pub type ArmTextureLook = Rc<dyn Fn(&PlayerSnapshot, bool) -> Option<ArmTexture>>;
pub type ArmOverlayLook = Rc<dyn Fn(&PlayerSnapshot, bool, &mut ArmOverlays)>;
pub type ArmFlameLook = Rc<dyn Fn(&PlayerSnapshot, bool) -> Option<Flames>>;
pub type ArmPoseModifier = Rc<dyn Fn(&mut dyn ArmPose)>;
pub type ExternalArmPose = Rc<dyn Fn(&PlayerSnapshot, bool, f32, &mut Mat4) -> f32>;
pub type MovementScale = Rc<dyn Fn(&str) -> f32>;
pub type ItemDisplayLook = Rc<dyn Fn(&ItemSnapshot, bool) -> Option<String>>;
pub type ClipSpeedLook = Rc<dyn Fn(&str, &str, &str) -> f32>;
pub type ArmDrawHandler = Rc<dyn Fn(&dyn ArmDraw)>;
pub type ItemDrawHandler = Rc<dyn Fn(&dyn ItemDraw) -> bool>;
pub type MenuRows = Rc<dyn Fn(&mut ContentBuilder)>;

// --- multi-method interfaces, with Java's defaults as defaults ---

/// Java's `AttackRules` (all methods default to "no opinion", `null`).
pub trait AttackRules {
    fn combo_index(
        &self,
        _stack: &ItemSnapshot,
        _main_hand: bool,
        _clip_count: i32,
    ) -> Option<i32> {
        None
    }
    fn unthrottled(&self, _stack: &ItemSnapshot) -> Option<bool> {
        None
    }
    fn swings_at_air(&self, _stack: &ItemSnapshot) -> Option<bool> {
        None
    }
}

/// Java's `EquipRules` (all methods default to "no opinion", `null`).
pub trait EquipRules {
    fn changed(&self, _before: &ItemSnapshot, _after: &ItemSnapshot) -> Option<bool> {
        None
    }
    fn skip(
        &self,
        _before: &ItemSnapshot,
        _after: &ItemSnapshot,
        _main_hand: bool,
    ) -> Option<bool> {
        None
    }
}

/// Java's `PoseTarget`: an editor pose target. `pack_values` defaults
/// to `read` and `applies_now` defaults to `true`, as in Java.
pub trait PoseTarget {
    fn read(&self, left_arm: bool) -> Vec<f32>;
    fn write(&mut self, left_arm: bool, values: &[f32]);
    fn pack_values(&self, left_arm: bool) -> Vec<f32> {
        self.read(left_arm)
    }
    fn applies_now(&self, _left_arm: bool) -> bool {
        true
    }
}

/// Java's `State`: the live, read-only view of the running engine.
pub trait State {
    fn tick(&self) -> i64;
    fn active(&self) -> bool;
    fn first_person(&self) -> bool;
    fn left_handed(&self) -> bool;
    fn clip(&self, layer: &str) -> Option<Clip>;
    fn clip_on(&self, main_hand: bool) -> Option<Clip>;
    fn equip_phase(&self, main_hand: bool) -> String;
    fn kind(&self, main_hand: bool) -> String;
    fn is(&self, state: &str) -> bool;
}

/// Java's `ArmPose`: one arm's pose being edited by an
/// `ArmPoseModifier`. The fluent Java mutators return `&mut Self` here.
/// Moves/turns are clamped by the engine to `ARM_POSE_MAX_MOVE` /
/// `ARM_POSE_MAX_TURN` (Java's contract).
pub trait ArmPose {
    fn move_view(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose;
    fn turn_view(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose;
    fn move_local(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose;
    fn turn_local(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose;
    fn scale(&mut self, factor: f32) -> &mut dyn ArmPose;
    fn pivot(&mut self, pivot: &str) -> &mut dyn ArmPose;
    fn rig(&self) -> Mat4;
    fn left_arm(&self) -> bool;
    fn main_hand(&self) -> bool;
    fn partial_tick(&self) -> f32;
    fn player(&self) -> &PlayerSnapshot;
    fn stack(&self) -> Option<&ItemSnapshot>;
}

/// Java's `ArmDraw`: the context handed to an `ArmDrawHandler`.
///
/// Stage 4b boundary: Java's `poseStack()` / `sink()` / `playerModel()`
/// / `armPart()` / `sleevePart()` are live host render objects. This
/// crate has no such types; they are modelled as the Stage 3
/// `TransformablePart` each part carries, and a handler can only be
/// invoked by glue inside the host's render hook (Stage 4b).
pub trait ArmDraw {
    fn player(&self) -> &PlayerSnapshot;
    fn left_arm(&self) -> bool;
    fn partial_tick(&self) -> f32;
    fn light(&self) -> i32;
    fn overlay(&self) -> i32;
    fn slim(&self) -> bool;
    fn pose_stack(&self) -> Option<&TransformablePart>;
    fn sink(&self) -> Option<&TransformablePart>;
    fn player_model(&self) -> Option<&TransformablePart>;
    fn arm_part(&self) -> Option<&TransformablePart>;
    fn sleeve_part(&self) -> Option<&TransformablePart>;
    fn through_minecraft(&self) -> bool;
}

/// Java's `ItemDraw`: the context handed to an `ItemDrawHandler`.
/// Same Stage 4b boundary as `ArmDraw` for `pose_stack` / `sink`.
pub trait ItemDraw {
    fn stack(&self) -> &ItemSnapshot;
    fn player(&self) -> &PlayerSnapshot;
    fn left_arm(&self) -> bool;
    fn partial_tick(&self) -> f32;
    fn pose_stack(&self) -> Option<&TransformablePart>;
    fn sink(&self) -> Option<&TransformablePart>;
    fn light(&self) -> i32;
    fn overlay(&self) -> i32;
    fn display_context(&self) -> String;
    fn matrix(&self, dest: Mat4) -> Mat4;
}

// --- data interfaces, as structs with Java's accessor methods ---

/// Java's `Clip`: one playing clip, as data.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub layer: String,
    pub time: f32,
    pub length: f32,
    pub looping: bool,
    pub holding: bool,
    pub arms: i32,
    pub playback: i64,
    pub ticket: i64,
    pub reason: String,
    pub tokens: BTreeMap<String, f32>,
}
impl Clip {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn layer(&self) -> &str {
        &self.layer
    }
    pub fn time(&self) -> f32 {
        self.time
    }
    pub fn length(&self) -> f32 {
        self.length
    }
    pub fn looping(&self) -> bool {
        self.looping
    }
    pub fn holding(&self) -> bool {
        self.holding
    }
    pub fn arms(&self) -> i32 {
        self.arms
    }
    pub fn playback(&self) -> i64 {
        self.playback
    }
    pub fn ticket(&self) -> i64 {
        self.ticket
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn token(&self, name: &str) -> bool {
        self.tokens.contains_key(name)
    }
    pub fn token_time(&self, name: &str) -> f32 {
        self.tokens.get(name).copied().unwrap_or(0.0)
    }
}

/// Java's `ClipRequest` (builder). Defaults from Java: main hand,
/// speed 1.0, blendIn/blendOut -1 (unset), priority `CLIP_ACTION` (70),
/// kick true, follow NaN (not following).
#[derive(Clone, Debug, PartialEq)]
pub struct ClipRequest {
    pub clip: String,
    pub main_hand: bool,
    pub both_arms: bool,
    pub speed: f32,
    pub blend_in: f32,
    pub blend_out: f32,
    pub looping: bool,
    pub hold: bool,
    pub start_at: f32,
    pub priority: i32,
    pub item_rig: Option<String>,
    pub kick: bool,
    pub protect: bool,
    pub follow: f32,
}
impl ClipRequest {
    pub fn named(clip: impl Into<String>) -> Self {
        Self {
            clip: clip.into(),
            main_hand: true,
            both_arms: false,
            speed: 1.0,
            blend_in: -1.0,
            blend_out: -1.0,
            looping: false,
            hold: false,
            start_at: 0.0,
            priority: CLIP_ACTION,
            item_rig: None,
            kick: true,
            protect: false,
            follow: f32::NAN,
        }
    }
    pub fn hand(mut self, main_hand: bool) -> Self {
        self.main_hand = main_hand;
        self
    }
    pub fn both_arms(mut self) -> Self {
        self.both_arms = true;
        self
    }
    pub fn speed(mut self, v: f32) -> Self {
        self.speed = v;
        self
    }
    pub fn blend_in(mut self, v: f32) -> Self {
        self.blend_in = v;
        self
    }
    pub fn blend_out(mut self, v: f32) -> Self {
        self.blend_out = v;
        self
    }
    pub fn looping(mut self) -> Self {
        self.looping = true;
        self
    }
    pub fn hold_last_frame(mut self) -> Self {
        self.hold = true;
        self
    }
    pub fn start_at(mut self, v: f32) -> Self {
        self.start_at = v;
        self
    }
    pub fn priority(mut self, v: i32) -> Self {
        self.priority = v;
        self
    }
    pub fn item_rig(mut self, v: impl Into<String>) -> Self {
        self.item_rig = Some(v.into());
        self
    }
    pub fn kick(mut self, on: bool) -> Self {
        self.kick = on;
        self
    }
    pub fn protect(mut self, on: bool) -> Self {
        self.protect = on;
        self
    }
    pub fn follow_progress(mut self, v: f32) -> Self {
        self.follow = v;
        self
    }
    pub fn clip_name(&self) -> &str {
        &self.clip
    }
    pub fn is_main_hand(&self) -> bool {
        self.main_hand
    }
    pub fn is_both_arms(&self) -> bool {
        self.both_arms
    }
    pub fn get_speed(&self) -> f32 {
        self.speed
    }
    pub fn get_blend_in(&self) -> f32 {
        self.blend_in
    }
    pub fn get_blend_out(&self) -> f32 {
        self.blend_out
    }
    pub fn is_loop(&self) -> bool {
        self.looping
    }
    pub fn is_hold_last_frame(&self) -> bool {
        self.hold
    }
    pub fn get_start_at(&self) -> f32 {
        self.start_at
    }
    pub fn get_priority(&self) -> i32 {
        self.priority
    }
    pub fn get_item_rig(&self) -> Option<&str> {
        self.item_rig.as_deref()
    }
    pub fn is_kick(&self) -> bool {
        self.kick
    }
    pub fn is_protect(&self) -> bool {
        self.protect
    }
    pub fn get_follow_progress(&self) -> f32 {
        self.follow
    }
}

/// Java's `ClipSound`: a routed sound, or `none()`. Volume/pitch are
/// factors; NaN means "leave the clip's own value" (Java's default).
#[derive(Clone, Debug, PartialEq)]
pub struct ClipSound {
    pub event: Option<String>,
    pub none: bool,
    pub volume: f32,
    pub pitch: f32,
}
impl ClipSound {
    pub fn of(event: impl Into<String>) -> Self {
        Self {
            event: Some(event.into()),
            none: false,
            volume: f32::NAN,
            pitch: f32::NAN,
        }
    }
    pub fn none() -> Self {
        Self {
            event: None,
            none: true,
            volume: f32::NAN,
            pitch: f32::NAN,
        }
    }
    pub fn volume(mut self, v: f32) -> Self {
        self.volume = v;
        self
    }
    pub fn pitch(mut self, v: f32) -> Self {
        self.pitch = v;
        self
    }
    pub fn event_id(&self) -> Option<&str> {
        self.event.as_deref()
    }
    pub fn is_none(&self) -> bool {
        self.none
    }
    pub fn volume_factor(&self) -> f32 {
        self.volume
    }
    pub fn pitch_factor(&self) -> f32 {
        self.pitch
    }
}

/// Java's `ClipInfo`: static facts about a loaded clip. Java's
/// `NavigableMap<Float, Set<String>>` timelines become sorted
/// `(seconds, names)` lists (f32 has no total order for a map key).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipInfo {
    pub name: String,
    pub length: f32,
    pub loop_mode: String,
    pub bones: BTreeSet<String>,
    pub tokens: BTreeSet<String>,
    pub timeline: Vec<(f32, BTreeSet<String>)>,
    pub sounds: Vec<(f32, BTreeSet<String>)>,
    pub options: Vec<String>,
}
impl ClipInfo {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn length(&self) -> f32 {
        self.length
    }
    pub fn loop_mode(&self) -> &str {
        &self.loop_mode
    }
    pub fn bones(&self) -> &BTreeSet<String> {
        &self.bones
    }
    pub fn tokens(&self) -> &BTreeSet<String> {
        &self.tokens
    }
    pub fn timeline(&self) -> &[(f32, BTreeSet<String>)] {
        &self.timeline
    }
    pub fn sounds(&self) -> &[(f32, BTreeSet<String>)] {
        &self.sounds
    }
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

/// Java's `ClipEvent`: one clip lifecycle event for `ClipListener`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipEvent {
    pub phase: String,
    pub clip: String,
    pub layer: String,
    pub arms: i32,
    pub playback: i64,
    pub ticket: i64,
    pub time: f32,
    pub length: f32,
    pub reason: String,
    pub next: String,
}
impl ClipEvent {
    pub fn phase(&self) -> &str {
        &self.phase
    }
    pub fn clip(&self) -> &str {
        &self.clip
    }
    pub fn layer(&self) -> &str {
        &self.layer
    }
    pub fn arms(&self) -> i32 {
        self.arms
    }
    pub fn playback(&self) -> i64 {
        self.playback
    }
    pub fn ticket(&self) -> i64 {
        self.ticket
    }
    pub fn time(&self) -> f32 {
        self.time
    }
    pub fn length(&self) -> f32 {
        self.length
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn next(&self) -> &str {
        &self.next
    }
}

/// Java's `ClipQuery`: the clip a `ClipFilter` is asked about.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipQuery {
    pub clip: String,
    pub layer: String,
    pub arms: i32,
    pub reason: String,
    pub stack: ItemSnapshot,
    pub main_hand: bool,
}
impl ClipQuery {
    pub fn clip(&self) -> &str {
        &self.clip
    }
    pub fn layer(&self) -> &str {
        &self.layer
    }
    pub fn arms(&self) -> i32 {
        self.arms
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn stack(&self) -> &ItemSnapshot {
        &self.stack
    }
    pub fn main_hand(&self) -> bool {
        self.main_hand
    }
}

/// Java's `Moment`: a named engine moment for `MomentListener`, with
/// its cancel flag (interior, as Java's mutable moment object is).
#[derive(Clone, Debug)]
pub struct Moment {
    pub name: String,
    pub hand: i32,
    pub value: f64,
    pub detail: String,
    pub stack: ItemSnapshot,
    pub clip: String,
    pub source: String,
    pub cancelable: bool,
    canceled: std::cell::Cell<bool>,
}
impl Moment {
    pub fn new(name: impl Into<String>, hand: i32, value: f64) -> Self {
        Self {
            name: name.into(),
            hand,
            value,
            detail: String::new(),
            stack: ItemSnapshot::default(),
            clip: String::new(),
            source: String::new(),
            cancelable: false,
            canceled: std::cell::Cell::new(false),
        }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn hand(&self) -> i32 {
        self.hand
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn detail(&self) -> &str {
        &self.detail
    }
    pub fn stack(&self) -> &ItemSnapshot {
        &self.stack
    }
    pub fn clip(&self) -> &str {
        &self.clip
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn cancelable(&self) -> bool {
        self.cancelable
    }
    pub fn cancel(&self) {
        if self.cancelable {
            self.canceled.set(true);
        }
    }
    pub fn canceled(&self) -> bool {
        self.canceled.get()
    }
}

/// Java's `ArmOverlays`: up to `MAX` overlay layers; adding past the
/// cap sets the overflow flag and drops the layer, as in Java.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmOverlays {
    layers: Vec<(String, i32, bool)>,
    overflowed: bool,
}
impl ArmOverlays {
    pub const MAX: usize = 8;
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, texture: impl Into<String>, argb: i32, full_bright: bool) -> &mut Self {
        if self.layers.len() == Self::MAX {
            self.overflowed = true;
            return self;
        }
        self.layers.push((texture.into(), argb, full_bright));
        self
    }
    pub fn size(&self) -> usize {
        self.layers.len()
    }
    pub fn texture(&self, layer: usize) -> &str {
        &self.layers[layer].0
    }
    pub fn color(&self, layer: usize) -> i32 {
        self.layers[layer].1
    }
    pub fn full_bright(&self, layer: usize) -> bool {
        self.layers[layer].2
    }
    pub fn overflowed(&self) -> bool {
        self.overflowed
    }
    pub fn clear(&mut self) {
        self.layers.clear();
        self.overflowed = false;
    }
}

/// Java's `ArmTexture`: `of` / `skin` / `fullBright` / `tint`, with
/// Java's equality (texture, fullBright, tint). Tint -1 and a `None`
/// texture is the skin sentinel.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArmTexture {
    pub texture: Option<String>,
    pub full_bright: bool,
    pub tint: i32,
}
impl ArmTexture {
    pub fn of(texture: impl Into<String>) -> Self {
        Self {
            texture: Some(texture.into()),
            full_bright: false,
            tint: -1,
        }
    }
    pub fn skin() -> Self {
        Self {
            texture: None,
            full_bright: false,
            tint: -1,
        }
    }
    pub fn full_bright(mut self, on: bool) -> Self {
        self.full_bright = on;
        self
    }
    pub fn tint(mut self, argb: i32) -> Self {
        self.tint = argb;
        self
    }
    pub fn texture(&self) -> Option<&str> {
        self.texture.as_deref()
    }
    pub fn is_full_bright(&self) -> bool {
        self.full_bright
    }
    pub fn get_tint(&self) -> i32 {
        self.tint
    }
}

/// Java's `Flames`: `of` / `tint` / `scale`, with Java's equality.
/// Defaults: tint -1, scale 1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct Flames {
    pub sprite0: String,
    pub sprite1: String,
    pub tint: i32,
    pub scale: f32,
}
impl Flames {
    pub fn of(sprite0: impl Into<String>, sprite1: impl Into<String>) -> Self {
        Self {
            sprite0: sprite0.into(),
            sprite1: sprite1.into(),
            tint: -1,
            scale: 1.0,
        }
    }
    pub fn tint(mut self, argb: i32) -> Self {
        self.tint = argb;
        self
    }
    pub fn scale(mut self, factor: f32) -> Self {
        self.scale = factor;
        self
    }
    pub fn sprite0(&self) -> &str {
        &self.sprite0
    }
    pub fn sprite1(&self) -> &str {
        &self.sprite1
    }
    pub fn get_tint(&self) -> i32 {
        self.tint
    }
    pub fn get_scale(&self) -> f32 {
        self.scale
    }
}

/// Java's `ArmStates`: the burn/frost/mud builder an `ArmStateLook`
/// fills in. Java's interface returns itself from each setter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmStates {
    pub burn: f32,
    pub frost: f32,
    pub mud: i32,
}
impl ArmStates {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn burn(&mut self, v: f32) -> &mut Self {
        self.burn = v;
        self
    }
    pub fn frost(&mut self, v: f32) -> &mut Self {
        self.frost = v;
        self
    }
    pub fn mud(&mut self, v: i32) -> &mut Self {
        self.mud = v;
        self
    }
}

// --- static delegates: ApiRegistry group ---
pub fn version() -> i32 {
    VERSION
}
pub fn supports(feature: &str) -> bool {
    api_v3::supports(feature)
}
pub fn use_minecraft_hands(mod_id: &str, when: BoolFn) {
    api_registry::use_minecraft_hands(mod_id, when)
}
pub fn disable(mod_id: &str, when: BoolFn) {
    api_registry::disable(mod_id, when)
}
pub fn leave_items_to_minecraft(mod_id: &str, items: ItemPredicate) {
    api_registry::leave_items_to_minecraft(mod_id, items)
}
pub fn leave_both_hands_to_minecraft(mod_id: &str, items: ItemPredicate) {
    api_registry::leave_both_hands_to_minecraft(mod_id, items)
}
pub fn leave_hands_to_minecraft(mod_id: &str, when: HandCondition) {
    api_registry::leave_hands_to_minecraft(mod_id, when)
}
pub fn hide_arms(mod_id: &str, when: BoolFn) {
    api_registry::hide_arms(mod_id, when)
}
pub fn hide_armor_on_arms(mod_id: &str, when: BoolFn) {
    api_registry::hide_armor_on_arms(mod_id, when)
}
pub fn flames(mod_id: &str, look: FlameLook) {
    api_registry::flames(mod_id, look)
}
pub fn filter_animations(mod_id: &str, filter: AnimationFilter) {
    api_registry::filter_animations(mod_id, filter)
}
pub fn remove(mod_id: &str) {
    api_registry::remove(mod_id)
}
pub fn is_active() -> bool {
    api_registry::punchy_on()
}

// --- static delegates: ApiV3 group ---
pub fn priority(id: &str, priority: i32) {
    api_v3::priority(id, priority)
}
pub fn registrations(id: Option<&str>) -> Vec<String> {
    api_v3::registrations(id)
}
pub fn debug_info(id: &str, lines: StringFn) {
    api_v3::debug_info(id, lines)
}
pub fn budget(id: &str, micros_per_call: i32) {
    api_v3::budget(id, micros_per_call)
}
pub fn hand_owner(main_hand: bool) -> String {
    api_v3::hand_owner(main_hand)
}
pub fn state() -> Box<dyn State> {
    api_v3::state()
}
pub fn clip_exists(clip: &str) -> bool {
    api_v3::clip_exists(clip)
}
pub fn clip_names() -> Vec<String> {
    api_v3::clip_names()
}
pub fn clip_info(clip: &str) -> Option<ClipInfo> {
    api_v3::clip_info(clip)
}
pub fn sample_clip(clip: &str, bone: &str, seconds: f32, out9: &mut [f32]) -> bool {
    api_v3::sample_clip(clip, bone, seconds, out9)
}
pub fn kind_of(stack: &ItemSnapshot) -> String {
    api_v3::kind_of(stack)
}
pub fn arm_kind_of(stack: &ItemSnapshot) -> String {
    api_v3::arm_kind_of(stack)
}
pub fn item_pose_of(stack: &ItemSnapshot, left_arm: bool) -> Vec<f32> {
    api_v3::item_pose_of(stack, left_arm)
}
pub fn clip_for(stack: &ItemSnapshot, main_hand: bool, kind: &str) -> Option<String> {
    api_v3::clip_for(stack, main_hand, kind)
}
pub fn moment_bound(moment: &str) -> bool {
    api_v3::moment_bound(moment)
}
pub fn setting(row_id: &str) -> Option<serde_json::Value> {
    api_v3::setting(row_id)
}
pub fn on_clip(id: &str, listener: ClipListener) {
    api_v3::on_clip(id, listener)
}
pub fn on_moment(id: &str, prefix: &str, listener: MomentListener) {
    api_v3::on_moment(id, prefix, listener)
}
pub fn on_tick(id: &str, phase: &str, r: ActionFn) {
    api_v3::on_tick(id, phase, r)
}
pub fn on_reload(id: &str, listener: ReloadListener) {
    api_v3::on_reload(id, listener)
}
pub fn on_settings_changed(id: &str, listener: ActionFn) {
    api_v3::on_settings_changed(id, listener)
}
pub fn play_clip(id: &str, request: ClipRequest) -> i64 {
    api_v3::play_clip(id, request)
}
pub fn stop_clip(id: &str, ticket: i64) {
    api_v3::stop_clip(id, ticket)
}
pub fn drive_clip(id: &str, driver: ClipDriver) {
    api_v3::drive_clip(id, driver)
}
pub fn moment(name: &str) {
    api_v3::moment(name, NO_HAND, 0.0)
}
pub fn moment_hand(name: &str, main_hand: bool) {
    api_v3::moment(name, if main_hand { MAIN_HAND } else { OFF_HAND }, 0.0)
}
pub fn moment_value(name: &str, main_hand: bool, value: f64) {
    api_v3::moment(name, if main_hand { MAIN_HAND } else { OFF_HAND }, value)
}
pub fn attack(main_hand: bool, critical: bool) {
    api_v3::attack(main_hand, critical)
}
pub fn use_item(main_hand: bool) {
    api_v3::r#use(main_hand)
}
pub fn inspect() {
    api_v3::inspect()
}
pub fn trigger(trigger_id: &str, main_hand: bool) {
    api_v3::trigger(trigger_id, main_hand)
}
pub fn equip_cycle(main_hand: bool, immediate: bool) {
    api_v3::equip_cycle(main_hand, immediate)
}
pub fn react(left_arm: bool, kind: &str) {
    api_v3::react(left_arm, kind)
}
pub fn camera_strength(id: &str, scale: F64Fn) {
    api_v3::camera_strength(id, scale)
}
pub fn item_rig(main_hand: bool, kind: &str, persistent: bool) {
    api_v3::item_rig(main_hand, kind, persistent)
}
pub fn clear_item_rig(main_hand: bool, kind: &str) {
    api_v3::clear_item_rig(main_hand, kind)
}
pub fn play_third_person_clip(clip: &str) {
    api_v3::play_third_person_clip(clip)
}
pub fn item_pose(id: &str, modifier: ItemPoseModifier) {
    api_v3::item_pose(id, modifier)
}
pub fn movement_state(id: &str, look: MovementStateLook) {
    api_v3::movement_state(id, look)
}
pub fn off_arm_visibility(id: &str, look: OffArmLook) {
    api_v3::off_arm_visibility(id, look)
}
pub fn item_kind(id: &str, look: ItemKindLook) {
    api_v3::item_kind(id, look)
}
pub fn item_role(id: &str, look: ItemRoleLook) {
    api_v3::item_role(id, look)
}
pub fn equip_rules(id: &str, rules: Rc<dyn EquipRules>) {
    api_v3::equip_rules(id, rules)
}
pub fn attack_rules(id: &str, rules: Rc<dyn AttackRules>) {
    api_v3::attack_rules(id, rules)
}
pub fn filter_clips(id: &str, filter: ClipFilter) {
    api_v3::filter_clips(id, filter)
}
pub fn clip_speed(id: &str, look: ClipSpeedLook) {
    api_v3::clip_speed(id, look)
}
pub fn condition(id: &str, name: &str, when: BoolFn) {
    api_v3::condition(id, name, when)
}
pub fn set_condition(id: &str, name: &str, on: bool) {
    api_v3::set_condition(id, name, on)
}
pub fn condition_value(name: &str) -> bool {
    api_v3::condition_value(name)
}
pub fn item_condition(id: &str, name: &str, test: ItemPredicate) {
    api_v3::item_condition(id, name, test)
}
pub fn item_value(id: &str, name: &str, value: ItemValue) {
    api_v3::item_value(id, name, value)
}
pub fn rules(id: &str, json: &str) {
    api_v3::rules(id, json)
}
pub fn pack_option(key: &str) -> Option<String> {
    api_v3::pack_option(key)
}
pub fn pack_flag(key: &str, fallback: bool) -> bool {
    api_v3::pack_flag(key, fallback)
}
pub fn pack_number(key: &str, fallback: f64) -> f64 {
    api_v3::pack_number(key, fallback)
}
pub fn variable(id: &str, name: &str, value: F64Fn) {
    api_v3::variable(id, name, value)
}
pub fn set_variable(id: &str, name: &str, value: f64) {
    api_v3::set_variable(id, name, value)
}
pub fn variable_value(name: &str) -> f64 {
    api_v3::variable_value(name)
}
pub fn remap_clips(id: &str, remap: ClipRemap) {
    api_v3::remap_clips(id, remap)
}
pub fn sound_route(id: &str, route: SoundRoute) {
    api_v3::sound_route(id, route)
}
pub fn held_item_look(id: &str, look: HeldItemLook) {
    api_v3::held_item_look(id, look)
}
pub fn compat_data(id: &str, json: &str) {
    api_v3::compat_data(id, json)
}
pub fn on_frame(id: &str, phase: &str, listener: FrameListener) {
    api_v3::on_frame(id, phase, listener)
}
pub fn camera_animation(rotation: &mut Quat, offset: &mut Vec3) -> bool {
    api_v3::camera_animation(rotation, offset)
}
pub fn arm_pose(id: &str, stage: &str, modifier: ArmPoseModifier) {
    api_v3::arm_pose(id, stage, modifier)
}
pub fn external_arm_pose(id: &str, source: ExternalArmPose) {
    api_v3::external_arm_pose(id, source)
}
pub fn claim_arm(id: &str, when: ArmCondition) {
    api_v3::claim_arm(id, when)
}
pub fn arm_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    api_v3::arm_matrix(left_arm, dest)
}
pub fn item_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    api_v3::item_matrix(left_arm, dest)
}
pub fn particles(left_arm: bool, script: &str) {
    api_v3::particles(left_arm, script)
}
pub fn arm_states(id: &str, look: ArmStateLook) {
    api_v3::arm_states(id, look)
}
pub fn hot_items(id: &str, items: ItemPredicate) {
    api_v3::hot_items(id, items)
}
pub fn hide_layers(id: &str, look: LayerLook) {
    api_v3::hide_layers(id, look)
}
pub fn use_minecraft_hands_for(id: &str, when: ArmCondition) {
    api_v3::use_minecraft_hands_for(id, when)
}
pub fn hide_hands(id: &str, when: BoolFn) {
    api_v3::hide_hands(id, when)
}
pub fn arm_texture(id: &str, look: ArmTextureLook) {
    api_v3::arm_texture(id, look)
}
pub fn arm_overlays(id: &str, look: ArmOverlayLook) {
    api_v3::arm_overlays(id, look)
}
pub fn arm_flames(id: &str, look: ArmFlameLook) {
    api_v3::arm_flames(id, look)
}
pub fn draw_on_arm(id: &str, handler: ArmDrawHandler) {
    api_v3::draw_on_arm(id, handler)
}
pub fn draw_item(id: &str, handler: ItemDrawHandler) {
    api_v3::draw_item(id, handler)
}
pub fn hand_point_in_world(
    left_arm: bool,
    on_item: bool,
    x: f32,
    y: f32,
    z: f32,
    out_xyz: &mut [f64],
) -> bool {
    api_v3::hand_point_in_world(left_arm, on_item, x, y, z, out_xyz)
}
pub fn hand_point_on_screen(
    left_arm: bool,
    on_item: bool,
    x: f32,
    y: f32,
    z: f32,
    out_xy: &mut [f32],
) -> bool {
    api_v3::hand_point_on_screen(left_arm, on_item, x, y, z, out_xy)
}
pub fn movement_scale(id: &str, scale: MovementScale) {
    api_v3::movement_scale(id, scale)
}
pub fn item_display(id: &str, look: ItemDisplayLook) {
    api_v3::item_display(id, look)
}
pub fn keep_item_use_visuals(id: &str, items: ItemPredicate) {
    api_v3::keep_item_use_visuals(id, items)
}
pub fn restrict_setting(id: &str, row_id: &str, when: BoolFn) {
    api_v3::restrict_setting(id, row_id, when)
}
pub fn menu_rows(id: &str, tab_id: &str, after_row_id: Option<&str>, rows: MenuRows) {
    api_v3::menu_rows(id, tab_id, after_row_id, rows)
}
pub fn editor_target(
    id: &str,
    label: &str,
    target: std::rc::Rc<std::cell::RefCell<dyn PoseTarget>>,
) {
    api_v3::editor_target(id, label, target)
}
