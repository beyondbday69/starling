//! Port of `punchy.client.menu.core.MenuHost`: what the menu needs
//! from its host — lang resolution, the config being edited, and
//! persistence. The `mc` package implements it over the client; the
//! model tests implement it over plain data.

use crate::client::menu::api::text::Lang;
use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// The menu's host services.
pub trait MenuHost: Lang {
    fn config(&self) -> &PunchyConfig;
    fn config_mut(&mut self) -> &mut PunchyConfig;
    fn tuning(&self) -> &TuningData;
    fn tuning_mut(&mut self) -> &mut TuningData;
    /// Persist the config (Java saves on every change).
    fn save_config(&mut self);
    /// Persist the tuning data.
    fn save_tuning(&mut self);
}
