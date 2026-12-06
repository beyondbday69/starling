//! Port of `punchy.client.state.SwimmingStateMachine`: in water, the
//! swim handler loops `swiming` while submerged/swimming and
//! `swiming_above` when treading at the surface (the pack's spelling
//! kept). Swim plays route to the swim handler (`PlayRequest::swim`),
//! which Java's separate `SWIM_HANDLER` plays, layered under the
//! primary handler.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The swimming machine: the clip it owns on the swim handler.
#[derive(Clone, Debug, Default)]
pub struct SwimmingStateMachine {
    active_clip: Option<String>,
}

impl SwimmingStateMachine {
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
        let in_water = snap.in_water || snap.swimming;
        if in_water && !snap.on_ground {
            let candidates: &[&str] = if snap.submerged || snap.swimming {
                &["swiming", "swiming_above"]
            } else {
                &["swiming_above", "swiming"]
            };
            if let Some(name) = first_existing(ctx, candidates, Some(Hand::Main), snap.main_arm) {
                // Judge by the swim handler's actual clip, not the
                // last request (which may have lost arbitration).
                if ctx.swim_clip != Some(name.as_str()) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent =
                        play_intent(Source::SustainedUse, name.clone(), Hand::Main, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true).swim();
                    }
                    out.push(intent);
                }
                self.active_clip = Some(name);
                return;
            }
        }
        self.active_clip = None;
    }

    pub fn active_clip(&self) -> Option<&str> {
        self.active_clip.as_deref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
