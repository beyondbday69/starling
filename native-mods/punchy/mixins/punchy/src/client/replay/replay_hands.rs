//! Port of `punchy.client.replay.ReplayHands`: the entry point that
//! decides whether the viewed player's hands are Punchy's to draw
//! this frame, drives the [`ViewedClock`] catch-up, and ticks the
//! [`ViewedHands`] re-simulation.
//!
//! Java's `takesArm(...)` is called from the hand renderer with the
//! renderer, pose stack and submit collector, and finishes by
//! *drawing* via `ViewedArms.draw` — the render submission is the
//! Stage 4b boundary. The port keeps everything up to it: the clock
//! decision, the catch-up ticking, the scoping veto, and the
//! per-arm "takes" computation ([`ReplayHands::takes_arm`] returns
//! the decision and leaves the draw to the caller). Java's
//! error latch (`broken` — one failure disables the replay for the
//! session) has no fallible step to latch onto here; the field is
//! kept for parity.
//!
//! Java also gates on `CameraHands.viewing(player)` (the compat
//! package: the camera is following this player) and
//! `PunchyConfig.isModEnabled()` / `ArmSteps.ready()`; those arrive
//! as the `viewing` / `mod_enabled` / `steps_ready` inputs (defaults
//! at the call site until Stage 5/7 land).

use super::viewed_clock::{SAME_FRAME, START_OVER, ViewedClock};
use super::viewed_hands::{ViewedHands, ViewedSnapshot};
use crate::client::animation::punchy_animation_manager::PunchyAnimationManager;
use crate::client::state::Hand;

/// Java's `leftToMinecraft(player, hand, ...)`: the hand stays
/// vanilla when its stack is empty and the caller renders empty
/// hands vanilla (the off hand only when empty offhands are not
/// shown separately). The blacklist test is Stage 5 config — the
/// caller folds it into `blacklisted`.
pub fn left_to_minecraft(
    blacklisted: bool,
    stack_empty: bool,
    empty_hand_vanilla: bool,
    hand: Hand,
    show_empty_offhand: bool,
) -> bool {
    if blacklisted {
        return true;
    }
    stack_empty && empty_hand_vanilla && (hand == Hand::Main || !show_empty_offhand)
}

#[derive(Default)]
pub struct ReplayHands {
    clock: ViewedClock,
    /// Stage 5: the tuning data from the engine's applied config,
    /// handed to the viewed hands at build time.
    tuning: crate::config::punchy_tuning_config::TuningData,
    hands: Option<ViewedHands>,
    takes_main: bool,
    takes_off: bool,
    /// Java's `broken` latch (see the module note).
    broken: bool,
}

/// What `takes_arm` decided for one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakesArm {
    /// This hand is not Punchy's (vanilla draws it, or the replay is
    /// inactive / scoping / broken).
    Vanilla,
    /// Punchy poses this hand; the caller draws it from the viewed
    /// hands' pose matrices (Stage 4b).
    Punchy,
}

impl ReplayHands {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage 5: set the tuning data the viewed hands resolve custom
    /// clips against (the engine calls this from `apply_config`).
    pub fn set_tuning(&mut self, tuning: crate::config::punchy_tuning_config::TuningData) {
        self.tuning = tuning;
        if let Some(hands) = self.hands.as_mut() {
            hands.tuning = self.tuning.clone();
        }
    }

    pub fn hands(&self) -> Option<&ViewedHands> {
        self.hands.as_ref()
    }

    pub fn broken(&self) -> bool {
        self.broken
    }

    /// Java's `takesArm(...)`, up to the draw: advance the clock,
    /// (re)build and catch-up-tick the viewed hands as needed, and
    /// answer for `hand`. `viewed_id` / `frame_key` are the clock
    /// keys (Java used the player and pose-stack objects);
    /// `tick_count` / `now_nanos` are the player's tick count and the
    /// frame time. `partial` is the frame partial the poses are
    /// evaluated at.
    #[allow(clippy::too_many_arguments)]
    pub fn takes_arm(
        &mut self,
        viewing: bool,
        mod_enabled: bool,
        steps_ready: bool,
        viewed_id: Option<u64>,
        tick_count: i32,
        frame_key: Option<u64>,
        now_nanos: i64,
        snap: &ViewedSnapshot,
        manager: &PunchyAnimationManager,
        hand: Hand,
        partial: f32,
        empty_hand_vanilla: bool,
        show_empty_offhand: bool,
        blacklisted: [bool; 2],
    ) -> TakesArm {
        if self.broken || !viewing {
            return TakesArm::Vanilla;
        }
        let advance = self
            .clock
            .frame(viewed_id, tick_count, frame_key, now_nanos);
        if advance == SAME_FRAME {
            return if hand == Hand::Off {
                self.answer(self.takes_off)
            } else {
                self.answer(self.takes_main)
            };
        }
        self.takes_main = false;
        self.takes_off = false;
        if !mod_enabled || !steps_ready {
            self.hands = None;
            return TakesArm::Vanilla;
        }
        let mut advance = advance;
        if advance == START_OVER || self.hands.is_none() {
            let mut hands = ViewedHands::new(snap, manager);
            hands.tuning = self.tuning.clone();
            self.hands = Some(hands);
            advance = 0;
        }
        let hands = self.hands.as_mut().expect("just built");
        for _ in 0..advance {
            hands.tick(snap, manager);
        }
        if ViewedHands::scoping(snap) {
            return TakesArm::Vanilla;
        }
        let main_left = left_to_minecraft(
            blacklisted[0],
            snap.main_hand.is_empty(),
            empty_hand_vanilla,
            Hand::Main,
            show_empty_offhand,
        );
        let off_left = left_to_minecraft(
            blacklisted[1],
            snap.off_hand.is_empty(),
            empty_hand_vanilla,
            Hand::Off,
            show_empty_offhand,
        );
        let main_arm = hands.main_arm();
        let off_arm = main_arm.opposite();
        let off_shown_empty = hands.shown(Hand::Off).is_empty();
        let off_taken = !off_left
            && (!off_shown_empty
                || show_empty_offhand
                || hands.poses_arm(off_arm, partial, snap, manager));
        let mut takes = [false, false];
        takes[side_of(main_arm)] = !main_left;
        takes[side_of(off_arm)] = off_taken;
        if !takes[0] && !takes[1] {
            return TakesArm::Vanilla;
        }
        // Java: ViewedArms.draw(...) — the render submission, Stage
        // 4b. The decision is recorded exactly as Java recorded it
        // after a successful draw.
        self.takes_main = !main_left;
        self.takes_off = !off_left;
        if hand == Hand::Off {
            self.answer(self.takes_off)
        } else {
            self.answer(self.takes_main)
        }
    }

    fn answer(&self, takes: bool) -> TakesArm {
        if takes {
            TakesArm::Punchy
        } else {
            TakesArm::Vanilla
        }
    }
}

fn side_of(arm: crate::client::state::Arm) -> usize {
    match arm {
        crate::client::state::Arm::Left => 0,
        crate::client::state::Arm::Right => 1,
    }
}
