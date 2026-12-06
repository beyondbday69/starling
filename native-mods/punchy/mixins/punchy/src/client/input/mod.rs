//! Port of the Java package `punchy.client.input`: the keybind
//! catalogues. The host's per-mod keybind model declares keys
//! statically in the `NativeMod` entry (list.rs), so these modules
//! port the catalogues and the resolution logic; registration of
//! dynamic keys is the documented boundary in each file.

pub mod animation_keybinds;
pub mod punchy_keybinds;
