//! Port of `punchy.client.menu.core.ui.ModTargets`: the compat
//! page's per-mod targets (the API mod rows' data).

//! One compat target: a mod id and whether Punchy integrates with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModTarget {
    pub mod_id: String,
    pub enabled: bool,
}

/// The known targets and their config fields.
pub fn known_targets() -> Vec<(&'static str, &'static str)> {
    vec![
        ("spatial_gui", "spatialGuiCompat"),
        ("bettercombat", "bettercombatCompat"),
        ("swordblocking", "swordBlockingCompat"),
        ("interactive_stuff", "interactiveStuffCompat"),
    ]
}
