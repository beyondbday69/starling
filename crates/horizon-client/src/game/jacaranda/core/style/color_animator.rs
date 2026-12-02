//! Shared tint animation for outlines, glows, halos and their previews.

use std::f32::consts::TAU;

use super::super::color::{Argb, Gradient};
use super::{ColorAnimation, GradientAxis};

pub const SHIMMER_HALF: f32 = 0.14;

pub fn at(
    gradient: &Gradient,
    axis: GradientAxis,
    across: bool,
    animation: ColorAnimation,
    speed: f32,
    [x, y]: [f32; 2],
    time: f32,
) -> Argb {
    let t = if across { axis.at(x, y) } else { 0.0 };
    let sweep = GradientAxis::Diagonal.at(x, y);
    apply(gradient, animation, speed, t, sweep, time)
}

pub fn apply(
    gradient: &Gradient,
    animation: ColorAnimation,
    speed: f32,
    t: f32,
    sweep: f32,
    time: f32,
) -> Argb {
    let phase = time * speed;
    match animation {
        ColorAnimation::None => gradient.sample(t),
        ColorAnimation::Scroll if gradient.is_solid() => gradient.sample(0.0),
        ColorAnimation::Scroll => gradient.sample_looped(t - phase * 0.35),
        ColorAnimation::Pulse => {
            let k = 0.5 + 0.5 * sin(phase * TAU * 0.6);
            gradient.sample(t).lighten(0.38 * k)
        }
        ColorAnimation::Breathe => {
            let k = 0.5 + 0.5 * sin(phase * TAU * 0.5);
            gradient.sample(t).mul_alpha(0.45 + 0.55 * k)
        }
        ColorAnimation::Shimmer => shimmer(gradient.sample(t), sweep, shimmer_center(speed, time)),
        ColorAnimation::Rainbow => {
            let color = gradient.sample(t);
            let [_, s, v] = color.to_hsv();
            Argb::from_hsv(
                t * 0.35 + phase * 0.12,
                s.max(0.55),
                v.max(0.9),
                i32::from(color.a()),
            )
        }
    }
}

pub fn shimmer_center(speed: f32, time: f32) -> f32 {
    let s = time * speed / 2.6;
    (s - s.floor()) * 1.8 - 0.4
}

pub fn shimmer(color: Argb, sweep: f32, center: f32) -> Argb {
    let distance = (sweep - center).abs();
    if distance >= SHIMMER_HALF {
        return color;
    }
    let k = 1.0 - distance / SHIMMER_HALF;
    color.lighten(0.75 * k * k)
}

pub fn pulse(amount: f32, pulse_speed: f32, time: f32) -> f32 {
    if amount <= 0.0 {
        1.0
    } else {
        1.0 - amount * 0.5 + amount * 0.5 * sin(time * pulse_speed * TAU * 0.5)
    }
}

fn sin(angle: f32) -> f32 {
    f64::from(angle).sin() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shimmer_moves_across_the_item_and_preserves_alpha() {
        let gradient = Gradient::solid(Argb(0x8040_4040));
        let paint = |time| {
            at(
                &gradient,
                GradientAxis::Vertical,
                false,
                ColorAnimation::Shimmer,
                1.0,
                [0.5, 0.5],
                time,
            )
        };
        assert_eq!(paint(0.0), Argb(0x8040_4040));
        assert_eq!(paint(1.3), Argb(0x80cf_cfcf));
    }

    #[test]
    fn breathe_changes_opacity_while_pulse_changes_color() {
        let gradient = Gradient::solid(Argb(0x8040_4040));
        let paint = |a| apply(&gradient, a, 1.0, 0.0, 0.0, 0.0);
        assert_eq!(paint(ColorAnimation::Breathe), Argb(0x5d40_4040));
        assert_eq!(paint(ColorAnimation::Pulse), Argb(0x8064_6464));
        assert!((pulse(0.8, 1.0, 1.5) - 0.2).abs() < 1e-6);
    }
}
