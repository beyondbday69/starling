//! Port of `punchy.client.state.FallingStateMachine`: while the
//! player is genuinely falling (airborne, descending, with fall
//! distance building), loop the `falling` clip; falling into water
//! uses `falling_in_water`. Stops the moment the fall ends.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Fall distance before the falling clip takes over (Java's
/// threshold: short hops don't count).
pub const MIN_FALL_DISTANCE: f32 = 1.5;

/// The falling machine: the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct FallingStateMachine {
    active_clip: Option<String>,
}

impl FallingStateMachine {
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
        let falling = snap.is_falling() && snap.fall_distance > MIN_FALL_DISTANCE && !snap.climbing;
        if falling {
            let candidates: &[&str] = if snap.in_water {
                &["falling_in_water", "falling"]
            } else {
                &["falling"]
            };
            if let Some(name) = first_existing(ctx, candidates, Some(Hand::Main), snap.main_arm) {
                if ctx.current_clip != Some(name.as_str()) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent =
                        play_intent(Source::SustainedUse, name.clone(), Hand::Main, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true);
                    }
                    out.push(intent);
                }
                self.active_clip = Some(name);
                return;
            }
        }
        if let Some(name) = self.active_clip.take() {
            if ctx.current_clip == Some(name.as_str()) {
                out.push(Intent::stop(Source::SustainedUse, true));
            }
        }
    }

    pub fn is_falling_active(&self) -> bool {
        self.active_clip.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
