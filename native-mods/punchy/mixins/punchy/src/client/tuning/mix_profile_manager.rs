//! Port of `punchy.client.tuning.MixProfileManager`: profiles for
//! mix-pack selections (which pack option fills which slot), stored
//! like the other profile kinds.

use std::collections::BTreeMap;
use std::path::Path;

/// A mix profile: slot id → selected option id.
pub type MixProfile = BTreeMap<String, String>;

pub fn save(dir: &Path, name: &str, profile: &MixProfile) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let path = dir.join(format!(
        "{}.json",
        crate::client::config::config_profile_manager::sanitize_profile_name(name)
    ));
    serde_json::to_string_pretty(profile)
        .map(|text| std::fs::write(path, text).is_ok())
        .unwrap_or(false)
}

pub fn load(dir: &Path, name: &str) -> Option<MixProfile> {
    let path = dir.join(format!(
        "{}.json",
        crate::client::config::config_profile_manager::sanitize_profile_name(name)
    ));
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn list(dir: &Path) -> Vec<String> {
    crate::client::config::config_profile_manager::list_profiles(dir)
}
