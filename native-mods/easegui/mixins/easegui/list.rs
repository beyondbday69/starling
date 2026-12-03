// native_hooks::Game::native_mods (a hook point): EaseGUI's row in Options > Mods.
fn easegui_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: "easegui".into(),
        title: format!("EaseGUI {}", "0.1.0"),
        description: "Animates menus: buttons and sliders slide, scale and fade in.".into(),
        keys: Vec::new(),
    });
}
