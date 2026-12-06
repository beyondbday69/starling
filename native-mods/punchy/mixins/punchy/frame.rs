// native_hooks::Game::native_frame (a hook point): advances the Punchy
// engine's animation handlers each frame.
fn punchy_frame(game: &mut crate::game::Game<'_>, elapsed: std::time::Duration) {
    game.punchy_frame(elapsed);
}
