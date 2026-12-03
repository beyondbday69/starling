// native_screen_render_post (a hook point): the Mods button, or the open menu.
fn modmenu_render(
    game: &crate::game::Game<'_>,
    batch: &mut crate::hud::HudBatch,
    screen: &crate::mod_api::NativeScreenView<'_>,
) {
    crate::game::modmenu::render_post(
        game,
        batch,
        screen.id,
        [screen.rect[2], screen.rect[3]],
        screen.mouse,
    );
}
