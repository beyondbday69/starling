//! Port of `punchy.compat.CreateBacktankArm`: while the
//! player wears Create's netherite backtank on their chest,
//! the hands are left to the host's hand code (the backtank's
//! own arm rendering owns them).
//!
//! The check is a plain item-id test on the chest stack (Java
//! reads it through `GameFacts.chestStack` — no reflection
//! into Create), with Java's one-entry cache: the answer is
//! recomputed only when the chest item changes. Java caches
//! on the item's identity; registry items are singletons, so
//! the item id is the same key here. The registered condition
//! reads the chest stack through the API port's `GameFacts`,
//! as Java's does.

use std::cell::RefCell;
use std::rc::Rc;

use crate::client::api::api_registry;
use crate::client::api::game_facts::GameFacts;
use crate::client::state::snapshot::ItemSnapshot;

pub const ID: &str = "punchy/create_backtank";
const BACKTANK: &str = "create:netherite_backtank";

/// The backtank check, with its cache (Java's statics).
#[derive(Clone, Debug, Default)]
pub struct CreateBacktankArm {
    last_item: Option<String>,
    last_worn: bool,
}

impl CreateBacktankArm {
    /// Java's `CreateBacktankArm.worn`: `chest` is the local
    /// player's chest stack, if any.
    pub fn worn(&mut self, chest: Option<&ItemSnapshot>) -> bool {
        let Some(chest) = chest else {
            return false;
        };
        if self.last_item.as_deref() != Some(chest.id.as_str()) {
            self.last_worn = chest.id == BACKTANK;
            self.last_item = Some(chest.id.clone());
        }
        self.last_worn
    }
}

/// Java's `CreateBacktankArm.register` (a `KnownMods` entry,
/// gated on Create being loaded; `KnownMods` owns the
/// gating). The condition keeps the class's cache in a cell
/// behind the shared facts handle.
pub fn register(facts: Rc<dyn GameFacts>) {
    let arm = Rc::new(RefCell::new(CreateBacktankArm::default()));
    api_registry::use_minecraft_hands(
        ID,
        Rc::new(move || {
            let Some(player) = facts.local_player() else {
                return false;
            };
            let chest = facts.chest_stack(player);
            arm.borrow_mut().worn(chest.as_ref())
        }),
    );
}
