//! Jacaranda's textures as renderer images: the silhouette atlas, the built-in
//! particle sheets, and the procedural halos and trail masks. Each image keeps
//! one identity across frames and a revision the renderer re-uploads on.

use std::collections::HashMap;

use horizon_assets::resource_source::ResourceSource;

use super::super::{
    assets::ParticleImage,
    core::{
        color::Argb,
        fx::{HaloKey, TrailPicture, TrailTexture},
        particle::ParticleSheet,
    },
    geometry::{ATLAS_SIZE, Silhouettes},
};
use crate::gfx::jacaranda::{Image, ImageData, ImageId};

/// `Textures`' halo raster side: soft enough at 128 texels for the billboards
/// `ItemFx` builds (`Textures.halolight`).
const HALO_SIDE: usize = 128;

struct Owned {
    id: ImageId,
    size: [u32; 2],
    rgba: Vec<u8>,
    revision: u64,
}

impl Owned {
    fn new(size: [u32; 2], rgba: Vec<u8>) -> Self {
        Self {
            id: ImageId::new(),
            size,
            rgba,
            revision: 0,
        }
    }

    fn from_argb(width: usize, height: usize, argb: &[Argb]) -> Self {
        let mut rgba = Vec::with_capacity(argb.len() * 4);
        for pixel in argb {
            rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), pixel.a()]);
        }
        Self::new([width as u32, height as u32], rgba)
    }

    /// `Textures.haloLight`: premultiplied white-alpha pixels for `ADD_PREMULTIPLIED`.
    fn from_premultiplied_alpha(width: usize, height: usize, argb: &[Argb]) -> Self {
        let mut rgba = Vec::with_capacity(argb.len() * 4);
        for pixel in argb {
            let a = pixel.a();
            rgba.extend_from_slice(&[a, a, a, a]);
        }
        Self::new([width as u32, height as u32], rgba)
    }

    fn data(&self) -> ImageData<'_> {
        ImageData {
            id: self.id,
            revision: self.revision,
            size: self.size,
            rgba: &self.rgba,
        }
    }
}

pub(in crate::game) struct Images {
    /// The silhouette atlas: the alpha masks item outlines and glows sample.
    atlas: ImageId,
    atlas_rgba: Vec<u8>,
    atlas_revision: u64,
    painted: Option<ParticleImage>,
    painted_id: ImageId,
    light: Option<ParticleImage>,
    light_id: ImageId,
    /// 26-cell horizontal strip of vanilla `sga_a..z` particle glyphs.
    sga_glyphs: Option<Owned>,
    /// Bumped when `load_sheets` replaces the built-in sheets.
    sheets_revision: u64,
    halos: HashMap<HaloKey, Owned>,
    trails: [Option<Owned>; 12],
    /// Tinted glint textures, by ARGB tint (`Glints.tinted`).
    glints: HashMap<u32, Owned>,
    /// Vanilla's `misc/enchanted_glint_item`, repeated per pixel.
    glint: Option<Owned>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            atlas: ImageId::new(),
            atlas_rgba: Vec::new(),
            atlas_revision: 0,
            painted: None,
            painted_id: ImageId::new(),
            light: None,
            light_id: ImageId::new(),
            sga_glyphs: None,
            sheets_revision: 0,
            halos: HashMap::new(),
            trails: Default::default(),
            glints: HashMap::new(),
            glint: None,
        }
    }
}

impl Images {
    /// Resolve the built-in sheets through the active resource stack, so a
    /// player's pack can replace them as any other resource.
    pub fn load_sheets(&mut self, source: &ResourceSource) {
        self.sheets_revision = self.sheets_revision.wrapping_add(1);
        self.painted = ParticleImage::load(source, ParticleSheet::Painted).ok();
        self.light = ParticleImage::load(source, ParticleSheet::Light).ok();
        self.load_sga_glyphs(source);
    }

    fn load_sga_glyphs(&mut self, source: &ResourceSource) {
        let mut cells: [Option<(u32, u32, Vec<u8>)>; 26] = std::array::from_fn(|_| None);
        let mut side = 0u32;
        for (i, slot) in cells.iter_mut().enumerate() {
            let letter = char::from(b'a' + i as u8);
            let path = format!("assets/minecraft/textures/particle/sga_{letter}.png");
            if let Ok(bytes) = source.read(&path)
                && let Ok((w, h, rgba)) = crate::hud::decode_bytes(&bytes)
                && w > 0
                && h > 0
            {
                side = side.max(w).max(h);
                *slot = Some((w, h, rgba));
            }
        }
        if side == 0 {
            self.sga_glyphs = None;
            return;
        }
        let strip_w = side * 26;
        let mut strip = vec![0u8; (strip_w * side * 4) as usize];
        for (i, slot) in cells.into_iter().enumerate() {
            let Some((w, h, rgba)) = slot else {
                continue;
            };
            let x_off = i as u32 * side;
            let copy_w = w.min(side);
            let copy_h = h.min(side);
            for y in 0..copy_h {
                let src_row = (y * w * 4) as usize;
                let dst_row = ((y * strip_w + x_off) * 4) as usize;
                let len = (copy_w * 4) as usize;
                strip[dst_row..dst_row + len].copy_from_slice(&rgba[src_row..src_row + len]);
            }
        }
        let id = self
            .sga_glyphs
            .as_ref()
            .map_or_else(ImageId::new, |old| old.id);
        self.sga_glyphs = Some(Owned {
            id,
            size: [strip_w, side],
            rgba: strip,
            revision: self.sheets_revision,
        });
    }

    pub fn sga_glyphs(&self) -> Option<Image> {
        self.sga_glyphs.as_ref().map(|g| Image::Owned(g.id))
    }

    /// Whether the built-in sheets were resolved for this run already.
    pub fn loaded(&self) -> bool {
        self.painted.is_some() && self.light.is_some()
    }

    pub fn atlas(&self) -> Image {
        Image::Owned(self.atlas)
    }

    pub fn painted(&self) -> Option<Image> {
        self.painted.as_ref().map(|_| Image::Owned(self.painted_id))
    }

    pub fn light(&self) -> Option<Image> {
        self.light.as_ref().map(|_| Image::Owned(self.light_id))
    }

    /// The painted sheet for normal blending, `light`'s premultiplied sheet for
    /// additive ones: `Textures`' two variants of the same sprite.
    pub fn sheet(&self, premultiplied: bool) -> Option<Image> {
        if premultiplied {
            self.light()
        } else {
            self.painted()
        }
    }

    /// A halo's texture: the built-in shapes are rasterized once per key, a
    /// custom one is loaded from the resource stack.
    pub fn halo(&mut self, key: &HaloKey, source: Option<&ResourceSource>) -> Option<Image> {
        if let Some(image) = self.halos.get(key) {
            return Some(Image::Owned(image.id));
        }
        let image = match key.rasterize(HALO_SIDE) {
            Some(pixels) => Owned::from_premultiplied_alpha(HALO_SIDE, HALO_SIDE, &pixels),
            None => {
                let path = key.custom.as_deref()?;
                let bytes = source?.read(path).ok()?;
                let (width, height, rgba) = crate::hud::decode_bytes(&bytes).ok()?;
                Owned::new([width, height], rgba)
            }
        };
        self.halos.insert(key.clone(), image);
        self.halos.get(key).map(|image| Image::Owned(image.id))
    }

    pub fn trail(&mut self, texture: TrailTexture) -> Image {
        let slot = texture as usize;
        let image = self.trails[slot].get_or_insert_with(|| {
            let picture: TrailPicture = texture.make();
            Owned::from_argb(picture.width, picture.height, &picture_argb(&picture))
        });
        Image::Owned(image.id)
    }

    /// Vanilla's glint texture, registered once for this atlas.
    pub fn load_glint(&mut self, rgba: &[u8], size: [u32; 2]) {
        if self.glint.is_none() {
            self.glint = Some(Owned::new(size, rgba.to_vec()));
        }
    }

    pub fn glint(&self) -> Option<Image> {
        self.glint.as_ref().map(|image| Image::Owned(image.id))
    }

    /// `Glints.tinted`: the enchantment glint desaturated to its brightest
    /// channel and tinted, or `None` for the vanilla one.
    pub fn tinted_glint(&mut self, tint: Argb, base: &[u8], size: [u32; 2]) -> Option<Image> {
        let key = tint.0;
        if let Some(image) = self.glints.get(&key) {
            return Some(Image::Owned(image.id));
        }
        let (width, height) = (size[0] as usize, size[1] as usize);
        if base.len() != width * height * 4 {
            return None;
        }
        let mut rgba = base.to_vec();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            // `Glints.gray`: each texel keeps only its brightest channel, which
            // the style's tint then colours. The glint's own alpha stays.
            let brightest = u32::from(pixel[0].max(pixel[1]).max(pixel[2]));
            pixel[0] = (brightest * u32::from(tint.r()) / 255) as u8;
            pixel[1] = (brightest * u32::from(tint.g()) / 255) as u8;
            pixel[2] = (brightest * u32::from(tint.b()) / 255) as u8;
        }
        let image = Owned::new(size, rgba);
        self.glints.insert(key, image);
        self.glints.get(&key).map(|image| Image::Owned(image.id))
    }

    /// Take this frame's copy of the silhouette atlas when a cell was added.
    pub fn sync_atlas(&mut self, silhouettes: &mut Silhouettes) {
        if let Some(pixels) = silhouettes.upload_view() {
            self.atlas_rgba.clear();
            self.atlas_rgba.extend_from_slice(pixels.rgba);
            self.atlas_revision = pixels.revision;
        }
        // The borrow ends with the block; staging is done, so the atlas may mark
        // this revision uploaded.
        let revision = self.atlas_revision;
        silhouettes.mark_uploaded(revision);
    }

    /// This frame's images, in the renderer's format. Stable identities, so the
    /// renderer uploads only what changed.
    pub fn collect<'a>(&'a self, out: &mut Vec<ImageData<'a>>) {
        out.clear();
        if self.atlas_rgba.len() == ATLAS_SIZE * ATLAS_SIZE * 4 {
            out.push(ImageData {
                id: self.atlas,
                revision: self.atlas_revision,
                size: [ATLAS_SIZE as u32, ATLAS_SIZE as u32],
                rgba: &self.atlas_rgba,
            });
        }
        if let Some(painted) = &self.painted {
            out.push(ImageData {
                id: self.painted_id,
                revision: self.sheets_revision,
                size: [painted.width, painted.height],
                rgba: &painted.rgba,
            });
        }
        if let Some(light) = &self.light {
            out.push(ImageData {
                id: self.light_id,
                revision: self.sheets_revision,
                size: [light.width, light.height],
                rgba: &light.rgba,
            });
        }
        out.extend(self.halos.values().map(Owned::data));
        out.extend(self.trails.iter().flatten().map(Owned::data));
        out.extend(self.glints.values().map(Owned::data));
        out.extend(self.glint.iter().map(Owned::data));
        out.extend(self.sga_glyphs.iter().map(Owned::data));
    }
}

fn picture_argb(picture: &TrailPicture) -> Vec<Argb> {
    picture.argb.iter().copied().map(Argb).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tinted_glint_desaturates_to_its_brightest_channel_before_tinting() {
        let mut images = Images::default();
        let base = [
            [200, 100, 50, 255], // brightest 200
            [0, 0, 0, 0],
        ];
        let base: Vec<u8> = base.into_iter().flatten().collect();
        let tint = Argb(0xff80_4020);
        let Some(Image::Owned(id)) = images.tinted_glint(tint, &base, [2, 1]) else {
            panic!("a 2x1 glint image");
        };
        let mut out = Vec::new();
        images.collect(&mut out);
        let glint = out
            .iter()
            .find(|data| data.id == id)
            .expect("the tinted glint");
        // 200 * 0x80 / 255 = 100, 200 * 0x40 / 255 = 50, 200 * 0x20 / 255 = 25.
        assert_eq!(glint.rgba, [100, 50, 25, 255, 0, 0, 0, 0]);
        // The same tint is one image, not a new one each frame.
        let again = images.tinted_glint(tint, &base, [2, 1]);
        assert_eq!(again, Some(Image::Owned(id)));
    }

    #[test]
    fn trails_rasterize_once_per_shape_and_keep_their_pixels() {
        let mut images = Images::default();
        let soft = images.trail(TrailTexture::Soft);
        let solid = images.trail(TrailTexture::Solid);
        assert_ne!(soft, solid);
        assert_eq!(images.trail(TrailTexture::Soft), soft);
        let mut out = Vec::new();
        images.collect(&mut out);
        assert_eq!(out.len(), 2);
        for data in &out {
            assert!(data.rgba.chunks(4).any(|pixel| pixel[3] != 0));
        }
    }

    #[test]
    fn built_in_halos_rasterize_and_custom_ones_need_a_source() {
        use super::super::super::core::style::{Falloff, HaloShape};
        let mut images = Images::default();
        let soft = images.halo(&HaloKey::soft(Falloff::Linear), None);
        let Some(Image::Owned(id)) = soft else {
            panic!("a soft halo rasterizes");
        };
        assert_eq!(
            images.halo(&HaloKey::soft(Falloff::Linear), None),
            Some(Image::Owned(id))
        );
        let custom = HaloKey {
            shape: HaloShape::Custom,
            rays: 0,
            thickness100: 0,
            falloff: Falloff::Linear,
            custom: Some("jacaranda:missing_halo".into()),
        };
        assert_eq!(images.halo(&custom, None), None);
    }
}
