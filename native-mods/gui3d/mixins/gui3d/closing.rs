// The inventory screen is closing: drop the panel anchor.
fn gui3d_closing(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::ScreenView<'_>,
) {
    game.gui3d_closing(screen);
}
