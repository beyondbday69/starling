//! Port of `punchy.client.menu.punchy.ConfigProfiles`: the
//! Profiles page's actions over the config profile manager.

use crate::client::config::menu_bridge_config;
use crate::config::punchy_config::PunchyConfig;
use std::path::Path;

/// List the profiles in `dir`.
pub fn list(dir: &Path) -> Vec<String> {
    menu_bridge_config::list_profiles(dir)
}

/// Save the current config as a profile.
pub fn save_as(dir: &Path, name: &str, config: &PunchyConfig) -> bool {
    menu_bridge_config::save_current_as(dir, name, config)
}

/// Load a profile's config.
pub fn load(dir: &Path, name: &str) -> Option<PunchyConfig> {
    menu_bridge_config::load(dir, name)
}
