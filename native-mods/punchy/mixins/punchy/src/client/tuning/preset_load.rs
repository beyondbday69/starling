//! Port of `punchy.client.tuning.PresetLoad`: loading a built-in
//! preset (a named tuning + config bundle shipped with a pack) into
//! live data.

use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// A named preset: config JSON and/or tuning JSON texts.
#[derive(Clone, Debug, Default)]
pub struct Preset {
    pub name: String,
    pub config_json: Option<String>,
    pub tuning_json: Option<String>,
}

/// Apply a preset over the current data (Java replaces the config
/// wholesale and merges the tuning by top-level section).
pub fn load(preset: &Preset, config: &mut PunchyConfig, tuning: &mut TuningData) {
    if let Some(text) = &preset.config_json {
        *config = PunchyConfig::from_json(text);
    }
    if let Some(text) = &preset.tuning_json {
        *tuning = TuningData::from_json(text);
    }
}
