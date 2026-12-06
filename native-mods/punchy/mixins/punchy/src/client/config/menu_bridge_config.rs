//! Port of `punchy.client.config.MenuBridgeConfig`: the facade the
//! menu uses over the profile manager (and, for pack presets, the
//! preset loader). Pure delegation, as in Java.

use super::config_profile_manager as profiles;
use crate::config::punchy_config::PunchyConfig;
use std::path::Path;

pub fn list_profiles(dir: &Path) -> Vec<String> {
    profiles::list_profiles(dir)
}

pub fn save_current_as(dir: &Path, name: &str, data: &PunchyConfig) -> bool {
    let saved = profiles::save_current_as(dir, name, data);
    if saved {
        // Java also persists the hand-pose profiles under the same
        // sanitized name (HandPoseProfiles.save) — the tuning module's
        // own store, keyed identically.
        crate::client::tuning::hand_pose_profiles::save_name(&profiles::sanitize_profile_name(
            name,
        ));
    }
    saved
}

pub fn load(dir: &Path, name: &str) -> Option<PunchyConfig> {
    profiles::load(dir, name)
}

pub fn delete_profile(dir: &Path, name: &str) -> bool {
    profiles::delete_profile(dir, name)
}

pub fn active_profile_name(dir: &Path) -> Option<String> {
    profiles::active_profile_name(dir)
}

pub fn set_active_profile_name(dir: &Path, name: Option<&str>) {
    profiles::set_active_profile_name(dir, name);
}

pub fn sanitize_profile_name(input: &str) -> String {
    profiles::sanitize_profile_name(input)
}
