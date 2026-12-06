// native_hooks::Game::native_tick (a hook point): builds the Punchy
// engine's state snapshot from the game and ticks the engine.
fn punchy_tick(game: &mut crate::game::Game<'_>) {
    game.punchy_tick();
}
