//! `Glints`: the enchantment glint over an item's own quads — the scroll that
//! `TextureTransform.setupGlintTexturing` applies, and the desaturated, tinted
//! copies of the glint texture a style asks for.

use super::super::core::color::Argb;
use super::images::Images;
use crate::gfx::jacaranda::{Foil, Image};
use crate::item_render::Glint;

/// `GLINT_TEXTURING`'s scale for a GUI item, and the world's for one held or
/// dropped (`ENTITY_GLINT_TEXTURING` is 0.5, `Glints`' GUI one 8.0).
pub(in crate::game) const GUI_SCALE: f32 = 8.0;
pub(in crate::game) const WORLD_SCALE: f32 = 0.5;

/// The glint over a quad: its texture, the scroll's transform and the strength
/// the accessibility option asks for.
pub(in crate::game) fn foil(image: Image, glint: &Glint, strength: f32) -> Foil {
    Foil {
        image,
        transform: transform(glint),
        strength,
    }
}

/// `setupGlintTexturing`'s translation * rotation * scale, as a matrix over the
/// model UV (`Glint::uv`).
pub(in crate::game) fn transform(glint: &Glint) -> glam::Mat4 {
    let [dx, dy] = glint.uv([0.0, 0.0]);
    let [ax, ay] = glint.uv([1.0, 0.0]);
    let [bx, by] = glint.uv([0.0, 1.0]);
    let (ux, uy) = (ax - dx, ay - dy);
    let (vx, vy) = (bx - dx, by - dy);
    glam::Mat4::from_cols_array(&[
        ux, uy, 0.0, 0.0, //
        vx, vy, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        dx, dy, 0.0, 1.0,
    ])
}

/// The glint's texture: vanilla's, or a style's tinted copy of it.
pub(in crate::game) fn image(
    images: &mut Images,
    tint: Argb,
    vanilla: Option<Image>,
    base: &[u8],
    size: [u32; 2],
) -> Option<Image> {
    if tint == Argb::TRANSPARENT {
        return vanilla;
    }
    images.tinted_glint(tint, base, size).or(vanilla)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glint() -> Glint {
        Glint {
            speed: 0.5,
            alpha: 0.75,
            millis: 1234.0,
            scale: GUI_SCALE,
        }
    }

    /// The matrix must give the same UV as `Glint::uv`, which is what the item
    /// renderer uses for its own glint quads.
    #[test]
    fn the_texture_matrix_reproduces_the_glint_uvs() {
        let glint = glint();
        let m = transform(&glint);
        for uv in [[0.0, 0.0], [1.0, 0.0], [0.25, 0.75], [0.5, 0.5]] {
            let mapped = m.transform_point3(glam::Vec3::new(uv[0], uv[1], 0.0));
            let expected = glint.uv(uv);
            assert!((mapped.x - expected[0]).abs() < 1e-5);
            assert!((mapped.y - expected[1]).abs() < 1e-5);
        }
    }

    /// A tint of zero is the vanilla glint, and a tint with no pixels to tint
    /// falls back to it rather than drawing nothing.
    #[test]
    fn a_missing_or_untinted_glint_falls_back_to_vanilla() {
        let mut images = Images::default();
        let vanilla = Some(Image::White);
        assert_eq!(
            image(&mut images, Argb::TRANSPARENT, vanilla, &[], [0, 0]),
            vanilla
        );
        assert_eq!(
            image(&mut images, Argb(0xffff_0000), vanilla, &[0; 3], [1, 1]),
            vanilla
        );
        let tinted = image(
            &mut images,
            Argb(0xffff_0000),
            vanilla,
            &[255, 255, 255, 255],
            [1, 1],
        );
        assert!(matches!(tinted, Some(Image::Owned(_))));
    }
}
