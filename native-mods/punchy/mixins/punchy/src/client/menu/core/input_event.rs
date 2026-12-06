//! Port of `punchy.client.menu.core.InputEvent`: one input event
//! delivered to the menu.

//! A menu input event.
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    Click { x: i32, y: i32, button: u8 },
    Drag { x: i32, y: i32 },
    Release { x: i32, y: i32 },
    Scroll { x: i32, y: i32, amount: f32 },
    Key { name: String, pressed: bool },
    Char(char),
}
