//! Port of `punchy.client.animation.AnimationIntentCoordinator`: within
//! one tick, state machines *request* clip plays instead of playing
//! directly; only the highest-priority request survives to the flush at
//! the end of the tick (a later request wins ties, as Java's `>=`).
//!
//! Java holds one static pending operation (a `Runnable`). The Rust port
//! holds the pending `Intent` as data. Java's flush also ticks the
//! switch-stop fixes, the boat driver and the charged-throw machine and
//! notifies `InspectSound` and the Stage 7 `Engine`; those live in their
//! own stages — the engine's tick calls them around `flush` in the same
//! order (see `client::engine::PunchyEngine::tick`).

use crate::client::state::Intent;

/// Java's `Source` enum: who is asking, with its arbitration priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    ActionVariation,
    Equip,
    Mining,
    Attack,
    SustainedUse,
    TwoHandedUse,
    SafetyStop,
}

impl Source {
    /// Java's `priority` field.
    pub fn priority(self) -> i32 {
        match self {
            Source::ActionVariation => 10,
            Source::Equip => 20,
            Source::Mining => 60,
            Source::Attack => 70,
            Source::SustainedUse => 80,
            Source::TwoHandedUse => 90,
            Source::SafetyStop => 100,
        }
    }

    /// The source's name, as Java's `source.name()` (used by the Stage 7
    /// clip-event wrapper).
    pub fn name(self) -> &'static str {
        match self {
            Source::ActionVariation => "ACTION_VARIATION",
            Source::Equip => "EQUIP",
            Source::Mining => "MINING",
            Source::Attack => "ATTACK",
            Source::SustainedUse => "SUSTAINED_USE",
            Source::TwoHandedUse => "TWO_HANDED_USE",
            Source::SafetyStop => "SAFETY_STOP",
        }
    }
}

/// The coordinator's pending state (Java's statics).
#[derive(Clone, Debug, Default)]
pub struct AnimationIntentCoordinator {
    pending_source: Option<Source>,
    pending: Option<Intent>,
}

impl AnimationIntentCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `beginTick`: forget last tick's unflushed request.
    pub fn begin_tick(&mut self) {
        self.pending_source = None;
        self.pending = None;
    }

    /// Java's `request`: keep the request with the highest priority; a
    /// request of equal priority replaces the pending one.
    pub fn request(&mut self, intent: Intent) {
        let source = intent.source;
        if self.pending_source.is_none()
            || source.priority() >= self.pending_source.unwrap().priority()
        {
            self.pending_source = Some(source);
            self.pending = Some(intent);
        }
    }

    /// Java's `discardPendingForEquipTransition`.
    pub fn discard_pending_for_equip_transition(&mut self) {
        self.pending_source = None;
        self.pending = None;
    }

    /// Java's `flush`: take the pending intent (the caller applies it).
    pub fn flush(&mut self) -> Option<Intent> {
        self.pending_source = None;
        self.pending.take()
    }

    pub fn pending_source(&self) -> Option<Source> {
        self.pending_source
    }
}
