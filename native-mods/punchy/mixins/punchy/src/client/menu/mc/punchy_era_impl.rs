//! Port of `punchy.client.menu.mc.PunchyEraImpl`: the era
//! marker's host implementation (the value the menu reports).

//! The era this build reports.
pub fn era() -> &'static str {
    crate::client::menu::punchy::punchy_era::ERA
}
