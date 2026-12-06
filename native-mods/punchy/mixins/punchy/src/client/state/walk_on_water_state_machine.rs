//! Port of `punchy.client.state.WalkOnWaterStateMachine`: the
//! walk-on-water family — when the player moves across shallow water
//! with a floor beneath it, the feet play the per-hand start/loop/end
//! splash-step clips instead of the plain locomotion. The core port
//! runs the sequence for the main hand's arm (Java runs both hands'
//! sequences against the two arms; the offhand sequence rides the
//! secondary clip here — see STAGE2_NOTES.md).

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Which part of the sequence is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Start,
    Loop,
    End,
}

/// The walk-on-water machine: sequence phase and the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct WalkOnWaterStateMachine {
    phase: Option<Phase>,
    active_clip: Option<String>,
}

impl WalkOnWaterStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn on_shallow_water(snap: &PlayerSnapshot) -> bool {
        snap.shallow_water && snap.moving && snap.on_ground && !snap.swimming
    }

    fn play(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        out: &mut Vec<Intent>,
        phase: Phase,
    ) {
        let part = match phase {
            Phase::Start => "start",
            Phase::Loop => "loop",
            Phase::End => "end",
        };
        let candidates = [format!("walk_on_water_{part}"), "walk_on_water".to_string()];
        let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
        if let Some(name) = first_existing(ctx, &refs, Some(Hand::Main), snap.main_arm) {
            let speed = super::speed_for(ctx, &name);
            let mut intent = play_intent(Source::ActionVariation, name.clone(), Hand::Main, speed);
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
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        if Self::on_shallow_water(snap) {
            match self.phase {
                None => self.play(snap, ctx, out, Phase::Start),
                Some(Phase::Start) => {
                    let start_done = !ctx.playing
                        || self
                            .active_clip
                            .as_deref()
                            .is_some_and(|name| ctx.current_clip != Some(name));
                    if start_done {
                        self.play(snap, ctx, out, Phase::Loop);
                    }
                }
                Some(Phase::Loop) => {}
                Some(Phase::End) => self.play(snap, ctx, out, Phase::Start),
            }
        } else if matches!(self.phase, Some(Phase::Start) | Some(Phase::Loop)) {
            self.play(snap, ctx, out, Phase::End);
        } else if self.phase == Some(Phase::End) && !ctx.playing {
            self.phase = None;
            self.active_clip = None;
        }
    }

    pub fn is_active(&self) -> bool {
        self.phase.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
