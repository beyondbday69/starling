//! Perceptual interpolation in the Oklab color space.

use super::Argb;

pub fn from_argb(color: Argb) -> [f32; 4] {
    let [r, g, b] = color.rgb().map(to_linear);
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let [l, m, s] = [l, m, s].map(|v| f64::from(v).cbrt() as f32);
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        f32::from(color.a()) / 255.0,
    ]
}

pub fn to_argb([lightness, a, b, alpha]: [f32; 4]) -> Argb {
    let l = lightness + 0.396_337_78 * a + 0.215_803_76 * b;
    let m = lightness - 0.105_561_346 * a - 0.063_854_17 * b;
    let s = lightness - 0.089_484_18 * a - 1.291_485_5 * b;
    let [l, m, s] = [l, m, s].map(|v| v * v * v);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_4 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    let [r, g, b] = [r, g, b].map(|v| from_linear(v).clamp(0.0, 1.0));
    Argb::of_float(alpha.clamp(0.0, 1.0), r, g, b)
}

pub fn lerp(a: Argb, b: Argb, t: f32) -> Argb {
    if a == b {
        return a;
    }
    let mut x = from_argb(a);
    let mut y = from_argb(b);
    // Fade from/to the visible hue rather than the arbitrary RGB in a clear pixel.
    if a.a() == 0 {
        x[..3].copy_from_slice(&y[..3]);
    } else if b.a() == 0 {
        y[..3].copy_from_slice(&x[..3]);
    }
    let t = t.clamp(0.0, 1.0);
    to_argb(std::array::from_fn(|i| x[i] + (y[i] - x[i]) * t))
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        f64::from((v + 0.055) / 1.055).powf(2.4) as f32
    }
}

fn from_linear(v: f32) -> f32 {
    if v <= 0.0 {
        0.0
    } else if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * f64::from(v).powf(1.0 / 2.4) as f32 - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perceptual_midpoint_and_transparent_endpoints() {
        assert_eq!(lerp(Argb::BLACK, Argb::WHITE, 0.5), Argb(0xff63_6363));
        assert_eq!(
            lerp(Argb(0x00ff_ff00), Argb(0xff00_0080), 0.5),
            Argb(0x8000_0080)
        );
        assert_eq!(
            lerp(Argb(0xff00_0080), Argb(0x00ff_ff00), 0.5),
            Argb(0x8000_0080)
        );
    }
}
