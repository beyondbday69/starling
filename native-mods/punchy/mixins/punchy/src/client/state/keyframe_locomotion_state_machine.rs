//! Port of `punchy.client.state.KeyframeLocomotionStateMachine`:
//! when the pack ships keyframed locomotion clips (the
//! `punchy_moves_*` family), play the one matching the movement
//! direction and speed tier, looped, as the base layer everything
//! else overrides (ACTION_VARIATION priority — the lowest). Clip
//! names keep the pack's spelling (`foward`).

use super::movement_state_machine::SpeedTier;
use super::{EngineCtx, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The keyframe locomotion machine: the clip it currently owns.
#[derive(Clone, Debug, Default)]
pub struct KeyframeLocomotionStateMachine {
    active_clip: Option<String>,
}

impl KeyframeLocomotionStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// The locomotion clip for a snapshot, if the pack has one:
    /// direction from the dominant motion axis, tier from speed.
    pub fn desired_clip(snap: &PlayerSnapshot, ctx: &EngineCtx) -> Option<String> {
        if !snap.moving || !snap.on_ground || snap.swimming || snap.climbing || snap.crawling {
            return None;
        }
        let forward = snap.forward_speed;
        let strafe = snap.strafe_speed;
        let direction = if forward.abs() >= strafe.abs() {
            if forward >= 0.0 { "foward" } else { "back" }
        } else if strafe >= 0.0 {
            "right"
        } else {
            "left"
        };
        let tier = if snap.sneaking {
            "crouch"
        } else if snap.sprinting {
            "sprint"
        } else if forward.abs().max(strafe.abs()) > 0.22 {
            "run"
        } else {
            "walk"
        };
        let name = format!("punchy_moves_{tier}_{direction}");
        if ctx.has_clip(&name) {
            Some(name)
        } else {
            // Fall back to the tier's forward clip, then plain walk.
            first_existing(
                ctx,
                &[
                    &format!("punchy_moves_{tier}_foward"),
                    "punchy_moves_walk_foward",
                ],
                None,
                snap.main_arm,
            )
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        let desired = Self::desired_clip(snap, ctx);
        match desired {
            Some(name) => {
                if ctx.current_clip != Some(name.as_str()) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent = play_intent(
                        Source::ActionVariation,
                        name.clone(),
                        super::Hand::Main,
                        speed,
                    );
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true).arm(None);
                    }
                    out.push(intent);
                }
                self.active_clip = Some(name);
            }
            None => {
                if let Some(name) = self.active_clip.take() {
                    if ctx.current_clip == Some(name.as_str()) {
                        out.push(Intent::stop(Source::ActionVariation, true));
                    }
                }
            }
        }
    }

    pub fn active_clip(&self) -> Option<&str> {
        self.active_clip.as_deref()
    }

    /// The tier a snapshot is in (shared with the movement machine's
    /// classification for the debug dump).
    pub fn tier_of(snap: &PlayerSnapshot) -> SpeedTier {
        if !snap.moving {
            SpeedTier::Still
        } else if snap.sprinting {
            SpeedTier::Sprint
        } else if snap.forward_speed.abs().max(snap.strafe_speed.abs()) > 0.22 {
            SpeedTier::Run
        } else {
            SpeedTier::Walk
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
