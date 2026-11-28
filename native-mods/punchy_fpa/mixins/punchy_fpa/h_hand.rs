#[allow(clippy::too_many_arguments)]
fn punchy_fpa_hand(
    game: &crate::game::Game<'_>,
    hand: horizon_client::first_person::Hand,
    stack: Option<&horizon_client::items::ItemStack>,
    partial: f32,
    swing: f32,
    x: &mut f32,
    y: &mut f32,
    z: &mut f32,
    pitch: &mut f32,
    yaw: &mut f32,
    roll: &mut f32,
) {
    use crate::game::punchy_fpa::{self, MOD_ID};
    if !game.native_on(MOD_ID) {
        return;
    }
    let _ = swing;
    let hand_idx = match hand {
        horizon_client::first_person::Hand::Main => 0u8,
        horizon_client::first_person::Hand::Off => 1u8,
    };
    let stack_id = stack.map(|s| &*s.item).unwrap_or("");
    punchy_fpa::with_runtime(|rt| {
        let out = rt.compute_hand_pose(hand_idx, stack_id, partial);
        if !out.visible {
            *y -= 48.0;
            return;
        }
        *x += out.x;
        *y += out.y;
        *z += out.z;
        *pitch += out.pitch_deg;
        *yaw += out.yaw_deg;
        *roll += out.roll_deg;
    });
}
