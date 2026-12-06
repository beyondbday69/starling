//! Port of `punchy.client.menu.punchy.PunchyStore`: the menu's
//! store — the working copies of config + tuning the menu edits,
//! with dirty tracking for saves.

use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// The menu's working store.
#[derive(Clone, Debug, Default)]
pub struct PunchyStore {
    pub config: PunchyConfig,
    pub tuning: TuningData,
    pub config_dirty: bool,
    pub tuning_dirty: bool,
}

impl PunchyStore {
    pub fn new(config: PunchyConfig, tuning: TuningData) -> Self {
        Self {
            config,
            tuning,
            config_dirty: false,
            tuning_dirty: false,
        }
    }

    pub fn mark_config_dirty(&mut self) {
        self.config_dirty = true;
    }

    pub fn mark_tuning_dirty(&mut self) {
        self.tuning_dirty = true;
    }

    pub fn saved(&mut self) {
        self.config_dirty = false;
        self.tuning_dirty = false;
    }
}
