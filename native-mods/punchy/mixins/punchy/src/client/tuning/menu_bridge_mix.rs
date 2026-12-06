//! Port of `punchy.client.tuning.MenuBridgeMix`: the menu's view of
//! mix-pack selections — reading and writing the config's three mix
//! maps through one facade.

use crate::config::punchy_config::PunchyConfig;

/// The selected option for a slot (`punchy_default` when unset).
pub fn selected_option<'a>(config: &'a PunchyConfig, slot: &str) -> &'a str {
    config
        .animation_pack_selections
        .get(slot)
        .map(String::as_str)
        .unwrap_or(crate::config::punchy_tuning_config::MIX_DEFAULT_OPTION_ID)
}

pub fn set_selection(config: &mut PunchyConfig, slot: &str, option: &str) {
    if option == crate::config::punchy_tuning_config::MIX_DEFAULT_OPTION_ID {
        config.animation_pack_selections.remove(slot);
    } else {
        config
            .animation_pack_selections
            .insert(slot.to_string(), option.to_string());
    }
}

pub fn selected_type_option<'a>(config: &'a PunchyConfig, slot: &str, entry_type: &str) -> &'a str {
    config
        .animation_pack_type_selections
        .get(&format!("{slot}:{entry_type}"))
        .map(String::as_str)
        .unwrap_or(crate::config::punchy_tuning_config::MIX_DEFAULT_OPTION_ID)
}

pub fn set_type_selection(config: &mut PunchyConfig, slot: &str, entry_type: &str, option: &str) {
    let key = format!("{slot}:{entry_type}");
    if option == crate::config::punchy_tuning_config::MIX_DEFAULT_OPTION_ID {
        config.animation_pack_type_selections.remove(&key);
    } else {
        config
            .animation_pack_type_selections
            .insert(key, option.to_string());
    }
}

pub fn is_forced(config: &PunchyConfig, specific_id: &str) -> bool {
    config
        .mix_specific_force_override
        .get(specific_id)
        .copied()
        .unwrap_or(false)
}

pub fn set_forced(config: &mut PunchyConfig, specific_id: &str, forced: bool) {
    if forced {
        config
            .mix_specific_force_override
            .insert(specific_id.to_string(), true);
    } else {
        config.mix_specific_force_override.remove(specific_id);
    }
}
