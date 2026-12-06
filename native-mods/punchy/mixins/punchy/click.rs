// native_hooks::Game::native_settings_click (a hook point): handles clicks in Options > Mods > Punchy.
fn punchy_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    if mod_id == crate::game::punchy::ID {
        game.punchy_settings_click(button);
    }
}
