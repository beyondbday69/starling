//! Port of `punchy.client.menu.api.Glyph`: the small icon glyphs the
//! menu draws beside rows and tabs (texture names under
//! `textures/gui/menu/`).

//! A glyph reference: its texture path inside the mod's assets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub texture: &'static str,
}

impl Glyph {
    pub const SEARCH: Glyph = Glyph {
        texture: "punchy:textures/gui/menu/glyphs/search.png",
    };
    pub const CLOSE: Glyph = Glyph {
        texture: "punchy:textures/gui/menu/glyphs/close.png",
    };
    pub const REFRESH: Glyph = Glyph {
        texture: "punchy:textures/gui/menu/glyphs/refresh.png",
    };
    pub const LOGO: Glyph = Glyph {
        texture: "punchy:textures/gui/menu/punchy_logo.png",
    };
}
