//! Port of `punchy.client.state.ConsumeStateMachine`: eating and
//! drinking play a three-part family — a start clip, a looping middle
//! while the use continues, and an end clip when it finishes or is
//! interrupted. The families are `eat_*` / `drink_*` (with the `use_`
//! type clips as fallbacks), at SUSTAINED_USE priority.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Which part of the family is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Start,
    Loop,
    End,
}

/// The consume machine: the family and phase in progress.
#[derive(Clone, Debug, Default)]
pub struct ConsumeStateMachine {
    phase: Option<Phase>,
    family: &'static str,
    active_hand: Option<Hand>,
    active_clip: Option<String>,
    was_using: bool,
}

impl ConsumeStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn family_of(snap: &PlayerSnapshot) -> Option<&'static str> {
        let item = snap.use_item();
        if item.is_food() {
            Some("eat")
        } else if item.is_drink() {
            Some("drink")
        } else {
            None
        }
    }

    fn candidates(family: &str, phase: Phase) -> Vec<String> {
        let part = match phase {
            Phase::Start => "start",
            Phase::Loop => "loop",
            Phase::End => "end",
        };
        vec![
            format!("{family}_{part}"),
            format!("use_{family}"),
            format!("use_{family}_{part}"),
        ]
    }

    fn play_phase(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        out: &mut Vec<Intent>,
        phase: Phase,
        hand: Hand,
    ) {
        let family = self.family;
        let candidates = Self::candidates(family, phase);
        let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
        if let Some(name) = first_existing(ctx, &refs, Some(hand), snap.main_arm) {
            let speed = super::speed_for(ctx, &name);
            let mut intent = play_intent(Source::SustainedUse, name.clone(), hand, speed);
            if phase == Phase::Loop {
                if let Intent {
                    action: super::IntentAction::Play(request),
                    ..
                } = &mut intent
                {
                    *request = request.clone().looping(true);
                }
            }
            out.push(intent);
            self.active_clip = Some(name);
            self.phase = Some(phase);
            self.active_hand = Some(hand);
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        let family = Self::family_of(snap);
        let consuming = snap.using_item && family.is_some();
        if consuming {
            let hand = snap.used_hand;
            let family = family.unwrap();
            if !self.was_using || self.family != family || self.active_hand != Some(hand) {
                self.family = family;
                self.play_phase(snap, ctx, out, Phase::Start, hand);
            } else if self.phase == Some(Phase::Start) {
                // The start clip finished (or is about to): move to
                // the loop when the handler is free or still on start.
                let start_done = !ctx.playing
                    || self
                        .active_clip
                        .as_deref()
                        .is_some_and(|name| ctx.current_clip != Some(name));
                if start_done {
                    self.play_phase(snap, ctx, out, Phase::Loop, hand);
                }
            }
        } else if self.was_using && self.phase.is_some() {
            if let Some(hand) = self.active_hand {
                let family = self.family;
                let candidates = Self::candidates(family, Phase::End);
                let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
                if let Some(name) = first_existing(ctx, &refs, Some(hand), snap.main_arm) {
                    let speed = super::speed_for(ctx, &name);
                    out.push(play_intent(Source::SustainedUse, name, hand, speed));
                }
            }
            self.phase = None;
            self.active_clip = None;
            self.active_hand = None;
        }
        self.was_using = consuming;
    }

    pub fn is_consuming(&self) -> bool {
        self.phase.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
