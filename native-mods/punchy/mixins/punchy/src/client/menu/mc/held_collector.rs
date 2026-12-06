//! Port of `punchy.client.menu.mc.HeldCollector`: collects the
//! held models for the showcase from the frame's posed arms.

use crate::client::menu::core::held_model::HeldModel;

/// Collect the two hands' models.
pub fn collect(main: HeldModel, off: HeldModel) -> Vec<HeldModel> {
    vec![main, off]
}
