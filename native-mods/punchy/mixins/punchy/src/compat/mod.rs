//! Ports of `punchy.compat` — Punchy's built-in support for other
//! mods (Stage 7).
//!
//! Of the 33 Java classes, 11 are ported here; the other 22 are
//! n/a in Horizon (their target mod does not exist in this client,
//! or the class works purely by reflecting into the other mod's
//! own classes/render pipeline, which has no equivalent surface
//! here — see the verdict list in the Stage 7 notes). The ported
//! ones are the classes whose logic is Punchy-side: presence
//! checks, snapshot predicates registered into the Punchy API,
//! the CEM/ETF resource scan, and the Spatial GUI hand-animation
//! state machine (Horizon has its own Spatial GUI as a native
//! mod, so that target exists here).
//!
//! Registration: in Java each `*Hands` class has a `register()`
//! that calls the static `PunchyApi` register methods, and
//! `KnownMods` decides which classes get to run it. Both halves
//! keep that shape here: the ported classes expose `register`
//! functions that call `crate::client::api::api_registry`'s
//! register functions directly, and
//! `crate::client::api::known_mods` owns the gating — its
//! `COMPAT` table carries each entry's id and presence gate,
//! and its registrar seam (`known_mods::set_registrar`) is
//! called once per present, not-taken-away entry with the
//! entry's id, which is where the integrator dispatches to
//! these `register` functions. As in Java, the classes' own
//! `register` functions do not re-check presence or
//! taken-away: `KnownMods.add` already did, and the registry
//! counts `punchy/` entries at query time only while built-in
//! mod support is on.
//!
//! Conditions that read game facts capture an
//! `Rc<dyn GameFacts>` at registration, the API port's
//! reduction of Java's `ApiRegistry.facts()`.

pub mod brush_hands;
pub mod camera_hands;
pub mod crawl_compat;
pub mod create_backtank_arm;
pub mod create_extendo_grip;
pub mod emf_etf_cem_compat;
pub mod installed_mods;
pub mod invisible_arms;
pub mod optional_classes;
pub mod recent;
pub mod spatial_gui_compat;
