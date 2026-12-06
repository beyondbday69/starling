//! Port of `punchy.client.menu.core.Glyphs`: the menu's glyph
//! textures by name (the tab/glyph art shipped in the assets).

//! Glyph texture lookup by short name.
pub fn texture_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "search" => "punchy:textures/gui/menu/glyphs/search.png",
        "close" => "punchy:textures/gui/menu/glyphs/close.png",
        "refresh" => "punchy:textures/gui/menu/glyphs/refresh.png",
        "logo" => "punchy:textures/gui/menu/punchy_logo.png",
        "logo_shine" => "punchy:textures/gui/menu/punchy_logo_shine.png",
        _ => return None,
    })
}
