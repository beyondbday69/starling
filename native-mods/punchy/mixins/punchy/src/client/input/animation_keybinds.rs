//! Port of `punchy.client.input.AnimationKeybinds` (36 lines): the
//! inspect key. Java registers a `KeyMapping` (`key.punchy.inspect`,
//! KEYSYM, GLFW 73 = I, in the Punchy category) once, and on each
//! client tick-end, with no screen open, drains its click queue into
//! `InspectActionTracker.record()`.
//!
//! Horizon: the host declares this key statically — list.rs declares
//! `inspect` = `key.punchy.inspect`, default `key.keyboard.i` — and
//! the glue's key hook sets the snapshot's inspect edge (runtime.rs).
//! This module is the catalogue entry plus the resolution rule
//! (a press counts only with no screen open, in world).

use crate::client::input::punchy_keybinds::KeyDef;

/// The inspect key definition (Java's `KeyMapping` arguments).
pub const INSPECT_KEY: KeyDef = KeyDef {
    id: "key.punchy.inspect",
    glfw_code: 73, // GLFW_KEY_I
    host_key: "key.keyboard.i",
    category: "punchy:tuning",
};

/// Whether the registration has happened (Java's `registered` flag);
/// in Horizon registration is the list.rs declaration, so this is the
/// catalogue's own record that `register` was called.
pub fn register() -> KeyDef {
    INSPECT_KEY
}

/// Java's tick-end rule: an inspect press is recorded only when no
/// screen is open and the player is in world. Returns true when the
/// press should record an inspect (the glue then sets the snapshot's
/// inspect edge / the inspect action tracker).
pub fn press_records(screen_open: bool, in_world: bool) -> bool {
    !screen_open && in_world
}
