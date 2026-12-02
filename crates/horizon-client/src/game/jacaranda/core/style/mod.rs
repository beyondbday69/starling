//! Looks, temporal color effects, glyph atlases and swing-trail presets.

mod choices;
pub mod color_animator;
pub mod font_sheet;
mod glyph_alphabet;
pub mod looks;
mod settings;
mod trail_preset;

pub use choices::*;
pub use glyph_alphabet::GlyphAlphabet;
pub use settings::*;
pub use trail_preset::TrailPreset;
