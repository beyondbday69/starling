//! Textured quads submitted by the game. Geometry and image identities survive
//! a frame; world rules, item state and simulation stay in the game.

use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use glam::Mat4;

mod pipeline;
mod render;
pub(crate) use pipeline::Depth;
pub(crate) use render::{Gpu, Inputs, Target, View};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// RGBA8 in memory, red in the low byte on the CPU.
    pub color: u32,
    pub uv: [f32; 2],
    pub band: f32,
    /// Separate from the sprite UV: a decal or the vanilla items atlas.
    pub foil_uv: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Material {
    #[default]
    Cutout,
    BodyTranslucent,
    Outline,
    Edge,
    Painted,
    Add,
    AddCulled,
    Premultiplied,
    Glint,
    GuiOutline,
    Shimmer,
    LightBrighten,
    LightFill,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ImageId(u64);

impl ImageId {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for ImageId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Image {
    #[default]
    White,
    EntityAtlas,
    ShimmerBand,
    Owned(ImageId),
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Filter {
    #[default]
    Nearest,
    Linear,
    RepeatLinear,
}

pub struct ImageData<'a> {
    pub id: ImageId,
    pub revision: u64,
    pub size: [u32; 2],
    pub rgba: &'a [u8],
}

/// The order of world-only submissions. GUI draws have submission order and
/// their own per-item depth buffer, not any of these world stages.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Stage {
    #[default]
    Body,
    Outline,
    Glint,
    Brighten,
    Fill,
    Effect,
    Particle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub stage: Stage,
    pub material: Material,
    pub image: Image,
    pub filter: Filter,
    pub model: Mat4,
    pub light: Option<u32>,
    pub color: [f32; 4],
    /// Band center and inverse width. The vertices hold the unshifted phase.
    pub band: Option<[f32; 2]>,
    pub foil: Option<Foil>,
}

impl Default for Draw {
    fn default() -> Self {
        Self {
            stage: Stage::Body,
            material: Material::Cutout,
            image: Image::White,
            filter: Filter::Nearest,
            model: Mat4::IDENTITY,
            light: None,
            color: [1.0; 4],
            band: None,
            foil: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foil {
    pub image: Image,
    pub transform: Mat4,
    pub strength: f32,
}

#[derive(Clone, Default)]
pub struct Batch {
    vertices: Vec<Vertex>,
    runs: Vec<Run>,
}

#[derive(Clone)]
struct Run {
    draw: Draw,
    vertices: Range<u32>,
    retained: Option<Arc<[Vertex]>>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.runs.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub fn mark(&self) -> u32 {
        self.runs.len() as u32
    }

    pub fn quad(&mut self, draw: Draw, quad: [Vertex; 4]) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(quad);
        self.runs.push(Run {
            draw,
            vertices: first..first + 4,
            retained: None,
        });
    }

    /// Extend a run that started at or after `mark`. Do not merge across a
    /// GUI item's draw boundary, even if the two draws have the same state.
    pub fn append_quad(&mut self, mark: u32, draw: Draw, quad: [Vertex; 4]) {
        if self.mark() > mark
            && let Some(run) = self.runs.last_mut()
            && run.retained.is_none()
            && run.draw == draw
        {
            self.vertices.extend(quad);
            run.vertices.end += 4;
        } else {
            self.quad(draw, quad);
        }
    }

    /// A slice in a stable, immutable allocation. A new allocation is a
    /// different mesh even if the old allocation's address is later reused.
    pub fn retained(&mut self, draw: Draw, vertices: Arc<[Vertex]>, range: Range<u32>) {
        if !range.is_empty() {
            debug_assert!(range.start.is_multiple_of(4) && range.end.is_multiple_of(4));
            debug_assert!(range.end as usize <= vertices.len());
            self.runs.push(Run {
                draw,
                vertices: range,
                retained: Some(vertices),
            });
        }
    }
}

#[derive(Default)]
pub struct Frame<'a> {
    pub world: Option<&'a Batch>,
    pub hand: Option<&'a Batch>,
    pub images: &'a [ImageData<'a>],
}

/// An item's draw, interleaved with the normal HUD by its vertex offset: the
/// runs join the item's own `Blend::Depth` pass, under its scissor and against
/// the depth it wrote.
#[derive(Clone)]
pub struct GuiItem {
    /// The HUD's first vertex of the item these runs belong to.
    pub at: u32,
    pub runs: Range<u32>,
}

#[derive(Clone, Default)]
pub struct Gui {
    pub batch: Batch,
    pub items: Vec<GuiItem>,
    pub blur_at: usize,
}

impl Gui {
    /// Close an item that started at `first` (a [`Batch::mark`]) whose first HUD
    /// vertex is `at`.
    pub fn item(&mut self, at: u32, first: u32) {
        let runs = first..self.batch.mark();
        if !runs.is_empty() {
            self.items.push(GuiItem { at, runs });
        }
    }
}
