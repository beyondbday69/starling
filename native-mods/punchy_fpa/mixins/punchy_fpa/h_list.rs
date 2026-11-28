fn punchy_fpa_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::punchy_fpa::{MOD_ID, MOD_NAME, MOD_VERSION};
    mods.push(crate::game::native_hooks::NativeMod {
        id: MOD_ID.to_string(),
        title: format!("{MOD_NAME} {MOD_VERSION}"),
        description: "First-person character, item, camera, and action animations.".to_string(),
        keys: Vec::new(),
    });
}
