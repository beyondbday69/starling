// native_screen_char_typed_pre (a hook point).
fn modmenu_char(
    game: &crate::game::Game<'_>,
    screen: &crate::mod_api::NativeScreenView<'_>,
    c: char,
    canceled: &mut bool,
) {
    if crate::game::modmenu::char_typed(game, screen.id, c) {
        *canceled = true;
    }
}
