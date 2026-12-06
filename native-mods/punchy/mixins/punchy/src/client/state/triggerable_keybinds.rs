//! Port of `punchy.client.state.TriggerableKeybinds`: the triggerable
//! key definitions — named keys a player can bind to play a clip on
//! press. The built-in definition is the inspect key; Stage 5 added
//! the tuning data's triggerable entries as definitions too (see
//! `find_triggerable_in`). The host glue turns a bound key's press
//! into the snapshot's triggerable event carrying the definition's
//! name.

/// One triggerable key definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerableKey {
    /// The definition's name; also the clip/type name it plays.
    pub name: String,
    /// Whether the clip holds while the key is held (sustained) or
    /// plays once per press.
    pub sustained: bool,
}

/// The built-in triggerable definitions.
pub fn builtin_triggerables() -> Vec<TriggerableKey> {
    vec![TriggerableKey {
        name: "inspect".to_string(),
        sustained: false,
    }]
}

/// Look up a definition by (normalized) name.
pub fn find_triggerable(name: &str) -> Option<TriggerableKey> {
    find_triggerable_in(name, None)
}

/// Look up a definition by (normalized) name, built-ins first, then
/// the tuning data's triggerable entries (Stage 5: entries authored
/// with `trigger_on_input` are key definitions too — their key/id
/// names the definition, their animation names the clip, which the
/// definition's name carries through the resolver chain).
pub fn find_triggerable_in(
    name: &str,
    tuning: Option<&crate::config::punchy_tuning_config::TuningData>,
) -> Option<TriggerableKey> {
    let key = crate::client::animation::punchy_animation_manager::normalize_type_key(name);
    let norm = crate::client::animation::punchy_animation_manager::normalize_type_key;
    if let Some(def) = builtin_triggerables()
        .into_iter()
        .find(|def| norm(&def.name) == key)
    {
        return Some(def);
    }
    let tuning = tuning?;
    tuning.triggerable_entries().into_iter().find_map(|entry| {
        let def_name = entry
            .key
            .clone()
            .or_else(|| entry.id.clone())
            .or_else(|| entry.name.clone())?;
        if norm(&def_name) != key {
            return None;
        }
        Some(TriggerableKey {
            name: entry
                .animation
                .clone()
                .or_else(|| entry.name.clone())
                .unwrap_or(def_name),
            sustained: entry.keep_looping.as_deref() == Some("true"),
        })
    })
}
