//! Port of `punchy.client.config.PunchyModMenu`: the ModMenu entry
//! point descriptor. In Horizon the equivalent entry is the mod's row
//! in Options > Mods (the bundle's `list.rs` registration), and the
//! menu opens through the settings hook glue — this module carries
//! the descriptor data both use.

//! The menu's entry descriptor.
pub struct ModMenuEntry {
    /// The mod id the entry belongs to.
    pub mod_id: &'static str,
    /// The lang key of the entry's label (`key.punchy.open_config` is
    /// the keybind's; the menu title uses the mod name key path).
    pub title_key: &'static str,
}

pub const ENTRY: ModMenuEntry = ModMenuEntry {
    mod_id: crate::ID,
    title_key: "punchy.menu.title",
};
