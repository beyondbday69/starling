//! Procedural halo texture keys and alpha profiles. Custom keys retain the
//! resource name and are loaded, not rasterized, by the texture consumer.

use std::sync::Arc;

use super::super::{
    color::Argb,
    style::{Falloff, Halo, HaloShape},
};
use super::math::round;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct HaloKey {
    pub shape: HaloShape,
    pub rays: i32,
    pub thickness100: i32,
    pub falloff: Falloff,
    pub custom: Option<Arc<str>>,
}

impl HaloKey {
    pub fn from_halo(halo: &Halo) -> Self {
        let shape = halo.shape;
        Self {
            shape,
            rays: if matches!(shape, HaloShape::Rays | HaloShape::Star) {
                halo.rays
            } else {
                0
            },
            thickness100: if matches!(shape, HaloShape::Ring | HaloShape::Rays | HaloShape::Flare) {
                round(100.0 * halo.thickness)
            } else {
                0
            },
            falloff: halo.falloff,
            custom: (shape == HaloShape::Custom).then(|| Arc::from(halo.custom.as_str())),
        }
    }

    pub fn soft(falloff: Falloff) -> Self {
        Self {
            shape: HaloShape::Soft,
            rays: 0,
            thickness100: 0,
            falloff,
            custom: None,
        }
    }

    pub fn slug(&self) -> String {
        fn slug(label: &str) -> &str {
            label.rsplit('.').next().unwrap_or(label)
        }
        let mut key = format!(
            "{}_{}_{}_{}",
            slug(self.shape.label_key()),
            self.rays,
            self.thickness100,
            slug(self.falloff.label_key())
        );
        if self.shape == HaloShape::Custom {
            use std::fmt::Write;
            let hash = self
                .custom
                .as_deref()
                .unwrap_or_default()
                .encode_utf16()
                .fold(0_u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
            let _ = write!(key, "_{hash:x}");
        }
        key
    }

    pub fn rasterize(&self, size: usize) -> Option<Vec<Argb>> {
        if self.shape == HaloShape::Custom {
            return None;
        }
        let t = (self.thickness100 as f32 / 100.0).max(0.05);
        let f = self.falloff;
        let mut pixels = Vec::with_capacity(size.checked_mul(size)?);
        for y in 0..size {
            for x in 0..size {
                let a = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let b = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let r = (a * a + b * b).sqrt();
                let wave = |rays| {
                    let theta = f64::from(b).atan2(f64::from(a)) as f32;
                    0.5 + 0.5 * f64::from(theta * rays as f32).cos() as f32
                };
                let alpha = match self.shape {
                    HaloShape::Soft => f.at(r),
                    HaloShape::Ring => {
                        f.at((r - (1.0 - t * 0.5 - 0.04)).abs() / (t * 0.5)) * edge(r)
                    }
                    HaloShape::Rays => {
                        let sharp = 1.5 + 18.0 * (1.0 - t);
                        let ray = f64::from(wave(self.rays.max(2))).powf(f64::from(sharp)) as f32
                            * f.at(r);
                        let core = f.at(r / 0.42) * 0.85;
                        core.max(ray) * edge(r)
                    }
                    HaloShape::Star => {
                        let reach =
                            0.42 + 0.58 * f64::from(wave(self.rays.max(3))).powf(3.0) as f32;
                        f.at(r / reach) * edge(r)
                    }
                    HaloShape::Diamond => f.at(a.abs() + b.abs()),
                    HaloShape::Square => f.at(a.abs().max(b.abs())),
                    HaloShape::Flare => {
                        let w = 0.03 + 0.12 * t;
                        let horizontal = f.at(b.abs() / w) * f.at(a.abs());
                        let vertical = f.at(a.abs() / w) * f.at(b.abs()) * 0.7;
                        f.at(r / 0.35).max(horizontal.max(vertical)) * edge(r * 0.98)
                    }
                    HaloShape::Custom => unreachable!("custom textures are resource-backed"),
                };
                pixels.push(Argb::WHITE.with_alpha(round(alpha.clamp(0.0, 1.0) * 255.0)));
            }
        }
        Some(pixels)
    }
}

fn edge(r: f32) -> f32 {
    if r >= 1.0 {
        0.0
    } else if r <= 0.9 {
        1.0
    } else {
        (1.0 - r) / 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_halos_match_fabric_alpha_profiles() {
        // Fabric 1.0.7 Shapes.halo, 32x32, with the default halo settings.
        for (shape, expected) in [
            (HaloShape::Soft, 0xb065_fad3_6477_c000),
            (HaloShape::Ring, 0x8955_e9bd_e477_c000),
            (HaloShape::Rays, 0x0695_429d_2477_c000),
            (HaloShape::Star, 0x9100_415e_2477_c000),
            (HaloShape::Diamond, 0x0b7e_01fd_a477_c000),
            (HaloShape::Flare, 0x6f3a_18de_e477_c000),
            (HaloShape::Square, 0x0006_29cb_a477_c000),
        ] {
            let key = HaloKey::from_halo(&Halo {
                shape,
                ..Halo::default()
            });
            let pixels = key.rasterize(32).unwrap();
            let hash = pixels
                .into_iter()
                .fold(0u64, |h, p| h.wrapping_mul(31).wrapping_add(u64::from(p.0)));
            assert_eq!(hash, expected, "{shape:?}");
        }
    }

    #[test]
    fn custom_halo_keeps_the_pack_resource_instead_of_generating_pixels() {
        let key = HaloKey::from_halo(&Halo {
            shape: HaloShape::Custom,
            custom: "jacaranda:🗡".into(),
            ..Halo::default()
        });
        assert_eq!(key.custom.as_deref(), Some("jacaranda:🗡"));
        assert_eq!(key.slug(), "custom_0_0_smooth_4f8bb377");
        assert!(key.rasterize(32).is_none());
    }
}
