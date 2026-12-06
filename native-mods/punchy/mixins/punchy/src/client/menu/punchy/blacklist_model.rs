//! Port of `punchy.client.menu.punchy.BlacklistModel`: the Item
//! Blacklist page's model over the config's blacklist + dual map.

use crate::config::punchy_config::PunchyConfig;

/// One blacklist row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlacklistRow {
    pub entry: String,
    pub dual_handed: bool,
}

/// The page's rows, in config order.
pub fn rows(config: &PunchyConfig) -> Vec<BlacklistRow> {
    config
        .item_blacklist
        .iter()
        .map(|entry| BlacklistRow {
            entry: entry.clone(),
            dual_handed: config
                .blacklist_apply_dual_handed
                .get(entry)
                .copied()
                .unwrap_or(false),
        })
        .collect()
}

/// Add an entry (no duplicates, as in Java).
pub fn add(config: &mut PunchyConfig, entry: &str) {
    let entry = entry.trim().to_string();
    if !entry.is_empty() && !config.item_blacklist.contains(&entry) {
        config.item_blacklist.push(entry);
    }
}

/// Remove an entry and its dual flag.
pub fn remove(config: &mut PunchyConfig, entry: &str) {
    config.item_blacklist.retain(|e| e != entry);
    config.blacklist_apply_dual_handed.remove(entry);
}

/// Toggle an entry's dual-handed flag.
pub fn toggle_dual(config: &mut PunchyConfig, entry: &str) {
    let current = config
        .blacklist_apply_dual_handed
        .get(entry)
        .copied()
        .unwrap_or(false);
    if current {
        config.blacklist_apply_dual_handed.remove(entry);
    } else {
        config
            .blacklist_apply_dual_handed
            .insert(entry.to_string(), true);
    }
}
