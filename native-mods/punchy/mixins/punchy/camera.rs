// native_hooks::Game::native_camera_shake (a hook point): adds the Punchy
// camera bone's shake and offset for the frame.
fn punchy_camera_shake(
    game: &crate::game::Game<'_>,
    partial: f32,
    shake: &mut crate::game::native_hooks::NativeShake,
) {
    game.punchy_shake(partial, shake);
}
