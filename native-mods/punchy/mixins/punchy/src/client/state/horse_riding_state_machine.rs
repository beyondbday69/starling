//! Port of `punchy.client.state.HorseRidingStateMachine`: riding a
//! horse, play the mount clip on getting on, then the riding idle
//! while the mount is still and the riding loop while it moves (the
//! `newhorse_riding_*` family in the bundled pack).

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, RideKind, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Mount speed above which the riding loop replaces the idle.
pub const MOVE_THRESHOLD: f32 = 0.05;

/// The horse riding machine: mount edge plus the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct HorseRidingStateMachine {
    was_riding: bool,
    mounting: bool,
    active_clip: Option<String>,
}

impl HorseRidingStateMachine {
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
        let riding = snap.riding == RideKind::Horse;
        if riding && !self.was_riding {
            self.mounting = true;
            if let Some(name) = first_existing(
                ctx,
                &["newhorse_riding_mount", "horse_riding_mount"],
                Some(Hand::Main),
                snap.main_arm,
            ) {
                let speed = super::speed_for(ctx, &name);
                out.push(play_intent(
                    Source::SustainedUse,
                    name.clone(),
                    Hand::Main,
                    speed,
                ));
                self.active_clip = Some(name);
            }
        }
        if riding {
            let moving = snap.mount_speed.abs() > MOVE_THRESHOLD || snap.moving;
            let candidates: &[&str] = if moving {
                &[
                    "newhorse_riding_loop",
                    "horse_riding_loop",
                    "newhorse_riding_idle",
                ]
            } else {
                &[
                    "newhorse_riding_idle",
                    "horse_riding_idle",
                    "newhorse_riding_loop",
                ]
            };
            if let Some(name) = first_existing(ctx, candidates, Some(Hand::Main), snap.main_arm) {
                let mount_done = !self.mounting
                    || self.active_clip.as_deref() != Some(name.as_str())
                        && ctx.current_clip != self.active_clip.as_deref();
                if mount_done && ctx.current_clip != Some(name.as_str()) {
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
                    self.active_clip = Some(name);
                    self.mounting = false;
                }
            }
        } else if self.active_clip.is_some() {
            if let Some(name) = self.active_clip.take() {
                if ctx.current_clip == Some(name.as_str()) {
                    out.push(Intent::stop(Source::SustainedUse, true));
                }
            }
            self.mounting = false;
        }
        self.was_riding = riding;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
