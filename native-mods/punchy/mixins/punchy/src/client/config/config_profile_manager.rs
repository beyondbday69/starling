//! Port of `punchy.client.config.ConfigProfileManager`: named config
//! profiles stored as JSON files in a profiles directory, with the
//! active profile's name kept beside them. Filesystem access is by
//! path parameters (Java reads `Minecraft`'s game directory; the glue
//! supplies the host's per-mod data directory).

use crate::config::punchy_config::PunchyConfig;
use std::path::{Path, PathBuf};

/// The active-profile marker file inside the profiles directory.
pub const ACTIVE_FILE: &str = "active_profile.txt";

/// Java's `sanitizeProfileName`: file-safe characters only, no
/// leading/trailing separators, never empty.
pub fn sanitize_profile_name(input: &str) -> String {
    let mut out = String::new();
    for c in input.trim().chars() {
        if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
            out.push(c);
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        "profile".to_string()
    } else {
        out
    }
}

fn profile_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.json", sanitize_profile_name(name)))
}

/// The profile names available in `dir`, sorted (Java lists the
/// directory's `*.json` files).
pub fn list_profiles(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    if p.extension().is_some_and(|x| x == "json") {
                        p.file_stem().map(|s| s.to_string_lossy().into_owned())
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Save `data` as profile `name`; true on success.
pub fn save_current_as(dir: &Path, name: &str, data: &PunchyConfig) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    std::fs::write(profile_path(dir, name), data.to_json()).is_ok()
}

/// Load profile `name`, if it exists and parses.
pub fn load(dir: &Path, name: &str) -> Option<PunchyConfig> {
    let text = std::fs::read_to_string(profile_path(dir, name)).ok()?;
    Some(PunchyConfig::from_json(&text))
}

/// Delete profile `name`; true when a file was removed.
pub fn delete_profile(dir: &Path, name: &str) -> bool {
    std::fs::remove_file(profile_path(dir, name)).is_ok()
}

pub fn active_profile_name(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(ACTIVE_FILE))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn set_active_profile_name(dir: &Path, name: Option<&str>) {
    let path = dir.join(ACTIVE_FILE);
    match name {
        Some(name) => {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(path, sanitize_profile_name(name));
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}
