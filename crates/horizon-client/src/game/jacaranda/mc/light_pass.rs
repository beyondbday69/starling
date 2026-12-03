//! `LightPass`: the colored lights Jacaranda's items shed, projected onto the
//! surfaces around them (`LightSplats`), as the two passes that darken and fill.

use super::super::core::{
    color::Argb,
    particle::{
        LightQuad, LightSource,
        light_splats::{BlockBox, Blocks, LightSplats, MAX_BOXES},
    },
};
use super::batch::rgba;
use super::state::Jacaranda;
use crate::game::Game;
use crate::gfx::jacaranda::{Batch, Draw, Filter, Image, Material, Stage, Vertex};
use horizon_client::world::World;
use horizon_items::blocks::{BlockFacts, MAP_COLORS};
use horizon_world::{
    block_collision::BlockCollisionRegistry, level::Behaviours, level::data::state_flags,
};

/// `LightPass.draw`'s face budget: the lights nearest the camera first.
const MAX_FACES: usize = 1500;
/// `LightPass`'s `1.6` on the brightening pass.
const BRIGHTEN_GAIN: f32 = 1.6;
/// `LightPass`'s `0.22` on the filling pass.
const FILL_ALPHA: f32 = 0.22;

/// Emit both passes for `lights` into `batch`, and say whether anything was
/// drawn. Positions are made camera-relative, as the world's own geometry is.
pub(in crate::game) fn emit(
    batch: &mut Batch,
    lights: &[&LightSource],
    camera: [f64; 3],
    blocks: &impl Blocks,
    strength: f32,
) -> bool {
    if lights.is_empty() {
        return false;
    }
    let before = batch.mark();
    {
        let mut brighten = |quad: LightQuad| {
            push(
                batch,
                quad,
                camera,
                Material::LightBrighten,
                Stage::Brighten,
                |color| {
                    let gain = f32::from(color.a()) / 255.0 * BRIGHTEN_GAIN;
                    let scale = |c: u8| (f32::from(c) / 255.0 * gain).min(1.0);
                    [scale(color.r()), scale(color.g()), scale(color.b()), 1.0]
                },
            );
        };
        LightSplats::build(
            lights.iter().copied(),
            camera,
            blocks,
            strength,
            MAX_FACES,
            &mut brighten,
        );
    }
    {
        let mut fill = |quad: LightQuad| {
            push(
                batch,
                quad,
                camera,
                Material::LightFill,
                Stage::Fill,
                |color| {
                    [
                        f32::from(color.r()) / 255.0,
                        f32::from(color.g()) / 255.0,
                        f32::from(color.b()) / 255.0,
                        f32::from(color.a()) / 255.0 * FILL_ALPHA,
                    ]
                },
            );
        };
        LightSplats::build(
            lights.iter().copied(),
            camera,
            blocks,
            strength,
            MAX_FACES,
            &mut fill,
        );
    }
    batch.mark() > before
}

fn push(
    batch: &mut Batch,
    quad: LightQuad,
    camera: [f64; 3],
    material: Material,
    stage: Stage,
    color: impl Fn(Argb) -> [f32; 4],
) {
    let draw = Draw {
        stage,
        material,
        image: Image::White,
        filter: Filter::Nearest,
        model: glam::Mat4::IDENTITY,
        // The projected passes read no lightmap: they darken what they land on.
        light: None,
        color: [1.0; 4],
        band: None,
        foil: None,
    };
    let colors = quad.colors.map(|argb| {
        let [r, g, b, a] = color(argb);
        let to_byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        to_byte(r) | to_byte(g) << 8 | to_byte(b) << 16 | to_byte(a) << 24
    });
    let vertices = std::array::from_fn::<_, 4, _>(|index| {
        let [x, y, z] = quad.xyz[index];
        Vertex {
            pos: [
                x - camera[0] as f32,
                y - camera[1] as f32,
                z - camera[2] as f32,
            ],
            color: colors[index],
            uv: [0.0; 2],
            band: 0.0,
            foil_uv: [0.0; 2],
        }
    });
    batch.quad(draw, vertices);
}

/// The level as the projected light reads it (`LightPass.draw`'s
/// `LightSplats.Blocks`): the solid faces, their shape, the block's map colour
/// and the sky-darkened light around it.
pub(in crate::game) struct LevelBlocks<'a, 'r> {
    pub world: &'a World,
    pub behaviours: &'a Behaviours,
    pub facts: &'a BlockFacts,
    pub collision: &'a BlockCollisionRegistry<'r>,
    /// The dimension's sky darkening, as `Level.getSkyDarken` reports it.
    pub sky_darken: i32,
}

impl Blocks for LevelBlocks<'_, '_> {
    fn solid(&self, at: [i32; 3]) -> bool {
        let state = self.world.block(at[0], at[1], at[2]);
        self.behaviours.facts(state).flags & state_flags::SOLID_RENDER != 0
    }

    /// `LevelReader.getMaxLocalRawBrightness`: the brighter of the block light
    /// and the sky light the dimension's darkening leaves.
    fn ambient(&self, at: [i32; 3]) -> f32 {
        let light = self.world.light(at[0], at[1], at[2]);
        let sky = i32::from(light >> 4) - self.sky_darken;
        let level = sky.max(i32::from(light & 15)).clamp(0, 15);
        level as f32 / 15.0
    }

    /// How much of the light a block's own colour takes out of the pass.
    fn brightness(&self, at: [i32; 3]) -> f32 {
        let state = self.world.block(at[0], at[1], at[2]);
        let color = MAP_COLORS
            .get(usize::from(self.facts.get(state).map_color))
            .copied()
            .unwrap_or(0);
        let channel = |shift: u32| ((color >> shift) & 0xff) as f32;
        (0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)) / 255.0
    }

    fn boxes(&self, at: [i32; 3], into: &mut [BlockBox; MAX_BOXES]) -> usize {
        let state = self.world.block(at[0], at[1], at[2]);
        if self.world.is_air(state) {
            return 0;
        }
        if self.behaviours.facts(state).flags & state_flags::SOLID_RENDER != 0 {
            into[0] = BlockBox::FULL;
            return 1;
        }
        if let Some(shape) = self.collision.plain_shape(state)
            && !shape.is_empty()
        {
            let mut count = 0;
            for bounds in shape.boxes() {
                if count == MAX_BOXES {
                    break;
                }
                let (lo, hi) = (bounds.min_position(), bounds.max_position());
                into[count] = BlockBox {
                    min: [lo.x as f32, lo.y as f32, lo.z as f32],
                    max: [hi.x as f32, hi.y as f32, hi.z as f32],
                };
                count += 1;
            }
            return count;
        }
        // A shape nothing collides with, as a plant's cross: only a thin,
        // whole-block floor can catch the light.
        let outline = &self.facts.get(state).outline;
        if outline.is_empty() {
            return 0;
        }
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for bounds in outline.iter() {
            for i in 0..3 {
                lo[i] = lo[i].min(bounds[i]);
                hi[i] = hi[i].max(bounds[i + 3]);
            }
        }
        let Some(floor) = LightSplats::thin_floor(lo, hi) else {
            return 0;
        };
        into[0] = BlockBox {
            min: [0.0; 3],
            max: [1.0, floor, 1.0],
        };
        1
    }
}

impl Game<'_> {
    /// This frame's camera and projection `m11`, as the item draws and the
    /// projected light read them.
    pub(in crate::game) fn jacaranda_set_camera(
        &self,
        at: [f64; 3],
        yaw: f32,
        m11: f32,
        forward: [f32; 3],
        up: [f32; 3],
    ) {
        let dir = crate::logging::player_dir().join("config");
        Jacaranda::with(&dir, |state| {
            state.camera = at;
            state.camera_yaw = yaw;
            state.world_m11 = m11;
            state.camera_forward = forward;
            state.camera_up = up;
        });
    }

    /// Project the lights last frame's item draws collected onto the surfaces
    /// around them (`LightPass.draw`), after the level's own geometry.
    pub(in crate::game) fn jacaranda_world_lights(&mut self, camera: [f64; 3]) {
        let (Some(cell), Some(images_cell)) = (
            self.jacaranda_batch.as_ref(),
            self.jacaranda_images.as_ref(),
        ) else {
            return;
        };
        let dir = crate::logging::player_dir().join("config");
        let orientation = self.camera_orientation();
        let right = (orientation * glam::Vec3::X).to_array();
        let up = (orientation * glam::Vec3::Y).to_array();
        let forward = (orientation * glam::Vec3::NEG_Z).to_array();
        let mut batch = cell.borrow_mut();
        let mut images = images_cell.borrow_mut();
        let blocks = LevelBlocks {
            world: &self.world,
            behaviours: self.res.behaviours(),
            facts: self.res.facts(),
            collision: self.collision,
            sky_darken: self.sky_darken(),
        };
        Jacaranda::with(&dir, |state| {
            let settings = state.config.lights.clone();
            if settings.enabled && settings.built_in {
                let lights: Vec<&LightSource> = state
                    .lights
                    .nearest(camera, settings.max_sources.max(0) as usize)
                    .collect();
                if !lights.is_empty() {
                    emit(
                        batch.batch(super::batch::Target::World),
                        &lights,
                        camera,
                        &blocks,
                        settings.strength,
                    );
                }
            }
            batch.set_target(super::batch::Target::World);
            batch.set_model(glam::Mat4::IDENTITY);
            batch.set_light(super::batch::FULL_BRIGHT, true);
            let mut sink = super::batch::Sink {
                batch: &mut batch,
                images: &mut images,
                source: None,
            };
            state.emitters.sim_mut().render(
                super::super::core::particle::ParticleCamera {
                    position: camera,
                    right,
                    up,
                    forward,
                    near: 0.25,
                },
                &mut sink,
            );
        });
    }
}

/// A light's colour as the renderer's vertex colour: the two passes read it
/// through `LightQuad.colors`' `Argb`.
pub(in crate::game) fn vertex(argb: Argb) -> u32 {
    rgba(argb)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dark blocks under an open sky: a light above the floor reaches the floor.
    struct Floor;

    impl Blocks for Floor {
        fn solid(&self, at: [i32; 3]) -> bool {
            at[1] <= 0
        }
        fn ambient(&self, _: [i32; 3]) -> f32 {
            0.0
        }
        fn boxes(&self, at: [i32; 3], into: &mut [BlockBox; MAX_BOXES]) -> usize {
            if at[1] <= 0 {
                into[0] = BlockBox::FULL;
                1
            } else {
                0
            }
        }
    }

    fn light() -> LightSource {
        LightSource {
            position: [0.5, 1.0, 0.5],
            rgb: [1.0, 0.5, 0.25],
            radius: 3.0,
            strength: 1.0,
            level: 15,
            instance: None,
            own_hand: false,
        }
    }

    /// A brightening pass and a filling pass over the same faces, drawn only
    /// when the light reaches a surface at all.
    #[test]
    fn both_passes_are_drawn_over_the_faces_the_light_reaches() {
        let mut batch = Batch::default();
        let sources = [light()];
        let refs = [&sources[0]];
        assert!(emit(&mut batch, &refs, [0.0; 3], &Floor, 0.5));
        assert!(batch.mark() > 0);
        // Nothing without strength: `LightSplats::build`'s `power <= 0.01` guard.
        let mut none = Batch::default();
        assert!(!emit(&mut none, &refs, [0.0; 3], &Floor, 0.0));
        assert_eq!(none.mark(), 0);
        // And nothing with no light at all.
        assert!(!emit(&mut none, &[], [0.0; 3], &Floor, 1.0));
    }

    /// The vertex colour is RGBA8 with red in the low byte, as the shader reads it.
    #[test]
    fn projected_colours_use_the_renderer_byte_order() {
        assert_eq!(vertex(Argb(0xff33_2211)), 0xff11_2233);
        assert_eq!(vertex(Argb(0x8000_0000)), 0x8000_0000);
    }
}
