//! Port of `punchy.client.boat.BoatDriver`: the tick-time core of
//! first-person boat rowing. While the player rides a boat in first
//! person it decides, per arm, whether the arm is free, busy with an
//! action clip, using an item, hidden, or left to Minecraft; steers
//! the `RowingRig` from the boat's paddle state (or the reverse
//! keys); stows the off arm when both arms are occupied and the
//! rowing effort is high; hands arms over to and from the oars
//! through `ArmHandoff`; publishes `BoatHands`; and plays the
//! `oar_row` clip family on the swim handler.
//!
//! Java's class is statics reading `Minecraft` directly; here it is a
//! struct the engine owns, fed by the `PlayerSnapshot` (whose riding
//! fields the glue now fills from the host's boat entity — see
//! STAGE4_NOTES.md) and the engine's `PunchyAnimationManager`.
//!
//! Substitutions, all at Java's defaults until their stages land:
//! - `PunchyConfig.disableBoatFirstPersonAnimations()` /
//!   `isHandBlacklisted(...)` / `isModEnabled()` → the
//!   `config_*` fields below (Stage 5 wires the real config).
//! - `ItemAsks.offArmVisible()` (API, Stage 7) → `off_arm_visible`,
//!   refreshed by the engine each tick from the API asks.
//! - `ClipExtras.of(clip)` (API, Stage 7) → read in `play()`: the
//!   rest clip's oar extras set the grip, and the stroke clip's
//!   blend-in overrides the 0.3 s default when finite.
//! - `HandEquipStateMachine.getVisualOffhandStack` → the snapshot's
//!   off-hand stack (the snapshot *is* the visual stack the glue
//!   captured).
//! - `PoseHandler.isDualHandedPoseActive(1.0)` → the manager's
//!   dual-handed window test at the handler's interpolated time (the
//!   Rust handler has no overlay arm masks).
//! - `ArmHandoff.install()` (API, Stage 7) → `new()` registers the
//!   built-in arm pose over the shared handoff state; the callback
//!   applies the transition blending (the oar-pose inputs belong to
//!   the render-time oar pose computation, Stage 4b).

use std::cell::RefCell;
use std::rc::Rc;

use super::arm_handoff::ArmHandoff;
use super::boat_hands::BoatHands;
use super::boat_paddles;
use super::boats::side_of;
use super::hands_free;
use super::oar_clearance::OarClearance;
use super::oar_grip::OarGrip;
use super::oar_rig::OarRig;
use super::rowing_rig::RowingRig;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::punchy_animation_manager::{
    PunchyAnimationManager, clip_speed_multiplier,
};
use crate::client::state::{Arm, Hand, ItemSnapshot, PlayerSnapshot, RideKind};

/// The rowing clip names (`BoatDriver.STROKE` etc. and `IDLE`).
pub const STROKE: &str = "oar_row";
pub const STROKE_BACK: &str = "oar_row_back";
pub const STROKE_LEFT_ALONE: &str = "oar_row_left";
pub const STROKE_RIGHT_ALONE: &str = "oar_row_right";
pub const IDLE: &str = "oar_rest";

const BLEND_ON: f32 = 0.3;
const STOW_ON: f32 = 0.3;
const STOW_OFF: f32 = 0.06;
/// Ticks of low effort before a stowed arm unstows (`SETTLE`).
pub const SETTLE: i32 = 14;
const ROWS_THRESHOLD: f32 = 0.15;

#[derive(Default)]
pub struct BoatDriver {
    hands: BoatHands,
    handoff: Rc<RefCell<ArmHandoff>>,
    rowing: RowingRig,
    oar_rig: OarRig,
    grip: OarGrip,
    clearance: OarClearance,
    paddles: super::boat_paddles::BoatPaddles,
    // Per-side arm state (Java's static arrays; index = side_of(arm)).
    minecrafts: [bool; 2],
    busy: [bool; 2],
    holds: [bool; 2],
    reaching: [bool; 2],
    using: [bool; 2],
    hidden: [bool; 2],
    item: [bool; 2],
    free: [bool; 2],
    way: [i32; 2],
    on_oars: [bool; 2],
    stowed: bool,
    settled: i32,
    playing: Option<Rc<AnimationClip>>,
    playing_arm: Option<Arm>,
    // Config/API inputs at their Java defaults (see the module note).
    pub config_boat_animations_disabled: bool,
    pub config_mod_enabled: bool,
    pub config_hand_blacklisted: [bool; 2],
    pub off_arm_visible: Option<bool>,
}

impl BoatDriver {
    pub fn new() -> Self {
        let driver = Self {
            config_mod_enabled: true,
            ..Self::default()
        };
        // Stage 7: Java's `ArmHandoff.install()` — register the
        // built-in arm pose with the API over the shared handoff. The
        // callback applies the handoff's transition blending; the
        // oar-pose inputs (holds / the rig's oar matrix) belong to the
        // render-time oar pose computation (Stage 4b boundary).
        let handoff = driver.handoff.clone();
        crate::client::api::built_in_arm_pose::set(Rc::new(
            move |_snap, left_arm, partial_tick, out| {
                let side = if left_arm { 0 } else { 1 };
                handoff
                    .borrow_mut()
                    .pose(side, partial_tick, out, false, false)
            },
        ));
        driver
    }

    pub fn hands(&self) -> &BoatHands {
        &self.hands
    }

    pub fn hands_mut(&mut self) -> &mut BoatHands {
        &mut self.hands
    }

    /// The shared handoff state machine (Stage 7: also the state the
    /// built-in arm pose registered in `new` drives).
    pub fn handoff(&self) -> Rc<RefCell<ArmHandoff>> {
        self.handoff.clone()
    }

    pub fn rowing(&self) -> &RowingRig {
        &self.rowing
    }

    pub fn rowing_mut(&mut self) -> &mut RowingRig {
        &mut self.rowing
    }

    pub fn oar_rig(&self) -> &OarRig {
        &self.oar_rig
    }

    pub fn oar_rig_mut(&mut self) -> &mut OarRig {
        &mut self.oar_rig
    }

    pub fn grip(&self) -> &OarGrip {
        &self.grip
    }

    pub fn clearance_mut(&mut self) -> &mut OarClearance {
        &mut self.clearance
    }

    pub fn paddles_mut(&mut self) -> &mut super::boat_paddles::BoatPaddles {
        &mut self.paddles
    }

    /// Whether the swim handler is currently playing the driver's
    /// rowing clip (for the debug surface).
    pub fn playing_clip_name(&self) -> Option<&str> {
        self.playing.as_ref().map(|clip| clip.name())
    }

    pub fn stowed(&self) -> bool {
        self.stowed
    }

    /// Java's `tick()`: one game tick of the boat driver.
    pub fn tick(&mut self, snap: &PlayerSnapshot, manager: &mut PunchyAnimationManager) {
        self.handoff.borrow_mut().tick();
        let in_boat =
            snap.in_world && snap.riding == RideKind::Boat && !self.config_boat_animations_disabled;
        if in_boat {
            hands_free::release();
        }
        if in_boat && snap.first_person {
            self.tick_rowing(snap, manager);
        } else {
            self.leave(snap, manager);
        }
    }

    fn tick_rowing(&mut self, snap: &PlayerSnapshot, manager: &mut PunchyAnimationManager) {
        let handler = &manager.pose_handler;
        let current_clip = if handler.is_playing() {
            handler.current_clip().cloned()
        } else {
            None
        };
        let has_offhand = !snap.off_hand.is_empty();
        let dual_pose = match &current_clip {
            Some(clip) => {
                manager.is_dual_handed_active(clip, handler.interpolated_time(1.0), has_offhand)
            }
            None => false,
        };
        self.steer(snap);
        let off_side = side_of(snap.main_arm.opposite());

        for j in 0..2 {
            let arm = if j == 0 { Arm::Left } else { Arm::Right };
            let is_main = snap.main_arm == arm;
            let hand = if is_main { Hand::Main } else { Hand::Off };
            self.minecrafts[j] = self.config_hand_blacklisted[hand_index(hand)];
            self.using[j] = snap.using_item && snap.used_hand == hand;
            self.hidden[j] = !is_main && self.off_arm_visible == Some(false);
            let shown = self.shown(snap, manager, arm, is_main);
            self.item[j] = Self::item_shown(&shown);
            self.free[j] = !self.minecrafts[j] && !self.hidden[j] && !self.item[j];
            self.busy[j] = false;
        }
        if dual_pose {
            self.free[off_side] = false;
        }

        if let Some(clip) = &current_clip {
            if !clip.is_loop() {
                let mut action_arm = manager.pose_handler.active_arm();
                if action_arm.is_none() {
                    action_arm = manager.source_arm();
                }
                if action_arm.is_none() {
                    action_arm = Some(if snap.using_item && snap.used_hand == Hand::Off {
                        snap.main_arm.opposite()
                    } else {
                        snap.main_arm
                    });
                }
                let name = clip.name();
                let is_equip = Self::equip(name);
                let brings_in = name.starts_with("hand_in") || name.starts_with("swap");
                if manager.is_current_dual_handed_active(has_offhand) {
                    for side in 0..2 {
                        self.busy[side] = Self::busy_calc(
                            is_equip,
                            brings_in,
                            side,
                            off_side,
                            self.item[side],
                            self.stowed,
                        );
                    }
                } else if let Some(arm) = action_arm {
                    let side = side_of(arm);
                    self.busy[side] = Self::busy_calc(
                        is_equip,
                        brings_in,
                        side,
                        off_side,
                        self.item[side],
                        self.stowed,
                    );
                }
            }
        }

        self.stow(off_side);

        for k in 0..2 {
            let acting = self.using[k] || self.busy[k];
            let available = !self.minecrafts[k] && !self.hidden[k];
            let on_oar = available && !acting && (self.free[k] || k == off_side && self.stowed);
            if on_oar != self.on_oars[k] {
                self.hand_over(
                    k,
                    on_oar,
                    acting,
                    !available,
                    self.item[k] || dual_pose && k == off_side,
                );
                self.on_oars[k] = on_oar;
            }
            let mut holds = on_oar;
            let mut reaching = false;
            if available && self.handoff.borrow().dipping(k) {
                let swapped = self.handoff.borrow().swapped(k);
                if self.handoff.borrow().dipping_to_oar(k) {
                    holds = swapped;
                    reaching = !swapped;
                } else {
                    holds = !swapped;
                }
            }
            self.holds[k] = holds && available;
            self.reaching[k] = reaching;
        }

        self.hands.set(
            true,
            self.holds[0],
            self.holds[1],
            self.minecrafts[0],
            self.minecrafts[1],
        );
        self.hands.set_reaching(self.reaching[0], self.reaching[1]);
        self.hands.set_busy(self.busy[0], self.busy[1]);
        // Java's `Boats.push()`: the paddle-in-hand renderer reads the
        // holds — in the port that state is `BoatHands` itself, which
        // the render boundary (Stage 4b) consumes.
        self.rowing.arms(self.holds[0], self.holds[1]);
        let (way_left, way_right) = (self.way[0], self.way[1]);
        self.oar_rig.tick(way_left, way_right, &self.hands);
        self.rows();
        self.play(manager);
    }

    /// Java's `steer(mc, vehicle)`: the per-side way from the boat's
    /// paddle state, or the reverse keys when only `down` is held.
    fn steer(&mut self, snap: &PlayerSnapshot) {
        let [left, right, up, down] = snap.boat_input;
        if down && !up {
            self.way[0] = if right && !left { 0 } else { -1 };
            self.way[1] = if left && !right { 0 } else { -1 };
        } else {
            self.way[0] = if snap.boat_paddle_left { 1 } else { 0 };
            self.way[1] = if snap.boat_paddle_right { 1 } else { 0 };
        }
        let paddle_left = Self::paddle_phase(snap, 0);
        let paddle_right = Self::paddle_phase(snap, 1);
        self.rowing
            .steer(self.way[0], self.way[1], paddle_left, paddle_right);
    }

    /// Java's `paddle(vehicle, side)`: the boat's rowing phase for the
    /// side, or NaN when it is not paddling.
    fn paddle_phase(snap: &PlayerSnapshot, side: usize) -> f32 {
        let paddling = if side == 0 {
            snap.boat_paddle_left
        } else {
            snap.boat_paddle_right
        };
        if paddling {
            snap.boat_rowing_time[side] / std::f32::consts::TAU
        } else {
            f32::NAN
        }
    }

    /// Java's `stow(off)`: stow the off arm when both arms are
    /// occupied and the rowing effort is high; unstow after `SETTLE`
    /// quiet ticks.
    fn stow(&mut self, off: usize) {
        let both_occupied = !self.free[0] && !self.free[1];
        let off_available = !self.minecrafts[off] && !self.hidden[off] && !self.using[off];
        let effort = self.rowing.effort();
        if !self.stowed {
            if both_occupied && off_available && effort > STOW_ON {
                self.stowed = true;
                self.settled = 0;
            }
        } else if !both_occupied || !off_available {
            self.stowed = false;
        } else if effort < STOW_OFF {
            self.settled += 1;
            if self.settled >= SETTLE {
                self.stowed = false;
            }
        } else {
            self.settled = 0;
        }
    }

    /// Java's `leave(player)`: leaving the boat (or first person) —
    /// publish inactive hands, stop the rowing, reset the rigs, and
    /// hand any on-oar arms back.
    fn leave(&mut self, snap: &PlayerSnapshot, manager: &mut PunchyAnimationManager) {
        self.hands.set(false, false, false, false, false);
        self.hands.set_reaching(false, false);
        self.hands.set_rows(0, false);
        self.stop_rowing(manager);
        self.rowing.reset();
        self.oar_rig.reset();
        self.handoff.borrow_mut().reset();
        self.stowed = false;
        self.settled = 0;
        for i in 0..2 {
            if self.on_oars[i] {
                let arm = if i == 0 { Arm::Left } else { Arm::Right };
                let is_main = snap.main_arm == arm;
                let shown = self.shown(snap, manager, arm, is_main);
                if Self::item_shown(&shown) {
                    self.handoff.borrow_mut().dip(i, false);
                } else {
                    self.handoff.borrow_mut().begin(i, TO_OAR_CONST);
                }
                self.on_oars[i] = false;
            }
        }
    }

    /// Java's `handOver(side, toOar, acting, minecrafts, item)`: pick
    /// the transition for an arm crossing between its own pose and
    /// the oar.
    fn hand_over(&mut self, side: usize, to_oar: bool, acting: bool, minecrafts: bool, item: bool) {
        let mut handoff = self.handoff.borrow_mut();
        if minecrafts {
            handoff.begin(side, FROM_OAR_CONST);
        } else if handoff.dipping(side) && !handoff.swapped(side) {
            handoff.begin(side, if acting { FROM_OAR_CONST } else { TO_OAR_CONST });
        } else if to_oar {
            if !item && handoff.near_oar(side) {
                handoff.begin(side, TO_OAR_CONST);
            } else {
                handoff.dip(side, true);
            }
        } else if acting {
            handoff.begin(side, FROM_OAR_CONST);
        } else if item {
            handoff.dip(side, false);
        } else {
            handoff.begin(side, TO_OAR_CONST);
        }
    }

    /// Java's `busy(equip, bringsIn, side, off)`: whether an action
    /// clip keeps this arm off its oar. A stowed off arm doing an
    /// equip is not busy (the equip plays on the oar side).
    fn busy_calc(
        equip: bool,
        brings_in: bool,
        side: usize,
        off: usize,
        item: bool,
        stowed: bool,
    ) -> bool {
        if equip && side == off && stowed {
            false
        } else {
            !brings_in || item
        }
    }

    /// Java's `rows()`: publish the rowing pattern from the rigs'
    /// drive on the holding sides.
    fn rows(&mut self) {
        let left = if self.holds[0] {
            self.rowing.drive(0)
        } else {
            0.0
        };
        let right = if self.holds[1] {
            self.rowing.drive(1)
        } else {
            0.0
        };
        let left_rows = left.abs() > ROWS_THRESHOLD;
        let right_rows = right.abs() > ROWS_THRESHOLD;
        let arms = if left_rows && right_rows {
            3
        } else if left_rows {
            1
        } else if right_rows {
            2
        } else {
            0
        };
        let strongest = if left.abs() >= right.abs() {
            left
        } else {
            right
        };
        self.hands.set_rows(arms, strongest < 0.0);
    }

    /// Java's `itemShown(shown)`: a shown stack that is not a forearm
    /// shield occupies the hand.
    fn item_shown(shown: &ItemSnapshot) -> bool {
        !shown.is_empty() && !boat_paddles::on_forearm(shown)
    }

    /// Java's `equip(name)`: the clip is an equip/swap clip (or no
    /// clip).
    fn equip(name: &str) -> bool {
        name.starts_with("hand_out") || name.starts_with("hand_in") || name.starts_with("swap")
    }

    /// Java's `shown(player, arm, main)`: the stack the arm renders —
    /// the hand's stack (the visual offhand for the off hand) run
    /// through the manager's item overrides, as
    /// `PunchyAnimationManager.resolveRenderStack` does.
    fn shown(
        &self,
        snap: &PlayerSnapshot,
        manager: &PunchyAnimationManager,
        arm: Arm,
        is_main: bool,
    ) -> ItemSnapshot {
        let mut stack = if is_main {
            snap.main_hand.clone()
        } else {
            snap.off_hand.clone()
        };
        let over = manager.item_override(arm);
        if over.stack_set {
            stack = match &over.stack {
                Some(id) => ItemSnapshot::of(id.clone()),
                None => ItemSnapshot::default(),
            };
        }
        stack
    }

    /// Java's `play()`: keep the swim handler playing the rowing clip
    /// while a holding side has its paddles in hand.
    fn play(&mut self, manager: &mut PunchyAnimationManager) {
        let registry = &manager.registry;
        let stroke = registry.resolve_custom_clip(STROKE);
        let stroke_back = registry.resolve_custom_clip(STROKE_BACK);
        let rest = registry.resolve_custom_clip(IDLE);
        // Stage 7: Java's `OarGrip.setup(ClipExtras.of(rest).oar())` —
        // the rest clip's oar extras become the grip setup (unset when
        // the clip carries none, Java's no-extras path).
        let rest_setup = rest
            .as_ref()
            .and_then(|clip| clip.extras())
            .and_then(|extras| extras.oar())
            .map(|oar| oar.to_setup());
        self.grip.setup(rest_setup);
        let in_hands = boat_paddles::in_hands(&self.hands, self.config_mod_enabled);
        let left_holds = in_hands && self.holds[0];
        let right_holds = in_hands && self.holds[1];
        if (left_holds || right_holds) && stroke.is_some() {
            let stroke = stroke.expect("checked above");
            let left_alone = registry.resolve_custom_clip(STROKE_LEFT_ALONE);
            let right_alone = registry.resolve_custom_clip(STROKE_RIGHT_ALONE);
            self.rowing.clips(
                Some(stroke.clone()),
                Some(stroke.clone()),
                Some(stroke_back.clone().unwrap_or_else(|| stroke.clone())),
                rest,
                left_alone,
                right_alone,
            );
            let single_arm: Option<Arm> = if left_holds && right_holds {
                None
            } else if left_holds {
                Some(Arm::Left)
            } else {
                Some(Arm::Right)
            };
            let swim = &mut manager.swim_handler;
            let playing_now = self.playing.is_some()
                && swim.is_playing()
                && swim
                    .current_clip()
                    .zip(self.playing.as_ref())
                    .is_some_and(|(a, b)| Rc::ptr_eq(a, b));
            if playing_now && single_arm.is_some() && self.playing_arm != single_arm {
                if let Some(arm) = single_arm {
                    swim.request_clear_arm(arm.opposite());
                }
            } else if playing_now && single_arm.is_none() && self.playing_arm.is_some() {
                if let Some(arm) = self.playing_arm {
                    swim.request_blend_in_arm(arm.opposite());
                }
            }
            swim.set_loop_speed_params(1.0, 0.0);
            swim.set_ignore_dual_handed(single_arm.is_some());
            swim.set_active_arm(single_arm);
            swim.set_looping(true);
            swim.set_frozen(false);
            let speed = clip_speed_multiplier(&stroke, manager.animation_speed);
            if !playing_now
                || self
                    .playing
                    .as_ref()
                    .is_none_or(|playing| !Rc::ptr_eq(playing, &stroke))
            {
                // Stage 7: Java's extras blendIn for the stroke clip,
                // or 0.3 when absent/NaN.
                let blend_in = stroke
                    .extras()
                    .map(|extras| extras.blend_in())
                    .filter(|value| value.is_finite())
                    .unwrap_or(BLEND_ON);
                swim.set_blend_in_duration_next(blend_in);
                swim.play_with_blend_from_current(stroke.clone(), speed, false);
                self.playing = Some(stroke);
            }
            swim.set_timeline_speed_scale(1.0);
            swim.set_speed_multiplier(speed);
            self.playing_arm = single_arm;
        } else {
            self.stop_rowing(manager);
        }
    }

    /// Java's `stopRowing()`.
    fn stop_rowing(&mut self, manager: &mut PunchyAnimationManager) {
        if let Some(playing) = self.playing.take() {
            let swim = &mut manager.swim_handler;
            if swim
                .current_clip()
                .is_some_and(|clip| Rc::ptr_eq(clip, &playing))
            {
                swim.set_ignore_dual_handed(false);
                swim.set_looping(false);
                swim.set_timeline_speed_scale(1.0);
                swim.stop_with_blend_out();
            }
            self.rowing.clips(None, None, None, None, None, None);
            self.playing_arm = None;
        }
    }
}

/// Java's `ArmHandoff.TO_OAR` / `FROM_OAR` lengths, re-exported here
/// for the driver's transition calls.
const TO_OAR_CONST: f32 = super::arm_handoff::TO_OAR;
const FROM_OAR_CONST: f32 = super::arm_handoff::FROM_OAR;

fn hand_index(hand: Hand) -> usize {
    match hand {
        Hand::Main => 0,
        Hand::Off => 1,
    }
}
