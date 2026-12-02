//! Tint an existing glint image without changing its mask or brightness.

use super::Argb;

pub fn tinted(picture: Argb, tint: Argb) -> Argb {
    let rgb = tint.rgb();
    let unit = rgb_light(rgb);
    if unit <= 0.0 {
        return Argb::BLACK.with_alpha(i32::from(picture.a()));
    }
    let scale = (light(picture) / unit).sqrt();
    let [r, g, b] = rgb.map(|v| v * scale);
    Argb::of_float(f32::from(picture.a()) / 255.0, r, g, b)
}

pub fn light(color: Argb) -> f32 {
    rgb_light(color.rgb())
}

fn rgb_light([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r * r + 0.7152 * g * g + 0.0722 * b * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_keeps_the_mask_and_scales_by_source_light() {
        let pixel = Argb(0x6a40_4040);
        assert_eq!(tinted(pixel, Argb(0xff00_ff00)), Argb(0x6a00_4c00));
        assert_eq!(tinted(pixel, Argb::BLACK), Argb(0x6a00_0000));
    }
}
