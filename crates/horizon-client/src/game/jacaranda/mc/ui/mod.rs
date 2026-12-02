//! `dev.jacaranda.mc.ui`: the screen's engine half. `gfx` paints the portable
//! page over the game's HUD batch, `platform` answers what it asks the game
//! (the item registry, names, the clipboard, the config folder), `preview_state`
//! draws the turning item in the pane, and `screen` runs the app: its frame,
//! its input and which screen it returns to.

pub(in crate::game) mod game;
pub(in crate::game) mod gfx;
pub(in crate::game) mod platform;
pub(in crate::game) mod preview_state;
pub(in crate::game) mod screen;

#[cfg(test)]
mod tests;
