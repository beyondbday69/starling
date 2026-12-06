//! Port of `punchy.client.state.CrossbowTime`: the crossbow charge-time
//! fit. Vanilla charges a crossbow in 25 ticks; a faster crossbow
//! (quick-charge) must play its draw clip proportionally faster, capped
//! at Java's `MOST_FASTER` multiplier.

/// Vanilla crossbow charge time, in ticks.
pub const VANILLA_TICKS: f32 = 25.0;
/// The fastest the draw clip may be sped up.
pub const MOST_FASTER: f32 = 5.0;

/// The handler speed multiplier that makes a draw clip of vanilla length
/// finish in `charge_ticks` ticks, given the `ANIMATION_SPEED` setting:
/// `min(MOST_FASTER, VANILLA / charge) / max(0.01, speed)`. Outside the
/// (0, VANILLA) charge range the fit does not apply and Java's plain
/// clip speed multiplier stands (returned here as the `inv_speed` term
/// only, i.e. a fit factor of 1).
pub fn speed_multiplier(charge_ticks: f32, animation_speed: f32) -> f32 {
    let inv_speed = 1.0 / animation_speed.max(0.01);
    if charge_ticks > 0.0 && charge_ticks < VANILLA_TICKS {
        (VANILLA_TICKS / charge_ticks).min(MOST_FASTER) * inv_speed
    } else {
        inv_speed
    }
}

/// True when the fit applies to this charge time at all.
pub fn fit_applies(charge_ticks: f32) -> bool {
    charge_ticks > 0.0 && charge_ticks < VANILLA_TICKS
}
