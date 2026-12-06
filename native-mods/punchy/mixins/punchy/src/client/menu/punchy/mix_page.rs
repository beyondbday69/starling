//! Port of `punchy.client.menu.punchy.MixPage`: the Mix page's
//! model — slot rows built from the catalog and the config.

use super::mix_pack_list::MixPackList;
use super::mix_slot_row::MixSlotRow;
use crate::client::tuning::menu_bridge_mix;
use crate::config::punchy_config::PunchyConfig;

/// Build the page's rows.
pub fn rows(config: &PunchyConfig, catalog: &MixPackList) -> Vec<MixSlotRow> {
    catalog
        .slots()
        .iter()
        .map(|slot| MixSlotRow {
            slot_id: slot.clone(),
            label_key: format!("punchy.menu.mix.slot.{slot}"),
            options: catalog
                .options(slot)
                .into_iter()
                .map(|id| super::mix_option::MixOption {
                    is_compat: false,
                    id,
                })
                .collect(),
            selected: menu_bridge_mix::selected_option(config, slot).to_string(),
        })
        .collect()
}
