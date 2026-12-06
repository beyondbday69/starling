// Punchy's row in Options > Mods. The first time the list is built, the bundled
// animation files are loaded through the ported loaders and their counts logged,
// so a broken bundle shows up in the log instead of silently doing nothing.
fn punchy_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::punchy::{DESCRIPTION, ID, NAME, VERSION};
    crate::game::punchy_glue::punchy_load_builtin_once();
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.to_string(),
        title: format!("{NAME} {VERSION}"),
        description: DESCRIPTION.to_string(),
        // Stage 5: the mod's two keybinds, rebindable in Options >
        // Mods like the sibling mods' (the host stores the player's
        // choice; the key hook reads it through `native_mod_key`).
        // Names/labels are Java's `key.punchy.inspect` /
        // `key.punchy.open_config`; defaults are Java's GLFW_KEY_I
        // and GLFW_KEY_F8.
        keys: vec![
            [
                "inspect".to_string(),
                "Inspect".to_string(),
                "key.keyboard.i".to_string(),
            ],
            [
                "open_menu".to_string(),
                "Open Punchy Menu".to_string(),
                "key.keyboard.f8".to_string(),
            ],
        ],
    });
}

