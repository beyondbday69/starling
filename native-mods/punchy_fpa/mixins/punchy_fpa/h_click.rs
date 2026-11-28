fn punchy_fpa_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::punchy_fpa::{self, MOD_ID};
    if mod_id != MOD_ID {
        return;
    }
    let updated = punchy_fpa::with_runtime(|rt| rt.config.click_setting(button));
    if let Some((key, val)) = updated {
        game.native_set_setting(MOD_ID, key, &val);
    }
}
