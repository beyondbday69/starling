fn punchy_fpa_camera(
    game: &crate::game::Game<'_>,
    partial: f32,
    position: &mut [f64; 3],
    yaw: &mut f32,
    pitch: &mut f32,
) {
    use crate::game::punchy_fpa::{self, MOD_ID};
    if !game.native_on(MOD_ID) {
        return;
    }
    punchy_fpa::with_runtime(|rt| {
        rt.update_frame(partial);
        if rt.last_snapshot.first_person && rt.config.enable_camera_animations {
            rt.camera.apply_to_camera(position, yaw, pitch);
        }
    });
}
