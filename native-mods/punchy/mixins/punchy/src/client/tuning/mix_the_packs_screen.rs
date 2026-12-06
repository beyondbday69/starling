//! Port of `punchy.client.tuning.MixThePacksScreen`: the "mix the
//! packs" screen's model — the slot list with each slot's options and
//! current selection, over the config's mix maps.

use super::menu_bridge_mix;
use crate::config::punchy_config::PunchyConfig;

/// One slot row of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotRow {
    pub slot_id: String,
    pub selected_option: String,
    pub options: Vec<String>,
}

/// Build the screen's rows for the known slots and their options
/// (the catalog itself is pack data; the glue supplies it).
pub fn rows(config: &PunchyConfig, catalog: &[(String, Vec<String>)]) -> Vec<SlotRow> {
    catalog
        .iter()
        .map(|(slot, options)| SlotRow {
            slot_id: slot.clone(),
            selected_option: menu_bridge_mix::selected_option(config, slot).to_string(),
            options: options.clone(),
        })
        .collect()
}

/// Cycle a slot's selection to the next option (wrapping).
pub fn cycle(config: &mut PunchyConfig, row: &SlotRow) {
    if row.options.is_empty() {
        return;
    }
    let current = menu_bridge_mix::selected_option(config, &row.slot_id);
    let idx = row.options.iter().position(|o| o == current).unwrap_or(0);
    let next = &row.options[(idx + 1) % row.options.len()];
    menu_bridge_mix::set_selection(config, &row.slot_id, next);
}
