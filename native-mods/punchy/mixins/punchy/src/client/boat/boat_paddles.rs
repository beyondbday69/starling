//! Port of `punchy.client.boat.BoatPaddles`: the boat model's paddle
//! parts and the shield-on-forearm rules.
//!
//! The part posing (`posed`) writes into [`PaddlePart`]s — the
//! model-part state a host render-pose hook hands over in Stage 4b
//! (Java got the parts from the boat model in `Boats.posed`, gated on
//! the render state saying the local player rides). The item rules
//! (`onForearm`, `shieldOnForearm`, `itemPutAway`, `offArmHolds`) are
//! pure over the snapshot and `BoatHands`.
//!
//! Java's `inHands()` also reads `PunchyConfig.isModEnabled()` — the
//! config is Stage 5; the port takes it as a parameter with the Java
//! default (enabled) at the call sites.

use super::boat_hands::BoatHands;
use super::boats::PaddlePart;
use super::oar_rig::OarRig;
use crate::client::state::{Arm, ItemSnapshot, PlayerSnapshot};

/// Java's `onForearm(stack)`: a shield rides on the forearm instead
/// of in the hand.
pub fn on_forearm(stack: &ItemSnapshot) -> bool {
    !stack.is_empty() && stack.is_shield()
}

/// Java's `inHands()`: boat hands are active and the mod is enabled.
pub fn in_hands(hands: &BoatHands, mod_enabled: bool) -> bool {
    hands.active() && mod_enabled
}

/// Java's `shieldOnForearm(player, arm)`: the arm's hand holds a
/// shield, the paddles are in the hands, and the arm holds its oar.
pub fn shield_on_forearm(
    snap: &PlayerSnapshot,
    hands: &BoatHands,
    mod_enabled: bool,
    arm: Arm,
) -> bool {
    let hand = arm.hand(snap.main_arm);
    on_forearm(snap.item_in_hand(hand)) && in_hands(hands, mod_enabled) && hands.holds(side(arm))
}

/// Java's `itemPutAway(player, arm)`: for the local player, an arm
/// holding its oar puts away anything that is not a forearm shield.
pub fn item_put_away(
    snap: &PlayerSnapshot,
    hands: &BoatHands,
    mod_enabled: bool,
    arm: Arm,
    is_local_player: bool,
) -> bool {
    if !in_hands(hands, mod_enabled) || !is_local_player {
        return false;
    }
    if !hands.holds(side(arm)) {
        return false;
    }
    let hand = arm.hand(snap.main_arm);
    !on_forearm(snap.item_in_hand(hand))
}

/// Java's `offArmHolds()`: the off arm holds or reaches for its oar.
pub fn off_arm_holds(snap: &PlayerSnapshot, hands: &BoatHands, mod_enabled: bool) -> bool {
    if !in_hands(hands, mod_enabled) {
        return false;
    }
    let off_side = side(snap.main_arm.opposite());
    hands.holds(off_side) || hands.reaching(off_side)
}

fn side(arm: Arm) -> usize {
    match arm {
        Arm::Left => 0,
        Arm::Right => 1,
    }
}

/// Java's `BoatPaddles` statics as a struct: the ridden boat's paddle
/// parts, remembered between `posed` calls (Java's `RIDDEN`).
#[derive(Default)]
pub struct BoatPaddles {
    ridden: [Option<u64>; 2],
}

impl BoatPaddles {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `ridden(side)`: the part id of the ridden boat's paddle
    /// on that side, as last posed.
    pub fn ridden(&self, side: usize) -> Option<u64> {
        self.ridden[side]
    }

    /// Java's `posed(left, right, ridden)`: pose the boat model's
    /// paddle parts for this frame. `parts` are the two paddle parts
    /// (left, right) with their caller-chosen ids. When the local
    /// player rides and the paddles are in the hands, holding sides
    /// hide their paddle (it is in the hand instead) and resting sides
    /// keep/apply their captured rest rotation; otherwise both parts
    /// go home and show. (With the procedural rig disabled upstream,
    /// Java's `OarRig.pose` branch never runs; it is kept here behind
    /// the same `active()` test.)
    pub fn posed(
        &mut self,
        left: (u64, &mut PaddlePart),
        right: (u64, &mut PaddlePart),
        ridden: bool,
        hands: &BoatHands,
        mod_enabled: bool,
        oar_rig: &mut OarRig,
        partial: f32,
    ) {
        let (left_id, left) = left;
        let (right_id, right) = right;
        if ridden && in_hands(hands, mod_enabled) {
            self.ridden = [Some(left_id), Some(right_id)];
            Self::side(0, left_id, left, hands, oar_rig, partial);
            Self::side(1, right_id, right, hands, oar_rig, partial);
        } else {
            oar_rig.home(left_id, left);
            oar_rig.home(right_id, right);
            Self::show(left);
            Self::show(right);
        }
    }

    fn side(
        side: usize,
        part_id: u64,
        paddle: &mut PaddlePart,
        hands: &BoatHands,
        oar_rig: &mut OarRig,
        partial: f32,
    ) {
        if oar_rig.active() {
            oar_rig.pose(part_id, paddle, side, partial);
            Self::show(paddle);
        } else {
            oar_rig.home(part_id, paddle);
            if hands.holds(side) {
                paddle.visible = false;
                paddle.skip_draw = true;
            } else {
                Self::show(paddle);
                if hands.rests(side) {
                    match hands.rest(side) {
                        None => {
                            // Capturing needs write access to the
                            // hands state; the driver-side caller does
                            // it via `capture_rest` below.
                        }
                        Some(rest) => {
                            paddle.x_rot = rest[0];
                            paddle.y_rot = rest[1];
                            paddle.z_rot = rest[2];
                        }
                    }
                }
            }
        }
    }

    fn show(paddle: &mut PaddlePart) {
        paddle.visible = true;
        paddle.skip_draw = false;
    }
}

/// Java's rest-capture half of `BoatPaddles.side`: when a resting
/// side has no captured rest rotation yet, capture the paddle's
/// current rotation into `BoatHands`. Split out because `posed`
/// borrows the hands immutably for the hold/rest tests; callers run
/// this first for resting sides.
pub fn capture_rest(hands: &mut BoatHands, side: usize, paddle: &PaddlePart) {
    if hands.rests(side) && hands.rest(side).is_none() {
        hands.keep_rest(side, paddle.x_rot, paddle.y_rot, paddle.z_rot);
    }
}
