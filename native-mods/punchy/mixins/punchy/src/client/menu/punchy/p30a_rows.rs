//! Port of `punchy.client.menu.punchy.P30aRows`: the extra rows
//! the menu adds beyond the settings table — the compat page's
//! built-in-mod-support row and the General page's added rows are
/// already in the settings table in the port (Java adds them in
/// `forTab`); this module names the additions for the pages.

/// Row ids added beyond the base table, by tab.
pub fn added_rows(tab: &str) -> &'static [&'static str] {
    match tab {
        "general" => &[
            "general.inspect_volume",
            "general.empty_hand_vanilla",
            "general.show_both_hands",
        ],
        "compat" => &[
            "compat.better_combat",
            "compat.sword_blocking",
            "compat.interactive_stuff",
            "compat.builtin_mod_support",
        ],
        _ => &[],
    }
}
