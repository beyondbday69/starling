// native_hooks::Game::native_hud (a hook point): draws Punchy's menu
// overlay while it is open (the full menu's HUD surface; the settings
// rows in Options > Mods are the fallback entry point).
fn punchy_hud(game: &mut crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch) {
    game.punchy_menu_draw(batch);
}
