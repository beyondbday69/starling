// The inventory has drawn itself (Render.Post): warp its panel.
fn gui3d_render_fg(
    game: &crate::game::Game<'_>,
    draw: &mut crate::hud::HudBatch,
    screen: &crate::game::native_hooks::ScreenView<'_>,
) {
    game.gui3d_render_post(draw, screen);
}
