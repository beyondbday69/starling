// native_hooks::Game::native_key (a hook point): tracks Punchy's inspect
// key (Java's default binding, GLFW_KEY_I) for the snapshot's inspect edge.
fn punchy_on_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    game.punchy_key(key, pressed);
}
