//! Port of `punchy.compat.CreateExtendoGrip`: holding
//! Create's extendo grip in the off hand (and not in the main
//! hand) extends the main hand's reach, so the main hand is
//! left to the host's hand code, which knows the extended
//! grip's rendering.
//!
//! A plain item-id test on the two held stacks (Java reads
//! them through `GameFacts.heldStack` — no reflection into
//! Create), so it ports directly onto the snapshot.

use std::rc::Rc;

use crate::client::api::api_registry;
use crate::client::state::snapshot::PlayerSnapshot;

pub const ID: &str = "punchy/create_extendo_grip";
const GRIP: &str = "create:extendo_grip";

/// Java's `CreateExtendoGrip.register` (a `KnownMods` entry,
/// gated on Create being loaded; `KnownMods` owns the
/// gating).
pub fn register() {
    api_registry::leave_hands_to_minecraft(
        ID,
        Rc::new(|snap, main_hand| main_hand_gripped(snap, main_hand)),
    );
}

/// Java's `CreateExtendoGrip.mainHandGripped`.
pub fn main_hand_gripped(snap: &PlayerSnapshot, main_hand: bool) -> bool {
    main_hand && snap.off_hand.id == GRIP && snap.main_hand.id != GRIP
}
