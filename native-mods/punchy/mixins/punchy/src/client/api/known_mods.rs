//! Port of `punchy.client.api.KnownMods`: Punchy's built-in
//! support for known mods. Two parts:
//!
//! - The model/hands lists: when a model mod (Figura, CPM, …) or a
//!   hand-wear mod (Artifacts, Aether, …) is loaded, Punchy
//!   registers a `useMinecraftHands` rule under `punchy/<mod>` so
//!   those mods draw the arms; Ismah's presence also turns on the
//!   armor-on-arms answer.
//! - The compat entries: one per `punchy.compat.*Hands` class, each
//!   gated on its mod being loaded (some on extra conditions), each
//!   registering its own API rules.
//!
//! Divergences: there is no Fabric/NeoForge loader in Horizon, so
//! [`loaded`] answers from a host-supplied set of loaded mod ids
//! ([`set_loaded_mods`]) that the glue installs; only `minecraft`
//! is loaded by default, as in Java's fallback. The compat classes
//! themselves are the compat package's concern (not this stage):
//! their registrations are represented by the [`COMPAT`] data
//! table (ids, presence gates, in Java's order), and `register`
//! hands each present entry to the installable registrar seam
//! ([`set_registrar`]) instead of calling the class directly. The
//! two entries whose presence test is a compat class's own
//! `present()` probe (player animator, simple bedrock model,
//! curios, prometheus) are gated on their mod id being loaded,
//! which is what those probes reduce to here.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use super::api_registry;
use super::ids;

/// Java's `MODEL_HANDS`: model mods whose arms Punchy leaves to
/// Minecraft's hand code.
pub const MODEL_HANDS: &[&str] = &["figura", "cpm", "yes_steve_model", "better_player_model"];
/// Java's `HAND_WEAR`: hand-wear mods, same treatment.
pub const HAND_WEAR: &[&str] = &["artifacts", "aether", "ismah"];
/// Java's `ARMOR_ON_ARMS`.
pub const ARMOR_ON_ARMS: &[&str] = &["ismah"];

/// One compat entry (Java's `add(support, id, present, register)`
/// rows in `register`): the registration id, the mods that must be
/// loaded, and the mods that must not be.
pub struct CompatEntry {
    pub id: &'static str,
    pub requires: &'static [&'static str],
    pub forbids: &'static [&'static str],
}

/// Java's compat registration rows, in order. Entries whose Java
/// presence test is unconditional (`camera`, `invisibility`,
/// `brush`, `charged_throw`) require nothing; `carryon` also
/// forbids the first-person mods, as Java's test does.
pub const COMPAT: &[CompatEntry] = &[
    CompatEntry {
        id: "punchy/playeranimator",
        requires: &["playeranimator"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/player_animation_library",
        requires: &["player_animation_library"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/epicfight",
        requires: &["epicfight"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/mowziesmobs",
        requires: &["mowziesmobs"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/carryon",
        requires: &["carryon"],
        forbids: &["firstperson", "firstpersonmod"],
    },
    CompatEntry {
        id: "punchy/simplebedrockmodel",
        requires: &["simplebedrockmodel"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/camera",
        requires: &[],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/invisibility",
        requires: &[],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/accessories",
        requires: &["accessories"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/curios",
        requires: &["curios"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/create_backtank",
        requires: &["create"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/create_extendo_grip",
        requires: &["create"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/brush",
        requires: &[],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/entity_model_features",
        requires: &["entity_model_features"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/essential",
        requires: &["essential"],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/charged_throw",
        requires: &[],
        forbids: &[],
    },
    CompatEntry {
        id: "punchy/prometheus",
        requires: &["prometheus"],
        forbids: &[],
    },
];

thread_local! {
    static LOADED_MODS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static ARMOR_ON_ARMS_FLAG: RefCell<bool> = const { RefCell::new(false) };
    static REGISTRAR: RefCell<Option<Rc<dyn Fn(&str)>>> = const { RefCell::new(None) };
}

/// Install the host's set of loaded mod ids (the seam replacing
/// Java's Fabric/NeoForge loader lookups).
pub fn set_loaded_mods(mods: HashSet<String>) {
    LOADED_MODS.with(|loaded| *loaded.borrow_mut() = mods);
}

/// Install the compat registrar: called once per present
/// [`COMPAT`] entry during [`register`], with the entry's id (the
/// seam for the compat package's own `register` functions).
pub fn set_registrar(registrar: Option<Rc<dyn Fn(&str)>>) {
    REGISTRAR.with(|slot| *slot.borrow_mut() = registrar);
}

/// Java's `KnownMods.loaded`: `minecraft` always counts as loaded;
/// anything else answers from the installed set.
pub fn loaded(id: &str) -> bool {
    if id == "minecraft" {
        return true;
    }
    LOADED_MODS.with(|loaded| loaded.borrow().contains(id))
}

/// Java's `KnownMods.armorOnArms`.
pub fn armor_on_arms() -> bool {
    ARMOR_ON_ARMS_FLAG.with(|flag| *flag.borrow())
}

/// Java's `KnownMods.register`: the model/hands rules, the
/// armor-on-arms flag, and the compat entries.
pub fn register() {
    let mut hands: Vec<String> = Vec::new();
    for group in [MODEL_HANDS, HAND_WEAR] {
        for id in group {
            if loaded(id) && !api_registry::taken_away(&format!("punchy/{id}")) {
                if !ids::taken_by_rules(&format!("punchy/{id}")) {
                    hands.push(id.to_string());
                }
                api_registry::use_minecraft_hands(&format!("punchy/{id}"), Rc::new(|| true));
            }
        }
    }
    for id in ARMOR_ON_ARMS {
        let loaded = loaded(id);
        ARMOR_ON_ARMS_FLAG.with(|flag| {
            let mut flag = flag.borrow_mut();
            *flag = *flag | loaded;
        });
    }
    if !hands.is_empty() {
        log::info!(
            "Punchy: drawing the first-person arms through Minecraft's hand code for {}",
            hands.join(", ")
        );
    }
    let mut support: Vec<String> = Vec::new();
    for entry in COMPAT {
        add(&mut support, entry);
    }
    log::info!("Punchy: built-in mod support on for {}", support.join(", "));
}

/// Java's `add`: when the entry is present and its id was not
/// taken away, run its registration (here: the registrar seam),
/// remembering it in the support list unless rules took the id.
fn add(support: &mut Vec<String>, entry: &CompatEntry) {
    if api_registry::taken_away(entry.id) {
        return;
    }
    let present =
        entry.requires.iter().all(|id| loaded(id)) && entry.forbids.iter().all(|id| !loaded(id));
    if !present {
        return;
    }
    let registrar = REGISTRAR.with(|slot| slot.borrow().clone());
    let result = match registrar {
        Some(registrar) => {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| registrar(entry.id)))
        }
        None => Ok(()),
    };
    match result {
        Ok(()) => {
            if !ids::taken_by_rules(entry.id) {
                support.push(entry.id.to_string());
            }
        }
        Err(payload) => {
            log::warn!(
                "Punchy: could not set up the built-in support {}: {}",
                entry.id,
                super::kind::panic_line(&*payload)
            );
        }
    }
}
