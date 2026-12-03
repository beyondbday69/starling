//! The pack/body/shape split and item restyling for a captured baked-model layer.

use std::collections::HashMap;

use super::super::core::{
    color::Argb,
    config::Contexts,
    fx::Mesh,
    style::{GlintMode, Style},
};
use super::{
    quad_pixels::QuadPixels,
    silhouettes::{Cell, Silhouettes, vivid_color},
    sprite::{SpriteId, SpriteSource},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AtlasKind {
    Items,
    Blocks,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuadSheet {
    CutoutItem,
    TranslucentItem,
    CutoutBlockItem,
    TranslucentBlockItem,
    Other { blended: bool },
}

impl QuadSheet {
    fn blended(self) -> bool {
        matches!(
            self,
            Self::TranslucentItem | Self::TranslucentBlockItem | Self::Other { blended: true }
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuadMaterial {
    pub atlas: AtlasKind,
    pub sheet: QuadSheet,
}

/// CPU input in baked-quad order, before the display/layer pose. For
/// `horizon_assets::bake::ModelQuad` use `positions`, `uv` (already local to the
/// sprite), and the unit vector of `facing`. Keep the original quad for the
/// draw pass: a restyling plan doesn't rewrite geometry or other material data.
#[derive(Clone, Copy)]
pub struct QuadCapture<'a> {
    pub xyz: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub normal: [f32; 3],
    pub sprite: SpriteId,
    pub sprite_path: &'a str,
    pub material: QuadMaterial,
    /// Use `inside_out_cuboid` on the source element, before baking discards
    /// its endpoints. It is not inferable from the baked winding alone.
    pub inside_out: bool,
}

/// A pack's outline geometry is made from cuboids reversed along all three axes.
pub fn inside_out_cuboid(from: [f32; 3], to: [f32; 3]) -> bool {
    from.into_iter().zip(to).all(|(from, to)| from > to)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PackOutlines {
    pub present: bool,
    /// The body is translucent enough that the pack outline stays in place.
    pub kept: bool,
}

impl PackOutlines {
    /// Aggregate pack state across the layers of one draw.
    pub fn merge(&mut self, layer: Self) {
        self.present |= layer.present;
        self.kept |= layer.kept;
    }

    pub fn allows_effect(self, contexts: &Contexts, gui: bool, special: bool) -> bool {
        (!gui || contexts.gui_outline)
            && !special
            && (!self.present || contexts.override_pack_outlines)
            && !self.kept
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemFoil {
    None,
    Standard,
    Special,
}

#[derive(Clone, Copy, Debug)]
pub struct LayerOptions {
    pub gui: bool,
    pub shader_pack_world: bool,
    pub improved_transparency: bool,
    pub tint_texture_available: bool,
    pub foil: ItemFoil,
}

#[derive(Clone, Copy, Debug)]
pub struct LayerDecision {
    pub restyle: RestyleOptions,
    pub foil: ItemFoil,
    /// Pass full light to the draw even when the shader pack or OIT vetoes a
    /// pipeline replacement, as distinct from `restyle.fullbright`.
    pub fullbright_light: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RestyleOptions {
    /// Use the reduced draw list, if this model had any pack outlines.
    pub drawn: bool,
    pub unshaded: bool,
    pub fullbright: bool,
    pub glint_tint: Argb,
    pub improved_transparency: bool,
    pub tint_texture_available: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Restyling {
    Original,
    /// Use unshaded normal and standard-glint pipelines, but retain the
    /// original special glint pipeline. `None` means the vanilla item glint
    /// texture, including when a requested tinted texture was unavailable.
    Unshaded {
        atlas: AtlasKind,
        fullbright: bool,
        translucent: bool,
        glint_tint: Option<Argb>,
    },
    /// Only replace the standard glint texture on the original pipeline.
    TintedGlint(Argb),
}

impl QuadMaterial {
    fn restyling(self, options: RestyleOptions) -> Restyling {
        if self.atlas == AtlasKind::Other || matches!(self.sheet, QuadSheet::Other { .. }) {
            return Restyling::Original;
        }
        let translucent = self.sheet.blended();
        let tint = (options.glint_tint != Argb::TRANSPARENT && options.tint_texture_available)
            .then_some(options.glint_tint);
        if options.unshaded && (!translucent || !options.improved_transparency) {
            Restyling::Unshaded {
                atlas: self.atlas,
                fullbright: options.fullbright,
                translucent,
                glint_tint: tint,
            }
        } else {
            tint.map_or(Restyling::Original, Restyling::TintedGlint)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestyledQuad {
    /// The index into the original `BakedItemModel::quads` (not the shape list).
    pub index: usize,
    pub restyling: Restyling,
    pub translucent: bool,
}

/// A split view with no duplicate quad arrays. The order within each pass is
/// the order the baked model submitted its quads in.
#[derive(Default)]
pub struct RestyledQuads {
    all: Vec<RestyledQuad>,
}

impl RestyledQuads {
    pub fn all(&self) -> &[RestyledQuad] {
        &self.all
    }

    pub fn opaque(&self) -> impl Iterator<Item = &RestyledQuad> {
        self.all.iter().filter(|quad| !quad.translucent)
    }

    pub fn translucent(&self) -> impl Iterator<Item = &RestyledQuad> {
        self.all.iter().filter(|quad| quad.translucent)
    }
}

struct Variant {
    options: RestyleOptions,
    quads: RestyledQuads,
}

struct CapturedQuad {
    xyz: [[f32; 3]; 4],
    uv: [[f32; 2]; 4],
    normal: [f32; 3],
    material: QuadMaterial,
    sprite: usize,
    pixels: QuadPixels,
    outline: bool,
    bucket_sprite: bool,
}

struct CapturedSprite {
    id: SpriteId,
    size: [usize; 2],
    animated: bool,
    frame: Option<[usize; 2]>,
    cell: Option<Cell>,
    color: Option<Argb>,
}

#[derive(Default)]
pub struct Faces {
    pub prepared: Mesh,
    pub vivid: Argb,
    pub generation: u32,
}

/// Keep one per baked-model identity and bucket mode (not per stack draw).
/// Rebuild it if the baked quads or their source pixels are replaced.
pub struct QuadSet {
    pub bucket: bool,
    pub outlines: PackOutlines,
    all: Vec<CapturedQuad>,
    drawn: Option<Vec<usize>>,
    shape: Vec<usize>,
    sprites: Vec<CapturedSprite>,
    shape_sprites: Vec<usize>,
    variants: [Option<Variant>; 4],
    next_variant: usize,
    faces: Faces,
    faces_token: Option<(usize, u32)>,
}

impl QuadSet {
    pub fn new<'a>(
        quads: impl IntoIterator<Item = QuadCapture<'a>>,
        bucket: bool,
        source: &impl SpriteSource,
    ) -> Option<Self> {
        let mut sprites = Vec::new();
        let mut by_id = HashMap::new();
        let all: Vec<_> = quads
            .into_iter()
            .map(|quad| {
                let (sprite, source_pixels) = *by_id.entry(quad.sprite).or_insert_with(|| {
                    let slot = sprites.len();
                    let pixels = source.pixels(quad.sprite);
                    sprites.push(CapturedSprite {
                        id: quad.sprite,
                        size: pixels.size(),
                        animated: pixels.frame().is_some(),
                        frame: pixels.frame(),
                        cell: None,
                        color: None,
                    });
                    (slot, pixels)
                });
                let pixels = QuadPixels::read(source_pixels, quad.uv);
                let path = quad
                    .sprite_path
                    .split_once(':')
                    .map_or(quad.sprite_path, |(_, path)| path);
                CapturedQuad {
                    xyz: quad.xyz,
                    uv: quad.uv,
                    normal: quad.normal,
                    material: quad.material,
                    sprite,
                    pixels,
                    outline: quad.inside_out && pixels.plain_color,
                    bucket_sprite: bucket && path.contains("bucket"),
                }
            })
            .collect();
        if all.is_empty() {
            return None;
        }
        let present = all.iter().any(|quad| quad.outline);
        let body = all.iter().enumerate().filter(|(_, quad)| !quad.outline);
        let kept = present && {
            let (mut total, mut see) = (0usize, 0);
            for (_, quad) in body.clone() {
                total += 1;
                see += usize::from(quad.pixels.translucent);
            }
            see != 0 && see >= total.div_ceil(4)
        };
        let shape: Vec<_> = body
            .filter(|(_, quad)| !bucket || quad.bucket_sprite)
            .map(|(index, _)| index)
            .collect();
        let drawn = present.then(|| {
            let bucket_bounds = bucket
                .then(|| bounds(shape.iter().flat_map(|&i| all[i].xyz)))
                .flatten();
            all.iter()
                .enumerate()
                .filter(|(_, quad)| {
                    !quad.outline || (bucket && !bucket_bounds.is_some_and(|b| next_to(quad, b)))
                })
                .map(|(index, _)| index)
                .collect()
        });
        let mut used = vec![false; sprites.len()];
        let shape_sprites = shape
            .iter()
            .filter_map(|&index| {
                let slot = all[index].sprite;
                (!std::mem::replace(&mut used[slot], true)).then_some(slot)
            })
            .collect();
        Some(Self {
            bucket,
            outlines: PackOutlines { present, kept },
            all,
            drawn,
            shape,
            sprites,
            shape_sprites,
            variants: Default::default(),
            next_variant: 0,
            faces: Faces::default(),
            faces_token: None,
        })
    }

    pub fn layer(
        &self,
        style: &Style,
        contexts: &Contexts,
        options: LayerOptions,
    ) -> LayerDecision {
        let drawn = contexts.override_pack_outlines
            && style.outline.enabled
            && style.outline.opacity > 0.0
            && (!options.gui || contexts.gui_outline)
            && !self.outlines.kept
            && self.drawn.is_some();
        let unshaded = (!style.shade_item && (!options.gui || contexts.gui_shading)
            || style.fullbright_item)
            && !options.shader_pack_world;
        let glint_tint = if options.foil == ItemFoil::Standard && !options.shader_pack_world {
            style.glint_tint()
        } else {
            Argb::TRANSPARENT
        };
        LayerDecision {
            restyle: RestyleOptions {
                drawn,
                unshaded,
                fullbright: unshaded && style.fullbright_item,
                glint_tint,
                improved_transparency: options.improved_transparency,
                tint_texture_available: options.tint_texture_available,
            },
            foil: if style.glint.mode == GlintMode::Off {
                ItemFoil::None
            } else {
                options.foil
            },
            fullbright_light: style.fullbright_item,
        }
    }

    /// Reuse a small number of recent variants; changing styles or tint colors
    /// continuously won't accumulate copies of the draw lists.
    pub fn restyled(&mut self, options: RestyleOptions) -> &RestyledQuads {
        if let Some(slot) = self.variants.iter().position(|variant| {
            variant
                .as_ref()
                .is_some_and(|variant| variant.options == options)
        }) {
            return &self.variants[slot].as_ref().unwrap().quads;
        }
        let drawn = self.drawn.as_deref().filter(|_| options.drawn);
        let slot = self.next_variant;
        self.next_variant = (slot + 1) % self.variants.len();
        let variant = self.variants[slot].get_or_insert_with(|| Variant {
            options,
            quads: RestyledQuads::default(),
        });
        variant.options = options;
        let out = &mut variant.quads.all;
        out.clear();
        let restyled = |index: usize| {
            let material = self.all[index].material;
            RestyledQuad {
                index,
                restyling: material.restyling(options),
                translucent: material.sheet.blended(),
            }
        };
        match drawn {
            Some(indices) => out.extend(indices.iter().copied().map(restyled)),
            None => out.extend((0..self.all.len()).map(restyled)),
        }
        &variant.quads
    }

    /// The prepared mesh, valid for this atlas generation and animation state.
    /// `None` means the layer cannot fit in a fresh atlas. If a capture across
    /// several layers changes generation, don't mix it with the old UVs.
    pub fn faces(&mut self, atlas: &mut Silhouettes, source: &impl SpriteSource) -> Option<&Faces> {
        let mut changed = self.faces_token != Some(atlas.token());
        for &index in &self.shape_sprites {
            let sprite = &mut self.sprites[index];
            if sprite.animated {
                let frame = source.frame(sprite.id);
                changed |= sprite.frame != frame;
                sprite.frame = frame;
            }
        }
        if changed {
            self.faces_token = None;
            atlas.prepare_sprites(self.shape_sprites.iter().map(|&index| {
                let sprite = &self.sprites[index];
                (sprite.id, sprite.frame, sprite.size)
            }))?;
            let mut vivid = Argb::TRANSPARENT;
            for &index in &self.shape_sprites {
                let sprite = &mut self.sprites[index];
                let pixels = source.pixels(sprite.id);
                sprite.cell = atlas.cell(sprite.id, pixels);
                if vivid == Argb::TRANSPARENT && sprite.cell.is_some() {
                    vivid = *sprite.color.get_or_insert_with(|| vivid_color(pixels));
                }
            }
            self.faces.prepared.clear();
            for &index in &self.shape {
                let q = &self.all[index];
                if let Some(cell) = self.sprites[q.sprite].cell {
                    self.faces.prepared.add(
                        q.xyz,
                        q.uv.map(|uv| cell.map_uv(uv)),
                        q.normal,
                        cell.see_through && q.pixels.see_through,
                        0,
                    );
                }
            }
            self.faces.prepared.shape_hash();
            self.faces.generation = atlas.generation();
            self.faces.vivid = vivid;
            self.faces_token = Some(atlas.token());
        }
        Some(&self.faces)
    }

    /// The prepared mesh when already valid for `atlas`'s current generation
    /// and none of the model's shape sprites are animated.
    pub fn cached_faces(&self, atlas: &Silhouettes) -> Option<&Faces> {
        if self.faces_token == Some(atlas.token())
            && !self
                .shape_sprites
                .iter()
                .any(|&index| self.sprites[index].animated)
        {
            Some(&self.faces)
        } else {
            None
        }
    }
}

fn bounds(mut points: impl Iterator<Item = [f32; 3]>) -> Option<[[f32; 3]; 2]> {
    let first = points.next()?;
    Some(points.fold([first; 2], |[lo, hi], point| {
        [
            std::array::from_fn(|i| lo[i].min(point[i])),
            std::array::from_fn(|i| hi[i].max(point[i])),
        ]
    }))
}

fn next_to(quad: &CapturedQuad, [lo, hi]: [[f32; 3]; 2]) -> bool {
    quad.xyz
        .into_iter()
        .all(|point| (0..3).all(|i| !(point[i] < lo[i] - 0.1 || point[i] > hi[i] + 0.1)))
}

#[cfg(test)]
mod tests;
