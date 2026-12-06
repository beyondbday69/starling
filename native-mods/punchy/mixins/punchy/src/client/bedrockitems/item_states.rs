//! Port of `punchy.client.bedrockitems.ItemStates`: the per-held-item
//! render state the Bedrock item system keeps while an item is in
//! hand — which definition claimed it, which action clip is playing
//! on its bones and how far through it, and the hand it is in. The
//! state is what lets a hand-in finish into the idle loop and a
//! hand-out play when the item leaves.

use crate::client::state::Hand;

/// The lifecycle of one Bedrock item in hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemPhase {
    /// Playing the `hand_in` clip.
    HandIn,
    /// Looping (or holding) the `idle` clip.
    #[default]
    Idle,
    /// Playing a one-shot action clip (`useItem`, `inspect`, …).
    Action,
    /// Playing the `hand_out` clip; the item is removed when it ends.
    HandOut,
    /// No definition/clip: the host renders the item as usual.
    Plain,
}

/// Render state of one hand's Bedrock item.
#[derive(Clone, Debug)]
pub struct ItemState {
    pub hand: Hand,
    /// The claimed item id, empty when the hand is empty.
    pub item_id: String,
    pub phase: ItemPhase,
    /// The clip playing on the item's bones, if any.
    pub clip: Option<String>,
    /// Seconds into the clip.
    pub clip_time: f32,
    /// Whether the current clip loops.
    pub looping: bool,
}

impl ItemState {
    pub fn new(hand: Hand) -> Self {
        Self {
            hand,
            item_id: String::new(),
            phase: ItemPhase::Plain,
            clip: None,
            clip_time: 0.0,
            looping: false,
        }
    }

    /// Start a clip from its beginning.
    pub fn play(&mut self, phase: ItemPhase, clip: Option<String>, looping: bool) {
        self.phase = phase;
        self.clip = clip;
        self.clip_time = 0.0;
        self.looping = looping;
    }

    /// Advance the clip clock; returns true when a non-looping clip
    /// has finished (the caller moves the phase on).
    pub fn advance(&mut self, dt_seconds: f32, clip_length: f32) -> bool {
        if self.clip.is_none() {
            return false;
        }
        self.clip_time += dt_seconds.max(0.0);
        if clip_length <= 0.0 {
            return false;
        }
        if self.clip_time >= clip_length {
            if self.looping {
                self.clip_time %= clip_length;
                false
            } else {
                true
            }
        } else {
            false
        }
    }

    /// The hand's item changed: reset to a fresh state for it.
    pub fn reset_for(&mut self, item_id: &str) {
        self.item_id = item_id.to_string();
        self.phase = ItemPhase::Plain;
        self.clip = None;
        self.clip_time = 0.0;
        self.looping = false;
    }
}
