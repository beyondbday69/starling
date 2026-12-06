//! Port of `punchy.client.menu.mc.PagesWiring`: wiring the
//! pages to their backends — the tab order the shell shows.

//! The shell's tab order.
pub const TAB_ORDER: [&str; 8] = [
    "general",
    "movement",
    "effects",
    "world",
    "compat",
    "blacklist",
    "mix",
    "profiles",
];
