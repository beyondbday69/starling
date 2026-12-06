//! Port of `punchy.client.animation.KeyEasing`: the named easing curves a
//! keyframe's interpolation can carry after a `|` mark (`linear|easeOutBack`),
//! the curve evaluation table, and the "carry-on" interpolation helpers the
//! sampler uses when a curve overshoots.

use super::data::keyframe::Keyframe;
use super::data::math::{Quat, Vec3};
use std::cell::RefCell;

/// The mark separating an interpolation mode from its curve name.
pub const MARK: char = '|';

/// Curve names, in table order; `ease(curve, x)` indexes into this order.
pub const NAMES: [&str; 30] = [
    "easeInSine",
    "easeOutSine",
    "easeInOutSine",
    "easeInQuad",
    "easeOutQuad",
    "easeInOutQuad",
    "easeInCubic",
    "easeOutCubic",
    "easeInOutCubic",
    "easeInQuart",
    "easeOutQuart",
    "easeInOutQuart",
    "easeInQuint",
    "easeOutQuint",
    "easeInOutQuint",
    "easeInExpo",
    "easeOutExpo",
    "easeInOutExpo",
    "easeInCirc",
    "easeOutCirc",
    "easeInOutCirc",
    "easeInBack",
    "easeOutBack",
    "easeInOutBack",
    "easeInElastic",
    "easeOutElastic",
    "easeInOutElastic",
    "easeInBounce",
    "easeOutBounce",
    "easeInOutBounce",
];

const BACK: f64 = 1.70158;
const BACK_IN_OUT: f64 = 2.5949095;
const ELASTIC: f64 = std::f64::consts::PI * 2.0 / 3.0;
const ELASTIC_IN_OUT: f64 = std::f64::consts::PI * 4.0 / 9.0;

/// The sample points `carry_on` interpolates through.
pub const POINTS: [f32; 4] = [0.0, 0.33333334, 0.6666667, 1.0];
pub const POINT_COUNT: usize = POINTS.len();

thread_local! {
    static CAUGHT: RefCell<Option<Vec3>> = const { RefCell::new(None) };
}

/// The curve index for a name, tolerant of case, `_`, `-` and spaces; -1 when
/// the name is not a known curve.
pub fn named(text: &str) -> i32 {
    let key: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .collect::<String>()
        .to_lowercase();
    NAMES
        .iter()
        .position(|name| name.to_lowercase() == key)
        .map_or(-1, |i| i as i32)
}

/// The curve index for an exact table name (what follows the mark in a
/// stored interpolation), or -1.
fn by_name(name: &str) -> i32 {
    NAMES
        .iter()
        .position(|n| *n == name)
        .map_or(-1, |i| i as i32)
}

/// `mode|curveName`, the stored interpolation form.
pub fn with_curve(mode: &str, curve: usize) -> String {
    format!("{mode}|{}", NAMES[curve])
}

/// The mode part of an interpolation (before the mark), or the whole string.
pub fn mode(interpolation: Option<&str>) -> Option<&str> {
    interpolation.map(|text| match text.find(MARK) {
        Some(at) => &text[..at],
        None => text,
    })
}

/// The curve a segment `prev -> next` eases with, from `next`'s stored
/// interpolation; -1 when there is none.
pub fn curve(prev: Option<&Keyframe>, next: Option<&Keyframe>) -> i32 {
    let (Some(prev), Some(next)) = (prev, next) else {
        return -1;
    };
    if std::ptr::eq(prev, next) {
        return -1;
    }
    let Some(interpolation) = next.interpolation.as_deref() else {
        return -1;
    };
    match interpolation.find(MARK) {
        Some(at) => by_name(&interpolation[at + 1..]),
        None => -1,
    }
}

/// Segment progress of `time` between the two keyframes, clamped to [0, 1].
pub fn progress(prev: &Keyframe, next: &Keyframe, time: f32) -> f32 {
    let start = prev.time_stamp;
    let span = next.time_stamp - start;
    let t = if span == 0.0 {
        0.0
    } else {
        (time - start) / span
    };
    t.clamp(0.0, 1.0)
}

/// The time at segment `progress` between the two keyframes.
pub fn time_at(prev: &Keyframe, next: &Keyframe, progress: f64) -> f32 {
    prev.time_stamp + progress as f32 * (next.time_stamp - prev.time_stamp)
}

pub fn overshoots(eased: f64) -> bool {
    eased < 0.0 || eased > 1.0
}

pub fn point_time(prev: &Keyframe, next: &Keyframe, i: usize) -> f32 {
    time_at(prev, next, f64::from(POINTS[i]))
}

/// Lagrange "carry-on": the value at eased progress `eased`, through the
/// segment's values sampled at `POINTS`. `None` when a sample is missing or
/// the sample times are not strictly increasing in progress.
pub fn carry_on(
    values: &[Option<Vec3>],
    prev: &Keyframe,
    next: &Keyframe,
    eased: f64,
) -> Option<Vec3> {
    let mut samples = [0.0f64; POINT_COUNT];
    for i in 0..POINT_COUNT {
        values.get(i).copied().flatten()?;
        samples[i] = f64::from(progress(prev, next, point_time(prev, next, i)));
        if i > 0 && !(samples[i] > samples[i - 1]) {
            return None;
        }
    }
    let (mut out_x, mut out_y, mut out_z) = (0.0, 0.0, 0.0);
    for j in 0..POINT_COUNT {
        let mut basis = 1.0;
        for k in 0..POINT_COUNT {
            if k != j {
                basis *= (eased - samples[k]) / (samples[j] - samples[k]);
            }
        }
        let value = values[j].expect("checked above");
        out_x += basis * f64::from(value.x);
        out_y += basis * f64::from(value.y);
        out_z += basis * f64::from(value.z);
    }
    Some(Vec3::new(out_x as f32, out_y as f32, out_z as f32))
}

/// Spherical carry-on between two Euler poses (degrees), through quaternions.
pub fn carry_on_spherical(from: Vec3, to: Vec3, eased: f64) -> Vec3 {
    let start = Quat::rotation_xyz(
        from.x.to_radians(),
        from.y.to_radians(),
        from.z.to_radians(),
    );
    let end = Quat::rotation_xyz(to.x.to_radians(), to.y.to_radians(), to.z.to_radians());
    start
        .slerp(end, eased as f32)
        .euler_angles_xyz()
        .scale(180.0 / std::f32::consts::PI)
}

/// True when every sample is present and equal to the first.
pub fn still(values: &[Option<Vec3>]) -> bool {
    values
        .iter()
        .all(|value| value.is_some() && *value == values[0])
}

/// Starts capturing an Euler pose for `caught` (Java's ThreadLocal capture).
pub fn catch_angles() {
    CAUGHT.with(|caught| *caught.borrow_mut() = Some(Vec3::splat(f32::NAN)));
}

pub fn angles(euler_deg: Vec3) {
    CAUGHT.with(|caught| {
        if let Some(slot) = caught.borrow_mut().as_mut() {
            *slot = euler_deg;
        }
    });
}

/// Takes the captured pose, or `None` when nothing (or only the NaN marker)
/// was captured.
pub fn caught() -> Option<Vec3> {
    CAUGHT.with(|caught| {
        let taken = caught.borrow_mut().take();
        taken.filter(|value| !value.x.is_nan())
    })
}

/// The easing table, by curve index; unknown indices are linear.
pub fn ease(curve: i32, x: f64) -> f64 {
    match curve {
        0 => 1.0 - (x * std::f64::consts::PI / 2.0).cos(),
        1 => (x * std::f64::consts::PI / 2.0).sin(),
        2 => -((std::f64::consts::PI * x).cos() - 1.0) / 2.0,
        3 => x * x,
        4 => 1.0 - (1.0 - x) * (1.0 - x),
        5 => {
            if x < 0.5 {
                2.0 * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(2) / 2.0
            }
        }
        6 => x * x * x,
        7 => 1.0 - (1.0 - x).powi(3),
        8 => {
            if x < 0.5 {
                4.0 * x * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
            }
        }
        9 => x * x * x * x,
        10 => 1.0 - (1.0 - x).powi(4),
        11 => {
            if x < 0.5 {
                8.0 * x * x * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(4) / 2.0
            }
        }
        12 => x * x * x * x * x,
        13 => 1.0 - (1.0 - x).powi(5),
        14 => {
            if x < 0.5 {
                16.0 * x * x * x * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(5) / 2.0
            }
        }
        15 => {
            if x == 0.0 {
                0.0
            } else {
                2.0f64.powf(10.0 * x - 10.0)
            }
        }
        16 => {
            if x == 1.0 {
                1.0
            } else {
                1.0 - 2.0f64.powf(-10.0 * x)
            }
        }
        17 => {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                1.0
            } else if x < 0.5 {
                2.0f64.powf(20.0 * x - 10.0) / 2.0
            } else {
                (2.0 - 2.0f64.powf(-20.0 * x + 10.0)) / 2.0
            }
        }
        18 => 1.0 - (1.0 - x.powi(2)).sqrt(),
        19 => (1.0 - (x - 1.0).powi(2)).sqrt(),
        20 => {
            if x < 0.5 {
                (1.0 - (1.0 - (2.0 * x).powi(2)).sqrt()) / 2.0
            } else {
                ((1.0 - (-2.0 * x + 2.0).powi(2)).sqrt() + 1.0) / 2.0
            }
        }
        21 => (BACK + 1.0) * x * x * x - BACK * x * x,
        22 => 1.0 + (BACK + 1.0) * (x - 1.0).powi(3) + BACK * (x - 1.0).powi(2),
        23 => {
            if x < 0.5 {
                (2.0 * x).powi(2) * ((BACK_IN_OUT + 1.0) * 2.0 * x - BACK_IN_OUT) / 2.0
            } else {
                ((2.0 * x - 2.0).powi(2) * ((BACK_IN_OUT + 1.0) * (x * 2.0 - 2.0) + BACK_IN_OUT)
                    + 2.0)
                    / 2.0
            }
        }
        24 => {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                1.0
            } else {
                -2.0f64.powf(10.0 * x - 10.0) * ((x * 10.0 - 10.75) * ELASTIC).sin()
            }
        }
        25 => {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                1.0
            } else {
                2.0f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * ELASTIC).sin() + 1.0
            }
        }
        26 => {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                1.0
            } else if x < 0.5 {
                -(2.0f64.powf(20.0 * x - 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin()) / 2.0
            } else {
                2.0f64.powf(-20.0 * x + 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin() / 2.0
                    + 1.0
            }
        }
        27 => 1.0 - bounce_out(1.0 - x),
        28 => bounce_out(x),
        29 => {
            if x < 0.5 {
                (1.0 - bounce_out(1.0 - 2.0 * x)) / 2.0
            } else {
                (1.0 + bounce_out(2.0 * x - 1.0)) / 2.0
            }
        }
        _ => x,
    }
}

fn bounce_out(x: f64) -> f64 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if x < 1.0 / d1 {
        n1 * x * x
    } else if x < 2.0 / d1 {
        let x = x - 1.5 / d1;
        n1 * x * x + 0.75
    } else if x < 2.5 / d1 {
        let x = x - 2.25 / d1;
        n1 * x * x + 0.9375
    } else {
        let x = x - 2.625 / d1;
        n1 * x * x + 0.984375
    }
}
