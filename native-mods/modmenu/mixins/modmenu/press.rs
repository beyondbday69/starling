// native_screen_mouse_button_pressed_pre (a hook point).
fn modmenu_press(
    game: &crate::game::Game<'_>,
    screen: &crate::mod_api::NativeScreenView<'_>,
    button: i32,
    canceled: &mut bool,
) {
    if crate::game::modmenu::mouse_pressed(
        game,
        screen.id,
        [screen.rect[2], screen.rect[3]],
        screen.mouse,
        button,
    ) {
        *canceled = true;
    }
}
