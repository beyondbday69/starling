fn punchy_fpa_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use crate::game::punchy_fpa::{self, MOD_ID};
    if !game.native_on(MOD_ID) || !game.native_playing() {
        return;
    }
    punchy_fpa::with_runtime(|rt| {
        rt.on_key(key, pressed);
    });
}
