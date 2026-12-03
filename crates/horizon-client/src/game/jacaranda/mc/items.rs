//! The draw seam: an item's resolved model captured as a `QuadSet`, its style
//! decided from the stack, and its passes emitted into the frame's batch.
//!
//! The engine supplies what only it knows — the atlas pixels, the resolved
//! layers and the pose — and the hooks read the item through `ItemFacts`.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;

use glam::Mat4;
use horizon_assets::bake::ModelQuad;
use horizon_items::items::ItemStack;

use super::super::{
    core::{
        config::Contexts,
        fx::Where,
        particle::{EmissionFrame, OPAQUE_MASK, ToWorld},
    },
    geometry::{
        AtlasKind, ItemFoil, QuadCapture, QuadMaterial, QuadSet, QuadSheet, RestyledQuads,
        RgbaImage, Silhouettes, SpriteId, SpritePixels, SpriteSource,
    },
    stack_facts::StackFacts,
};
use super::attack;
use super::batch::{Sink, rgba};
use super::glints;
use super::item_hook::{self, Placement};
use super::lights;
use super::materials;
use super::state::Jacaranda;
use crate::game::Game;
use crate::gfx::jacaranda::{Draw, Filter, Image, Stage, Vertex};
use crate::hud::{HudAtlas, Rect};
use crate::item_render::{Foil, ItemQuad, ItemRenderState, LayerGeometry};

/// The atlas as a sprite source: identity by sprite name (so it survives a
/// frame), pixels by that name's rectangle.
pub(in crate::game) struct NamedSprites<'a> {
    atlas: &'a HudAtlas,
    pixels: OnceCell<Cow<'a, [u8]>>,
    ids: HashMap<String, SpriteId>,
}

impl<'a> NamedSprites<'a> {
    pub fn new(atlas: &'a HudAtlas) -> Self {
        Self {
            atlas,
            pixels: OnceCell::new(),
            ids: HashMap::new(),
        }
    }

    /// Assign the identity of every sprite these layers name, before the
    /// capture reads pixels through it.
    pub fn register(&mut self, state: &ItemRenderState) {
        for layer in &state.layers {
            let LayerGeometry::Quads(baked) = &layer.geometry else {
                continue;
            };
            for quad in &baked.quads {
                let name = &quad.material.sprite;
                if self.ids.contains_key(name) {
                    continue;
                }
                let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ self.atlas.revision;
                for byte in name.as_bytes() {
                    hash ^= u64::from(*byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
                self.ids.insert(name.clone(), SpriteId(hash));
            }
        }
    }

    pub fn id(&self, name: &str) -> SpriteId {
        self.ids.get(name).copied().unwrap_or(SpriteId(u64::MAX))
    }

    fn rect(&self, name: &str) -> Option<Rect> {
        // Vanilla sprites in `HudAtlas` are packed without their `minecraft:` prefix.
        let stripped = name.strip_prefix("minecraft:").unwrap_or(name);
        self.atlas
            .sprites
            .get(name)
            .or_else(|| self.atlas.sprites.get(stripped))
            .or_else(|| self.atlas.sprites.get("misc/missingno"))
            .copied()
    }

    fn pixels_of(&self, rect: Rect, size: [usize; 2]) -> SpritePixels<'_> {
        let [width, height] = [self.atlas.width, self.atlas.height];
        let origin = [
            (rect.u0 * width as f32).round() as usize,
            (rect.v0 * height as f32).round() as usize,
        ];
        let pixels = self.pixels.get_or_init(|| self.atlas.pixels());
        let image = RgbaImage::new([width as usize, height as usize], pixels)
            .and_then(|atlas| atlas.region(origin, size));
        match image {
            Some(image) => SpritePixels::from_sheet(size, image, 0),
            None => SpritePixels::missing(size),
        }
    }
}

impl SpriteSource for NamedSprites<'_> {
    fn pixels(&self, sprite: SpriteId) -> SpritePixels<'_> {
        let Some(name) = self
            .ids
            .iter()
            .find(|(_, id)| **id == sprite)
            .map(|(name, _)| name.clone())
        else {
            return SpritePixels::missing([1, 1]);
        };
        let Some(rect) = self.rect(&name) else {
            return SpritePixels::missing([1, 1]);
        };
        self.pixels_of(rect, [rect.w as usize, rect.h as usize])
    }
}

impl Game<'_> {
    /// Capture `stack`'s model as drawn at `pose` and emit Jacaranda's passes
    /// for it: the body when the style restyles it, its outline, glow and
    /// particles, and — in the GUI — its flat outline.
    pub(in crate::game) fn jacaranda_item(
        &self,
        stack: &ItemStack,
        state: &ItemRenderState,
        pose: Mat4,
        light: u32,
        place: Placement,
    ) -> bool {
        if state.is_empty() {
            return false;
        }
        let (Some(batch_cell), Some(images_cell)) = (
            self.jacaranda_batch.as_ref(),
            self.jacaranda_images.as_ref(),
        ) else {
            return false;
        };
        let facts = StackFacts::new(stack, self.res.items());
        let dir = crate::logging::player_dir().join("config");
        // `ItemHook.effects`' `f.pixel`: the framebuffer's height.
        let window_height = self
            .renderer
            .as_ref()
            .map_or(720.0, |r| r.config.height as f32);
        Jacaranda::with(&dir, |j| {
            let Some(look) = item_hook::decide(&mut j.resolver, &facts, &j.config.contexts, place)
            else {
                return false;
            };
            let mut source = NamedSprites::new(&self.gui.atlas);
            source.register(state);
            let Some(mut set) = capture(state, &source) else {
                return false;
            };
            // The item's own quads in the pose's space, as vanilla submits them.
            let mut quads = Vec::new();
            state.submit(
                &self.pack.item_renderer,
                &self.gui.atlas.sprites,
                &self.item_host(),
                pose,
                &mut quads,
            );
            let foil = foil_of(&quads);
            // `LayerRenderState.submit` draws a layer under `pose * itemTransform`,
            // which is the pose the reference hands its effect hooks
            // (`ItemHook.Draw.pose`): the captured model is in the layer's own
            // space, so the transform belongs here and not in the capture.
            let model = state
                .layers
                .first()
                .map_or(pose, |layer| pose * layer.matrix);
            // A draw too far from the camera is left as vanilla draws it.
            if place.where_.in_world()
                && place.where_ != Where::FirstPerson
                && model.transform_point3(glam::Vec3::ZERO).length()
                    > j.config.performance.outline_distance
            {
                return false;
            }
            let mut batch = batch_cell.borrow_mut();
            let mut images = images_cell.borrow_mut();
            let options = item_hook::options(place, foil, false, true, true);
            let contexts = j.config.contexts.clone();
            let mut frame = j.frame.clone();
            frame.reset();
            frame.context = place.where_;
            frame.time = j.time;
            frame.dt = j.dt;
            frame.instance = Some(std::sync::Arc::from(&*stack.item));
            // The item's place in the world, when it is drawn there: the pose
            // is camera-relative, so world = camera + model(point).
            if place.where_.in_world() {
                let camera = j.camera;
                frame.to_world = Some(std::sync::Arc::new(move |point: [f32; 3]| {
                    let at = model.transform_point3(glam::Vec3::from_array(point));
                    [
                        camera[0] + f64::from(at.x),
                        camera[1] + f64::from(at.y),
                        camera[2] + f64::from(at.z),
                    ]
                }));
            }
            batch.set_light(light, look.outline.emissive);
            batch.set_model(model);
            batch.set_target(target(place));
            // The body, when the style replaces the layer's material, with the
            // glint the style asks for over it.
            {
                let glint = self.glint_frame.glint(if place.gui {
                    glints::GUI_SCALE
                } else {
                    glints::WORLD_SCALE
                });
                let glint_image = images.glint();
                let foil = item_hook::foil(
                    &look,
                    foil,
                    place.gui,
                    self.glint_frame.alpha,
                    glint.as_ref(),
                    glint_image,
                );
                let layers = item_hook::layers(&mut set, &look, &contexts, options);
                // Starling already submits the item's own body and vanilla glint;
                // Jacaranda only emits its outline, glow, halo, glyph, shimmer,
                // trail and light passes over it.
                let _ = (foil, layers);
            }
            // The captured model, for the blade and the light it sheds.
            let mut mesh = crate::game::jacaranda::core::fx::Mesh::default();
            if let Some(faces) = set.faces(&mut j.silhouettes, &source) {
                mesh.copy_from(&faces.prepared);
            }
            // This draw's frame: its eye, its silhouette mask and the effects
            // its place allows, as `ItemHook.effects` builds them.
            {
                let centre = mesh.center();
                let mask = j.silhouettes.snapshot();
                item_hook::item_frame(
                    &mut frame,
                    &contexts,
                    &j.config.performance,
                    place,
                    set.outlines,
                    model,
                    mask,
                    centre,
                    window_height,
                    j.world_m11,
                    j.camera_forward,
                    j.camera_up,
                );
            }
            if place.gui {
                // A GUI item's outline is the flat one drawn below, from its
                // retained record (`GuiOutlines`); the extruded pass would draw
                // a second, opaque rim over the slot.
                frame.outline = false;
            }
            let epoch = j.silhouettes.generation();
            {
                let mut sink = Sink {
                    batch: &mut batch,
                    images: &mut images,
                    source: None,
                };
                item_hook::effects(
                    &mut set,
                    &look,
                    &frame,
                    &mut j.fx,
                    &mut j.cache,
                    &mut j.silhouettes,
                    epoch,
                    &source,
                    &mut sink,
                );
            }
            // The ribbon a swing of this instance lays, and the particles it
            // sheds along the blade (`ItemHook.swingTrail`).
            if place.where_.in_world()
                && let Some(model_blade) = item_hook::blade(&mesh)
                && model.determinant().abs() > 1e-12
            {
                let key = frame.instance.as_deref().unwrap_or("item");
                let to_trail = |point: [f32; 3]| -> [f64; 3] {
                    let at = model.transform_point3(glam::Vec3::from_array(point));
                    [f64::from(at.x), f64::from(at.y), f64::from(at.z)]
                };
                let blade = [to_trail(model_blade[0]), to_trail(model_blade[1])];
                attack::swing(&mut j.trails, key, blade, j.clock, &look);
                let mut ribbons = Vec::new();
                j.trails
                    .render(key, &mut |quad| ribbons.push(quad), j.clock);
                if !ribbons.is_empty() {
                    let from_trail = model.inverse();
                    let mut sink = Sink {
                        batch: &mut batch,
                        images: &mut images,
                        source: None,
                    };
                    for ribbon in ribbons {
                        let mut xyz = [[0.0f32; 3]; 4];
                        for (v, corner) in xyz.iter_mut().zip(ribbon.xyz) {
                            let at = from_trail.transform_point3(glam::Vec3::new(
                                corner[0] as f32,
                                corner[1] as f32,
                                corner[2] as f32,
                            ));
                            *v = [at.x, at.y, at.z];
                        }
                        sink.trail_quad(
                            ribbon.texture,
                            crate::game::jacaranda::core::fx::FxQuad {
                                material: if ribbon.additive {
                                    crate::game::jacaranda::core::fx::Material::Trail
                                } else {
                                    crate::game::jacaranda::core::fx::Material::TrailPainted
                                },
                                texture: crate::game::jacaranda::core::fx::FxTexture::Silhouette,
                                xyz,
                                uv: ribbon.uv,
                                colors: ribbon.argb,
                                normal: [0.0, 0.0, 1.0],
                                tone: None,
                            },
                        );
                    }
                }
                if !look.trail.particle.is_empty()
                    && j.dt > 0.0
                    && (place.where_ != Where::FirstPerson || contexts.particles_first_person)
                {
                    let swing = attack::progress(&j.trails, key);
                    let eye = (place.where_ == Where::FirstPerson).then_some(j.camera);
                    let to_world = frame
                        .to_world
                        .as_deref()
                        .map(|map| map as &crate::game::jacaranda::core::particle::ToWorld<'_>);
                    let dt = j.dt;
                    let sim = j.emitters.sim_mut();
                    attack::shed(
                        &mut j.trail_particles,
                        &look,
                        swing,
                        dt,
                        model_blade,
                        to_world,
                        eye,
                        sim,
                        None,
                    );
                }
            }
            // The light this item sheds, at the model's centre.
            {
                let world = frame.to_world.as_deref().and_then(|to_world| {
                    (!mesh.is_empty()).then(|| {
                        let center = mesh.center();
                        let mut at = to_world(center);
                        if place.where_ == Where::FirstPerson {
                            at = lights::hand_spot(j.camera, j.camera_yaw, 1.0);
                        }
                        at
                    })
                });
                item_hook::light(&mut j.lights, &look, &frame, world, &j.config.lights);
            }
            if place.where_.in_world() && j.dt > 0.0 && !mesh.is_empty() {
                let to_world = frame.to_world.as_deref().map(|map| map as &ToWorld<'_>);
                let emission = EmissionFrame {
                    instance: frame.instance.as_deref(),
                    to_world,
                    dt: j.dt,
                    particles: place.where_ != Where::FirstPerson
                        || contexts.particles_first_person,
                    glyphs: true,
                };
                j.emitters.emit(&look, &mesh, emission, OPAQUE_MASK, None);
            }
            if place.gui {
                // `GuiOutlines`: the outline is drawn flat from the model's
                // retained record, sampling the silhouette atlas. The effects
                // above leave it off so the item is not outlined twice.
                let mut outline_frame = frame.clone();
                outline_frame.outline = true;
                let atlas = images.atlas();
                let mut sink = Sink {
                    batch: &mut batch,
                    images: &mut images,
                    source: None,
                };
                item_hook::gui_outline(
                    &mut mesh,
                    &look,
                    &contexts,
                    &outline_frame,
                    &mut j.fx,
                    &mut j.gui_cache,
                    epoch,
                    atlas,
                    &mut sink,
                    model,
                );
            }
            true
        })
    }
}

fn target(place: Placement) -> super::batch::Target {
    use super::batch::Target;
    match place.where_ {
        Where::Gui => Target::Gui,
        Where::FirstPerson => Target::Hand,
        _ => Target::World,
    }
}

/// The foil the item's own quads ask for (`ItemFeatureRenderer`'s layer foil).
fn foil_of(quads: &[ItemQuad]) -> ItemFoil {
    for quad in quads {
        match quad.foil {
            Foil::None => {}
            Foil::Standard => return ItemFoil::Standard,
            Foil::Special => return ItemFoil::Special,
        }
    }
    ItemFoil::None
}

/// The item's own quads through the material of the layer they came from
/// (`ItemHook.layer`'s unshaded body).
fn emit_body(
    sink: &mut Sink<'_>,
    restyled: &RestyledQuads,
    quads: &[ItemQuad],
    light: u32,
    foil: Option<crate::gfx::jacaranda::Foil>,
) {
    for quad in restyled.all() {
        let Some(source) = quads.get(quad.index) else {
            continue;
        };
        let draw = Draw {
            stage: Stage::Body,
            material: materials::item(quad.translucent, false),
            image: Image::EntityAtlas,
            filter: Filter::Nearest,
            // The item quads are already in the pose's space.
            model: Mat4::IDENTITY,
            light: Some(light),
            color: [1.0; 4],
            band: None,
            foil,
        };
        let color = rgba(super::super::core::color::Argb(source.color));
        let vertices = std::array::from_fn::<_, 4, _>(|i| Vertex {
            pos: source.pos[i].to_array(),
            color,
            uv: source.uv[i],
            band: 0.0,
            foil_uv: source.foil_uv[i],
        });
        sink.batch.quad(draw, vertices);
    }
}

/// Capture the draw's baked layers as one quad set (`ItemHook.capture`).
fn capture<'a>(state: &'a ItemRenderState, source: &NamedSprites<'a>) -> Option<QuadSet> {
    let mut captures = Vec::new();
    for layer in &state.layers {
        let LayerGeometry::Quads(baked) = &layer.geometry else {
            // A special model's geometry arrives as item quads, which have no
            // baked quads to grow outlines from, as in the reference.
            continue;
        };
        for quad in &baked.quads {
            captures.push(capture_quad(quad, source));
        }
    }
    QuadSet::new(captures, false, source)
}

fn capture_quad<'a>(quad: &'a ModelQuad, source: &NamedSprites<'a>) -> QuadCapture<'a> {
    QuadCapture {
        xyz: quad.positions,
        uv: quad.uv,
        normal: crate::item_render::direction_vector(quad.facing).to_array(),
        sprite: source.id(&quad.material.sprite),
        sprite_path: &quad.material.sprite,
        material: QuadMaterial {
            atlas: AtlasKind::Items,
            sheet: if quad.material.force_translucent {
                QuadSheet::TranslucentItem
            } else {
                QuadSheet::CutoutItem
            },
        },
        inside_out: false,
    }
}

impl Game<'_> {
    /// The style contexts of this frame, as the settings page edits them.
    pub(in crate::game) fn jacaranda_contexts(&self) -> Contexts {
        let dir = crate::logging::player_dir().join("config");
        Jacaranda::with(&dir, |j| j.config.contexts.clone())
    }
}
