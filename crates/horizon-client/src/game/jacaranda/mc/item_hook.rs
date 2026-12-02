//! `ItemHook`: one item draw — the look its stack resolves to, its captured
//! model, the body pass the look restyles, and the effect passes it adds.

use std::sync::Arc;

use glam::Mat4;

use super::super::{
    core::{
        config::{Contexts, Lights as LightSettings},
        fx::{FxCache, FxFrame, FxSink, ItemFx, Mesh, Where},
        particle::{LightEmission, LightField, QuadKind},
        rules::{ItemFacts, Resolver},
        style::{GlintMode, Style},
    },
    geometry::{
        ItemFoil, LayerDecision, LayerOptions, QuadSet, RestyledQuads, Silhouettes, SpriteSource,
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
}

impl Placement {
    pub fn from_where(where_: Where) -> Self {
        Self {
            where_,
            on_body: where_ == Where::ThirdPerson,
            hand: matches!(where_, Where::FirstPerson | Where::ThirdPerson),
            gui: where_ == Where::Gui,
        }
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
pub(in crate::game) fn effects(
    set: &mut QuadSet,
    style: &Arc<Style>,
    frame: &FxFrame,
    fx: &mut ItemFx,
    cache: &mut FxCache,
    silhouettes: &mut Silhouettes,
    source: &impl SpriteSource,
    sink: &mut dyn FxSink,
) {
    let mut mesh = Mesh::default();
    if let Some(faces) = set.faces(silhouettes, source) {
        mesh.copy_from(&faces.prepared);
    }
    effects_on_mesh(&mut mesh, style, frame, fx, cache, sink);
}

/// The style's effects over a model that is already captured (`ItemHook`'s
/// `drawEffects`), as the worn-armour hook draws its own mesh.
pub(in crate::game) fn effects_on_mesh(
    mesh: &mut Mesh,
    style: &Arc<Style>,
    frame: &FxFrame,
    fx: &mut ItemFx,
    cache: &mut FxCache,
    sink: &mut dyn FxSink,
) {
    let parts = ItemFx::timed_parts(style);
    let key = frame.instance.as_deref().unwrap_or("item");
    if let Some(kept) = cache.find(key, mesh, style, parts, 0, frame) {
        kept.replay(frame.time, sink);
    } else {
        cache.record(key, fx, mesh, style, parts, 0, frame, sink);
    }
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

/// A GUI item's outline, drawn flat in the item's own depth pass
/// (`GuiOutlines`): the silhouette faces in the outline's colour, culled, on
/// the GUI outline material.
pub(in crate::game) fn gui_outline(
    set: &mut QuadSet,
    style: &Style,
    light: u32,
    atlas: Image,
    silhouettes: &mut Silhouettes,
    source: &impl SpriteSource,
    sink: &mut Sink<'_>,
    model: Mat4,
) -> bool {
    if !style.outline.enabled || style.outline.opacity <= 0.0 {
        return false;
    }
    let Some(faces) = set.faces(silhouettes, source) else {
        return false;
    };
    let color = style.outline.colors.sample(0.5);
    let alpha = (style.outline.opacity * f32::from(color.a()) / 255.0).clamp(0.0, 1.0);
    let draw = Draw {
        stage: Stage::Outline,
        material: super::materials::gui_outline(),
        image: atlas,
        filter: Filter::Nearest,
        model,
        light: Some(light),
        color: [
            f32::from(color.r()) / 255.0,
            f32::from(color.g()) / 255.0,
            f32::from(color.b()) / 255.0,
            alpha,
        ],
        band: None,
        foil: None,
    };
    let mut drawn = false;
    for quad in faces.prepared.quads() {
        if quad.cell < 0 || quad.kind == super::super::core::particle::QuadKind::Cover {
            continue;
        }
        let color = super::batch::rgba(color);
        let vertices = std::array::from_fn::<_, 4, _>(|i| Vertex {
            pos: quad.xyz[i],
            color,
            uv: quad.uv[i],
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
    use super::*;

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
