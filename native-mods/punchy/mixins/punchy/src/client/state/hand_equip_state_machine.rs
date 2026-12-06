//! Port of `punchy.client.state.HandEquipStateMachine`: when a hand's
//! held stack changes, play the hand-out clip for the old item, then
//! the hand-in clip for the new one, with the new item forced onto
//! the arm (the equip override) while it comes in. Empty-to-item is
//! hand-in only; item-to-empty is hand-out only. Requests go out at
//! EQUIP priority.
//!
//! Java's full machine also handles tuning-driven per-item equip
//! clips, dual-wield mirroring and the render-time item swap points;
//! the tuning branches are Stage 5 and the swap points are Stage 3
//! (noted in STAGE2_NOTES.md). The core out→in sequence, its timing
//! (phase ends when the handler leaves the phase's clip) and the
//! override lifecycle are ported here.

use super::stack_diff::StackDiff;
use super::{EngineCtx, Hand, Intent, IntentAction, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Which half of an out→in sequence is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Out,
    In,
}

/// Per-hand equip sequence state.
#[derive(Clone, Debug, Default)]
struct HandEquip {
    phase: Option<Phase>,
    clip: Option<String>,
    /// The item id coming in (forced by the override during `In`).
    incoming: Option<String>,
}

/// The equip machine: the stack diff plus one sequence per hand.
#[derive(Clone, Debug, Default)]
pub struct HandEquipStateMachine {
    pub diff: StackDiff,
    main: HandEquip,
    off: HandEquip,
}

impl HandEquipStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn hand_state(&mut self, hand: Hand) -> &mut HandEquip {
        match hand {
            Hand::Main => &mut self.main,
            Hand::Off => &mut self.off,
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        let changes = self.diff.update(snap);
        for (index, hand) in [Hand::Main, Hand::Off].into_iter().enumerate() {
            let change = changes[index];
            let state = self.hand_state(hand);
            // Advance a running sequence: the phase ends when the
            // handler is no longer playing the phase's clip.
            if let Some(phase) = state.phase {
                let clip_playing = state
                    .clip
                    .as_deref()
                    .is_some_and(|name| ctx.current_clip == Some(name));
                if !clip_playing && !ctx.playing {
                    match phase {
                        Phase::Out => {
                            state.phase = None;
                            state.clip = None;
                            if let Some(incoming) = state.incoming.clone() {
                                self.start_in(snap, ctx, out, hand, incoming);
                            }
                        }
                        Phase::In => {
                            state.phase = None;
                            state.clip = None;
                            state.incoming = None;
                            out.push(Intent {
                                source: Source::Equip,
                                action: IntentAction::EquipOverride {
                                    arm: hand.arm(snap.main_arm),
                                    item_id: None,
                                },
                            });
                        }
                    }
                }
            }
            // A fresh stack change starts a sequence (unless one is
            // already running for this hand; Java restarts on change,
            // and the phase check above settles the old one first on
            // the next tick).
            if change.changed && self.hand_state(hand).phase.is_none() {
                let new_item = snap.item_in_hand(hand);
                if change.became_empty {
                    self.start_out(snap, ctx, out, hand, None);
                } else if change.became_held {
                    self.start_in(snap, ctx, out, hand, new_item.id.clone());
                } else {
                    // Item → different item: out, then in.
                    let incoming = new_item.id.clone();
                    self.start_out(snap, ctx, out, hand, Some(incoming));
                }
            }
        }
    }

    fn start_out(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        out: &mut Vec<Intent>,
        hand: Hand,
        incoming: Option<String>,
    ) {
        let Some(name) = first_existing(ctx, &["hand_out", "handout"], Some(hand), snap.main_arm)
        else {
            // No hand-out clip: go straight to the in half.
            if let Some(incoming) = incoming {
                self.start_in(snap, ctx, out, hand, incoming);
            }
            return;
        };
        let speed = super::speed_for(ctx, &name);
        out.push(play_intent(Source::Equip, name.clone(), hand, speed));
        let state = self.hand_state(hand);
        state.phase = Some(Phase::Out);
        state.clip = Some(name);
        state.incoming = incoming;
    }

    fn start_in(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        out: &mut Vec<Intent>,
        hand: Hand,
        incoming: String,
    ) {
        let Some(name) = first_existing(ctx, &["hand_in", "handin"], Some(hand), snap.main_arm)
        else {
            return;
        };
        let arm = hand.arm(snap.main_arm);
        // Force the incoming item onto the arm for the hand-in.
        out.push(Intent {
            source: Source::Equip,
            action: IntentAction::EquipOverride {
                arm,
                item_id: Some(incoming.clone()),
            },
        });
        let speed = super::speed_for(ctx, &name);
        out.push(play_intent(Source::Equip, name.clone(), hand, speed));
        let state = self.hand_state(hand);
        state.phase = Some(Phase::In);
        state.clip = Some(name);
        state.incoming = Some(incoming);
    }

    /// True while either hand is mid-sequence (Java's equip-in-progress
    /// check other machines consult).
    pub fn is_equip_in_progress(&self) -> bool {
        self.main.phase.is_some() || self.off.phase.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
