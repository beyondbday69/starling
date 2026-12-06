//! Port of `punchy.client.menu.core.Theme`: the menu's theme —
//! palette plus the reduce-motion / menu-size preferences Java's
//! General page exposes.

use crate::client::gui::bedrock_ui_style::PALETTE;

/// The menu theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub panel: u32,
    pub panel_light: u32,
    pub border: u32,
    pub text: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub danger: u32,
    /// Menu scale choice (`smaller` / `auto` / `larger`).
    pub size: MenuSize,
    /// Reduce-motion choice (`auto` / `on` / `off`).
    pub reduce_motion: ReduceMotion,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuSize {
    Smaller,
    #[default]
    Auto,
    Larger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReduceMotion {
    #[default]
    Auto,
    On,
    Off,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            panel: PALETTE.panel,
            panel_light: PALETTE.panel_light,
            border: PALETTE.border,
            text: PALETTE.text,
            text_dim: PALETTE.text_dim,
            accent: PALETTE.accent,
            danger: PALETTE.danger,
            size: MenuSize::default(),
            reduce_motion: ReduceMotion::default(),
        }
    }
}

impl Theme {
    /// Whether animations should be reduced (Auto follows the OS
    /// setting, which the host does not expose; it reads as off).
    pub fn motion_reduced(&self) -> bool {
        self.reduce_motion == ReduceMotion::On
    }

    /// The UI scale factor for the size choice.
    pub fn scale(&self) -> f32 {
        match self.size {
            MenuSize::Smaller => 0.85,
            MenuSize::Auto => 1.0,
            MenuSize::Larger => 1.15,
        }
    }
}
