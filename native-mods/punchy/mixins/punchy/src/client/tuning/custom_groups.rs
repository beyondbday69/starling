//! Port of `punchy.client.tuning.CustomGroups`: user-defined item
//! groups for tuning entries, over the tuning data's definitions.

use crate::config::punchy_tuning_config::TuningData;

/// All group names the data defines, sorted.
pub fn group_names(data: &TuningData) -> Vec<String> {
    let mut names: Vec<String> = data
        .custom_groups
        .as_ref()
        .map(|gs| gs.iter().filter_map(|g| g.name.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    names.sort();
    names
}

/// Whether `item_id` belongs to the named group.
pub fn contains(data: &TuningData, group: &str, item_id: &str) -> bool {
    data.group_items(group)
        .is_some_and(|items| items.iter().any(|i| i == item_id))
}

/// Expand a tuning item list, replacing group names with their items
/// (Java's group expansion when matching entries).
pub fn expand(data: &TuningData, items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        match data.group_items(item) {
            Some(members) => out.extend(members.iter().cloned()),
            None => out.push(item.clone()),
        }
    }
    out
}
