// native_screen_key_pressed_pre (a hook point).
fn modmenu_key(
    game: &crate::game::Game<'_>,
    screen: &crate::mod_api::NativeScreenView<'_>,
    key: &str,
    canceled: &mut bool,
) {
    if crate::game::modmenu::key_pressed(game, screen.id, [screen.rect[2], screen.rect[3]], key) {
        *canceled = true;
    }
}
