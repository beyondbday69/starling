//! Port of `punchy.client.gui.BedrockUiStyle`: the menu's colour
//! palette (Bedrock-style dark panels), shared by the menu core's
//! theme. Values are ARGB.

//! The palette's named colours.
pub struct Palette {
    pub panel: u32,
    pub panel_light: u32,
    pub border: u32,
    pub text: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub accent_dim: u32,
    pub danger: u32,
}

/// Java's menu palette.
pub const PALETTE: Palette = Palette {
    panel: 0xE61B1E24,
    panel_light: 0xFF2A2D36,
    border: 0xFF3E424E,
    text: 0xFFF2F2F2,
    text_dim: 0xFFB9BDC7,
    accent: 0xFFFFC44D,
    accent_dim: 0xFF8A6D2F,
    danger: 0xFFE5534B,
};
