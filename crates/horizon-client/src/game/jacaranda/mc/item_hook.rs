//! `ItemHook`: one item draw — the look its stack resolves to, its captured
//! model, the body pass the look restyles, and the effect passes it adds.

use std::sync::Arc;

use glam::Mat4;

use super::super::core::config::Performance;
use super::super::core::fx::{FxParts, FxQuad, Material, rand};
use super::super::core::particle::AlphaMask;
use super::super::{
    core::{
        config::{Contexts, Lights as LightSettings},
        fx::{FxCache, FxFrame, FxSink, ItemFx, Mesh, Where},
        particle::{LightEmission, LightField, QuadKind},
        rules::{ItemFacts, Resolver},
        style::{GlintMode, Style},
    },
    geometry::{
        ItemFoil, LayerDecision, LayerOptions, PackOutlines, QuadSet, RestyledQuads, Silhouettes,
        SpriteSource,
    },
};
use super::batch::Sink;
use super::glints;
use crate::gfx::jacaranda::{Draw, Filter, Foil, Image, Stage, Vertex};

/// Where an item is drawn, as the hook decides it (`ItemHook.where`).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct Placement {
    pub where_: Where,
    /// The item is drawn on the player's own body.
    pub on_body: bool,
    /// The item is drawn in a hand, in front of the camera.
    pub hand: bool,
    /// The pose is the GUI's flat one.
    pub gui: bool,
    /// The draw's seed (`LayerRenderState.seed`), which tells one entity's or
    /// one slot's copy of an item from another's in the effect caches.
    pub seed: i32,
}

impl Placement {
    pub fn from_where(where_: Where) -> Self {
        Self {
            where_,
            on_body: where_ == Where::ThirdPerson,
            hand: matches!(where_, Where::FirstPerson | Where::ThirdPerson),
            gui: where_ == Where::Gui,
            seed: 0,
        }
    }

    /// The same place, drawn with `seed` (`ItemHook.Draw.seed`).
    pub fn with_seed(mut self, seed: i32) -> Self {
        self.seed = seed;
        self
    }
}

/// `ItemHook.decide`: the look this item's stack draws with here, or `None`
/// when the item is left as vanilla draws it.
pub(in crate::game) fn decide(
    resolver: &mut Resolver,
    facts: &(impl ItemFacts + ?Sized),
    contexts: &Contexts,
    place: Placement,
) -> Option<Arc<Style>> {
    let look = resolver.look_for(facts)?;
    let allowed = match place.where_ {
        Where::Gui => contexts.gui,
        Where::FirstPerson => contexts.first_person,
        Where::ThirdPerson => contexts.third_person,
        Where::Ground => contexts.dropped,
        Where::ItemFrame => contexts.item_frames,
        Where::OtherEntity => contexts.other_entities,
        Where::Preview => true,
    };
    allowed.then_some(look)
}

/// The items that keep their pack's own outline (`PackOutlines`), which the
/// style's outline must not draw over.
pub(in crate::game) fn allows_outline(
    set: &QuadSet,
    contexts: &Contexts,
    place: Placement,
    special: bool,
) -> bool {
    set.outlines.allows_effect(contexts, place.gui, special)
}

/// The per-draw facts `QuadSet::layer` needs beyond the style, as
/// `ItemHook.layer` passes them.
pub(in crate::game) fn options(
    place: Placement,
    foil: ItemFoil,
    shader_pack_world: bool,
    improved_transparency: bool,
    tint_texture_available: bool,
) -> LayerOptions {
    LayerOptions {
        gui: place.gui,
        shader_pack_world,
        improved_transparency,
        tint_texture_available,
        foil,
    }
}

/// The style's decision and the layers it draws, for `set`'s next draw.
pub(in crate::game) struct Layers<'a> {
    pub decision: LayerDecision,
    pub quads: &'a RestyledQuads,
}

pub(in crate::game) fn layers<'a>(
    set: &'a mut QuadSet,
    style: &Style,
    contexts: &Contexts,
    options: LayerOptions,
) -> Layers<'a> {
    let decision = set.layer(style, contexts, options);
    Layers {
        decision,
        quads: set.restyled(decision.restyle),
    }
}

/// The style's effects for one draw, riding on the captured model
/// (`ItemHook.endState`/`drawEffects`), retained by item identity.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn effects(
    set: &mut QuadSet,
    style: &Arc<Style>,
    frame: &FxFrame,
    fx: &mut ItemFx,
    cache: &mut FxCache,
    silhouettes: &mut Silhouettes,
    epoch: u32,
    source: &impl SpriteSource,
    sink: &mut dyn FxSink,
) {
    let mut mesh = Mesh::default();
    if let Some(faces) = set.faces(silhouettes, source) {
        mesh.copy_from(&faces.prepared);
    }
    effects_on_mesh(&mut mesh, style, frame, fx, cache, epoch, sink);
}

/// The style's effects over a model that is already captured (`ItemHook`'s
/// `drawEffects`), as the worn-armour hook draws its own mesh.
pub(in crate::game) fn effects_on_mesh(
    mesh: &mut Mesh,
    style: &Arc<Style>,
    frame: &FxFrame,
    fx: &mut ItemFx,
    cache: &mut FxCache,
    epoch: u32,
    sink: &mut dyn FxSink,
) {
    // The parts that only change with the clock are drawn every frame; the
    // rest (`ItemHook.drawEffects`'s `still = 15 & ~timed`) is retained by
    // item identity. The outline is a still part: keeping only the timed ones
    // here would leave every item outlined by nothing at all.
    let timed = ItemFx::timed_parts(style);
    let still = FxParts::ALL.without(timed);
    let key = frame.instance.as_deref().unwrap_or("item");
    if !still.empty() {
        if let Some(kept) = cache.find(key, mesh, style, still, epoch, frame) {
            kept.replay(frame.time, sink);
        } else {
            cache.record(key, fx, mesh, style, still, epoch, frame, sink);
        }
    }
    if !timed.empty() {
        fx.draw_parts(mesh, style, frame, sink, timed);
    }
}

/// `ItemHook.effects`' per-draw frame: the item's place in the camera, the eye
/// looking at it, the pixel a texel covers and which effects its place allows.
/// `model` is the draw's pose, layer transform included, so the camera basis
/// and eye are the reference's (`d.pose`, `d.toCam`).
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn item_frame(
    frame: &mut FxFrame,
    contexts: &Contexts,
    performance: &Performance,
    place: Placement,
    outlines: PackOutlines,
    model: Mat4,
    mask: Arc<dyn AlphaMask>,
    centre: [f32; 3],
    window_height: f32,
    world_m11: f32,
    camera_forward: [f32; 3],
    camera_up: [f32; 3],
) {
    // The camera's basis in the model's space: world and hand poses are
    // camera-relative world-space, so both turn the camera's forward and up by
    // the inverse pose. The GUI starts from (0, 0, -1) and (0, -1, 0) because
    // its pose flips y.
    let (forward, up) = if place.gui {
        (glam::Vec3::NEG_Z, glam::Vec3::NEG_Y)
    } else if place.where_ == Where::Preview {
        (glam::Vec3::NEG_Z, glam::Vec3::Y)
    } else {
        (
            glam::Vec3::from_array(camera_forward),
            glam::Vec3::from_array(camera_up),
        )
    };
    let inverse = model.inverse();
    frame.view(
        inverse.transform_vector3(forward).to_array(),
        inverse.transform_vector3(up).to_array(),
    );
    let world = place.where_.in_world();
    if place.where_ != Where::Gui && place.where_ != Where::Preview {
        let eye = inverse.transform_point3(glam::Vec3::ZERO);
        frame.ray(std::array::from_fn(|i| centre[i] - eye[i]));
        frame.eye = eye.to_array();
        frame.eye_known = true;
    }
    frame.mask = Some(mask);
    if frame.eye_known {
        // `ItemHook.effects`' `m11`: the hand's fixed 1/tan(35°), the world's projection.
        let m11 = if place.hand {
            1.0 / 35.0_f32.to_radians().tan()
        } else {
            world_m11
        };
        let m11 = m11.max(0.1);
        frame.pixel = 2.0 / (m11 * window_height.max(1.0));
        frame.view_height = 2.0 / m11;
        frame.near = near_in_model(model);
    }
    // `ItemHook.effects`: the outline is off in the GUI unless the contexts ask
    // for it, and a place too far from the camera loses the animated effects.
    frame.outline = outlines.allows_effect(contexts, place.gui, false);
    let distance = if world && place.where_ != Where::FirstPerson {
        model.transform_point3(glam::Vec3::ZERO).length()
    } else {
        0.0
    };
    frame.distance = distance;
    let near = distance <= performance.effect_distance;
    if place.gui {
        frame.glow = contexts.gui_glow;
        frame.halo = contexts.gui_halo;
        frame.glyphs = contexts.gui_glyphs;
        frame.particles = false;
    } else {
        frame.glow = near;
        frame.halo = near;
        frame.glyphs = near;
        frame.particles = near
            && world
            && (place.where_ != Where::FirstPerson || contexts.particles_first_person);
    }
    let seed = rand::of(frame.instance.as_deref().unwrap_or("minecraft:air"));
    frame.seed = seed;
}

/// `ItemHook.nearInModel`: the near plane in the model's own units.
fn near_in_model(model: Mat4) -> f32 {
    let scale = model.determinant().abs().cbrt();
    if scale > 1.0e-6 { 0.05 / scale } else { 0.0 }
}

/// The tags a weapon carries, as item tags the rules can read
/// (`ItemHook.WEAPON_TAGS`).
const WEAPON_TAGS: [&str; 14] = [
    "minecraft:swords",
    "minecraft:axes",
    "minecraft:spears",
    "c:tools/melee_weapon",
    "c:tools/melee_weapons",
    "c:tools/trident",
    "c:tools/mace",
    "c:tools/spear",
    "c:swords",
    "c:axes",
    "forge:tools/swords",
    "forge:tools/axes",
    "forge:swords",
    "forge:axes",
];

/// The words a weapon's id carries when no tag names it
/// (`ItemHook.WEAPON_WORDS`).
const WEAPON_WORDS: [&str; 29] = [
    "sword",
    "axe",
    "trident",
    "mace",
    "spear",
    "katana",
    "dagger",
    "scythe",
    "hammer",
    "glaive",
    "halberd",
    "rapier",
    "sickle",
    "blade",
    "saber",
    "sabre",
    "cutlass",
    "lance",
    "claymore",
    "knife",
    "machete",
    "cleaver",
    "naginata",
    "kunai",
    "francisca",
    "javelin",
    "warhammer",
    "flail",
    "falchion",
];

/// `ItemHook.weapon`: whether this item is a melee weapon, from the tags that
/// name one or its own path. A pickaxe is a tool, not a weapon.
pub(in crate::game) fn weapon(facts: &(impl ItemFacts + ?Sized)) -> bool {
    if WEAPON_TAGS.iter().any(|tag| facts.has_tag(tag)) {
        return true;
    }
    let id = facts.id();
    let path = id.split_once(':').map_or(id, |(_, path)| path);
    if path.contains("pickaxe") {
        return false;
    }
    WEAPON_WORDS.iter().any(|word| path.contains(word))
}

/// The light this draw sheds (`ItemHook.effects`' light add): its colour,
/// level, radius and flicker at the model's world centre. `world` is `None`
/// when the draw has no place in the world to light.
pub(in crate::game) fn light(
    lights: &mut LightField,
    look: &Style,
    frame: &FxFrame,
    world: Option<[f64; 3]>,
    settings: &LightSettings,
) {
    if !settings.enabled || !look.light.enabled {
        return;
    }
    let Some(position) = world else {
        return;
    };
    lights.add(LightEmission {
        instance: frame.instance.clone(),
        position,
        color: look.light_color(),
        level: look.light.level,
        radius: look.light.radius,
        flicker: look.light.flicker,
        time: frame.time,
        own_hand: matches!(frame.context, Where::FirstPerson | Where::ThirdPerson),
    });
}

/// The style's glint over the item's own quads (`ItemHook`'s foil): the scroll
/// transform and the tinted or vanilla glint image.
pub(in crate::game) fn foil(
    style: &Style,
    foil: ItemFoil,
    gui: bool,
    strength: f32,
    glint: Option<&crate::item_render::Glint>,
    image: Option<Image>,
) -> Option<Foil> {
    if style.glint.mode == GlintMode::Off || foil == ItemFoil::None {
        return None;
    }
    let glint = glint?;
    let image = image?;
    let scale = if gui {
        glints::GUI_SCALE
    } else {
        glints::WORLD_SCALE
    };
    let scaled = crate::item_render::Glint { scale, ..*glint };
    Some(glints::foil(image, &scaled, strength))
}

/// A GUI item's outline, drawn flat in the item's own pass (`GuiOutlines`):
/// the outline geometry the model's retained record holds, in the outline's
/// colour on the GUI outline material. `GuiOutlines.Record.of` keeps only the
/// record's plain outline runs, and so does this.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn gui_outline(
    mesh: &mut Mesh,
    style: &Arc<Style>,
    contexts: &Contexts,
    frame: &FxFrame,
    fx: &mut ItemFx,
    cache: &mut FxCache,
    epoch: u32,
    atlas: Image,
    sink: &mut Sink<'_>,
    model: Mat4,
) -> bool {
    if !contexts.gui_outline || !style.outline.enabled || style.outline.opacity <= 0.0 {
        return false;
    }
    // `GuiOutlines.keep`: the model's outline runs, retained by item identity in
    // a cache of their own so the effects' capture of the same item stays whole.
    let key = frame.instance.as_deref().unwrap_or("item");
    let kept = match cache.find(key, mesh, style, FxParts::OUTLINE, epoch, frame) {
        Some(kept) => kept,
        None => {
            let Some(kept) = cache.record(
                key,
                fx,
                mesh,
                style,
                FxParts::OUTLINE,
                epoch,
                frame,
                &mut |_: FxQuad| {},
            ) else {
                return false;
            };
            kept
        }
    };
    // The colour rides on the vertices, as `GuiOutlines.Record.write` sets it;
    // the draw's own tint stays white so it is not applied twice. A lit
    // `GuiOutlines` vertex carries the lightmap's brightest texel.
    let draw = Draw {
        stage: Stage::Outline,
        material: super::materials::gui_outline(),
        image: atlas,
        filter: Filter::Nearest,
        model,
        light: Some(super::batch::FULL_BRIGHT),
        color: [1.0; 4],
        band: None,
        foil: None,
    };
    let tones = kept.tones(frame.time);
    let mut drawn = false;
    for (index, quad) in kept.quads().iter().enumerate() {
        // `GuiOutlines.Record.of` keeps the plain outline runs; a glint or
        // edge run of the same record is left to the effects above.
        if quad.material != Material::Outline {
            continue;
        }
        let colors = tones.colors(index);
        let vertices = std::array::from_fn::<_, 4, _>(|v| Vertex {
            pos: quad.xyz[v],
            color: super::batch::rgba(colors[v]),
            uv: quad.uv[v],
            band: 0.0,
            foil_uv: [0.0; 2],
        });
        sink.batch
            .batch(super::batch::Target::Gui)
            .quad(draw, vertices);
        drawn = true;
    }
    drawn
}

/// `ItemHook.blade`: the grip and tip of the model's blade, in model space,
/// from the quads the capture prepared. `None` when the model has no blade
/// long enough to trail.
pub(in crate::game) fn blade(mesh: &Mesh) -> Option<[[f32; 3]; 2]> {
    // The rim quads when the model has any, its faces otherwise.
    let use_kind = if mesh.quads().iter().any(|q| q.kind == QuadKind::Solid) {
        QuadKind::Solid
    } else {
        QuadKind::Face
    };
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for quad in mesh.quads().iter().filter(|q| q.kind == use_kind) {
        for v in quad.xyz {
            let s = v[0] + v[1];
            lo = lo.min(s);
            hi = hi.max(s);
        }
    }
    // A blade runs along the model's own diagonal.
    if hi - lo < 0.2 {
        return None;
    }
    let reach = 0.0625;
    let mut tip = [0.0f32; 3];
    let mut tip_count = 0u32;
    let mut root = [0.0f32; 3];
    let mut root_count = 0u32;
    for quad in mesh.quads().iter().filter(|q| q.kind == use_kind) {
        for v in quad.xyz {
            let s = v[0] + v[1];
            if s >= hi - reach {
                tip = std::array::from_fn(|i| tip[i] + v[i]);
                tip_count += 1;
            }
            if s <= lo + reach {
                root = std::array::from_fn(|i| root[i] + v[i]);
                root_count += 1;
            }
        }
    }
    if tip_count == 0 || root_count == 0 {
        return None;
    }
    let tip = tip.map(|v| v / tip_count as f32);
    let root = root.map(|v| v / root_count as f32);
    Some([
        std::array::from_fn(|i| root[i] + (tip[i] - root[i]) * 0.2),
        tip,
    ])
}

#[cfg(test)]
mod tests {
    use super::super::core::fx::{FxQuad, Material};
    use super::*;
    /// Every quad the style's effects emit, in order, as the draw sink sees them.
    #[derive(Default)]
    struct Recorder(Vec<FxQuad>);

    impl FxSink for Recorder {
        fn quad(&mut self, quad: FxQuad) {
            self.0.push(quad);
        }
    }

    /// A flat, see-through item model: one face of a cuboid, as an enchanted
    /// tool's sprite is.
    fn face() -> Mesh {
        let mut mesh = Mesh::default();
        mesh.add(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [[0.0; 2]; 4],
            [0.0, 0.0, 1.0],
            true,
            0,
        );
        mesh
    }

    /// The retained effects keep the still parts, so an item still draws its
    /// outline: only the glow, halo and glyphs are drawn afresh each frame
    /// (`ItemHook.drawEffects`).
    #[test]
    fn an_items_effects_include_its_outline() {
        let mut mesh = face();
        let look = Arc::new(Style::default());
        assert!(
            !ItemFx::timed_parts(&look).contains(FxParts::OUTLINE),
            "the outline is a still part"
        );
        let frame = FxFrame {
            context: Where::FirstPerson,
            eye: [0.5, 0.5, 2.0],
            eye_known: true,
            pixel: 0.01,
            ..FxFrame::default()
        };
        let mut sink = Recorder::default();
        effects_on_mesh(
            &mut mesh,
            &look,
            &frame,
            &mut ItemFx::default(),
            &mut FxCache::new(),
            0,
            &mut sink,
        );
        assert!(
            sink.0.iter().any(|quad| quad.material == Material::Outline),
            "an outline quad among {} the effects drew",
            sink.0.len()
        );
    }

    /// The frame looks at the item through the draw's own matrix: the eye, the
    /// pixel a texel covers and the auto-off-too-far gates all follow it.
    #[test]
    fn the_frame_looks_at_the_item_through_the_draws_pose() {
        let mut silhouettes = Silhouettes::default();
        let place = Placement::from_where(Where::FirstPerson);
        let mut frame = FxFrame::default();
        item_frame(
            &mut frame,
            &Contexts::default(),
            &Performance::default(),
            place,
            PackOutlines::default(),
            // The item sits two blocks in front of the camera.
            Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -2.0)),
            silhouettes.snapshot(),
            [0.5, 0.5, 0.5],
            720.0,
            1.5,
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
        );
        assert!(frame.eye_known);
        assert_eq!(frame.eye, [0.0, 0.0, 2.0]);
        assert_eq!(frame.forward, [0.0, 0.0, -1.0]);
        assert_eq!(frame.up, [0.0, 1.0, 0.0]);
        // The hand's fixed 1/tan(35°) and the framebuffer's height.
        let m11 = 1.0 / 35.0_f32.to_radians().tan();
        assert!((frame.pixel - 2.0 / (m11 * 720.0)).abs() < 1.0e-9);
        assert!(frame.outline && frame.glow && frame.halo);

        // A GUI item has no eye and its place asks the contexts for the outline.
        let mut gui = FxFrame::default();
        let mut contexts = Contexts::default();
        contexts.gui_outline = false;
        item_frame(
            &mut gui,
            &contexts,
            &Performance::default(),
            Placement::from_where(Where::Gui),
            PackOutlines::default(),
            Mat4::IDENTITY,
            silhouettes.snapshot(),
            [0.5; 3],
            720.0,
            1.5,
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
        );
        assert!(!gui.eye_known);
        assert!(!gui.outline);
        assert!(!gui.particles);
    }

    fn quad(mesh: &mut Mesh, x: f32, y: f32) {
        mesh.add(
            [
                [x, y, 0.0],
                [x + 1.0, y, 0.0],
                [x + 1.0, y, 1.0],
                [x, y, 1.0],
            ],
            [[0.0; 2]; 4],
            [0.0, 0.0, 1.0],
            false,
            0,
        );
    }

    /// The grip sits a fifth of the way from the blade's root to its tip, and a
    /// model too short to be a blade has none.
    #[test]
    fn the_blade_runs_from_its_grip_to_its_tip() {
        let mut mesh = Mesh::default();
        quad(&mut mesh, 0.0, 0.0);
        quad(&mut mesh, 0.0, 1.0);
        let [grip, tip] = blade(&mesh).expect("a blade");
        assert_eq!(tip, [0.5, 1.5, 0.5]);
        assert_eq!(grip, [0.1, 0.3, 0.1]);

        let mut stub = Mesh::default();
        quad(&mut stub, 0.0, 0.0);
        assert!(blade(&stub).is_none());
        assert!(blade(&Mesh::default()).is_none());
    }

    /// A weapon is named by a tag or by its own path, and a pickaxe never is.
    #[test]
    fn a_weapon_is_named_by_its_tag_or_its_path() {
        struct Facts<'a>(&'a str, &'a [&'a str]);

        impl ItemFacts for Facts<'_> {
            fn id(&self) -> &str {
                self.0
            }

            fn has_tag(&self, id: &str) -> bool {
                self.1.contains(&id)
            }
        }

        assert!(weapon(&Facts("mod:iron_katana", &[])));
        assert!(weapon(&Facts("mod:thing", &["c:tools/melee_weapon"])));
        assert!(!weapon(&Facts("minecraft:iron_pickaxe", &[])));
        // A pickaxe is no weapon even when a tag names it.
        assert!(!weapon(&Facts("minecraft:iron_pickaxe", &[])));
        assert!(!weapon(&Facts("minecraft:stick", &[])));
    }

    /// The options carry the place's GUI flag and the caller's pack facts.
    #[test]
    fn the_layer_options_come_from_the_place_and_the_pack() {
        let gui = options(
            Placement::from_where(Where::Gui),
            ItemFoil::Special,
            true,
            false,
            true,
        );
        assert!(gui.gui);
        assert!(gui.shader_pack_world);
        assert!(!gui.improved_transparency);
        assert!(gui.tint_texture_available);
        assert_eq!(gui.foil, ItemFoil::Special);
        let hand = options(
            Placement::from_where(Where::FirstPerson),
            ItemFoil::None,
            false,
            true,
            false,
        );
        assert!(!hand.gui);
        assert_eq!(hand.foil, ItemFoil::None);
    }
}
