//! Port of `punchy.client.menu.punchy.DataOps`: the menu's data
//! operations — reset-to-defaults and reload.

use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// Reset the config to Java's defaults.
pub fn reset_config(config: &mut PunchyConfig) {
    *config = PunchyConfig::default();
}

/// Reset the tuning data to empty (Java's defaults come from the
/// bundled template at next load).
pub fn reset_tuning(tuning: &mut TuningData) {
    *tuning = TuningData::default();
}
