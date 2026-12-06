// native_hooks::Game::native_command (a hook point): handles the
// `/punchy` debug command (current clip/state dump).
fn punchy_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    game.punchy_command(command, ran);
}
