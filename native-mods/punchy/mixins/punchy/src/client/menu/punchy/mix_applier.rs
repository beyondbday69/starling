//! Port of `punchy.client.menu.punchy.MixApplier`: applying a
//! mix selection to the live engine (the selection maps are the
//! config's; applying means the resolver re-reads them, which the
//! engine does every tick once the config is applied).

use crate::config::punchy_config::PunchyConfig;

/// Apply the config's current mix selections: returns the number of
/// slot selections in force.
pub fn apply(config: &PunchyConfig) -> usize {
    config.animation_pack_selections.len() + config.animation_pack_type_selections.len()
}
