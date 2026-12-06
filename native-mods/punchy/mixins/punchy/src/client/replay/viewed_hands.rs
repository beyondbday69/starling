//! Port of `punchy.client.replay.ViewedHands`: the first-person
//! hands of the *viewed* player (the player the camera follows — a
//! spectated player, or the local player from a follow camera),
//! re-simulated from that player's observable state: equip swaps,
//! swings, item uses, crossbow shots, swimming and horse riding, on
//! three pose layers (main hand, off hand, swim) plus the procedural
//! `Gait`.
//!
//! Java reads an `AbstractClientPlayer` directly; the port reads a
//! [`ViewedSnapshot`] — the same fields, flattened — which the render
//! boundary builds for the viewed player (Stage 4b; there is no
//! viewed-player render entry in the host yet, so nothing constructs
//! these snapshots in game yet — see STAGE4_NOTES.md). Clip
//! resolution goes through [`super::viewed_clips`], the port of
//! Java's `state.ViewedClips`.
//!
//! Divergences forced by the port's shape, all behaviour-preserving
//! at the boundaries that exist today:
//! - `LiveSprings` (Java's reflection save/restore of the *local*
//!   movement machine's springs around viewed plays) has no work to
//!   do here: the viewed layers are separate handlers and never touch
//!   the local player's machines. The calls are kept as comments.
//! - `PoseHandler.isDualHandedPoseActive` / `resolveArmPoseOwnership`
//!   are re-implemented locally over the Rust handler's state (the
//!   overlay arm-mask path does not exist in the Rust handler).
//! - Java's `pose(parts, partial)` *applies* the layers to model
//!   parts; the port's `pose_matrices` returns the layers' bone
//!   matrices in the same application order (off, main, swim) for
//!   the Stage 4b boundary to apply.

use std::collections::HashMap;
use std::rc::Rc;

use super::gait::Gait;
use super::swing_watch::SwingWatch;
use super::viewed_clips::{self, Sequence};
use super::viewed_items::ViewedItems;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::pose_handler::PoseHandler;
use crate::client::animation::punchy_animation_manager::{
    PunchyAnimationManager, clip_speed_multiplier, is_clip_named,
};
use crate::client::state::{Arm, Hand, ItemSnapshot};

/// One tick of the viewed player's observable state (Java's
/// `AbstractClientPlayer` reads, flattened).
#[derive(Clone, Debug)]
pub struct ViewedSnapshot {
    pub main_arm: Arm,
    pub main_hand: ItemSnapshot,
    pub off_hand: ItemSnapshot,
    pub using_item: bool,
    pub used_hand: Hand,
    /// Ticks the current use has been held (`getTicksUsingItem`).
    pub ticks_using_item: i32,
    pub swinging: bool,
    pub swing_time: i32,
    pub swinging_hand: Option<Hand>,
    /// Per-tick position delta (`getX() - xo`, …).
    pub delta: [f32; 3],
    /// Body yaw in degrees (`getYRot`).
    pub y_rot_deg: f32,
    pub on_ground: bool,
    pub sprinting: bool,
    pub crouching: bool,
    pub swimming: bool,
    pub in_water: bool,
    pub under_water: bool,
    pub passenger: bool,
    /// Abilities flying (`getAbilities().flying`).
    pub flying: bool,
    pub fall_flying: bool,
    pub vehicle_is_horse: bool,
    /// The horse's per-tick delta (dx, dz) when riding one.
    pub vehicle_delta: [f32; 2],
    pub scoping: bool,
}

impl Default for ViewedSnapshot {
    fn default() -> Self {
        Self {
            main_arm: Arm::Right,
            main_hand: ItemSnapshot::default(),
            off_hand: ItemSnapshot::default(),
            using_item: false,
            used_hand: Hand::Main,
            ticks_using_item: 0,
            swinging: false,
            swing_time: 0,
            swinging_hand: None,
            delta: [0.0, 0.0, 0.0],
            y_rot_deg: 0.0,
            on_ground: true,
            sprinting: false,
            crouching: false,
            swimming: false,
            in_water: false,
            under_water: false,
            passenger: false,
            flying: false,
            fall_flying: false,
            vehicle_is_horse: false,
            vehicle_delta: [0.0, 0.0],
            scoping: false,
        }
    }
}

impl ViewedSnapshot {
    pub fn item_in_hand(&self, hand: Hand) -> &ItemSnapshot {
        match hand {
            Hand::Main => &self.main_hand,
            Hand::Off => &self.off_hand,
        }
    }

    pub fn use_item(&self) -> &ItemSnapshot {
        self.item_in_hand(self.used_hand)
    }

    fn has_offhand_item(&self) -> bool {
        !self.off_hand.is_empty()
    }
}

const TICK_SECONDS: f32 = 0.05;
/// Java's `MAX_PUT_AWAY`: ticks an equip-out may run before the new
/// item is brought up regardless.
const MAX_PUT_AWAY: i32 = 12;
/// Java's `ATTACK_GAP`: ticks before the same attack clip may
/// retrigger.
const ATTACK_GAP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    None,
    Out,
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Eat,
    Drink,
    Shield,
    Bow,
    Crossbow,
    Trident,
    Spear,
    Horn,
    Other,
}

#[derive(Clone, Debug)]
struct HandState {
    /// Java's `Hand.hand`: which hand this state belongs to (the
    /// owner indexes by it; kept for parity and debugging).
    #[allow(dead_code)]
    hand: Hand,
    shown: ItemSnapshot,
    pending: Option<ItemSnapshot>,
    phase: Phase,
    clip: Option<Rc<AnimationClip>>,
    attack_clip: Option<Rc<AnimationClip>>,
    ticks: i32,
    since_attack: i32,
    charged: bool,
}

impl HandState {
    fn new(hand: Hand, shown: ItemSnapshot) -> Self {
        Self {
            hand,
            charged: shown.charged_crossbow,
            shown,
            pending: None,
            phase: Phase::None,
            clip: None,
            attack_clip: None,
            ticks: 0,
            since_attack: 100,
        }
    }
}

#[derive(Clone, Debug)]
struct UseState {
    hand: Hand,
    kind: Kind,
    stack: ItemSnapshot,
    ticks: i32,
    clip: Option<Rc<AnimationClip>>,
    sequence: Option<Sequence>,
    in_loop: bool,
}

#[derive(Clone, Debug, Default)]
struct ArmItem {
    stack: ItemSnapshot,
    hidden: bool,
    force_show: bool,
}

impl ArmItem {
    fn set(&mut self, stack: ItemSnapshot, hidden: bool, force_show: bool) {
        self.stack = stack;
        self.hidden = hidden;
        self.force_show = force_show;
    }
}

#[derive(Clone, Debug, Default)]
struct Look {
    left: ArmItem,
    right: ArmItem,
    source: Option<Arm>,
    both: bool,
    shield: bool,
    thrown: bool,
}

const MAIN_LAYER: usize = 0;
const OFF_LAYER: usize = 1;

pub struct ViewedHands {
    /// Java's `mainLayer` / `offLayer` (index with `MAIN_LAYER` /
    /// `OFF_LAYER`).
    layers: [PoseHandler; 2],
    swim_layer: PoseHandler,
    gait: Gait,
    main: HandState,
    off: HandState,
    main_arm: Arm,
    use_state: Option<UseState>,
    main_source: Option<Arm>,
    off_source: Option<Arm>,
    main_look: Option<Look>,
    off_look: Option<Look>,
    swings: SwingWatch,
    /// Stage 5: the tuning data the clip lookups consult (set by
    /// `ReplayHands` from the engine's applied config).
    pub tuning: crate::config::punchy_tuning_config::TuningData,
    swim_clip: Option<Rc<AnimationClip>>,
    ride_clip: Option<Rc<AnimationClip>>,
    items: ViewedItems,
}

impl ViewedHands {
    /// Java's `ViewedHands(player)` constructor: capture the player's
    /// current stacks and arm, prime the swing watch, reset the gait,
    /// and cold-start any use already in progress.
    pub fn new(snap: &ViewedSnapshot, manager: &PunchyAnimationManager) -> Self {
        let mut hands = Self {
            layers: [PoseHandler::new(), PoseHandler::new()],
            swim_layer: PoseHandler::new(),
            gait: Gait::new(),
            main: HandState::new(Hand::Main, snap.main_hand.clone()),
            off: HandState::new(Hand::Off, snap.off_hand.clone()),
            main_arm: snap.main_arm,
            use_state: None,
            main_source: None,
            off_source: None,
            main_look: None,
            off_look: None,
            swings: SwingWatch::new(),
            tuning: crate::config::punchy_tuning_config::TuningData::default(),
            swim_clip: None,
            ride_clip: None,
            items: ViewedItems::new(),
        };
        hands.swings.started(snap.swinging, snap.swing_time);
        hands.gait.reset();
        if snap.using_item {
            hands.start_use(snap, manager, true);
        }
        hands
    }

    /// Java's `tick(player)`: one tick of the re-simulation.
    pub fn tick(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        self.main_arm = snap.main_arm;
        self.main.since_attack += 1;
        self.off.since_attack += 1;
        self.tick_gait(snap);
        self.tick_use(snap, manager);
        self.tick_swing(snap, manager);
        let main_actual = snap.main_hand.clone();
        self.tick_equip(Hand::Main, &main_actual, snap, manager);
        let off_actual = snap.off_hand.clone();
        self.tick_equip(Hand::Off, &off_actual, snap, manager);
        let main_actual = snap.main_hand.clone();
        self.tick_crossbow(Hand::Main, &main_actual, snap, manager);
        let off_actual = snap.off_hand.clone();
        self.tick_crossbow(Hand::Off, &off_actual, snap, manager);
        self.tick_swim_and_ride(snap, manager);
        let speed = manager.animation_speed;
        self.layers[MAIN_LAYER].tick(TICK_SECONDS, speed);
        self.layers[OFF_LAYER].tick(TICK_SECONDS, speed);
        self.swim_layer.tick(TICK_SECONDS, speed);
        self.bring_up_at_swap(Hand::Main, snap, manager);
        self.bring_up_at_swap(Hand::Off, snap, manager);
        let main_source = self.main_source;
        self.main_look = self.look(MAIN_LAYER, main_source, snap, manager);
        let off_source = self.off_source;
        self.off_look = self.look(OFF_LAYER, off_source, snap, manager);
    }

    pub fn main_arm(&self) -> Arm {
        self.main_arm
    }

    pub fn hand_of(&self, arm: Arm) -> Hand {
        if arm == self.main_arm {
            Hand::Main
        } else {
            Hand::Off
        }
    }

    pub fn arm_of(&self, hand: Hand) -> Arm {
        hand.arm(self.main_arm)
    }

    /// Java's `shown(hand)`: the stack this hand currently shows
    /// (mid-equip, the outgoing stack).
    pub fn shown(&self, hand: Hand) -> &ItemSnapshot {
        match hand {
            Hand::Main => &self.main.shown,
            Hand::Off => &self.off.shown,
        }
    }

    pub fn shown_arm(&self, arm: Arm) -> &ItemSnapshot {
        self.shown(self.hand_of(arm))
    }

    pub fn gait(&self) -> &Gait {
        &self.gait
    }

    /// The current clip on a hand layer (debug/tests).
    pub fn layer_clip_name(&self, hand: Hand) -> Option<&str> {
        self.layers[Self::layer_of(hand)].current_clip_name()
    }

    /// The current clip on the swim layer (debug/tests).
    pub fn swim_clip_name(&self) -> Option<&str> {
        self.swim_layer.current_clip_name()
    }

    /// Java's `scoping(player)`.
    pub fn scoping(snap: &ViewedSnapshot) -> bool {
        snap.scoping
    }

    fn hand_state(&self, hand: Hand) -> &HandState {
        match hand {
            Hand::Main => &self.main,
            Hand::Off => &self.off,
        }
    }

    fn hand_state_mut(&mut self, hand: Hand) -> &mut HandState {
        match hand {
            Hand::Main => &mut self.main,
            Hand::Off => &mut self.off,
        }
    }

    fn layer_of(hand: Hand) -> usize {
        match hand {
            Hand::Main => MAIN_LAYER,
            Hand::Off => OFF_LAYER,
        }
    }

    fn other_layer(layer: usize) -> usize {
        1 - layer
    }

    /// The manager's dual-handed window test for one of the viewed
    /// layers at its interpolated time (Java's
    /// `PoseHandler.isDualHandedPoseActive`, non-overlay path).
    fn dual_pose_active(
        &self,
        layer: usize,
        partial: f32,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> bool {
        let handler = &self.layers[layer];
        if let Some(clip) = handler.current_clip() {
            if handler.is_playing() || handler.is_blend_out_active() {
                let time = handler.interpolated_time(partial);
                if manager.is_dual_handed_active(clip, time, snap.has_offhand_item()) {
                    return true;
                }
            }
        }
        if let (Some(clip), Some(_arm)) = (handler.secondary_clip(), handler.secondary_arm()) {
            let time = handler.secondary_time();
            return manager.is_dual_handed_active(clip, time, snap.has_offhand_item());
        }
        false
    }

    /// Java's `layerFor(arm, partialTicks)`: a dual-handed layer
    /// poses both arms; otherwise the arm's own hand layer.
    pub fn layer_for(
        &self,
        arm: Arm,
        partial: f32,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> usize {
        if self.dual_pose_active(OFF_LAYER, partial, snap, manager) {
            OFF_LAYER
        } else if self.dual_pose_active(MAIN_LAYER, partial, snap, manager) {
            MAIN_LAYER
        } else {
            Self::layer_of(self.hand_of(arm))
        }
    }

    /// Java's `PoseHandler.resolveArmPoseOwnership` (non-overlay
    /// path), as `(owns_arm, dual_handed)` for one layer and arm.
    fn arm_pose_ownership(
        &self,
        layer: &PoseHandler,
        arm: Arm,
        partial: f32,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> (bool, bool) {
        if let Some(clip) = layer.current_clip() {
            if layer.is_playing() || layer.is_blend_out_active() {
                let time = layer.interpolated_time(partial);
                let dual = manager.is_dual_handed_active(clip, time, snap.has_offhand_item());
                let owns = dual || layer.active_arm() == Some(arm);
                if owns && (dual || clip_has_tracks_for_arm(clip, arm)) {
                    return (true, dual);
                }
            }
        }
        if let (Some(clip), Some(secondary_arm)) = (layer.secondary_clip(), layer.secondary_arm()) {
            let dual = manager.is_dual_handed_active(
                clip,
                layer.secondary_time(),
                snap.has_offhand_item(),
            );
            if secondary_arm == arm || dual {
                return (true, dual);
            }
        }
        (false, false)
    }

    /// Java's `posesArm(arm, partialTicks)`: whether the viewed hands
    /// (rather than vanilla) pose this arm this frame.
    pub fn poses_arm(
        &self,
        arm: Arm,
        partial: f32,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> bool {
        let hand = self.hand_of(arm);
        if self.hand_state(hand).phase != Phase::None {
            return true;
        }
        let (_main_owns, main_dual) =
            self.arm_pose_ownership(&self.layers[MAIN_LAYER], arm, partial, snap, manager);
        let (off_owns, _) =
            self.arm_pose_ownership(&self.layers[OFF_LAYER], arm, partial, snap, manager);
        main_dual
            || (off_owns && hand == Hand::Off)
            || self
                .arm_pose_ownership(&self.swim_layer, arm, partial, snap, manager)
                .0
    }

    /// Java's `drawn(arm, player)`: the stack the arm actually draws
    /// with — the use stack while using, else the shown stack as the
    /// current look's item effects rewrite it.
    pub fn drawn(&self, arm: Arm, snap: &ViewedSnapshot) -> ItemSnapshot {
        let shown = self.shown_arm(arm).clone();
        let hand = self.hand_of(arm);
        if snap.using_item && snap.used_hand == hand {
            return shown;
        }
        let Some(look) = self.look_for(arm) else {
            return shown;
        };
        if look.thrown && look.source == Some(arm) {
            return ItemSnapshot::default();
        }
        let arm_item = if arm == Arm::Left {
            &look.left
        } else {
            &look.right
        };
        if arm_item.hidden {
            ItemSnapshot::default()
        } else if !arm_item.stack.is_empty() {
            arm_item.stack.clone()
        } else if !arm_item.force_show
            && look.both
            && look.source.is_some()
            && look.source != Some(arm)
            && !look.shield
        {
            ItemSnapshot::default()
        } else {
            shown
        }
    }

    /// Java's `plainWhileUsed(hand)`: while a use clip with mesh
    /// suppression windows plays, whether the plain (vanilla) item
    /// pose applies.
    pub fn plain_while_used(&self, hand: Hand) -> bool {
        let Some(use_state) = &self.use_state else {
            return false;
        };
        if use_state.hand != hand || use_state.clip.is_none() {
            return false;
        }
        let layer = &self.layers[Self::layer_of(hand)];
        if !layer.is_playing() {
            return false;
        }
        let Some(clip) = layer.current_clip() else {
            return false;
        };
        if is_clip_named(clip, "use_shield") || is_clip_named(clip, "use_trident") {
            return true;
        }
        if !clip.has_effect_any("start_mesh_animation")
            && !clip.has_effect_any("loadstart")
            && !clip.has_effect_any("load_start")
            && !clip.has_effect_any("suppress_mesh_animation")
        {
            return false;
        }
        let time = layer.current_time();
        let suppress = last_effect(clip, "suppress_mesh_animation", time);
        let start = last_effect(clip, "start_mesh_animation", time)
            .max(last_effect(clip, "loadstart", time))
            .max(last_effect(clip, "load_start", time));
        suppress > start || start < 0.0
    }

    /// Java's `pose(parts, partialTicks)`, as data: the layers' bone
    /// matrices merged in Java's application order (off layer, then
    /// main layer, then the swim layer while it is engaged). Java
    /// applies them onto the model's parts; Stage 4b applies these.
    pub fn pose_matrices(
        &self,
        partial: f32,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> HashMap<String, Mat4> {
        let main_dual = self.dual_pose_active(MAIN_LAYER, partial, snap, manager);
        let off_dual = self.dual_pose_active(OFF_LAYER, partial, snap, manager);
        let mut matrices = HashMap::new();
        if !main_dual || off_dual {
            matrices.extend(self.layers[OFF_LAYER].pose_matrices(partial));
        }
        if !off_dual {
            matrices.extend(self.layers[MAIN_LAYER].pose_matrices(partial));
        }
        if self.swim_clip.is_some()
            || self.swim_layer.is_playing()
            || self.swim_layer.is_blend_out_active()
        {
            matrices.extend(self.swim_layer.pose_matrices(partial));
        }
        matrices
    }

    fn look_for(&self, arm: Arm) -> Option<&Look> {
        let main_look = self.main_look.as_ref();
        let off_look = self.off_look.as_ref();
        match off_look {
            None => main_look,
            Some(off) => {
                if !off.both && self.hand_of(arm) != Hand::Off {
                    main_look
                } else {
                    off_look
                }
            }
        }
    }

    /// Java's `look(layer, source)`: parse the layer's current clip
    /// effects into an item `Look`.
    fn look(
        &mut self,
        layer: usize,
        source: Option<Arm>,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) -> Option<Look> {
        let handler = &self.layers[layer];
        let clip = if handler.is_playing() {
            handler.current_clip().cloned()
        } else {
            None
        }?;
        let time = handler.current_time();
        let mut look = Look {
            source,
            both: manager.is_dual_handed_active(&clip, time, snap.has_offhand_item()),
            shield: is_clip_named(&clip, "use_shield"),
            thrown: is_clip_named(&clip, "use_trident_throw")
                || is_clip_named(&clip, "use_trident_throw_loyalty"),
            ..Look::default()
        };
        let mut effects: Vec<String> = clip.effects().iter().cloned().collect();
        item_effects(&effects, &mut look, &mut self.items);
        for (_, set) in clip.timeline_effects_up_to(time) {
            effects = set.iter().cloned().collect();
            item_effects(&effects, &mut look, &mut self.items);
        }
        Some(look)
    }

    fn tick_gait(&mut self, snap: &ViewedSnapshot) {
        let yaw = snap.y_rot_deg.to_radians() as f64;
        let (dx, dy, dz) = (
            snap.delta[0] as f64,
            snap.delta[1] as f64,
            snap.delta[2] as f64,
        );
        let forward = (-dx * yaw.sin() + dz * yaw.cos()) as f32;
        let left = (dx * yaw.cos() + dz * yaw.sin()) as f32;
        let on_foot = !snap.swimming && !snap.fall_flying && !snap.passenger && !snap.flying;
        self.gait.tick(
            forward,
            left,
            dy as f32,
            snap.on_ground,
            snap.sprinting,
            snap.crouching,
            on_foot,
        );
    }

    fn tick_swim_and_ride(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        let registry = &manager.registry;
        let swim = if snap.swimming {
            viewed_clips::exact(registry, "swiming")
        } else if snap.in_water && !snap.on_ground && !snap.under_water && !snap.passenger {
            viewed_clips::exact(registry, "swiming_above")
        } else {
            None
        };
        if !same_clip(&swim, &self.swim_clip) {
            self.swim_clip = swim.clone();
            match swim {
                None => {
                    self.swim_layer.set_looping(false);
                    self.swim_layer.stop_immediate_with_smooth_blend_out(0.3);
                }
                Some(clip) => {
                    self.swim_layer.set_active_arm(None);
                    self.play_swim(clip, manager);
                }
            }
        }

        let ride = if snap.vehicle_is_horse {
            let (dx, dz) = (snap.vehicle_delta[0], snap.vehicle_delta[1]);
            let moving = dx * dx + dz * dz > 0.0025;
            viewed_clips::exact(
                registry,
                if moving {
                    "newhorse_riding_loop"
                } else {
                    "newhorse_riding_idle"
                },
            )
        } else {
            None
        };
        let main_current = self.layers[MAIN_LAYER].current_clip().cloned();
        let main_is_ride = match (&main_current, &self.ride_clip) {
            (Some(current), Some(ride)) => Rc::ptr_eq(current, ride),
            _ => false,
        };
        if !same_clip(&ride, &self.ride_clip) {
            if main_is_ride && ride.is_none() {
                self.layers[MAIN_LAYER].set_looping(false);
                self.layers[MAIN_LAYER].stop_immediate_with_smooth_blend_out(0.3);
            }
            self.ride_clip = ride.clone();
        }
        let main_busy = self
            .use_state
            .as_ref()
            .is_some_and(|use_state| use_state.hand == Hand::Main)
            || self.main.phase != Phase::None;
        if let Some(clip) = ride {
            if !main_busy
                && (main_current.is_none()
                    || main_is_ride && !same_clip(&main_current, &Some(clip.clone())))
            {
                self.layers[MAIN_LAYER].set_active_arm(None);
                let from_current = main_current.is_some();
                self.play(MAIN_LAYER, clip, false, from_current, true, None, manager);
            }
        }
    }

    fn tick_swing(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        if !self.swings.started(snap.swinging, snap.swing_time) || snap.using_item {
            return;
        }
        let hand = SwingWatch::hand(snap.swinging_hand);
        let layer = Self::layer_of(hand);
        let since = self.hand_state(hand).since_attack;
        let attack_clip = self.hand_state(hand).attack_clip.clone();
        let layer_clip = self.layers[layer].current_clip().cloned();
        let retrigger = since >= ATTACK_GAP
            || !self.layers[layer].is_playing()
            || !same_clip(&layer_clip, &attack_clip);
        if !retrigger {
            return;
        }
        let actual = snap.item_in_hand(hand).clone();
        self.finish_equip(hand, &actual);
        let stack = self.hand_state(hand).shown.clone();
        let arm = self.arm_of(hand);
        if let Some(clip) = viewed_clips::attack(
            &manager.registry,
            &self.tuning,
            &stack,
            hand,
            self.main_arm,
            arm == Arm::Right,
        ) {
            let dual = manager.is_dual_handed_active(&clip, 0.0, snap.has_offhand_item());
            self.layers[layer].set_active_arm(if dual { None } else { Some(arm) });
            self.layers[layer].set_looping(false);
            self.play(layer, clip.clone(), false, false, false, Some(arm), manager);
            if dual {
                let other = Self::other_layer(layer);
                self.layers[other].set_looping(false);
                self.layers[other].stop_immediate_with_smooth_blend_out(0.1);
            }
            let state = self.hand_state_mut(hand);
            state.attack_clip = Some(clip);
            state.since_attack = 0;
        }
    }

    fn tick_equip(
        &mut self,
        hand: Hand,
        actual: &ItemSnapshot,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) {
        if self
            .use_state
            .as_ref()
            .is_some_and(|use_state| use_state.hand == hand)
        {
            self.finish_equip(hand, actual);
            return;
        }
        let layer = Self::layer_of(hand);
        let arm = self.arm_of(hand);
        let right = arm == Arm::Right;
        match self.hand_state(hand).phase {
            Phase::None => {
                if !same_item(&self.hand_state(hand).shown, actual) {
                    self.hand_state_mut(hand).pending = Some(actual.clone());
                    let shown = self.hand_state(hand).shown.clone();
                    let clip = if shown.is_empty() {
                        None
                    } else {
                        viewed_clips::equip(
                            &manager.registry,
                            &self.tuning,
                            false,
                            &shown,
                            hand,
                            self.main_arm,
                            right,
                        )
                    };
                    match clip {
                        Some(clip) => {
                            let from_current = self.layers[layer].is_playing();
                            self.layers[layer].set_active_arm(Some(arm));
                            self.layers[layer].set_looping(false);
                            self.play(
                                layer,
                                clip.clone(),
                                false,
                                from_current,
                                false,
                                Some(arm),
                                manager,
                            );
                            let state = self.hand_state_mut(hand);
                            state.clip = Some(clip);
                            state.phase = Phase::Out;
                            state.ticks = 0;
                        }
                        None => self.bring_up(hand, snap, manager),
                    }
                }
            }
            Phase::Out => {
                self.hand_state_mut(hand).ticks += 1;
                if !same_item(
                    self.hand_state(hand)
                        .pending
                        .as_ref()
                        .unwrap_or(&ItemSnapshot::default()),
                    actual,
                ) {
                    self.hand_state_mut(hand).pending = Some(actual.clone());
                }
                let playing_clip = self.layers[layer].current_clip().cloned();
                let on_clip = self.layers[layer].is_playing()
                    && same_clip(&playing_clip, &self.hand_state(hand).clip);
                let done = !on_clip
                    || Self::at_swap(self.hand_state(hand), &self.layers[layer])
                    || self.hand_state(hand).ticks >= MAX_PUT_AWAY;
                if done {
                    self.bring_up(hand, snap, manager);
                }
            }
            Phase::In => {
                self.hand_state_mut(hand).ticks += 1;
                if !same_item(&self.hand_state(hand).shown, actual) {
                    self.hand_state_mut(hand).phase = Phase::None;
                    self.tick_equip(hand, actual, snap, manager);
                } else if !self.layers[layer].is_playing()
                    || !same_clip(
                        &self.layers[layer].current_clip().cloned(),
                        &self.hand_state(hand).clip,
                    )
                {
                    let state = self.hand_state_mut(hand);
                    state.phase = Phase::None;
                    state.clip = None;
                }
            }
        }
    }

    /// Java's `atSwap(hand, layer)`: the equip-out clip reached its
    /// swap point (or its end).
    fn at_swap(state: &HandState, layer: &PoseHandler) -> bool {
        match &state.clip {
            Some(clip) => {
                if !layer.is_playing() || !same_clip(&layer.current_clip().cloned(), &state.clip) {
                    return false;
                }
                let time = layer.current_time();
                clip.is_effect_active("swap_end", time)
                    || clip.is_effect_active("swap_items", time)
                    || clip.is_effect_active("swap_item", time)
                    || clip.length() <= 0.0
                    || time >= clip.length() - 0.05
            }
            None => false,
        }
    }

    fn bring_up_at_swap(
        &mut self,
        hand: Hand,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) {
        let layer = Self::layer_of(hand);
        if self.hand_state(hand).phase == Phase::Out
            && Self::at_swap(self.hand_state(hand), &self.layers[layer])
        {
            self.bring_up(hand, snap, manager);
        }
    }

    /// Java's `bringUp(hand, layer, arm)`: swap the shown stack to the
    /// pending one and play the equip-in clip, or blend out when
    /// there is none.
    fn bring_up(&mut self, hand: Hand, _snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        let layer = Self::layer_of(hand);
        let arm = self.arm_of(hand);
        {
            let state = self.hand_state_mut(hand);
            state.shown = state.pending.take().unwrap_or_default();
            state.charged = state.shown.charged_crossbow;
        }
        let shown = self.hand_state(hand).shown.clone();
        let empty_off = hand == Hand::Off && shown.is_empty();
        let clip = if empty_off {
            None
        } else {
            viewed_clips::equip(
                &manager.registry,
                &self.tuning,
                true,
                &shown,
                hand,
                self.main_arm,
                arm == Arm::Right,
            )
        };
        match clip {
            None => {
                let state = self.hand_state_mut(hand);
                state.phase = Phase::None;
                state.clip = None;
                if self.layers[layer].is_playing() && self.layers[layer].current_clip().is_some() {
                    self.layers[layer].set_looping(false);
                    self.layers[layer].stop_immediate_with_smooth_blend_out(0.2);
                }
            }
            Some(clip) => {
                let from_current = self.layers[layer].is_playing();
                self.layers[layer].set_active_arm(Some(arm));
                self.layers[layer].set_looping(false);
                self.play(
                    layer,
                    clip.clone(),
                    false,
                    from_current,
                    false,
                    Some(arm),
                    manager,
                );
                let state = self.hand_state_mut(hand);
                state.clip = Some(clip);
                state.phase = Phase::In;
                state.ticks = 0;
            }
        }
    }

    fn finish_equip(&mut self, hand: Hand, actual: &ItemSnapshot) {
        let state = self.hand_state_mut(hand);
        state.shown = actual.clone();
        state.pending = None;
        state.phase = Phase::None;
        state.clip = None;
    }

    fn tick_use(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        let using = snap.using_item && !snap.use_item().is_empty();
        if using {
            let hand = snap.used_hand;
            let stack = snap.use_item().clone();
            let kind = kind_of(&stack);
            let continuing = self.use_state.as_ref().is_some_and(|use_state| {
                use_state.hand == hand
                    && use_state.kind == kind
                    && same_item(&use_state.stack, &stack)
            });
            if continuing {
                if let Some(use_state) = &mut self.use_state {
                    use_state.ticks += 1;
                    use_state.stack = stack;
                }
                self.continue_use(snap, manager);
            } else {
                if self.use_state.is_some() {
                    self.end_use(snap, manager, false);
                }
                self.start_use(snap, manager, false);
            }
        } else if self.use_state.is_some() {
            self.end_use(snap, manager, true);
        }
    }

    fn start_use(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager, cold: bool) {
        let hand = snap.used_hand;
        let stack = snap.use_item().clone();
        let kind = kind_of(&stack);
        let mut use_state = UseState {
            hand,
            kind,
            stack: stack.clone(),
            ticks: snap.ticks_using_item.max(0),
            clip: None,
            sequence: None,
            in_loop: false,
        };
        let actual = snap.item_in_hand(hand).clone();
        self.finish_equip(hand, &actual);
        let arm = self.arm_of(hand);
        let right = arm == Arm::Right;
        let registry = &manager.registry;
        match kind {
            Kind::Eat | Kind::Drink => {
                let sequence = viewed_clips::consume(
                    registry,
                    &self.tuning,
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                    kind == Kind::Drink,
                );
                use_state.clip = sequence
                    .start
                    .clone()
                    .or_else(|| sequence.loop_clip.clone());
                use_state.in_loop = sequence.start.is_none();
                use_state.sequence = Some(sequence);
            }
            Kind::Shield => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    "use_shield",
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Bow => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    "use_bow",
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Crossbow => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    "use_crossbow",
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Trident => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    "use_trident",
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Spear => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    spear_pose(use_state.ticks),
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Horn => {
                use_state.clip = viewed_clips::use_clip(
                    registry,
                    &self.tuning,
                    "use_horn",
                    &stack,
                    hand,
                    self.main_arm,
                    right,
                );
            }
            Kind::Other => {}
        }
        if let Some(clip) = use_state.clip.clone() {
            let layer = Self::layer_of(hand);
            let dual = manager.is_dual_handed_active(&clip, 0.0, snap.has_offhand_item());
            self.layers[layer].set_active_arm(if dual { None } else { Some(arm) });
            let looping = if kind != Kind::Eat && kind != Kind::Drink {
                !clip.is_hold_on_last_frame()
            } else {
                use_state.in_loop
            };
            let from_current = self.layers[layer].is_playing();
            self.play(layer, clip, cold, from_current, looping, Some(arm), manager);
            if dual {
                let other = Self::other_layer(layer);
                self.layers[other].set_looping(false);
                self.layers[other].stop_immediate_with_smooth_blend_out(0.1);
            }
        }
        self.use_state = Some(use_state);
    }

    fn continue_use(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager) {
        let Some(use_state) = self.use_state.clone() else {
            return;
        };
        let layer = Self::layer_of(use_state.hand);
        let arm = self.arm_of(use_state.hand);
        if (use_state.kind == Kind::Eat || use_state.kind == Kind::Drink) && !use_state.in_loop {
            if let Some(sequence) = &use_state.sequence {
                let loop_clip = sequence.loop_clip.clone();
                let current = self.layers[layer].current_clip().cloned();
                let stale = !self.layers[layer].is_playing()
                    || !same_clip(&current, &use_state.clip)
                    || use_state.clip.as_ref().is_some_and(|clip| {
                        clip.length() > 0.0
                            && self.layers[layer].current_time() >= clip.length() - 0.05
                    });
                if stale {
                    if let Some(loop_clip) = loop_clip {
                        if let Some(state) = &mut self.use_state {
                            state.in_loop = true;
                            state.clip = Some(loop_clip.clone());
                        }
                        self.play(layer, loop_clip, false, true, true, Some(arm), manager);
                    }
                }
            }
        } else if use_state.kind == Kind::Spear {
            let clip = viewed_clips::use_clip(
                &manager.registry,
                &self.tuning,
                spear_pose(use_state.ticks),
                &use_state.stack,
                use_state.hand,
                self.main_arm,
                arm == Arm::Right,
            );
            if let Some(clip) = clip {
                if !same_clip(&Some(clip.clone()), &use_state.clip) {
                    let looping = !clip.is_hold_on_last_frame();
                    if let Some(state) = &mut self.use_state {
                        state.clip = Some(clip.clone());
                    }
                    self.play(layer, clip, false, true, looping, Some(arm), manager);
                }
            }
        }
        let _ = snap;
    }

    fn end_use(&mut self, snap: &ViewedSnapshot, manager: &PunchyAnimationManager, released: bool) {
        let Some(use_state) = self.use_state.take() else {
            return;
        };
        if use_state.clip.is_none() {
            return;
        }
        let layer = Self::layer_of(use_state.hand);
        let arm = self.arm_of(use_state.hand);
        let right = arm == Arm::Right;
        let mut clip: Option<Rc<AnimationClip>> = None;
        if released {
            match use_state.kind {
                Kind::Eat | Kind::Drink => {
                    clip = use_state.sequence.as_ref().and_then(|s| s.end.clone());
                }
                Kind::Bow => {
                    if bow_power(use_state.ticks) >= 0.1 {
                        clip = viewed_clips::release(
                            &manager.registry,
                            &self.tuning,
                            "use_bow_shot",
                            &use_state.stack,
                            use_state.hand,
                        );
                    }
                }
                Kind::Trident => {
                    if use_state.ticks >= 10 {
                        clip = viewed_clips::use_clip(
                            &manager.registry,
                            &self.tuning,
                            "use_trident_throw",
                            &use_state.stack,
                            use_state.hand,
                            self.main_arm,
                            right,
                        );
                    }
                }
                _ => {}
            }
        }
        match clip {
            Some(clip) => {
                let dual = manager.is_dual_handed_active(&clip, 0.0, snap.has_offhand_item());
                self.layers[layer].set_active_arm(if dual { None } else { Some(arm) });
                self.layers[layer].set_blend_in_duration_next(0.05);
                self.layers[layer].set_blend_in_easing_next(
                    crate::client::animation::pose_handler::BlendInEasing::Smooth,
                );
                self.layers[layer].set_blend_in_real_time_next();
                self.play(layer, clip, false, true, false, Some(arm), manager);
            }
            None => {
                if same_clip(&self.layers[layer].current_clip().cloned(), &use_state.clip) {
                    self.layers[layer].set_looping(false);
                    self.layers[layer].stop_immediate_with_smooth_blend_out(0.25);
                }
            }
        }
    }

    fn tick_crossbow(
        &mut self,
        hand: Hand,
        actual: &ItemSnapshot,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
    ) {
        let charged_now = actual.charged_crossbow;
        let was_charged = self.hand_state(hand).charged;
        let shot = was_charged
            && !charged_now
            && same_item(&self.hand_state(hand).shown, actual)
            && self.use_state.is_none();
        self.hand_state_mut(hand).charged = charged_now;
        if shot {
            let arm = self.arm_of(hand);
            if let Some(clip) = viewed_clips::use_clip(
                &manager.registry,
                &self.tuning,
                "use_crossbow_shot",
                actual,
                hand,
                self.main_arm,
                arm == Arm::Right,
            ) {
                let layer = Self::layer_of(hand);
                let dual = manager.is_dual_handed_active(&clip, 0.0, snap.has_offhand_item());
                self.layers[layer].set_active_arm(if dual { None } else { Some(arm) });
                let from_current = self.layers[layer].is_playing();
                self.play(layer, clip, false, from_current, false, Some(arm), manager);
            }
        }
    }

    /// Java's `play(layer, clip, cold, fromCurrent, loop, source)`:
    /// play on one of the hand layers and remember its source arm.
    /// (Java's `LiveSprings.save/restore` around the play is a no-op
    /// here — see the module note.)
    fn play(
        &mut self,
        layer: usize,
        clip: Rc<AnimationClip>,
        cold: bool,
        from_current: bool,
        looping: bool,
        source: Option<Arm>,
        manager: &PunchyAnimationManager,
    ) {
        match layer {
            MAIN_LAYER => self.main_source = source,
            _ => self.off_source = source,
        }
        let speed = clip_speed_multiplier(&clip, manager.animation_speed);
        let hold = clip.is_hold_on_last_frame();
        let handler = &mut self.layers[layer];
        if from_current && !cold {
            handler.play_with_blend_from_current(clip, speed, hold);
        } else {
            handler.play_with(clip, speed, cold, hold);
        }
        handler.set_looping(looping);
    }

    /// The swim layer's play (Java inlines it in `tickSwimAndRide`:
    /// looping, no source arm).
    fn play_swim(&mut self, clip: Rc<AnimationClip>, manager: &PunchyAnimationManager) {
        let speed = clip_speed_multiplier(&clip, manager.animation_speed);
        let hold = clip.is_hold_on_last_frame();
        self.swim_layer.play_with(clip, speed, false, hold);
        self.swim_layer.set_looping(true);
    }
}

/// Java's clip identity test (`==` on clip objects).
fn same_clip(a: &Option<Rc<AnimationClip>>, b: &Option<Rc<AnimationClip>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Java's `sameItem(a, b)`: same item (either may be empty; two
/// empties are the same).
fn same_item(a: &ItemSnapshot, b: &ItemSnapshot) -> bool {
    if a.is_empty() || b.is_empty() {
        a.is_empty() && b.is_empty()
    } else {
        a.id == b.id
    }
}

/// Java's `clipHasTracksForArm`: the clip animates a bone of this
/// arm (bone naming follows `RowingRig.side`).
fn clip_has_tracks_for_arm(clip: &AnimationClip, arm: Arm) -> bool {
    let side = match arm {
        Arm::Left => 0,
        Arm::Right => 1,
    };
    clip.tracks()
        .keys()
        .any(|bone| crate::client::boat::rowing_rig::RowingRig::side_of_bone(bone) == side)
}

/// Java's `lastEffect(clip, effect, time)`: the last time the effect
/// fired at or before `time` — +∞ when it is a static effect, −∞
/// when it never fired.
fn last_effect(clip: &AnimationClip, effect: &str, time: f32) -> f32 {
    if clip.has_effect(effect) {
        return f32::INFINITY;
    }
    let mut last = f32::NEG_INFINITY;
    for (at, set) in clip.timeline_effects_up_to(time) {
        if set.contains(effect) {
            last = at;
        }
    }
    last
}

/// Java's `itemEffects(effects, look)`: the switch/hide/show item
/// effects of one effect set, in Java's two passes.
fn item_effects(effects: &[String], look: &mut Look, items: &mut ViewedItems) {
    for effect in effects {
        let s = effect.to_lowercase();
        let s = s.trim();
        if let Some(id) = s.strip_prefix("left_switch_item_") {
            let stack = items.stack(id);
            look.left.set(stack, false, true);
        } else if let Some(id) = s.strip_prefix("right_switch_item_") {
            let stack = items.stack(id);
            look.right.set(stack, false, true);
        }
    }
    for effect in effects {
        let s = effect.to_lowercase();
        let s = s.trim().to_string();
        if s.starts_with("hide_left_switch_item_") {
            look.left.set(ItemSnapshot::default(), true, false);
        } else if s.starts_with("hide_right_switch_item_") {
            look.right.set(ItemSnapshot::default(), true, false);
        } else if s == "show_left_switch_item" || s.starts_with("show_left_switch_item_") {
            let id = if s.len() > "show_left_switch_item_".len() {
                &s["show_left_switch_item_".len()..]
            } else {
                ""
            };
            let stack = if !id.is_empty() && id != "*" {
                items.stack(id)
            } else {
                ItemSnapshot::default()
            };
            look.left.set(stack, false, true);
        } else if s == "show_right_switch_item" || s.starts_with("show_right_switch_item_") {
            let id = if s.len() > "show_right_switch_item_".len() {
                &s["show_right_switch_item_".len()..]
            } else {
                ""
            };
            let stack = if !id.is_empty() && id != "*" {
                items.stack(id)
            } else {
                ItemSnapshot::default()
            };
            look.right.set(stack, false, true);
        }
        if s == "hide_item" {
            if let Some(source) = look.source {
                let target = if source == Arm::Right {
                    &mut look.left
                } else {
                    &mut look.right
                };
                target.set(ItemSnapshot::default(), true, false);
            }
        }
        if s == "hide_opposite_hand_item" || s == "show_opposite_hand_item" {
            if let Some(source) = look.source {
                let hide = s == "hide_opposite_hand_item";
                let target = if source == Arm::Right {
                    &mut look.left
                } else {
                    &mut look.right
                };
                target.set(ItemSnapshot::default(), hide, !hide);
            }
        }
    }
}

/// Java's `spearPose(ticks)`: the spear pose stage for a use
/// duration.
fn spear_pose(ticks: i32) -> &'static str {
    if ticks < 8 {
        "use_spear_pose_1"
    } else if ticks < 18 {
        "use_spear_pose_2"
    } else {
        "use_spear_pose_3"
    }
}

/// Java's `kindOf(stack)`: the use kind from the stack's use
/// animation.
fn kind_of(stack: &ItemSnapshot) -> Kind {
    match stack.use_animation.as_str() {
        "eat" => Kind::Eat,
        "drink" => Kind::Drink,
        "block" => Kind::Shield,
        "bow" => Kind::Bow,
        "crossbow" => Kind::Crossbow,
        "trident" => Kind::Trident,
        "spear" => Kind::Spear,
        "toot_horn" => Kind::Horn,
        _ => Kind::Other,
    }
}

/// Java's `BowItem.getPowerForTime(ticks)`.
fn bow_power(ticks: i32) -> f32 {
    let f = ticks as f32 / 20.0;
    let power = (f * f + 2.0 * f) / 3.0;
    power.min(1.0)
}
