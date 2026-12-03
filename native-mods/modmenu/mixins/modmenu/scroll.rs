// native_screen_mouse_scrolled_pre (a hook point).
fn modmenu_scroll(
    game: &crate::game::Game<'_>,
    screen: &crate::mod_api::NativeScreenView<'_>,
    scroll: [f64; 2],
    canceled: &mut bool,
) {
    if crate::game::modmenu::scrolled(game, screen.id, [screen.rect[2], screen.rect[3]], scroll[1])
    {
        *canceled = true;
    }
}
