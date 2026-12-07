// A press over the inventory: the panel owns clicks while it is up.
fn gui3d_mouse_pre(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::ScreenView<'_>,
    button: i32,
    modifiers: u32,
    canceled: &mut bool,
) {
    game.gui3d_mouse_pre(screen, button, modifiers, canceled);
}
