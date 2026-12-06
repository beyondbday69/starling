//! Port of `punchy.client.state.MiningStateMachine`: while the player
//! is breaking a block, loop the mining clip for the current style
//! (forward / sideways / digging, from the snapshot's style field —
//! Java derives it from the targeted face and motion); while mining
//! *with* a use held (eating while breaking, etc.) use the mining-use
//! family. Requests go out at MINING priority, and the clip stops
//! with the Java blend-out when mining ends.

use super::mining_action_tracker::MiningActionTracker;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The mining machine: the tracker plus the clip it currently owns.
#[derive(Clone, Debug, Default)]
pub struct MiningStateMachine {
    pub tracker: MiningActionTracker,
    active_clip: Option<String>,
    active_hand: Option<Hand>,
}

impl MiningStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn desired_clip(&self, snap: &PlayerSnapshot, ctx: &EngineCtx) -> Option<String> {
        let hand = Hand::Main;
        if snap.using_item {
            // Mining while using: the mining-use family wins when the
            // pack ships it.
            let use_candidates: &[&str] = if snap.mining_style == 2 {
                &[
                    "mining_use_digging",
                    "mining_use_foward",
                    "mining_use_forward",
                ]
            } else {
                &[
                    "mining_use_foward",
                    "mining_use_forward",
                    "mining_use_digging",
                ]
            };
            if let Some(name) = first_existing(ctx, use_candidates, Some(hand), snap.main_arm) {
                return Some(name);
            }
        }
        let style_candidates: &[&str] = match snap.mining_style {
            1 => &["mining_sideways", "mining_foward", "mining_forward"],
            2 => &["mining_digging", "mining_foward", "mining_forward"],
            _ => &["mining_foward", "mining_forward", "mining_sideways"],
        };
        first_existing(ctx, style_candidates, Some(hand), snap.main_arm)
            .or_else(|| first_existing(ctx, &["mining"], Some(hand), snap.main_arm))
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        self.tracker.feed(snap);
        if snap.mining {
            let desired = self.desired_clip(snap, ctx);
            match desired {
                Some(name) => {
                    // Only the handler's actual state counts here: a
                    // request that lost arbitration last tick must be
                    // re-requested, not believed.
                    let already = ctx.owns_current(&name, Some(Hand::Main.arm(snap.main_arm)));
                    if !already {
                        let speed = super::speed_for(ctx, &name);
                        let mut intent =
                            play_intent(Source::Mining, name.clone(), Hand::Main, speed);
                        if let Intent {
                            action: super::IntentAction::Play(request),
                            ..
                        } = &mut intent
                        {
                            *request = request.clone().looping(true);
                        }
                        out.push(intent);
                        self.active_clip = Some(name);
                        self.active_hand = Some(Hand::Main);
                    }
                }
                None => {
                    self.stop(ctx, out);
                }
            }
        } else if self.active_clip.is_some() {
            self.stop(ctx, out);
        }
    }

    fn stop(&mut self, ctx: &EngineCtx, out: &mut Vec<Intent>) {
        if let Some(name) = self.active_clip.take() {
            self.active_hand = None;
            if ctx.current_clip == Some(name.as_str()) {
                out.push(Intent::stop(Source::Mining, true));
            }
        }
    }

    pub fn active_clip(&self) -> Option<&str> {
        self.active_clip.as_deref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
