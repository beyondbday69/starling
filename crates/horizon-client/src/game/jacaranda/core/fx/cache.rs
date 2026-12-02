//! Owner-thread LRU of CPU effect geometry. Deferred draws retain an `Arc<Kept>`;
//! eviction or a new build never changes geometry already handed to a draw.

use std::{mem, ops::Range, sync::Arc};

use indexmap::IndexMap;

use super::super::color::Argb;
use super::super::style::{
    ColorAnimation, GradientAxis, Outline, OutlineMode, Space, Style, color_animator,
};
use super::math::{dot, length, sub};
use super::{FxFrame, FxParts, FxQuad, FxSink, GlyphReach, ItemFx, Mesh, Where};

const MAX_ENTRIES: usize = 384;
const MAX_SPARES: usize = 16;
const STALE_LIMIT: f32 = 2.0;

#[derive(Default)]
pub struct FxCache {
    entries: IndexMap<Arc<str>, Entry>,
    spares: Vec<KeptBuffers>,
    frame: u64,
    access: u64,
    generation: u64,
}

struct Entry {
    kept: Arc<Kept>,
    handed: Option<u64>,
    access: u64,
    revision: u64,
}

/// Prevents a queued rebuild from undoing a later synchronous capture or clear.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct RefreshStamp {
    generation: u64,
    revision: Option<u64>,
}

impl FxCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.entries.clear();
        self.spares.clear();
    }

    /// Call before installing worker completions and drawing the new frame.
    pub fn new_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub fn find(
        &mut self,
        id: &str,
        mesh: &Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
    ) -> Option<Arc<Kept>> {
        self.lookup(id, mesh, look, parts, epoch, |kept| {
            if fixed_view(frame) {
                frame.view_known && kept.same_fixed_view(frame)
            } else {
                kept.staleness(mesh, frame) <= 1.0
            }
        })
    }

    /// A perspective view may temporarily draw stale geometry while rebuilding.
    pub fn stale(
        &mut self,
        id: &str,
        mesh: &Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
    ) -> Option<Arc<Kept>> {
        self.lookup(id, mesh, look, parts, epoch, |kept| {
            kept.staleness(mesh, frame) <= STALE_LIMIT
        })
    }

    fn lookup(
        &mut self,
        id: &str,
        mesh: &Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        view_fits: impl FnOnce(&Kept) -> bool,
    ) -> Option<Arc<Kept>> {
        let entry = self.entries.get_mut(id)?;
        self.access += 1;
        entry.access = self.access;
        let kept = &entry.kept;
        if !Arc::ptr_eq(&kept.look, look)
            || kept.parts != parts
            || kept.epoch != epoch
            || kept.shape != mesh.shape_hash()
            || !view_fits(kept)
        {
            return None;
        }
        entry.handed = Some(self.frame);
        Some(Arc::clone(kept))
    }

    /// Replays a fresh hit to an immediate sink at the current animation time.
    pub fn replay(
        &mut self,
        id: &str,
        mesh: &Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
    ) -> bool {
        let Some(kept) = self.find(id, mesh, look, parts, epoch, frame) else {
            return false;
        };
        kept.replay(frame.time, sink);
        true
    }

    /// Draws once to the sink and, for a known view, installs the same geometry
    /// in the cache. The returned handle can also supply reach to a glyph pass.
    pub fn record(
        &mut self,
        id: &str,
        fx: &mut ItemFx,
        mesh: &mut Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
    ) -> Option<Arc<Kept>> {
        if !cacheable(frame) {
            fx.draw_parts(mesh, look, frame, sink, parts);
            return None;
        }
        let id = if let Some((id, old)) = self.entries.swap_remove_entry(id) {
            self.retire(old);
            id
        } else {
            Arc::from(id)
        };
        let kept = Arc::new(Kept::capture(
            &mut self.spare(),
            fx,
            mesh,
            look,
            parts,
            epoch,
            frame,
            Some(sink),
        ));
        self.put(id, Arc::clone(&kept), Some(self.frame));
        Some(kept)
    }

    pub(super) fn stamp(&self, id: &str) -> RefreshStamp {
        RefreshStamp {
            generation: self.generation,
            revision: self.entries.get(id).map(|entry| entry.revision),
        }
    }

    pub(super) fn install(
        &mut self,
        id: Arc<str>,
        kept: Kept,
        stamp: RefreshStamp,
        epoch: u32,
    ) -> bool {
        if kept.epoch != epoch || stamp != self.stamp(&id) {
            self.recycle(kept.buffers);
            return false;
        }
        self.put(id, Arc::new(kept), None);
        true
    }

    fn put(&mut self, id: Arc<str>, kept: Arc<Kept>, handed: Option<u64>) {
        self.access += 1;
        let entry = Entry {
            kept,
            handed,
            access: self.access,
            revision: self.access,
        };
        if let Some(old) = self.entries.insert(id, entry) {
            self.retire(old);
        } else if self.entries.len() > MAX_ENTRIES {
            // Scan the small, dense table only on admission, not on every hit.
            let oldest = self
                .entries
                .values()
                .enumerate()
                .min_by_key(|(_, e)| e.access)
                .map(|(i, _)| i)
                .expect("the cache is over capacity");
            let (_, old) = self
                .entries
                .swap_remove_index(oldest)
                .expect("the LRU entry exists");
            self.retire(old);
        }
    }

    fn retire(&mut self, entry: Entry) {
        if entry.handed != Some(self.frame)
            && let Ok(kept) = Arc::try_unwrap(entry.kept)
        {
            self.recycle(kept.buffers);
        }
    }

    pub(super) fn spare(&mut self) -> KeptBuffers {
        self.spares.pop().unwrap_or_default()
    }

    pub(super) fn recycle(&mut self, mut buffers: KeptBuffers) {
        if self.spares.len() < MAX_SPARES {
            buffers.clear();
            self.spares.push(buffers);
        }
    }
}

fn fixed_view(frame: &FxFrame) -> bool {
    frame.context == Where::Gui && !frame.eye_known
}

pub(super) fn cacheable(frame: &FxFrame) -> bool {
    frame.view_known && (frame.eye_known || fixed_view(frame))
}

/// One immutable CPU capture, including the inputs used to validate it.
pub struct Kept {
    shape: i64,
    look: Arc<Style>,
    parts: FxParts,
    epoch: u32,
    forward: [f32; 3],
    eye: Option<[f32; 3]>,
    up: [f32; 3],
    glyph_reach: Option<GlyphReach>,
    buffers: KeptBuffers,
}

#[derive(Default)]
pub(super) struct KeptBuffers {
    quads: Vec<FxQuad>,
    runs: Vec<Range<usize>>,
    shimmer: Vec<[Argb; 4]>,
}

impl KeptBuffers {
    fn clear(&mut self) {
        self.quads.clear();
        self.runs.clear();
        self.shimmer.clear();
    }

    fn push(&mut self, mut quad: FxQuad) {
        if !quad.material.is_outline() || quad.tone.is_some_and(|tone| tone.alpha < 0.0) {
            quad.tone = None;
        }
        let index = self.quads.len();
        if self
            .quads
            .last()
            .is_some_and(|last| last.material == quad.material && last.texture == quad.texture)
        {
            self.runs
                .last_mut()
                .expect("the previous quad has a run")
                .end = index + 1;
        } else {
            self.runs.push(index..index + 1);
        }
        self.quads.push(quad);
    }

    fn prepare_shimmer(&mut self, outline: &Outline) {
        if outline.animation == ColorAnimation::Shimmer {
            let across = outline.mode == OutlineMode::Gradient;
            self.shimmer.extend(self.quads.iter().map(|quad| {
                quad.tone.map_or([Argb::TRANSPARENT; 4], |tone| {
                    tone.xy.map(|xy| {
                        color_animator::at(
                            &outline.colors,
                            outline.axis,
                            across,
                            ColorAnimation::None,
                            outline.speed,
                            xy,
                            0.0,
                        )
                    })
                })
            }));
        }
    }
}

impl Kept {
    /// Builds a detached capture (e.g. for a fixed GUI layer) and optionally
    /// reuses the buffers of an earlier, exclusively owned capture.
    pub fn build(
        fx: &mut ItemFx,
        into: Option<Self>,
        mesh: &mut Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
    ) -> Self {
        let mut buffers = into.map_or_else(KeptBuffers::default, |kept| kept.buffers);
        Self::capture(&mut buffers, fx, mesh, look, parts, epoch, frame, None)
    }

    pub(super) fn capture(
        buffers: &mut KeptBuffers,
        fx: &mut ItemFx,
        mesh: &mut Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
        mut forward_to: Option<&mut dyn FxSink>,
    ) -> Self {
        buffers.clear();
        let shape = mesh.shape_hash();
        fx.draw_parts(
            mesh,
            look,
            frame,
            &mut |quad: FxQuad| {
                if let Some(sink) = &mut forward_to {
                    buffers.push(quad.clone());
                    sink.quad(quad);
                } else {
                    buffers.push(quad);
                }
            },
            parts,
        );
        let glyph_reach = (look.glyphs.enabled
            && look.glyphs.space == Space::Attached
            && frame.view_known
            && frame.eye_known)
            .then(|| fx.measure_glyph_reach(mesh, frame));
        buffers.prepare_shimmer(&look.outline);
        Self {
            shape,
            look: Arc::clone(look),
            parts,
            epoch,
            forward: frame.forward,
            eye: frame.eye_known.then_some(frame.eye),
            up: frame.up,
            glyph_reach,
            buffers: mem::take(buffers),
        }
    }

    pub fn quads(&self) -> &[FxQuad] {
        &self.buffers.quads
    }

    /// Quad ranges in emission order. The first quad of each range carries the
    /// material and texture key shared by that run.
    pub fn runs(&self) -> &[Range<usize>] {
        &self.buffers.runs
    }

    pub fn glyph_reach(&self) -> Option<GlyphReach> {
        self.glyph_reach
    }

    fn same_fixed_view(&self, frame: &FxFrame) -> bool {
        self.eye.is_none()
            && sub(self.forward, frame.forward)
                .into_iter()
                .chain(sub(self.up, frame.up))
                .map(f32::abs)
                .sum::<f32>()
                < 1e-4
    }

    /// Perspective view error, in units of the fresh-hit tolerance. An unknown
    /// or invalid perspective returns `f32::MAX`.
    pub fn staleness(&self, mesh: &Mesh, frame: &FxFrame) -> f32 {
        let Some(eye) = self.eye else { return f32::MAX };
        if !frame.view_known || !frame.eye_known || !frame.pixel.is_finite() || frame.pixel <= 0.0 {
            return f32::MAX;
        }
        let depth = dot(sub(mesh.center(), frame.eye), frame.forward);
        if !depth.is_finite() || depth <= 1e-4 {
            return f32::MAX;
        }
        let projected_size = mesh.size().max(1e-4) / (depth * frame.pixel);
        let tolerance = (4.0 / projected_size).clamp(0.002, 0.08);
        let facing = dot(self.forward, frame.forward);
        let moved = length(sub(frame.eye, eye));
        if !facing.is_finite() || !moved.is_finite() {
            return f32::MAX;
        }
        let turn = (2.0 * (1.0 - facing)).max(0.0).sqrt();
        (turn / tolerance).max(moved / (tolerance * depth))
    }

    /// The unanimated, unscaled base colors of a shimmer outline quad. The
    /// renderer can combine them with the quad's tone alpha and band position.
    pub fn shimmer_base(&self, quad: usize) -> Option<[Argb; 4]> {
        self.quads().get(quad)?.tone?;
        self.buffers.shimmer.get(quad).copied()
    }

    pub fn tones(&self, time: f32) -> Tones<'_> {
        let outline = &self.look.outline;
        let mode = match outline.animation {
            ColorAnimation::None => ToneMode::Keep,
            ColorAnimation::Shimmer => {
                ToneMode::Band(color_animator::shimmer_center(outline.speed, time))
            }
            _ if outline.mode == OutlineMode::Gradient => ToneMode::Each,
            animation => ToneMode::Whole(color_animator::at(
                &outline.colors,
                outline.axis,
                false,
                animation,
                outline.speed,
                [0.0; 2],
                time,
            )),
        };
        Tones {
            kept: self,
            time,
            mode,
        }
    }

    pub fn replay(&self, time: f32, sink: &mut dyn FxSink) {
        let tones = self.tones(time);
        for (index, quad) in self.quads().iter().enumerate() {
            let mut quad = quad.clone();
            quad.colors = tones.colors(index);
            sink.quad(quad);
        }
    }
}

/// Draw-wide replay parameters for retained outline geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToneMode {
    Keep,
    Whole(Argb),
    Band(f32),
    Each,
}

pub struct Tones<'a> {
    kept: &'a Kept,
    time: f32,
    mode: ToneMode,
}

impl Tones<'_> {
    pub fn mode(&self) -> ToneMode {
        self.mode
    }

    pub fn colors(&self, index: usize) -> [Argb; 4] {
        let quad = &self.kept.quads()[index];
        let Some(tone) = quad.tone else {
            return quad.colors;
        };
        match self.mode {
            ToneMode::Keep => quad.colors,
            ToneMode::Whole(color) => [color.mul_alpha(tone.alpha); 4],
            ToneMode::Band(center) => {
                let base = self.kept.buffers.shimmer[index];
                std::array::from_fn(|v| {
                    let [x, y] = tone.xy[v];
                    let sweep = GradientAxis::Diagonal.at(x, y);
                    color_animator::shimmer(base[v], sweep, center).mul_alpha(tone.alpha)
                })
            }
            ToneMode::Each => {
                let outline = &self.kept.look.outline;
                tone.xy.map(|xy| {
                    color_animator::at(
                        &outline.colors,
                        outline.axis,
                        true,
                        outline.animation,
                        outline.speed,
                        xy,
                        self.time,
                    )
                    .mul_alpha(tone.alpha)
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::color::{Blend, Gradient, Stop};
    use super::super::{FxTexture, Material, OutlineTone};
    use super::*;

    fn mesh() -> Mesh {
        let mut mesh = Mesh::default();
        mesh.add(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [0.0, 0.0, 1.0],
            true,
            0,
        );
        mesh
    }

    fn perspective() -> FxFrame {
        FxFrame {
            context: Where::Ground,
            eye: [0.5, 0.5, 2.0],
            eye_known: true,
            pixel: 0.01,
            ..FxFrame::default()
        }
    }

    fn outline(texture: FxTexture) -> FxQuad {
        FxQuad {
            material: Material::Outline,
            texture,
            xyz: [[0.0; 3]; 4],
            uv: [[0.0; 2]; 4],
            colors: [Argb(0x1234_5678); 4],
            normal: [0.0, 0.0, 1.0],
            tone: Some(OutlineTone {
                xy: [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
                alpha: 0.5,
            }),
        }
    }

    fn captured(look: &Arc<Style>, quads: impl IntoIterator<Item = FxQuad>) -> Kept {
        let mut kept = Kept::build(
            &mut ItemFx::default(),
            None,
            &mut Mesh::default(),
            look,
            FxParts::OUTLINE,
            3,
            &FxFrame::default(),
        );
        for quad in quads {
            kept.buffers.push(quad);
        }
        kept.buffers.prepare_shimmer(&look.outline);
        kept
    }

    #[test]
    fn perspective_lookup_checks_inputs_and_view_error() {
        let look = Arc::new(Style::default());
        let mut cache = FxCache::new();
        let mut mesh = mesh();
        let mut frame = perspective();
        let parts = FxParts::OUTLINE;
        let kept = cache
            .record(
                "hand",
                &mut ItemFx::default(),
                &mut mesh,
                &look,
                parts,
                4,
                &frame,
                &mut |_: FxQuad| {},
            )
            .unwrap();
        frame.eye[0] = 0.58;
        assert!(cache.find("hand", &mesh, &look, parts, 4, &frame).is_some());
        assert!(
            cache
                .find("hand", &Mesh::default(), &look, parts, 4, &frame)
                .is_none()
        );
        assert!(
            cache
                .find("hand", &mesh, &Arc::new((*look).clone()), parts, 4, &frame)
                .is_none()
        );
        assert!(
            cache
                .find("hand", &mesh, &look, FxParts::HALO, 4, &frame)
                .is_none()
        );
        assert!(cache.find("hand", &mesh, &look, parts, 5, &frame).is_none());

        frame.eye[0] = 0.74;
        assert!((kept.staleness(&mesh, &frame) - 1.5).abs() < 1e-5);
        assert!(cache.find("hand", &mesh, &look, parts, 4, &frame).is_none());
        assert!(
            cache
                .stale("hand", &mesh, &look, parts, 4, &frame)
                .is_some()
        );
        frame.eye[0] = 0.9;
        assert!(
            cache
                .stale("hand", &mesh, &look, parts, 4, &frame)
                .is_none()
        );
        frame.eye[0] = 0.5;
        frame.forward = [0.12, 0.0, -(1.0_f32 - 0.12_f32.powi(2)).sqrt()];
        assert!(cache.find("hand", &mesh, &look, parts, 4, &frame).is_none());
        assert!(
            cache
                .stale("hand", &mesh, &look, parts, 4, &frame)
                .is_some()
        );
        frame.pixel = 0.0;
        assert!(
            cache
                .stale("hand", &mesh, &look, parts, 4, &frame)
                .is_none()
        );
    }

    #[test]
    fn fixed_gui_compares_basis_and_records_only_known_views() {
        let look = Arc::new(Style::default());
        let mut cache = FxCache::new();
        let mut fx = ItemFx::default();
        let mut mesh = mesh();
        let mut frame = FxFrame::default();
        let parts = FxParts::OUTLINE;
        let mut live = Vec::new();
        let kept = cache
            .record(
                "gui",
                &mut fx,
                &mut mesh,
                &look,
                parts,
                3,
                &frame,
                &mut |quad| live.push(quad),
            )
            .unwrap();
        assert!(!live.is_empty());
        assert_eq!(live, kept.quads());
        frame.up[0] = 0.00005;
        let mut replayed = Vec::new();
        assert!(
            cache.replay("gui", &mesh, &look, parts, 3, &frame, &mut |quad| replayed
                .push(quad))
        );
        assert_eq!(live, replayed);
        assert!(cache.stale("gui", &mesh, &look, parts, 3, &frame).is_none());
        frame.up[0] = 0.01;
        assert!(cache.find("gui", &mesh, &look, parts, 3, &frame).is_none());
        frame.up[0] = 0.0;
        frame.view_known = false;
        assert!(cache.find("gui", &mesh, &look, parts, 3, &frame).is_none());
        assert!(
            cache
                .record(
                    "unknown",
                    &mut fx,
                    &mut mesh,
                    &look,
                    parts,
                    3,
                    &frame,
                    &mut |_: FxQuad| {}
                )
                .is_none()
        );
    }

    #[test]
    fn lru_eviction_keeps_recent_entries() {
        let look = Arc::new(Style::default());
        let mut cache = FxCache::new();
        for i in 0..MAX_ENTRIES {
            cache.put(
                Arc::from(i.to_string()),
                Arc::new(captured(&look, [])),
                None,
            );
        }
        let mesh = Mesh::default();
        let frame = FxFrame::default();
        let parts = FxParts::OUTLINE;
        assert!(cache.find("0", &mesh, &look, parts, 3, &frame).is_some());
        cache.put(Arc::from("next"), Arc::new(captured(&look, [])), None);
        assert!(cache.find("1", &mesh, &look, parts, 3, &frame).is_none());
        assert!(cache.find("0", &mesh, &look, parts, 3, &frame).is_some());
    }

    #[test]
    fn replacement_keeps_live_handles_and_recycles_only_after_a_frame() {
        let look = Arc::new(Style::default());
        let mut cache = FxCache::new();
        let mesh = Mesh::default();
        let frame = FxFrame::default();
        let parts = FxParts::OUTLINE;
        let quad = outline(FxTexture::Silhouette);
        cache.put(
            Arc::from("slot"),
            Arc::new(captured(&look, [quad.clone()])),
            None,
        );
        let drawn = cache.find("slot", &mesh, &look, parts, 3, &frame).unwrap();
        cache.put(
            Arc::from("slot"),
            Arc::new(captured(&look, [quad.clone()])),
            None,
        );
        assert_eq!(drawn.quads(), std::slice::from_ref(&quad));
        drop(cache.find("slot", &mesh, &look, parts, 3, &frame));
        cache.put(Arc::from("slot"), Arc::new(captured(&look, [quad])), None);
        assert!(cache.spares.is_empty());
        drop(cache.find("slot", &mesh, &look, parts, 3, &frame));
        cache.new_frame();
        cache.put(Arc::from("slot"), Arc::new(captured(&look, [])), None);
        let spare = cache.spare();
        assert!(spare.quads.is_empty() && spare.quads.capacity() > 0);
        cache.clear();
        assert_eq!(drawn.quads()[0].colors, [Argb(0x1234_5678); 4]);
    }

    #[test]
    fn capture_attaches_reach_for_perspective_glyphs_only() {
        let mut style = Style::default();
        style.glyphs.enabled = true;
        let look = Arc::new(style);
        let mut fx = ItemFx::default();
        let mut mesh = mesh();
        let parts = FxParts::OUTLINE;
        let kept = Kept::build(&mut fx, None, &mut mesh, &look, parts, 3, &perspective());
        assert!(kept.glyph_reach().is_some());
        let rebuilt = Kept::build(
            &mut fx,
            Some(kept),
            &mut mesh,
            &look,
            parts,
            3,
            &FxFrame::default(),
        );
        assert!(rebuilt.glyph_reach().is_none());
    }

    #[test]
    fn runs_are_contiguous_instead_of_regrouping_draw_order() {
        let fill = outline(FxTexture::Silhouette);
        let edge = FxQuad {
            material: Material::OutlineEdge,
            ..fill.clone()
        };
        let glyph = |n| FxQuad {
            material: Material::Glyph,
            texture: FxTexture::Glyph(n),
            ..fill.clone()
        };
        let kept = captured(
            &Arc::new(Style::default()),
            [
                fill.clone(),
                fill.clone(),
                edge,
                glyph(1),
                glyph(2),
                glyph(1),
                fill,
            ],
        );
        assert_eq!(kept.runs(), &[0..2, 2..3, 3..4, 4..5, 5..6, 6..7]);
    }

    fn animated_style(
        mode: OutlineMode,
        animation: ColorAnimation,
        colors: Gradient,
    ) -> Arc<Style> {
        Arc::new(Style {
            outline: Outline {
                animation,
                mode,
                colors,
                axis: GradientAxis::Horizontal,
                ..Outline::default()
            },
            ..Style::default()
        })
    }

    #[test]
    fn whole_animation_recolors_only_toned_outline_vertices() {
        let look = animated_style(
            OutlineMode::Solid,
            ColorAnimation::Pulse,
            Gradient::solid(Argb(0x8040_4040)),
        );
        let fill = outline(FxTexture::Silhouette);
        let static_glow = FxQuad {
            material: Material::GlowDisc,
            tone: None,
            ..fill.clone()
        };
        let kept = captured(&look, [fill, static_glow.clone()]);
        let mut output = Vec::new();
        kept.replay(1.25, &mut |quad| output.push(quad));
        assert_eq!(output[0].colors, [Argb(0x4040_4040); 4]);
        assert_eq!(output[1], static_glow);
        assert_eq!(kept.tones(0.0).colors(0), [Argb(0x4064_6464); 4]);
    }

    #[test]
    fn gradient_animation_uses_each_corner_and_opacity() {
        let look = animated_style(
            OutlineMode::Gradient,
            ColorAnimation::Breathe,
            Gradient::new(
                vec![Stop::new(0.0, Argb::BLACK), Stop::new(1.0, Argb::WHITE)],
                Blend::Rgb,
            ),
        );
        let kept = captured(&look, [outline(FxTexture::Silhouette)]);
        let tones = kept.tones(0.0);
        assert_eq!(tones.mode(), ToneMode::Each);
        assert_eq!(
            tones.colors(0),
            [
                Argb(0x5d00_0000),
                Argb(0x5dff_ffff),
                Argb(0x5dff_ffff),
                Argb(0x5d00_0000)
            ]
        );
    }

    #[test]
    fn shimmer_brightens_only_corners_in_its_current_band() {
        let look = animated_style(
            OutlineMode::Gradient,
            ColorAnimation::Shimmer,
            Gradient::new(
                vec![
                    Stop::new(0.0, Argb(0x8040_4040)),
                    Stop::new(1.0, Argb(0x8020_2020)),
                ],
                Blend::Rgb,
            ),
        );
        let kept = captured(&look, [outline(FxTexture::Silhouette)]);
        assert_eq!(
            kept.shimmer_base(0),
            Some([
                Argb(0x8040_4040),
                Argb(0x8020_2020),
                Argb(0x8020_2020),
                Argb(0x8040_4040)
            ])
        );
        assert_eq!(
            kept.tones(0.0).colors(0),
            [
                Argb(0x4040_4040),
                Argb(0x4020_2020),
                Argb(0x4020_2020),
                Argb(0x4040_4040)
            ]
        );
        assert_eq!(
            kept.tones(1.3).colors(0),
            [
                Argb(0x40cf_cfcf),
                Argb(0x40c7_c7c7),
                Argb(0x4020_2020),
                Argb(0x4040_4040)
            ]
        );
    }
}
