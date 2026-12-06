//! Port of `punchy.client.state.AttackStateMachine`: turns swings
//! into attack clips. Per swing it picks, in Java's order: the
//! critical clip for a falling (critical) swing; the mace/trident/
//! spear family clips for those weapons; the combo variation for
//! rapid repeated swings when the pack has one; and the plain handed
//! `attack` otherwise. Requests go out at ATTACK priority.

use super::attack_action_tracker::AttackActionTracker;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Ticks within which consecutive swings count as a combo chain.
const COMBO_WINDOW_TICKS: f32 = 20.0;

/// The attack machine's state: the tracker plus the combo chain.
#[derive(Clone, Debug, Default)]
pub struct AttackStateMachine {
    pub tracker: AttackActionTracker,
    combo_count: u32,
    last_swing_age: f32,
}

impl AttackStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        self.tracker.feed(snap);
        if !self.tracker.consume() {
            return;
        }
        let hand = self.tracker.last_hand().unwrap_or(Hand::Main);
        let item = snap.item_in_hand(hand);
        if item.on_cooldown {
            return;
        }
        // Combo chain bookkeeping: swings close together chain.
        if snap.age_ticks - self.last_swing_age <= COMBO_WINDOW_TICKS {
            self.combo_count = self.combo_count.saturating_add(1);
        } else {
            self.combo_count = 0;
        }
        self.last_swing_age = snap.age_ticks;

        let critical = self.tracker.last_critical() || (snap.swing_critical && snap.is_falling());
        let family = item.family();
        let candidates: Vec<&str> = if critical {
            vec!["attack_critical", "attack"]
        } else if family == "mace" {
            vec!["attack_mace", "attack"]
        } else if item.is_trident() {
            vec!["attack_trident", "attack"]
        } else if item.is_spear() {
            vec!["attack_spear", "attack"]
        } else if self.combo_count >= 2 {
            vec!["attack_combo_double_1", "attack_combo_double_2", "attack"]
        } else {
            vec!["attack"]
        };
        let Some(name) = first_existing(ctx, &candidates, Some(hand), snap.main_arm) else {
            // Variation clips (attack_1..attack_5) stand in for a plain
            // `attack` when the pack only ships those.
            let variations = ["attack_1", "attack_2", "attack_3", "attack_4", "attack_5"];
            let pick = variations[(self.combo_count as usize) % variations.len()];
            if let Some(name) = first_existing(ctx, &[pick, "attack_1"], Some(hand), snap.main_arm)
            {
                let speed = super::speed_for(ctx, &name);
                out.push(play_intent(Source::Attack, name, hand, speed));
            }
            return;
        };
        let speed = super::speed_for(ctx, &name);
        out.push(play_intent(Source::Attack, name, hand, speed));
    }

    pub fn combo_count(&self) -> u32 {
        self.combo_count
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
