// The inventory screen is about to draw: capture the panel anchor.
fn gui3d_render_pre(
    game: &crate::game::Game<'_>,
    draw: &mut crate::hud::HudBatch,
    screen: &crate::game::native_hooks::ScreenView<'_>,
    canceled: &mut bool,
) {
    game.gui3d_render_pre(draw, screen, canceled);
}
