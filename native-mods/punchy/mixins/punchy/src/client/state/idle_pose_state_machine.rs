//! Port of `punchy.client.state.IdlePoseStateMachine`: when nothing
//! else owns the handler and the player has been still for a moment,
//! play the idle clip (the `idle` type), recording it in the item
//! manager's idle tracking as Java does. The idle is the lowest
//! layer: any real action's priority beats it.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Ticks of stillness before the idle takes over.
pub const IDLE_DELAY_TICKS: f32 = 10.0;

/// The idle machine: how long the player has been idle-eligible.
#[derive(Clone, Debug, Default)]
pub struct IdlePoseStateMachine {
    idle_ticks: f32,
    active_clip: Option<String>,
}

impl IdlePoseStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn eligible(snap: &PlayerSnapshot) -> bool {
        snap.in_world
            && !snap.moving
            && !snap.using_item
            && !snap.mining
            && snap.on_ground
            && !snap.swimming
            && snap.riding == super::RideKind::None
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        if Self::eligible(snap) {
            self.idle_ticks += 1.0;
        } else {
            self.idle_ticks = 0.0;
            self.active_clip = None;
            return;
        }
        if self.idle_ticks < IDLE_DELAY_TICKS || ctx.playing {
            return;
        }
        if let Some(name) = first_existing(ctx, &["idle"], Some(Hand::Main), snap.main_arm) {
            let speed = super::speed_for(ctx, &name);
            let mut intent = play_intent(Source::ActionVariation, name.clone(), Hand::Main, speed);
            if let Intent {
                action: super::IntentAction::Play(request),
                ..
            } = &mut intent
            {
                *request = request.clone().looping(true);
            }
            out.push(intent);
            iam.set_idle_clip(Hand::Main.arm(snap.main_arm), Some(name.clone()));
            self.active_clip = Some(name);
        }
    }

    pub fn idle_ticks(&self) -> f32 {
        self.idle_ticks
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
