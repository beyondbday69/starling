//! `FxBatch`: the core's effect quads as renderer draws. One group per
//! material, image, filter and light, so a quad run keeps one pipeline.

use glam::Mat4;
use horizon_assets::resource_source::ResourceSource;

use super::super::core::{
    color::Argb,
    fx::{FxQuad, FxSink, FxTexture, HaloKey, Material as FxMaterial, TrailTexture},
    particle::{ParticleQuad, ParticleSink, ParticleTexture},
};
use super::images::Images;
use crate::gfx::jacaranda::{Batch, Draw, Filter, Gui, Image, Material, Stage, Vertex};

/// `LightTexture.FULL_BRIGHT`.
pub(in crate::game) const FULL_BRIGHT: u32 = 0x00f0_00f0;

/// Which of the frame's lists the next quads join.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Target {
    World,
    Hand,
    Gui,
}

pub(in crate::game) struct FxBatch {
    world: Batch,
    hand: Batch,
    gui: Gui,
    target: Target,
    model: Mat4,
    light: u32,
    emissive_outline: bool,
}

impl Default for FxBatch {
    fn default() -> Self {
        Self {
            world: Batch::default(),
            hand: Batch::default(),
            gui: Gui::default(),
            target: Target::World,
            model: Mat4::IDENTITY,
            light: FULL_BRIGHT,
            emissive_outline: true,
        }
    }
}

impl FxBatch {
    /// Drop last frame's draws and take this frame's item light and outline
    /// tone mode (`FxBatch.begin`).
    pub fn begin(&mut self, light: u32, emissive_outline: bool) {
        self.world.clear();
        self.hand.clear();
        self.gui.batch.clear();
        self.gui.items.clear();
        self.gui.blur_at = 0;
        self.target = Target::World;
        self.model = Mat4::IDENTITY;
        self.light = light;
        self.emissive_outline = emissive_outline;
    }

    /// Start a frame's lists (`FxBatch.newFrame`), keeping the item state the
    /// frame's first draw sets.
    pub fn new_frame(&mut self) {
        self.world.clear();
        self.hand.clear();
        self.gui.batch.clear();
        self.gui.items.clear();
        self.gui.blur_at = 0;
        self.target = Target::World;
        self.model = Mat4::IDENTITY;
    }

    /// The light and outline mode of one item's draw.
    pub fn set_light(&mut self, light: u32, emissive_outline: bool) {
        self.light = light;
        self.emissive_outline = emissive_outline;
    }

    pub fn set_target(&mut self, target: Target) {
        self.target = target;
    }

    /// The matrix vertex positions are in model space for: the item's pose.
    pub fn set_model(&mut self, model: Mat4) {
        self.model = model;
    }

    pub fn world(&self) -> &Batch {
        &self.world
    }

    pub fn hand(&self) -> &Batch {
        &self.hand
    }

    pub fn gui(&self) -> &Gui {
        &self.gui
    }

    pub fn is_empty(&self) -> bool {
        self.world.is_empty() && self.hand.is_empty() && self.gui.batch.is_empty()
    }

    /// A batch to append plain quads to (particles, projected light).
    pub fn batch(&mut self, target: Target) -> &mut Batch {
        self.set_target(target);
        match target {
            Target::Gui => &mut self.gui.batch,
            Target::Hand => &mut self.hand,
            Target::World => &mut self.world,
        }
    }

    /// Close a GUI item that started at `first` (`Batch::mark`) at the HUD's
    /// first vertex of that item.
    pub fn gui_item(&mut self, at: u32, first: u32) {
        self.gui.item(at, first);
    }

    /// Append one quad to the currently active target batch.
    pub fn quad(&mut self, draw: Draw, quad: [Vertex; 4]) {
        self.batch(self.target).quad(draw, quad);
    }
}

/// The batch and textures of one sink lifetime, so `FxSink` can resolve the
/// images a quad names.
pub(in crate::game) struct Sink<'a> {
    pub batch: &'a mut FxBatch,
    pub images: &'a mut Images,
    pub source: Option<&'a ResourceSource>,
}

impl Sink<'_> {
    fn draw(
        &mut self,
        material: Material,
        image: Image,
        filter: Filter,
        stage: Stage,
        light: u32,
    ) -> Draw {
        Draw {
            stage,
            material,
            image,
            filter,
            model: self.batch.model,
            light: Some(light),
            color: [1.0; 4],
            band: None,
            foil: None,
        }
    }

    fn texture(&mut self, texture: &FxTexture, additive: bool) -> Option<(Image, Filter)> {
        Some(match texture {
            FxTexture::Silhouette => (self.images.atlas(), Filter::Nearest),
            FxTexture::Halo(key) => (
                self.images.halo(key, self.source)?,
                if halo_linear(key) {
                    Filter::Linear
                } else {
                    Filter::Nearest
                },
            ),
            FxTexture::Glyph(_) => (self.images.sheet(!additive)?, Filter::Linear),
        })
    }
}

/// `Textures.halolight`'s custom shapes are loaded, so they filter; the
/// rasterized ones are nearest like every other painted mask.
fn halo_linear(key: &HaloKey) -> bool {
    key.custom.is_some()
}

impl FxSink for Sink<'_> {
    fn quad(&mut self, quad: FxQuad) {
        let Some((material, image, filter, stage, light)) = self.route(&quad) else {
            return;
        };
        let draw = self.draw(material, image, filter, stage, light);
        let colors = quad.colors.map(rgba);
        let vertices = std::array::from_fn::<_, 4, _>(|index| Vertex {
            pos: quad.xyz[index],
            color: colors[index],
            uv: quad.uv[index],
            band: quad.tone.map_or(0.0, |tone| tone.xy[index][0]),
            foil_uv: [0.0; 2],
        });
        let target = self.batch.target;
        let batch = self.batch.batch(target);
        batch.append_quad(0, draw, vertices);
    }
}

impl ParticleSink for Sink<'_> {
    fn quad(&mut self, quad: ParticleQuad<'_>) {
        let image = match quad.texture {
            ParticleTexture::BuiltIn => {
                let Some(image) = self.images.sheet(!quad.additive) else {
                    return;
                };
                image
            }
            ParticleTexture::Custom(_) => {
                let Some(image) = self.images.sheet(!quad.additive) else {
                    return;
                };
                image
            }
        };
        let (material, light) = if quad.additive {
            (Material::Premultiplied, FULL_BRIGHT)
        } else {
            (Material::Painted, self.batch.light)
        };
        let draw = self.draw(material, image, Filter::Linear, Stage::Particle, light);
        let color = rgba(quad.color);
        let vertices = std::array::from_fn::<_, 4, _>(|index| Vertex {
            pos: quad.xyz[index],
            color,
            uv: quad.uv[index],
            band: 0.0,
            foil_uv: [0.0; 2],
        });
        let target = self.batch.target;
        let batch = self.batch.batch(target);
        batch.append_quad(0, draw, vertices);
    }
}

impl Sink<'_> {
    #[allow(clippy::type_complexity)]
    fn route(&mut self, quad: &FxQuad) -> Option<(Material, Image, Filter, Stage, u32)> {
        let emissive = self.batch.emissive_outline;
        let light = self.batch.light;
        let (material, additive) = match quad.material {
            FxMaterial::Outline => (Material::Outline, false),
            FxMaterial::OutlineEdge => (Material::Edge, false),
            FxMaterial::OutlineGlint => (Material::Glint, true),
            // A built-in halo is premultiplied; a style's own image is not
            // (`Materials.additive(..., !custom)`).
            FxMaterial::Halo | FxMaterial::GlowDisc => (
                if matches!(&quad.texture, FxTexture::Halo(key) if key.custom.is_none()) {
                    Material::Premultiplied
                } else {
                    Material::Add
                },
                true,
            ),
            FxMaterial::Glyph => (Material::Add, true),
            FxMaterial::GlyphPainted => (Material::Painted, false),
            FxMaterial::Trail => (Material::Add, true),
            FxMaterial::TrailPainted => (Material::Painted, false),
        };
        let stage = if quad.material.is_outline() {
            if quad.material == FxMaterial::OutlineGlint {
                Stage::Glint
            } else {
                Stage::Outline
            }
        } else if matches!(quad.material, FxMaterial::Halo | FxMaterial::GlowDisc) {
            Stage::Effect
        } else {
            Stage::Particle
        };
        let (image, filter) = self.texture(&quad.texture, additive)?;
        // An emissive outline ignores the light it was given (`FxBatch.typeFor`).
        let light = if quad.material.is_outline() && emissive {
            FULL_BRIGHT
        } else {
            light
        };
        Some((material, image, filter, stage, light))
    }

    /// A trail quad whose texture the style names (`FxBatch.trailType`'s kind).
    pub fn trail_quad(&mut self, texture: TrailTexture, quad: FxQuad) {
        let image = self.images.trail(texture);
        let filter = if texture == TrailTexture::Solid {
            Filter::Nearest
        } else {
            Filter::Linear
        };
        let material = match quad.material {
            FxMaterial::TrailPainted => Material::Painted,
            _ => Material::Add,
        };
        let draw = self.draw(material, image, filter, Stage::Particle, self.batch.light);
        let colors = quad.colors.map(rgba);
        let vertices = std::array::from_fn::<_, 4, _>(|index| Vertex {
            pos: quad.xyz[index],
            color: colors[index],
            uv: quad.uv[index],
            band: quad.tone.map_or(0.0, |tone| tone.xy[index][0]),
            foil_uv: [0.0; 2],
        });
        let target = self.batch.target;
        let batch = self.batch.batch(target);
        batch.append_quad(0, draw, vertices);
    }
}

impl ParticleSink for Sink<'_> {
    fn quad(&mut self, quad: ParticleQuad<'_>) {
        let image = match quad.texture {
            ParticleTexture::BuiltIn => {
                let Some(image) = self.images.sheet(!quad.additive) else {
                    return;
                };
                image
            }
            ParticleTexture::Custom(_) => {
                let Some(image) = self.images.sheet(!quad.additive) else {
                    return;
                };
                image
            }
        };
        let (material, light) = if quad.additive {
            (Material::Premultiplied, FULL_BRIGHT)
        } else {
            (Material::Painted, self.batch.light)
        };
        let draw = self.draw(material, image, Filter::Linear, Stage::Particle, light);
        let color = rgba(quad.color);
        let vertices = std::array::from_fn::<_, 4, _>(|index| Vertex {
            pos: quad.xyz[index],
            color,
            uv: quad.uv[index],
            band: 0.0,
            foil_uv: [0.0; 2],
        });
        let target = self.batch.target;
        let batch = self.batch.batch(target);
        batch.append_quad(0, draw, vertices);
    }
}

/// `Argb` as the renderer's RGBA8 vertex colour, red in the low byte.
pub(in crate::game) fn rgba(color: Argb) -> u32 {
    (u32::from(color.a()) << 24)
        | (u32::from(color.b()) << 16)
        | (u32::from(color.g()) << 8)
        | u32::from(color.r())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_colours_are_rgba_with_red_in_the_low_byte() {
        assert_eq!(rgba(Argb(0xff11_2233)), 0xff33_2211);
        assert_eq!(rgba(Argb(0x0000_0000)), 0);
        assert_eq!(rgba(Argb(0x80ff_ff00)), 0x8000_ffff);
    }

    /// The shader reads the packed light as vanilla packs it: block light in
    /// the low byte, sky light in the third, 0..240, over 16 for the texel.
    #[test]
    fn full_bright_is_the_lightmap_s_brightest_texel() {
        assert_eq!(
            ((FULL_BRIGHT >> 4) & 15, (FULL_BRIGHT >> 20) & 15),
            (15, 15)
        );
        assert_eq!(
            (FULL_BRIGHT & 0xff, (FULL_BRIGHT >> 16) & 0xff),
            (0xf0, 0xf0)
        );
    }
}
