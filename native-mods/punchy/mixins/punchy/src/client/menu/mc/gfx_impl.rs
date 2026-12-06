//! Port of `punchy.client.menu.mc.GfxImpl`: the `Gfx` over the
//! client's HUD batch. The batch type is the host's, so the port
//! keeps the adapter's *contract* here (the glue constructs it over
//! the real batch in `mixins/punchy/hud.rs`): fills and text are
//! forwarded 1:1, textures are drawn as the batch's image quads, and
//! text width uses the host font's 6px-per-glyph average the HUD
/// batch itself uses for its monospace debug text.

/// The HUD batch's average glyph width (pixels).
pub const GLYPH_WIDTH: i32 = 6;

/// Measure a string the way the HUD batch's text does.
pub fn measure(text: &str) -> i32 {
    text.chars().count() as i32 * GLYPH_WIDTH
}
