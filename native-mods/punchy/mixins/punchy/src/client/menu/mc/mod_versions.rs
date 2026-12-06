//! Port of `punchy.client.menu.mc.ModVersions`: versions of the
//! mods the compat page lists.

//! A mod's version line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModVersion {
    pub mod_id: String,
    pub version: String,
}

/// Punchy's own version line.
pub fn punchy() -> ModVersion {
    ModVersion {
        mod_id: crate::ID.to_string(),
        version: crate::VERSION.to_string(),
    }
}
