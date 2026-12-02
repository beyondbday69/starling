//! Visual presets and Jacaranda's JSON config.

mod io;
mod preset;
mod settings;

pub use io::ConfigIo;
pub use preset::{PresetLayer, PresetParts, PresetScope};
pub use settings::{
    AutoSettings, Contexts, FamilyOverride, JacarandaConfig, Lights, Performance, Trails, TrimGlow,
};
