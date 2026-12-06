//! Port of `punchy.client.state.TriggerableKeybinds`: the triggerable
//! key definitions — named keys a player can bind to play a clip on
//! press. The built-in definition is the inspect key; user-defined
//! triggerables arrive with the Stage 5 config/tuning surface. The
//! host glue turns a bound key's press into the snapshot's
//! triggerable event carrying the definition's name.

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
    let key = crate::client::animation::punchy_animation_manager::normalize_type_key(name);
    builtin_triggerables().into_iter().find(|def| {
        crate::client::animation::punchy_animation_manager::normalize_type_key(&def.name) == key
    })
}
