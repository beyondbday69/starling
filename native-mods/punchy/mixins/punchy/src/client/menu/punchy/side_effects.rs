//! Port of `punchy.client.menu.punchy.SideEffects`: what changing
//! a setting must trigger beyond the value itself (Java recomputes
//! derived state on specific fields).

//! The side effects of changing `field`.
pub fn effects_for(field: &str) -> &'static [&'static str] {
    match field {
        "animationSpeed" => &["rescale_playback"],
        "enableTuning" => &["reload_tuning"],
        "enableMod" => &["restart_engine"],
        "itemBlacklist" => &["recheck_hands"],
        _ => &[],
    }
}
