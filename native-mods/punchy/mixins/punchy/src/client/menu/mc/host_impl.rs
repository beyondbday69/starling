//! Port of `punchy.client.menu.mc.HostImpl`: the `MenuHost`
//! implementation over plain data — the glue's host wraps the same
//! shape with the game's lang table and setting store.

use crate::client::menu::api::text::{Lang, MapLang};
use crate::client::menu::core::menu_host::MenuHost;
use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// A host over owned data (the model tests' host; the glue's host
/// has the same shape with live game reads).
pub struct HostImpl {
    pub lang: MapLang,
    pub config: PunchyConfig,
    pub tuning: TuningData,
    pub config_saves: usize,
    pub tuning_saves: usize,
}

impl HostImpl {
    pub fn new(lang: MapLang, config: PunchyConfig, tuning: TuningData) -> Self {
        Self {
            lang,
            config,
            tuning,
            config_saves: 0,
            tuning_saves: 0,
        }
    }
}

impl Lang for HostImpl {
    fn get(&self, key: &str) -> Option<&str> {
        self.lang.get(key)
    }
}

impl MenuHost for HostImpl {
    fn config(&self) -> &PunchyConfig {
        &self.config
    }
    fn config_mut(&mut self) -> &mut PunchyConfig {
        &mut self.config
    }
    fn tuning(&self) -> &TuningData {
        &self.tuning
    }
    fn tuning_mut(&mut self) -> &mut TuningData {
        &mut self.tuning
    }
    fn save_config(&mut self) {
        self.config_saves += 1;
    }
    fn save_tuning(&mut self) {
        self.tuning_saves += 1;
    }
}
