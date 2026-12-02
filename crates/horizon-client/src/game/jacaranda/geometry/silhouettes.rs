//! A CPU-owned dynamic silhouette atlas. The writer never rewrites a cell in
//! its generation; jobs keep the alpha bytes at the frontier they captured.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed},
    },
};

use super::super::core::{color::Argb, particle::AlphaMask};
use super::sprite::{SpriteId, SpritePixels};

pub const ATLAS_SIZE: usize = 1024;
const PIXELS: usize = ATLAS_SIZE * ATLAS_SIZE;
const MAX_CELL: usize = 256;
const SOLID: usize = 4;
const TEXEL: f32 = 1.0 / ATLAS_SIZE as f32;

type Frame = Option<[usize; 2]>;
type Alpha = Box<[AtomicU8]>;

/// A stable identity for computed images (e.g. a set of equipped armor textures).
/// If the source pixels change, use a new ID or clear the atlas.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PictureId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub bounds: [[f32; 2]; 2],
    pub see_through: bool,
    pub generation: u32,
}

impl Cell {
    pub fn map_uv(self, [u, v]: [f32; 2]) -> [f32; 2] {
        let [[u0, v0], [u1, v1]] = self.bounds;
        [u0 + u * (u1 - u0), v0 + v * (v1 - v0)]
    }
}

/// Entire atlas in row-major RGBA8 (white cell pixels, a transparent border).
/// The revision identifies these bytes even when only a cell was added.
pub struct AtlasPixels<'a> {
    pub rgba: &'a [u8],
    pub generation: u32,
    pub revision: u64,
}

#[derive(Clone, Copy)]
struct Shelf {
    x: usize,
    y: usize,
    height: usize,
}

impl Shelf {
    const FIRST: Self = Self {
        x: SOLID + 1,
        y: 0,
        height: SOLID + 1,
    };

    fn place(&mut self, [w, h]: [usize; 2]) -> Option<[usize; 2]> {
        let [width, height] = [w + 2, h + 2];
        if self.x + width > ATLAS_SIZE {
            self.x = 0;
            self.y += self.height;
            self.height = 0;
        }
        if self.y + height > ATLAS_SIZE {
            return None;
        }
        let origin = [self.x + 1, self.y + 1];
        self.x += width;
        self.height = self.height.max(height);
        Some(origin)
    }

    fn contains(self, x: usize, y: usize) -> bool {
        y < self.y || (y < self.y + self.height && x < self.x)
    }
}

struct Snapshot {
    alpha: Arc<Alpha>,
    shelf: Shelf,
    generation: u32,
}

impl AlphaMask for Snapshot {
    fn alpha(&self, u: f32, v: f32) -> u8 {
        // The source uses truncation, not floor, at the very edge of the atlas.
        let x = ((u * ATLAS_SIZE as f32) as i32) as usize;
        let y = ((v * ATLAS_SIZE as f32) as i32) as usize;
        if x < ATLAS_SIZE && y < ATLAS_SIZE && self.shelf.contains(x, y) {
            self.alpha[y * ATLAS_SIZE + x].load(Relaxed)
        } else {
            0
        }
    }

    fn texel(&self) -> f32 {
        TEXEL
    }

    fn generation(&self) -> u32 {
        self.generation
    }

    fn solid_uv(&self) -> [f32; 2] {
        [SOLID as f32 * 0.5 * TEXEL; 2]
    }
}

pub struct Silhouettes {
    identity: usize,
    generation: u32,
    revision: u64,
    uploaded: u64,
    shelf: Shelf,
    rgba: Vec<[u8; 4]>,
    alpha: Arc<Alpha>,
    snapshot: Option<Arc<dyn AlphaMask>>,
    sprites: HashMap<(SpriteId, Frame), Cell>,
    pictures: HashMap<PictureId, Cell>,
    downsampled: Vec<u8>,
}

impl Default for Silhouettes {
    fn default() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let mut atlas = Self {
            identity: ID.fetch_add(1, Relaxed),
            generation: 0,
            revision: 0,
            uploaded: 0,
            shelf: Shelf::FIRST,
            rgba: vec![[0; 4]; PIXELS],
            alpha: Arc::new(empty_alpha()),
            snapshot: None,
            sprites: HashMap::new(),
            pictures: HashMap::new(),
            downsampled: Vec::new(),
        };
        atlas.paint_solid();
        atlas
    }
}

fn empty_alpha() -> Alpha {
    (0..PIXELS).map(|_| AtomicU8::new(0)).collect()
}

impl Silhouettes {
    pub fn generation(&self) -> u32 {
        self.generation
    }

    pub(super) fn token(&self) -> (usize, u32) {
        (self.identity, self.generation)
    }

    /// Invalidate old cells on resource reload or when the shelf allocator
    /// runs out of space. Old jobs continue to sample their old atlas.
    pub fn clear(&mut self) {
        self.sprites.clear();
        self.pictures.clear();
        self.snapshot = None;
        self.rgba.fill([0; 4]);
        if let Some(alpha) = Arc::get_mut(&mut self.alpha) {
            for pixel in alpha.iter_mut() {
                *pixel.get_mut() = 0;
            }
        } else {
            self.alpha = Arc::new(empty_alpha());
        }
        self.generation = self.generation.wrapping_add(1);
        self.shelf = Shelf::FIRST;
        self.paint_solid();
    }

    pub fn cell(&mut self, id: SpriteId, sprite: SpritePixels<'_>) -> Option<Cell> {
        let key = (id, sprite.frame());
        if let Some(&cell) = self.sprites.get(&key) {
            return Some(cell);
        }
        let size = sprite.size();
        let input = sprite.current().map(|image| move |x, y| image.alpha(x, y));
        let cell = self.insert(size, input)?;
        self.sprites.insert(key, cell);
        Some(cell)
    }

    pub fn picture(
        &mut self,
        id: PictureId,
        size: [usize; 2],
        alpha: impl FnMut(usize, usize) -> u8,
    ) -> Option<Cell> {
        if let Some(&cell) = self.pictures.get(&id) {
            return Some(cell);
        }
        let cell = self.insert(size, Some(alpha))?;
        self.pictures.insert(id, cell);
        Some(cell)
    }

    /// Borrow the last published CPU pixels for upload (also when nothing is dirty,
    /// e.g. when a device recreates the texture).
    pub fn pixels(&self) -> AtlasPixels<'_> {
        AtlasPixels {
            rgba: self.rgba.as_flattened(),
            generation: self.generation,
            revision: self.revision,
        }
    }

    pub fn upload_view(&self) -> Option<AtlasPixels<'_>> {
        (self.uploaded != self.revision).then(|| self.pixels())
    }

    /// Call after staging the bytes from `upload_view`; a stale revision must
    /// not hide inserts made since that upload.
    pub fn mark_uploaded(&mut self, revision: u64) {
        if self.revision == revision {
            self.uploaded = revision;
        }
    }

    /// A cheap worker handle, reused until the atlas changes. Within a
    /// generation, bytes behind its captured shelf never change and future
    /// cells aren't visible. No atlas-sized copy on insertion or capture.
    pub fn snapshot(&mut self) -> Arc<dyn AlphaMask> {
        self.snapshot
            .get_or_insert_with(|| {
                Arc::new(Snapshot {
                    alpha: Arc::clone(&self.alpha),
                    shelf: self.shelf,
                    generation: self.generation,
                })
            })
            .clone()
    }

    /// Reserve a generation for a complete mesh, in order of first use. The
    /// descriptors must be for distinct sprite/frame keys; they are placed in
    /// the same order by `cell`. This avoids handing out a mesh whose first
    /// UVs were invalidated halfway through its capture.
    pub(super) fn prepare_sprites(
        &mut self,
        sprites: impl Iterator<Item = (SpriteId, Frame, [usize; 2])> + Clone,
    ) -> Option<()> {
        let mut shelf = self.shelf;
        if sprites.clone().all(|(id, frame, size)| {
            self.sprites.contains_key(&(id, frame)) || fits(&mut shelf, size)
        }) {
            return Some(());
        }
        let mut shelf = Shelf::FIRST;
        if sprites.clone().all(|(_, _, size)| fits(&mut shelf, size)) {
            self.clear();
            Some(())
        } else {
            None
        }
    }

    fn insert(
        &mut self,
        size: [usize; 2],
        alpha: Option<impl FnMut(usize, usize) -> u8>,
    ) -> Option<Cell> {
        let (step, [w, h]) = layout(size)?;
        self.downsampled.resize(w * h, 255);
        let mut see_through = false;
        if let Some(mut alpha) = alpha {
            let [sw, sh] = size;
            for (index, dest) in self.downsampled.iter_mut().enumerate() {
                let x = (index % w) * step;
                let y = (index / w) * step;
                let mut peak = 0;
                for sy in y..y + step.min(sh - y) {
                    for sx in x..x + step.min(sw - x) {
                        let pixel = alpha(sx, sy);
                        see_through |= pixel < 250;
                        peak = peak.max(pixel);
                    }
                }
                *dest = peak;
            }
        } else {
            self.downsampled.fill(255);
        }

        let [x, y] = match self.shelf.place([w, h]) {
            Some(origin) => origin,
            None => {
                self.clear();
                self.shelf
                    .place([w, h])
                    .expect("downsampled cell fits a fresh atlas")
            }
        };
        for (dy, row) in self.downsampled.chunks_exact(w).enumerate() {
            let start = (y + dy) * ATLAS_SIZE + x;
            for (dx, &a) in row.iter().enumerate() {
                let i = start + dx;
                self.rgba[i] = [255, 255, 255, a];
                self.alpha[i].store(a, Relaxed);
            }
        }
        self.changed();
        Some(Cell {
            bounds: [[x, y], [x + w, y + h]].map(|p| p.map(|i| i as f32 * TEXEL)),
            see_through,
            generation: self.generation,
        })
    }

    fn paint_solid(&mut self) {
        for y in 0..SOLID {
            for x in 0..SOLID {
                let i = y * ATLAS_SIZE + x;
                self.rgba[i] = [255; 4];
                self.alpha[i].store(255, Relaxed);
            }
        }
        self.changed();
    }

    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.snapshot = None;
    }
}

fn layout([w, h]: [usize; 2]) -> Option<(usize, [usize; 2])> {
    if w == 0 || h == 0 {
        return None;
    }
    let mut step = 1;
    while w / step > MAX_CELL || h / step > MAX_CELL {
        step *= 2;
    }
    // The floor in the loop above and the ceiling here are intentional:
    // an odd remainder can leave one extra texel along the longest axis.
    Some((step, [w.div_ceil(step), h.div_ceil(step)]))
}

fn fits(shelf: &mut Shelf, size: [usize; 2]) -> bool {
    layout(size).is_none_or(|(_, size)| shelf.place(size).is_some())
}

/// Pick the first frame's strongest hue cluster, or its neutral average.
/// Pixels below half alpha are not color samples.
pub fn vivid_color(sprite: SpritePixels<'_>) -> Argb {
    let Some(image) = sprite.first() else {
        return Argb::TRANSPARENT;
    };
    let [w, h] = image.size();
    let mut weight = [0.0; 24];
    let mut rgb = [[0.0; 3]; 24];
    let mut grey = 0.0;
    let mut grey_rgb = [0u64; 3];
    let mut grey_count = 0;
    for [r, g, b, a] in image.pixels_in([0, 0, w, h]) {
        if a < 128 {
            continue;
        }
        let [hue, saturation, value] = Argb(u32::from_be_bytes([a, r, g, b])).to_hsv();
        if saturation >= 0.18 && value >= 0.15 {
            let bin = ((hue * 24.0) as usize).min(23);
            let wgt = saturation * (0.4 + value);
            weight[bin] += wgt;
            for (out, channel) in rgb[bin].iter_mut().zip([r, g, b]) {
                *out += f32::from(channel) * wgt;
            }
        } else {
            grey += 0.35;
            grey_count += 1;
            for (out, channel) in grey_rgb.iter_mut().zip([r, g, b]) {
                *out += u64::from(channel);
            }
        }
    }
    let around = |i: usize| weight[i] + 0.5 * (weight[(i + 23) % 24] + weight[(i + 1) % 24]);
    let mut best = 0;
    for i in 1..24 {
        if around(i) > around(best) {
            best = i;
        }
    }
    if weight[best] > 0.5 && weight[best] >= grey * 0.25 {
        let [r, g, b] = rgb[best].map(|sum| (sum / weight[best]).round() as i32);
        Argb::of(255, r, g, b)
    } else if grey_count > 0 {
        let [r, g, b] = grey_rgb.map(|sum| (sum / grey_count) as i32);
        Argb::of(255, r, g, b)
    } else {
        Argb::TRANSPARENT
    }
}

#[cfg(test)]
mod tests {
    use super::super::RgbaImage;
    use super::*;

    #[test]
    fn packs_white_silhouettes_with_padding_and_max_alpha_downsampling() {
        let mut atlas = Silhouettes::default();
        let mask = atlas.snapshot();
        let [u, v] = mask.solid_uv();
        assert_eq!(mask.alpha(u, v), 255);
        let revision = atlas.upload_view().unwrap().revision;
        atlas.mark_uploaded(revision);
        assert!(atlas.upload_view().is_none());

        let mut rgba = [[7, 7, 7, 255]; 513];
        rgba[0][3] = 101;
        rgba[512][3] = 5;
        let image = RgbaImage::new([513, 1], rgba.as_flattened()).unwrap();
        let sprite = SpritePixels::from_sheet([513, 1], image, 0);
        let cell = atlas.cell(SpriteId(1), sprite).unwrap();
        assert_eq!(
            cell.bounds,
            [[6.0, 1.0], [263.0, 2.0]].map(|p| p.map(|n| n / 1024.0))
        );
        assert!(cell.see_through); // Even if a weak texel shares an opaque destination.
        let view = atlas.upload_view().unwrap();
        let at = |x: usize, y: usize| {
            let start = (y * 1024 + x) * 4;
            &view.rgba[start..start + 4]
        };
        assert_eq!(at(5, 1), [0, 0, 0, 0]);
        assert_eq!(at(6, 1), [255, 255, 255, 255]);
        assert_eq!(at(262, 1), [255, 255, 255, 5]);
        assert_eq!(at(263, 1), [0, 0, 0, 0]);
        atlas.mark_uploaded(revision); // Don't acknowledge stale bytes.
        assert!(atlas.upload_view().is_some());

        let picture = atlas
            .picture(PictureId(1), [1, 513], |_, y| if y == 1 { 176 } else { 9 })
            .unwrap();
        let mask = atlas.snapshot();
        let [u0, v0] = picture.bounds[0];
        assert!(picture.see_through);
        assert_eq!(mask.alpha(u0, v0), 176);
        assert_eq!(mask.alpha(u0, v0 + mask.texel() * 256.0), 9);
        assert_eq!(
            atlas.picture(PictureId(1), [0, 0], |_, _| panic!(
                "cached picture sampled"
            )),
            Some(picture)
        );
        assert_eq!(atlas.cell(SpriteId(1), sprite), Some(cell));
        let missing = atlas
            .cell(SpriteId(2), SpritePixels::missing([1, 1]))
            .unwrap();
        let [u, v] = missing.bounds[0];
        assert!(!missing.see_through);
        assert_eq!(atlas.snapshot().alpha(u, v), 255);
        assert!(
            atlas
                .cell(SpriteId(3), SpritePixels::missing([0, 1]))
                .is_none()
        );
    }

    #[test]
    fn worker_snapshots_do_not_observe_appended_or_reused_cells() {
        let mut atlas = Silhouettes::default();
        let first = atlas.picture(PictureId(1), [256, 256], |_, _| 87).unwrap();
        let old = atlas.snapshot();
        assert!(Arc::ptr_eq(&old, &atlas.snapshot()));
        let second = atlas.picture(PictureId(2), [256, 256], |_, _| 20).unwrap();
        let [u2, v2] = second.bounds[0];
        assert_eq!(old.alpha(u2, v2), 0);
        let later = atlas.snapshot();
        assert_eq!(later.alpha(u2, v2), 20);
        // Three 256px cells fit on each of three shelves. The tenth
        // insert clears the real 1024x1024 atlas, not a test capacity.
        for id in 3..=9 {
            atlas.picture(PictureId(id), [256, 256], |_, _| 10).unwrap();
        }
        let replacement = atlas
            .picture(PictureId(10), [256, 256], |_, _| 248)
            .unwrap();
        let [u, v] = first.bounds[0];
        let current = atlas.snapshot();
        assert_eq!(replacement.bounds, first.bounds);
        assert_eq!(current.generation(), 1);
        assert_eq!(atlas.generation(), replacement.generation);
        assert_eq!(current.alpha(u, v), 248);
        assert_eq!(current.alpha(u2, v2), 0);
        assert_eq!(old.generation(), 0);
        assert_eq!(old.alpha(u, v), 87);
        assert_eq!(later.alpha(u2, v2), 20);
        assert_eq!(current.alpha(1.0, v), 0);
    }

    #[test]
    fn palette_prefers_a_weighted_hue_then_falls_back_to_neutral_texels() {
        let color = |pixels: &[[u8; 4]]| {
            let size = [pixels.len(), 1];
            vivid_color(SpritePixels::from_sheet(
                size,
                RgbaImage::new(size, pixels.as_flattened()).unwrap(),
                0,
            ))
        };
        assert_eq!(
            color(&[
                [255, 0, 0, 128],
                [200, 0, 0, 255],
                [96, 96, 96, 255],
                [0, 0, 255, 127]
            ]),
            Argb(0xffe6_0000)
        );
        assert_eq!(
            color(&[[255, 0, 0, 127], [20, 20, 20, 255], [51, 51, 51, 255]]),
            Argb(0xff23_2323)
        );
        assert_eq!(color(&[[80, 80, 80, 0]]), Argb::TRANSPARENT);
        assert_eq!(
            vivid_color(SpritePixels::missing([16, 16])),
            Argb::TRANSPARENT
        );
    }
}
