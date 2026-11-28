fn punchy_fpa_frame(game: &mut crate::game::Game<'_>) {
    use crate::game::punchy_fpa;
    let _ = game;
    let partial = 1.0f32;
    punchy_fpa::with_runtime(|rt| {
        rt.update_frame(partial);
    });
}
