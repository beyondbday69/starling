//! Port of `punchy.client.fixes.SettingsFiles`: the settings
//! file layout — Punchy's config lives beside the game options
//! as `punchy.json`, with the per-pack overrides under
//! `config/punchy/`; Stage 5 owns reading/writing them, this
//! module is the path contract both stages share.

/// The main settings file name (game directory root).
pub const SETTINGS_FILE: &str = "punchy.json";
/// The folder for per-feature settings files.
pub const SETTINGS_DIR: &str = "config/punchy";

/// The path of a named settings file inside the settings dir.
pub fn settings_path(name: &str) -> String {
    format!("{SETTINGS_DIR}/{name}")
}
