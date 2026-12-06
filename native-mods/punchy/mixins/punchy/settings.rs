// native_hooks::Game::native_settings (a hook point): populates Options > Mods > Punchy buttons.
fn punchy_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == crate::game::punchy::ID {
        buttons.extend(game.punchy_settings());
    }
}
