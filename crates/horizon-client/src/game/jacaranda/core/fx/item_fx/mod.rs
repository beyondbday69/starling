//! View-dependent quads for cutout sheets, solid shells, and attached effects.

mod backdrops;
mod glow;
mod groups;
mod outside;
mod projection;
mod ribbons;
mod rims;

use super::super::{
    color::Argb,
    style::{ColorAnimation, Outline, OutlineMode, Space, Style, color_animator},
};
use super::{
    FxFrame, FxQuad, FxSink, FxTexture, Material, Mesh, OutlineTone,
    math::{Vec3, dot, length, sub},
};
use backdrops::Backdrops;
use glow::GlowScratch;
use groups::{Grids, Parts};
use outside::Outside;
use projection::{OutlineDepth, Screen};
use ribbons::Ends;

pub use backdrops::GlyphReach;

const FILLED_ALPHA: u8 = 26;
const EDGE_INSET: f32 = 0.0012;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct FxParts(u8);

impl FxParts {
    pub const GLOW: Self = Self(1);
    pub const HALO: Self = Self(2);
    pub const OUTLINE: Self = Self(4);
    pub const GLYPHS: Self = Self(8);
    pub const ALL: Self = Self(15);

    pub const fn empty(self) -> bool {
        self.0 == 0
    }
    pub const fn contains(self, part: Self) -> bool {
        self.0 & part.0 == part.0
    }
    pub const fn union(self, parts: Self) -> Self {
        Self(self.0 | parts.0)
    }
    pub const fn without(self, parts: Self) -> Self {
        Self(self.0 & !parts.0)
    }
}

impl std::ops::BitOr for FxParts {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl std::ops::BitAnd for FxParts {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

/// The per-instance cache key and optional contour kept with retained geometry.
#[derive(Clone, Copy, Default)]
pub struct GlyphView<'a> {
    pub key: Option<&'a str>,
    pub reach: Option<GlyphReach>,
}

pub struct ItemFx {
    pub smooth_edges: bool,
    parts: Parts,
    grids: Grids,
    screen: Screen,
    outside: Outside,
    gaps: Gaps,
    ends: Ends,
    drawn: Vec<bool>,
    glow: GlowScratch,
    backdrops: Backdrops,
}

impl Default for ItemFx {
    fn default() -> Self {
        Self {
            smooth_edges: true,
            parts: Parts::default(),
            grids: Grids::default(),
            screen: Screen::default(),
            outside: Outside::default(),
            gaps: Gaps::default(),
            ends: Ends::default(),
            drawn: Vec::new(),
            glow: GlowScratch::default(),
            backdrops: Backdrops::default(),
        }
    }
}

impl ItemFx {
    pub fn timed_parts(look: &Style) -> FxParts {
        let mut parts = FxParts::GLYPHS;
        if look.glow.animation != ColorAnimation::None || look.glow.pulse > 0.0 {
            parts = parts | FxParts::GLOW;
        }
        if look.halo.animation != ColorAnimation::None
            || look.halo.pulse > 0.0
            || look.halo.spin != 0.0
        {
            parts = parts | FxParts::HALO;
        }
        parts
    }

    pub fn draw(&mut self, mesh: &mut Mesh, look: &Style, frame: &FxFrame, sink: &mut dyn FxSink) {
        self.draw_parts(mesh, look, frame, sink, FxParts::ALL);
    }

    pub fn draw_parts(
        &mut self,
        mesh: &mut Mesh,
        look: &Style,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
        parts: FxParts,
    ) {
        self.draw_parts_with_reach(mesh, look, frame, sink, parts, GlyphView::default());
    }

    pub fn draw_parts_with_reach(
        &mut self,
        mesh: &mut Mesh,
        look: &Style,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
        parts: FxParts,
        glyph_view: GlyphView<'_>,
    ) {
        if mesh.is_empty() || parts.empty() {
            return;
        }
        let outlined = frame.outline && look.outline.enabled && look.outline.opacity > 0.0;
        let outline = outlined && parts.contains(FxParts::OUTLINE);
        let glow = parts.contains(FxParts::GLOW)
            && frame.glow
            && look.glow.enabled
            && look.glow.intensity > 0.0;
        let halo = parts.contains(FxParts::HALO)
            && frame.halo
            && look.halo.enabled
            && look.halo.intensity > 0.0;
        let width = look.outline.width / 16.0;
        let allowance = if outlined {
            width * (1.0 + look.outline.depth) + 0.125 + projection::FAR_GAP
        } else {
            0.0
        };
        if outline || glow {
            // The reference retains the last outline's closing width for a
            // timed glow-only pass, including the initial default on workers.
            if outline {
                self.gaps = Gaps::outline(width, frame.worn);
            }
            self.parts.prepare(mesh, frame);
            self.outside.reset();
            if frame.view_known {
                self.screen.build(mesh, frame);
                self.screen.depths(mesh, frame);
            }
            let mut view = View {
                mesh,
                frame,
                parts: &self.parts,
                screen: &self.screen,
                outside: &mut self.outside,
                gaps: self.gaps,
            };
            let mut outline_depth: OutlineDepth = projection::empty_outline_depth();
            let record_depth = outline && (glow || halo) && frame.view_known && frame.eye_known;
            if outline {
                let mut emit = |quad: FxQuad| {
                    if record_depth {
                        self.screen
                            .note_outline(&mut outline_depth, &quad.xyz, frame);
                    }
                    sink.quad(quad);
                };
                let edge = if self.smooth_edges && frame.view_known && frame.eye_known {
                    pixels(mesh, frame, 1.0).min(width)
                } else {
                    0.0
                };
                let mut ink = OutlineInk::new(mesh, frame, &look.outline, edge, &mut emit);
                rims::draw(&mut view, &mut self.grids, &mut self.drawn, &mut ink);
                ribbons::draw(&mut view, &mut self.ends, &mut ink);
            }
            if glow {
                let depth = record_depth.then_some(&outline_depth);
                let light = glow::LightDepth {
                    outline: depth,
                    reach: if record_depth { 0.0 } else { allowance },
                };
                self.glow
                    .draw(&mut view, &mut self.grids, look, light, sink);
            }
        }
        if halo {
            self.backdrops
                .halo(mesh, &look.halo, frame, sink, allowance);
        }
        if parts.contains(FxParts::GLYPHS)
            && frame.glyphs
            && look.glyphs.enabled
            && look.glyphs.space == Space::Attached
            && look.glyphs.opacity > 0.0
        {
            self.backdrops.glyphs(
                mesh,
                &look.glyphs,
                frame,
                sink,
                glyph_view.key,
                glyph_view.reach,
            );
        }
    }

    pub fn measure_glyph_reach(&mut self, mesh: &Mesh, frame: &FxFrame) -> GlyphReach {
        self.backdrops.measure_glyph_reach(mesh, frame)
    }
}

#[derive(Clone, Copy)]
struct Gaps {
    outside: f32,
    band_half: f32,
}

impl Default for Gaps {
    fn default() -> Self {
        Self {
            outside: 0.0625,
            band_half: 0.0,
        }
    }
}

impl Gaps {
    fn outline(w: f32, worn: bool) -> Self {
        let outside = if worn { (2.0 * w).max(0.0625) } else { 2.0 * w };
        Self {
            outside,
            band_half: w * 0.5,
        }
    }
}

struct View<'a> {
    mesh: &'a Mesh,
    frame: &'a FxFrame,
    parts: &'a Parts,
    screen: &'a Screen,
    outside: &'a mut Outside,
    gaps: Gaps,
}

impl View<'_> {
    fn covered(&self, point: Vec3, ignore: Option<usize>) -> bool {
        self.screen.covered(self.mesh, self.frame, point, |q| {
            ignore.is_some_and(|g| self.parts.owns(g, q))
        })
    }
}

struct OutlineInk<'a> {
    look: &'a Outline,
    frame: &'a FxFrame,
    sink: &'a mut dyn FxSink,
    width: f32,
    edge: f32,
    origin: [f32; 2],
    size: [f32; 2],
    gradient: bool,
    glint: bool,
    flat: Option<Argb>,
}

impl<'a> OutlineInk<'a> {
    fn new(
        mesh: &Mesh,
        frame: &'a FxFrame,
        look: &'a Outline,
        edge: f32,
        sink: &'a mut dyn FxSink,
    ) -> Self {
        let gradient = look.mode == OutlineMode::Gradient;
        let flat = (!gradient && look.animation != ColorAnimation::Shimmer).then(|| {
            color_animator::at(
                &look.colors,
                look.axis,
                false,
                look.animation,
                look.speed,
                [0.0; 2],
                frame.time,
            )
            .mul_alpha(look.opacity)
        });
        let [x, y, _] = mesh.min();
        let [w, h, _] = sub(mesh.max(), mesh.min());
        Self {
            look,
            frame,
            sink,
            width: look.width / 16.0,
            edge,
            origin: [x, y],
            size: [w.max(1.0e-4), h.max(1.0e-4)],
            gradient,
            glint: look.mode == OutlineMode::Glint || look.glint,
            flat,
        }
    }

    fn subdivisions(&self) -> usize {
        let animation = self.look.animation;
        if matches!(animation, ColorAnimation::Shimmer | ColorAnimation::Rainbow) {
            6
        } else if !self.gradient {
            1
        } else if animation == ColorAnimation::Scroll {
            6
        } else if self.look.colors.stops().len() <= 2 {
            1
        } else {
            (self.look.colors.stops().len() + 1).min(6)
        }
    }

    fn paint(
        &mut self,
        material: Material,
        xyz: [Vec3; 4],
        uv: [[f32; 2]; 4],
        points: [Vec3; 4],
        normal: Vec3,
    ) {
        let xy = points.map(|p| std::array::from_fn(|i| (p[i] - self.origin[i]) / self.size[i]));
        let edge = material == Material::OutlineEdge;
        let colors = xy.map(|coords| {
            let c = self.flat.unwrap_or_else(|| {
                let o = self.look;
                color_animator::at(
                    &o.colors,
                    o.axis,
                    self.gradient,
                    o.animation,
                    o.speed,
                    coords,
                    self.frame.time,
                )
                .mul_alpha(o.opacity)
            });
            if edge { c.mul_alpha(0.5) } else { c }
        });
        let alpha = if edge {
            self.look.opacity * 0.5
        } else {
            self.look.opacity
        };
        let uv = if material == Material::OutlineGlint {
            uv
        } else {
            [self.frame.mask().solid_uv(); 4]
        };
        self.sink.quad(FxQuad {
            material,
            texture: FxTexture::Silhouette,
            xyz,
            uv,
            colors,
            normal,
            tone: Some(OutlineTone { xy, alpha }),
        });
    }
}

fn pixels(mesh: &Mesh, frame: &FxFrame, count: f32) -> f32 {
    if frame.pixel <= 0.0 || !frame.eye_known {
        0.0
    } else {
        near_depth(mesh.center(), frame).max(0.0) * frame.pixel * count
    }
}

fn screen_size(mesh: &Mesh, frame: &FxFrame) -> f32 {
    let one = pixels(mesh, frame, 1.0);
    if one > 0.0 {
        mesh.size() / one
    } else {
        1_000_000.0
    }
}

fn near_depth(point: Vec3, frame: &FxFrame) -> f32 {
    dot(sub(point, frame.eye), frame.forward)
}

fn nearer_than_near(point: Vec3, frame: &FxFrame) -> bool {
    frame.near > 0.0 && frame.eye_known && near_depth(point, frame) < frame.near
}

fn corners(lo: Vec3, hi: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        std::array::from_fn(|axis| {
            if i & (1 << axis) == 0 {
                lo[axis]
            } else {
                hi[axis]
            }
        })
    })
}

fn farthest_corner(mesh: &Mesh, frame: &FxFrame) -> f32 {
    corners(mesh.min(), mesh.max())
        .into_iter()
        .map(|p| {
            if frame.eye_known {
                length(sub(p, frame.eye))
            } else {
                dot(p, frame.ray)
            }
        })
        .fold(-f32::MAX, f32::max)
}

#[cfg(test)]
mod tests;
