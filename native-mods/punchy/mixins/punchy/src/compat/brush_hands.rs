//! Port of `punchy.compat.BrushHands`: while the player is
//! brushing with a vanilla brush (a brush stack in the queried
//! hand is the stack in use, and no animation pack claims it),
//! that hand is left to the host's own hand code — the vanilla
//! brushing motion is the host's to draw.
//!
//! Java reads the held/use stacks through `GameFacts`; the
//! registered condition does the same through the API port's
//! `GameFacts` trait (stack identity is snapshot equality
//! there). The pure snapshot form of the test is [`brushing`].

use std::rc::Rc;

use crate::client::api::api_registry;
use crate::client::api::game_facts::GameFacts;
use crate::client::state::snapshot::{Hand, PlayerSnapshot};

pub const ID: &str = "punchy/brush";
const BRUSH: &str = "minecraft:brush";

/// Java's `BrushHands.register` (a `KnownMods` entry with an
/// always-true presence check; `KnownMods` owns the gating).
pub fn register(facts: Rc<dyn GameFacts>) {
    api_registry::leave_hands_to_minecraft(
        ID,
        Rc::new(move |player, main_hand| brushing_facts(&*facts, player, main_hand)),
    );
}

/// Java's `BrushHands.brushing`, through the facts.
fn brushing_facts(facts: &dyn GameFacts, player: &PlayerSnapshot, main_hand: bool) -> bool {
    let Some(held) = facts.held_stack(player, main_hand) else {
        return false;
    };
    facts.use_stack(player).as_ref() == Some(&held)
        && facts.item_id(&held).as_deref() == Some(BRUSH)
        && !facts.has_pack_entry(&held)
}

/// Java's `BrushHands.brushing`, over the snapshot: the used
/// stack is the queried hand's stack exactly when the
/// snapshot's used hand is that hand. `has_pack_entry` is the
/// one fact the snapshot does not carry.
pub fn brushing(snap: &PlayerSnapshot, main_hand: bool, has_pack_entry: bool) -> bool {
    let held = if main_hand {
        &snap.main_hand
    } else {
        &snap.off_hand
    };
    let used_is_held = snap.using_item && (snap.used_hand == Hand::Main) == main_hand;
    used_is_held && held.id == BRUSH && !has_pack_entry
}
