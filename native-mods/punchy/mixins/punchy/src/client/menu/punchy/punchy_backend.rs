//! Port of `punchy.client.menu.punchy.PunchyBackend`: the backend
//! the menu pages call — reads/writes over the store.

use super::punchy_store::PunchyStore;
use super::setting::{Setting, SettingValue};
use crate::config::punchy_config::PunchyConfig;

/// The menu backend over a store.
pub struct PunchyBackend<'a> {
    pub store: &'a mut PunchyStore,
}

impl PunchyBackend<'_> {
    pub fn get(&self, setting: &Setting) -> SettingValue {
        super::punchy_settings::get(&self.store.config, setting)
    }

    pub fn set(&mut self, setting: &Setting, value: SettingValue) {
        super::punchy_settings::set(&mut self.store.config, setting, value);
        self.store.mark_config_dirty();
    }

    pub fn config(&self) -> &PunchyConfig {
        &self.store.config
    }
}
