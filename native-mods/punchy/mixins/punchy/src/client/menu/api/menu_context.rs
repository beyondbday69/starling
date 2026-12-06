//! Port of `punchy.client.menu.api.MenuContext`: what a provider
//! sees while building — the config being edited and the services
//! the menu offers it.

use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;

/// The build context handed to menu providers.
pub struct MenuContext<'a> {
    pub config: &'a mut PunchyConfig,
    pub tuning: &'a mut TuningData,
    /// Whether the menu is in advanced mode (shows advanced rows).
    pub advanced: bool,
}
