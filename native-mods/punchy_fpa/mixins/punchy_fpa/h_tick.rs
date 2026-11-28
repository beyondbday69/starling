fn punchy_fpa_tick(game: &mut crate::game::Game<'_>) {
    use crate::game::punchy_fpa::{self, MOD_ID, state::PlayerSnapshot};
    let enabled = game.native_on(MOD_ID);
    let mut snap = PlayerSnapshot {
        first_person: game.camera_type.is_first_person(),
        paused: !game.native_playing(),
        mining_active: game.mining.is_some(),
        camera_yaw: game.yaw,
        camera_pitch: game.pitch,
        ..PlayerSnapshot::default()
    };
    if let Some(p) = game.player.as_ref() {
        snap.sleeping = p.sleeping;
        snap.fall_flying = p.fall_flying;
        snap.swimming = p.swimming;
    }

    punchy_fpa::with_runtime(|rt| {
        rt.config.enable_mod = enabled;
        if let Some(spd) = game
            .native_setting(MOD_ID, "animation_speed")
            .and_then(|s| s.parse::<f32>().ok())
        {
            rt.config.animation_speed = spd.clamp(0.5, 7.0);
        }
        if let Some(cam) = game
            .native_setting(MOD_ID, "enable_camera_animations")
            .and_then(|s| s.parse::<bool>().ok())
        {
            rt.config.enable_camera_animations = cam;
        }
        rt.tick(snap);
    });
}
