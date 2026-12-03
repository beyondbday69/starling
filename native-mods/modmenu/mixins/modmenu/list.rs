// native_hooks::Game::native_mods (a hook point): Mod Menu's row in Options > Mods.
fn modmenu_listed(mods: &mut Vec<crate::mod_api::NativeMod>) {
    crate::game::modmenu::listed(mods);
}
