// Punchy's row in Options > Mods. The first time the list is built, the bundled
// animation files are loaded through the ported loaders and their counts logged,
// so a broken bundle shows up in the log instead of silently doing nothing.
fn punchy_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::punchy::{DESCRIPTION, ID, NAME, VERSION};
    punchy_load_builtin_once();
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

/// Loads `player.animation.json` and `player_3_p.animation.json` (the bundle's
/// `data/` folder, staged as `native-data/punchy/`) through the ported loaders,
/// once per process, and logs the clip/bone/keyframe counts of each file.
fn punchy_load_builtin_once() {
    use crate::game::punchy::BuiltinAnimations;
    static LOADED: std::sync::OnceLock<Option<BuiltinAnimations>> = std::sync::OnceLock::new();
    LOADED.get_or_init(|| {
        let first = crate::native_data!("punchy", "player.animation.json");
        let third = crate::native_data!("punchy", "player_3_p.animation.json");
        let Ok(first) = std::str::from_utf8(first) else {
            log::warn!("[Punchy] bundled player.animation.json is not UTF-8");
            return None;
        };
        let Ok(third) = std::str::from_utf8(third) else {
            log::warn!("[Punchy] bundled player_3_p.animation.json is not UTF-8");
            return None;
        };
        let builtin = crate::game::punchy::parse_builtin(first, third);
        for (file, counts) in [
            ("player.animation.json", builtin.first_person_counts),
            ("player_3_p.animation.json", builtin.third_person_counts),
        ] {
            log::info!(
                "[Punchy] loaded {file}: {} clips, {} bone tracks, {} keyframes",
                counts.clips,
                counts.bone_tracks,
                counts.keyframes
            );
        }
        Some(builtin)
    });
}
