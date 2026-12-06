//! Port of `punchy.client.menu.punchy.ApiSettings`: the API
//! settings rows — the per-API-mod enable rows of the Compat page,
//! over the config's `apiDisabledIds`.

use crate::config::punchy_config::PunchyConfig;

/// Whether an API mod id is enabled (not in the disabled list).
pub fn is_enabled(config: &PunchyConfig, mod_id: &str) -> bool {
    config
        .api_disabled_ids
        .as_ref()
        .is_none_or(|ids| !ids.iter().any(|id| id == mod_id))
}

/// Enable/disable an API mod id.
pub fn set_enabled(config: &mut PunchyConfig, mod_id: &str, enabled: bool) {
    let ids = config.api_disabled_ids.get_or_insert_with(Vec::new);
    if enabled {
        ids.retain(|id| id != mod_id);
    } else if !ids.iter().any(|id| id == mod_id) {
        ids.push(mod_id.to_string());
    }
}
