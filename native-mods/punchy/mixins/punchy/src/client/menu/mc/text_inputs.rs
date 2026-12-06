//! Port of `punchy.client.menu.mc.TextInputs`: the menu's text
//! inputs (search + name prompt) and their shared editing rules.

use crate::client::menu::core::ui::text_field::TextField;

/// Apply a typed character to a field.
pub fn type_char(field: &mut TextField, c: char) {
    if !c.is_control() {
        field.insert(c);
    }
}

/// Apply a key name to a field (backspace/escape handling).
pub fn key(field: &mut TextField, name: &str) -> bool {
    match name {
        "backspace" => {
            field.backspace();
            true
        }
        _ => false,
    }
}
