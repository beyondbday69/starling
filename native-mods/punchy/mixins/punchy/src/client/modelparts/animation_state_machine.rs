//! Port of `punchy.client.modelparts.AnimationStateMachine`:
//! the model-parts animation lifecycle — a part set is idle
//! (no clip), entering (hand-in), looping its action, or
//! leaving (hand-out); transitions follow the item phases of
//! `bedrockitems::ItemPhase`, kept here as the generic machine
//! the item system drives.

use crate::client::bedrockitems::item_states::ItemPhase;

/// The model-parts animation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimationState {
    #[default]
    Idle,
    Entering,
    Looping,
    Leaving,
    Gone,
}

/// The machine: current state plus the phase it came from.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationStateMachine {
    pub state: AnimationState,
}

impl AnimationStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Follow an item phase change.
    pub fn on_phase(&mut self, phase: ItemPhase) {
        self.state = match phase {
            ItemPhase::HandIn => AnimationState::Entering,
            ItemPhase::Idle | ItemPhase::Action => AnimationState::Looping,
            ItemPhase::HandOut => AnimationState::Leaving,
            ItemPhase::Plain => AnimationState::Idle,
        };
    }

    /// A one-shot finished: leaving → gone, everything else
    /// settles to looping/idle.
    pub fn on_clip_finished(&mut self) {
        self.state = match self.state {
            AnimationState::Leaving => AnimationState::Gone,
            _ => AnimationState::Looping,
        };
    }
}
