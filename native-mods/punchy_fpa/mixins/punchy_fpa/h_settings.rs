fn punchy_fpa_settings(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    use crate::game::punchy_fpa::{self, MOD_ID};
    let _ = game;
    if mod_id != MOD_ID {
        return;
    }
    punchy_fpa::with_runtime(|rt| {
        buttons.extend(rt.config.settings_buttons());
    });
}
