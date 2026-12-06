//! Port of `punchy.client.state.CrossbowStateMachine`: charging a
//! crossbow loops the handed `use_crossbow` with the charge fit from
//! `CrossbowTime` applied to the handler speed; a loaded crossbow
//! holds its charged pose; firing plays `use_crossbow_shot`.

use super::crossbow_time;
use super::{EngineCtx, Hand, Intent, IntentAction, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The crossbow machine: charge state per current use.
#[derive(Clone, Debug, Default)]
pub struct CrossbowStateMachine {
    charging: bool,
    active_hand: Option<Hand>,
    was_using_crossbow: bool,
    was_charged: bool,
}

impl CrossbowStateMachine {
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
        let item = snap.use_item();
        let using_crossbow = snap.using_item && item.is_crossbow();
        if using_crossbow {
            let hand = snap.used_hand;
            if item.charged_crossbow {
                // Fully charged while still holding the use: the shot
                // fires on release (the using flag drops), handled
                // below by the was_charged edge.
                self.was_charged = true;
            } else if let Some(name) =
                first_existing(ctx, &["use_crossbow"], Some(hand), snap.main_arm)
            {
                let arm = hand.arm(snap.main_arm);
                if !ctx.owns_current(&name, Some(arm)) {
                    let speed = crossbow_time::speed_multiplier(
                        item.crossbow_charge_ticks as f32,
                        ctx.animation_speed,
                    );
                    let mut intent = play_intent(Source::SustainedUse, name, hand, speed);
                    if let Intent {
                        action: IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true);
                    }
                    out.push(intent);
                } else if crossbow_time::fit_applies(item.crossbow_charge_ticks as f32) {
                    // Keep the fit applied as the charge time becomes
                    // known (Java refits every tick of the draw).
                    out.push(Intent {
                        source: Source::SustainedUse,
                        action: IntentAction::SetSpeed {
                            speed: crossbow_time::speed_multiplier(
                                item.crossbow_charge_ticks as f32,
                                ctx.animation_speed,
                            ),
                        },
                    });
                }
                self.charging = true;
                self.active_hand = Some(hand);
            }
        } else if self.was_using_crossbow && self.was_charged {
            // Released with a charged crossbow: the shot.
            if let Some(hand) = self.active_hand {
                if let Some(name) = first_existing(
                    ctx,
                    &["use_crossbow_shot", "crossbow_shot"],
                    Some(hand),
                    snap.main_arm,
                ) {
                    let speed = super::speed_for(ctx, &name);
                    out.push(play_intent(Source::Attack, name, hand, speed));
                }
            }
            self.charging = false;
            self.active_hand = None;
            self.was_charged = false;
        } else if !using_crossbow {
            self.charging = false;
            self.active_hand = None;
            self.was_charged = false;
        }
        self.was_using_crossbow = using_crossbow;
    }

    pub fn is_charging(&self) -> bool {
        self.charging
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
