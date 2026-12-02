use super::sprite::SpritePixels;

/// Texture classifications over the quad's own UV rectangle in the first
/// sprite frame. Keep these with the captured quad instead of weak global
/// maps of baked-quad identities.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuadPixels {
    pub see_through: bool,
    pub plain_color: bool,
    pub translucent: bool,
}

impl QuadPixels {
    pub fn read(sprite: SpritePixels<'_>, uv: [[f32; 2]; 4]) -> Self {
        let mut result = Self {
            see_through: false,
            plain_color: true,
            translucent: false,
        };
        let Some(image) = sprite.first() else {
            return result;
        };
        let [w, h] = image.size();
        let [x0, x1] = span(&uv, 0, w);
        let [y0, y1] = span(&uv, 1, h);
        let mut partial = 0;
        let mut first = None;
        let mut second = None;
        for pixel in image.pixels_in([x0, y0, x1, y1]) {
            let a = pixel[3];
            result.see_through |= a < 250;
            partial += usize::from((16..240).contains(&a));
            if result.plain_color && a != 0 && first != Some(pixel) {
                if first.is_none() {
                    first = Some(pixel);
                } else if second.is_none() {
                    second = Some(pixel);
                } else if second != Some(pixel) {
                    result.plain_color = false;
                }
            }
        }
        result.translucent = partial >= ((x1 - x0) * (y1 - y0)).div_ceil(8);
        result
    }
}

fn span(uv: &[[f32; 2]; 4], axis: usize, size: usize) -> [usize; 2] {
    let mut lo = f32::MAX;
    let mut hi = -f32::MAX;
    for coords in uv {
        let value = coords[axis] * size as f32;
        // A malformed NaN UV has the same integer conversion as in the reference.
        if value.is_nan() {
            return [0, 1];
        }
        lo = lo.min(value);
        hi = hi.max(value);
    }
    let lo = ((lo + 0.001).floor() as usize).min(size - 1);
    let hi = ((hi - 0.001).ceil() as usize).clamp(lo + 1, size);
    [lo, hi]
}

#[cfg(test)]
mod tests {
    use super::super::sprite::{RgbaImage, sprite_local_uv};
    use super::*;

    #[test]
    fn classifies_the_quad_uv_rectangle_with_reference_alpha_thresholds() {
        let mut rgba = [[7, 11, 13, 255]; 16];
        rgba[3] = [31, 0, 0, 16];
        rgba[7] = [0, 0, 1, 0];
        rgba[4] = [1, 0, 0, 15];
        rgba[12] = [1, 0, 0, 250];
        let sprite = SpritePixels::from_sheet(
            [8, 2],
            RgbaImage::new([8, 2], rgba.as_flattened()).unwrap(),
            0,
        );
        let uv = sprite_local_uv(
            [
                [0.250_01, 0.5],
                [0.125, 0.5],
                [0.125, 0.25],
                [0.250_01, 0.25],
            ],
            [[0.125, 0.25], [0.375, 0.5]],
        );
        let left = QuadPixels::read(sprite, uv);
        assert_eq!(
            left,
            QuadPixels {
                see_through: true,
                plain_color: true,
                translucent: true
            }
        );
        let right = QuadPixels::read(sprite, [[0.5, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 1.0]]);
        assert!(right.see_through && !right.plain_color && !right.translucent);
        assert!(!QuadPixels::read(sprite, [[0.5, 1.0]; 4]).see_through);
        assert!(
            !QuadPixels::read(sprite, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]).translucent
        );
        assert_eq!(
            QuadPixels::read(SpritePixels::missing([8, 2]), uv),
            QuadPixels {
                see_through: false,
                plain_color: true,
                translucent: false,
            }
        );
    }
}
