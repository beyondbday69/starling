//! Port of `punchy.client.state.ChargedThrowStateMachine`: the
//! shared charge bookkeeping behind charged throws — how long the
//! current throw use has been held and whether it has crossed the
//! charged threshold (`ChargedThrow`). The trident machine owns the
//! clips; this machine owns the charge state other consumers (the
//! use machine's routing, the debug dump) read.

use super::charged_throw;
use super::throw_use;
use super::{EngineCtx, Intent, PlayerSnapshot};
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Charge state for the current throw use.
#[derive(Clone, Debug, Default)]
pub struct ChargedThrowStateMachine {
    charging: bool,
    use_ticks: i32,
    charged: bool,
}

impl ChargedThrowStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        _ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        _out: &mut Vec<Intent>,
    ) {
        if throw_use::is_throw_use(snap) {
            self.charging = true;
            self.use_ticks = snap.use_ticks;
            self.charged = charged_throw::is_charged(snap.use_ticks);
        } else {
            self.charging = false;
            self.use_ticks = 0;
            self.charged = false;
        }
    }

    pub fn is_charging(&self) -> bool {
        self.charging
    }

    pub fn is_charged(&self) -> bool {
        self.charged
    }

    pub fn use_ticks(&self) -> i32 {
        self.use_ticks
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
