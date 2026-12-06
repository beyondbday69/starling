//! Port of `punchy.client.menu.mc.InputMap`: mapping host input
//! to menu input events (key names are the host's, normalised the
//! same way the Stage 3 key glue normalises them).

use crate::client::menu::core::input_event::InputEvent;

/// A host key event → a menu event.
pub fn key_event(name: &str, pressed: bool) -> InputEvent {
    InputEvent::Key {
        name: name.to_string(),
        pressed,
    }
}

/// A host click → a menu event.
pub fn click_event(x: i32, y: i32, button: u8) -> InputEvent {
    InputEvent::Click { x, y, button }
}
