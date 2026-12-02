//! Borrowed source pixels, independent of how the renderer stores its sprites.

/// Identifies the sprite contents, not its atlas coordinates or its current frame.
/// The caller assigns one ID per contents in a resource load, and clears the
/// silhouette atlas when replacing them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SpriteId(pub u64);

#[derive(Clone, Copy)]
pub struct RgbaImage<'a> {
    size: [usize; 2],
    stride: usize,
    rgba: &'a [u8],
}

impl<'a> RgbaImage<'a> {
    pub fn new(size: [usize; 2], rgba: &'a [u8]) -> Option<Self> {
        Self::strided(size, size[0].checked_mul(4)?, rgba)
    }

    /// `stride` is in bytes. Padding after the final row need not be present.
    pub fn strided(size: [usize; 2], stride: usize, rgba: &'a [u8]) -> Option<Self> {
        let [w, h] = size;
        let row_bytes = w.checked_mul(4)?;
        if w == 0 || h == 0 || row_bytes > stride {
            return None;
        }
        let end = (h - 1).checked_mul(stride)?.checked_add(row_bytes)?;
        let rgba = rgba.get(..end)?;
        Some(Self { size, stride, rgba })
    }

    pub fn size(self) -> [usize; 2] {
        self.size
    }

    /// Borrow a subrectangle of a PNG sheet or of the CPU color atlas without copying rows.
    pub fn region(self, [x, y]: [usize; 2], [w, h]: [usize; 2]) -> Option<Self> {
        if x.checked_add(w)? > self.size[0] || y.checked_add(h)? > self.size[1] || w == 0 || h == 0
        {
            return None;
        }
        Self::strided([w, h], self.stride, &self.rgba[y * self.stride + x * 4..])
    }

    pub(super) fn alpha(self, x: usize, y: usize) -> u8 {
        self.rgba[y * self.stride + x * 4 + 3]
    }

    pub(super) fn pixels_in(
        self,
        [x0, y0, x1, y1]: [usize; 4],
    ) -> impl Iterator<Item = [u8; 4]> + 'a {
        (y0..y1).flat_map(move |y| {
            let offset = y * self.stride;
            self.rgba[offset + x0 * 4..offset + x1 * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
        })
    }
}

/// The frame at the start of the source (for classification and the palette)
/// and the frame currently displayed (for silhouette alpha). Neither borrows
/// GPU resources. For interpolated animations, use the first of the two frames
/// being blended, as in the reference.
#[derive(Clone, Copy)]
pub struct SpritePixels<'a> {
    size: [usize; 2],
    first: Option<RgbaImage<'a>>,
    current: Option<RgbaImage<'a>>,
    frame: Option<[usize; 2]>,
}

impl<'a> SpritePixels<'a> {
    /// No original image: a positive-sized sprite gets an opaque silhouette.
    pub fn missing(size: [usize; 2]) -> Self {
        Self::from_frames(size, None, None)
    }

    /// A decoded animation sheet and the physical frame index (not its position
    /// in the frame sequence). An invalid frame falls back to the first frame.
    pub fn from_sheet(size: [usize; 2], image: RgbaImage<'a>, index: usize) -> Self {
        let [w, h] = size;
        let [iw, ih] = image.size();
        let first = image.region([0; 2], size);
        let current = if iw > w || ih > h {
            let columns = (iw / w.max(1)).max(1);
            let frame = [(index % columns) * w, (index / columns).saturating_mul(h)];
            Some((frame, image.region(frame, size)))
        } else {
            None
        };
        Self::from_frames(size, first, current)
    }

    /// The first frame and, for an animation, `(identity, current image)`.
    /// Starling's `SpriteAnimation::pixels` already separates its RGBA frames:
    /// use e.g. `[blend.frame, 0]` as the identity and borrow their buffers.
    /// An unavailable current image falls back to the first, without aliasing
    /// its atlas cache key. For still sprites pass `None` for `current`.
    pub fn from_frames(
        size: [usize; 2],
        first: Option<RgbaImage<'a>>,
        current: Option<([usize; 2], Option<RgbaImage<'a>>)>,
    ) -> Self {
        let crop = |image: RgbaImage<'a>| image.region([0; 2], size);
        Self {
            size,
            first: first.and_then(crop),
            current: current.and_then(|(_, image)| image.and_then(crop)),
            frame: current.map(|(frame, _)| frame),
        }
    }

    pub fn size(self) -> [usize; 2] {
        self.size
    }

    pub fn frame(self) -> Option<[usize; 2]> {
        self.frame
    }

    pub(super) fn first(self) -> Option<RgbaImage<'a>> {
        self.first
    }

    pub(super) fn current(self) -> Option<RgbaImage<'a>> {
        self.current.or(self.first)
    }
}

/// A view of the source sprites at one animation time. `pixels` must borrow
/// from this immutable view, and report the same frame identity as `frame`.
/// Override `frame` when looking up the current frame is cheaper than finding
/// its pixels. Sprite dimensions and first-frame pixels stay fixed over the
/// lifetime of a baked quad set.
pub trait SpriteSource {
    fn pixels(&self, sprite: SpriteId) -> SpritePixels<'_>;

    fn frame(&self, sprite: SpriteId) -> Option<[usize; 2]> {
        self.pixels(sprite).frame()
    }
}

/// For captures submitted in packed atlas UVs. `ModelQuad::uv` is already
/// sprite-local, so the adapter at the baked-model boundary does not need this.
pub fn sprite_local_uv(uv: [[f32; 2]; 4], [[u0, v0], [u1, v1]]: [[f32; 2]; 2]) -> [[f32; 2]; 4] {
    let width = (u1 - u0).max(1e-9);
    let height = (v1 - v0).max(1e-9);
    uv.map(|[u, v]| [(u - u0) / width, (v - v0) / height])
}
