//! Port of `punchy.client.tuning.TuningProfileManager`: named tuning
//! profiles (`punchy_tuning.json` variants) in a directory — the
//! tuning side of the config profile manager, with the same file
//! discipline.

use crate::config::punchy_tuning_config::TuningData;
use std::path::{Path, PathBuf};

fn profile_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!(
        "{}.json",
        crate::client::config::config_profile_manager::sanitize_profile_name(name)
    ))
}

pub fn list_profiles(dir: &Path) -> Vec<String> {
    crate::client::config::config_profile_manager::list_profiles(dir)
}

pub fn save(dir: &Path, name: &str, data: &TuningData) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let text = serde_json::to_string_pretty(&data_to_json(data)).unwrap_or_default();
    std::fs::write(profile_path(dir, name), text).is_ok()
}

pub fn load(dir: &Path, name: &str) -> Option<TuningData> {
    let text = std::fs::read_to_string(profile_path(dir, name)).ok()?;
    Some(TuningData::from_json(&text))
}

pub fn delete(dir: &Path, name: &str) -> bool {
    std::fs::remove_file(profile_path(dir, name)).is_ok()
}

fn data_to_json(data: &TuningData) -> serde_json::Value {
    // The full serializer is `TuningData::to_value` (the inverse of
    // its parser); profiles ride it verbatim.
    data.to_value()
}
