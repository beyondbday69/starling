use std::sync::Arc;

use super::super::{
    color::{Argb, Blend, Gradient},
    config::Performance,
    style::{EmitShape, Emitter, GlyphAlphabet, Space, Style},
};
use super::{
    light_splats::{BlockBox, Blocks, LightQuad, LightSplats, MAX_BOXES},
    *,
};

const CAMERA: ParticleCamera = ParticleCamera {
    position: [0.0; 3],
    right: [1.0, 0.0, 0.0],
    up: [0.0, 1.0, 0.0],
    forward: [0.0, 0.0, -1.0],
    near: 0.0,
};

fn particle(texture: ParticleTexture, position: [f64; 3]) -> ParticleSpawn {
    ParticleSpawn {
        texture,
        colors: None,
        additive: false,
        position,
        velocity: [0.0; 3],
        lifetime: 1.0,
        size: 2.0,
        rotation: 0.0,
        spin: 0.0,
        gravity: 0.0,
        drag: 0.0,
        alpha: 1.0,
    }
}

fn close(actual: [f32; 3], expected: [f32; 3]) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-6),
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn simulation_integrates_drag_gravity_and_rotation_until_expiry() {
    let mut sim = ParticleSim::new(16);
    let mut colors = Gradient::of(&[Argb::WHITE, Argb::BLACK]);
    colors.set_blend(Blend::Rgb);
    assert_eq!(colors.sample(0.5), Argb(0xff80_8080));
    let position = [20_000_000.0, 5.0, -20_000_000.0];
    let camera = ParticleCamera { position, ..CAMERA };
    sim.spawn(ParticleSpawn {
        colors: Some(colors.clone()),
        velocity: [8.0, 0.0, -4.0],
        spin: 0.5,
        gravity: 4.0,
        drag: 0.75,
        ..particle(ParticleTexture::Shape(ParticleShape::Dot), position)
    });
    colors.stops_mut()[1].color = Argb::WHITE;
    assert_eq!(colors.sample(0.5), Argb::WHITE);
    sim.render(camera, &mut |_: ParticleQuad<'_>| {
        panic!("new particle has no opacity")
    });
    sim.step(0.5);
    let mut quads = 0;
    sim.render(camera, &mut |quad: ParticleQuad<'_>| {
        quads += 1;
        // One half-second with a drag multiplier of 1/2 and downward velocity 2.
        // The billboard is two blocks wide and has completed a quarter turn.
        close(quad.xyz[0], [3.0, -2.0, -1.0]);
        close(quad.xyz[1], [3.0, 0.0, -1.0]);
        close(quad.xyz[2], [1.0, 0.0, -1.0]);
        assert_eq!(
            quad.color,
            Argb(0xff80_8080),
            "live particles keep their ramp after a style edit"
        );
    });
    assert_eq!(quads, 1);
    sim.step(0.5);
    assert_eq!(sim.count(), 0);
}

#[test]
fn capacity_changes_trim_particles_and_allow_emission_again() {
    let mut sim = ParticleSim::new(0);
    let sprite = ParticleTexture::Shape(ParticleShape::Dot);
    for _ in 0..18 {
        sim.spawn(particle(sprite.clone(), [0.0; 3]));
    }
    assert_eq!(sim.count(), 16);
    assert!(sim.full());
    sim.set_capacity(1);
    assert_eq!(sim.count(), 1);
    sim.set_capacity(0);
    sim.spawn(particle(sprite.clone(), [0.0; 3]));
    assert_eq!(sim.count(), 0);
    sim.set_capacity(20);
    sim.spawn(ParticleSpawn {
        lifetime: 0.0,
        ..particle(sprite, [0.0; 3])
    });
    sim.step(0.025);
    assert_eq!(sim.count(), 1, "even a zero lifetime lasts at least 0.05 s");
    sim.step(0.025);
    assert_eq!(sim.count(), 0);
}

#[test]
fn render_orders_additive_then_far_to_near_painted_quads() {
    let mut sim = ParticleSim::new(16);
    for (texture, distance, additive) in [
        (ParticleTexture::Glyph(3), 1.0, false),
        (ParticleTexture::Shape(ParticleShape::Twinkle), 3.0, true),
        (ParticleTexture::Shape(ParticleShape::Dot), 8.0, false),
    ] {
        sim.spawn(ParticleSpawn {
            additive,
            ..particle(texture, [0.0, 0.0, -distance])
        });
    }
    sim.step(0.25);
    let mut order = Vec::new();
    sim.render(CAMERA, &mut |quad: ParticleQuad<'_>| {
        order.push((quad.texture.clone(), quad.additive, quad.color.a()));
        match quad.texture {
            ParticleTexture::Shape(ParticleShape::Dot) => {
                assert_eq!(quad.uv[0], [64.5 / 256.0, 63.5 / 256.0]);
                assert_eq!(quad.uv[2], [127.5 / 256.0, 0.5 / 256.0]);
            }
            ParticleTexture::Glyph(_) => {
                assert_eq!(quad.uv, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
            }
            _ => {}
        }
    });
    assert_eq!(
        order,
        [
            (ParticleTexture::Shape(ParticleShape::Twinkle), true, 204),
            (ParticleTexture::Shape(ParticleShape::Dot), false, 255),
            (ParticleTexture::Glyph(3), false, 255),
        ]
    );
}

#[test]
fn world_pass_shrinks_and_fades_particles_close_to_the_eye() {
    let mut sim = ParticleSim::new(16);
    sim.spawn(particle(ParticleTexture::Glyph(0), [0.0, 0.0, -0.1]));
    sim.spawn(particle(ParticleTexture::Glyph(1), [0.0, 0.0, -0.3]));
    sim.step(0.5);
    let mut quads = 0;
    sim.render(
        ParticleCamera {
            near: 1.25,
            ..CAMERA
        },
        &mut |quad: ParticleQuad<'_>| {
            quads += 1;
            assert_eq!(quad.texture, &ParticleTexture::Glyph(1));
            assert_eq!(quad.color.a(), 128);
            close(quad.xyz[0], [-0.24, -0.24, -0.3]);
        },
    );
    assert_eq!(quads, 1);
}

struct Mesh<'a>(&'a [QuadKind]);

impl EmissionMesh for Mesh<'_> {
    fn bounds(&self) -> Option<[[f32; 3]; 2]> {
        (!self.0.is_empty()).then(|| [[0.0; 3], [1.0, 1.0, (self.0.len() - 1) as f32]])
    }

    fn quad_count(&self) -> usize {
        self.0.len()
    }

    fn quad_kind(&self, index: usize) -> QuadKind {
        self.0[index]
    }

    fn surface(&self, index: usize) -> QuadSurface {
        QuadSurface {
            xyz: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
                .map(|[x, y]| [x, y, index as f32]),
            uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        }
    }
}

fn look(emitter: Emitter) -> Style {
    let mut look = Style::default();
    look.particles.enabled = true;
    look.particles.emitters.push(emitter);
    look
}

fn frame<'a>(id: &'a str, dt: f32, to_world: &'a ToWorld<'a>) -> EmissionFrame<'a> {
    EmissionFrame {
        instance: Some(id),
        to_world: Some(to_world),
        dt,
        particles: true,
        glyphs: true,
    }
}

fn local([x, y, z]: [f32; 3]) -> [f64; 3] {
    [f64::from(x), f64::from(y), f64::from(z)]
}

#[test]
fn emission_accumulates_by_instance_but_counts_repeated_draws_once() {
    let perf = Performance::default();
    let mut emitters = Emitters::new(ParticleSim::new(16));
    let mut look = look(Emitter {
        rate: 5.0,
        shape: EmitShape::Center,
        ..Emitter::default()
    });
    for expected in [0, 2] {
        emitters.begin_frame(0.1, &perf);
        for id in ["hand", "hand", "ground", "ground"] {
            emitters.emit(&look, &Mesh(&[]), frame(id, 0.1, &local), OPAQUE_MASK, None);
        }
        assert_eq!(emitters.sim().count(), expected);
    }
    look.particles.emitters[0].rate = 200.0;
    emitters.begin_frame(0.1, &perf);
    emitters.emit(
        &look,
        &Mesh(&[]),
        frame("hand", 0.1, &local),
        OPAQUE_MASK,
        None,
    );
    assert_eq!(
        emitters.sim().count(),
        14,
        "at most twelve from one emitter per frame"
    );
    emitters.begin_frame(0.0025, &perf);
    emitters.emit(
        &look,
        &Mesh(&[]),
        frame("hand", 0.0025, &local),
        OPAQUE_MASK,
        None,
    );
    assert_eq!(
        emitters.sim().count(),
        14,
        "discard excess spawns rather than backlogging them"
    );
    emitters.clear();
    assert_eq!(emitters.sim().count(), 0);
}

#[test]
fn movement_only_emitters_ignore_teleports_and_forget_inactive_instances() {
    let perf = Performance::default();
    let mut emitters = Emitters::new(ParticleSim::new(16));
    let look = look(Emitter {
        rate: 20.0,
        only_moving: true,
        ..Emitter::default()
    });
    let draw = |emitters: &mut Emitters, offset: f64| {
        emitters.begin_frame(0.1, &perf);
        let transform = |p| {
            let [x, y, z] = local(p);
            [x + offset, y, z]
        };
        emitters.emit(
            &look,
            &Mesh(&[]),
            frame("item", 0.1, &transform),
            OPAQUE_MASK,
            None,
        );
    };
    draw(&mut emitters, 0.0);
    draw(&mut emitters, 5.0);
    assert_eq!(emitters.sim().count(), 0);
    draw(&mut emitters, 5.2);
    assert_eq!(emitters.sim().count(), 2);
    for _ in 0..255 {
        emitters.begin_frame(0.1, &perf);
    }
    draw(&mut emitters, 5.6);
    assert_eq!(
        emitters.sim().count(),
        2,
        "an abandoned instance starts with no motion history"
    );
}

#[test]
fn vanilla_budget_is_separate_and_requests_use_game_tick_velocity() {
    let perf = Performance {
        max_particles: 0,
        max_vanilla_per_second: 10,
        ..Performance::default()
    };
    let look = look(Emitter {
        particle: "minecraft:flame".into(),
        rate: 200.0,
        size: 2.0,
        speed: 1.0,
        spread: 0.0,
        shape: EmitShape::Center,
        colors: Gradient::solid(Argb(0xffa2_b3c4)),
        ..Emitter::default()
    });
    let mut emitters = Emitters::new(ParticleSim::new(16));
    let mut velocities = Vec::new();
    let mut spawn = |p: VanillaParticle<'_>, sim: &mut ParticleSim| {
        assert!(sim.full());
        assert_eq!(
            (p.id, p.position, p.size, p.color),
            ("minecraft:flame", [1.5, 2.5, 3.5], 2.0, Argb(0xffa2_b3c4))
        );
        velocities.push(p.velocity.map(|v| v as f32));
        false // A rejected request still consumes a token.
    };
    let at = |p| {
        let [x, y, z] = local(p);
        [x + 1.0, y + 2.0, z + 3.0]
    };
    for (refill, dt) in [(0.1, 0.1), (0.05, 0.05), (4.0, 0.1)] {
        emitters.begin_frame(refill, &perf);
        emitters.emit(
            &look,
            &Mesh(&[]),
            frame("item", dt, &at),
            OPAQUE_MASK,
            Some(&mut spawn),
        );
    }
    // Initial token, no token at half, then a saved burst of two.
    assert_eq!(velocities.len(), 3);
    close(velocities[0], [-0.027_514_333, 0.059_198_6, -0.002_117_263]);
    assert_eq!(emitters.sim().count(), 0);
}

#[test]
fn emission_samples_silhouettes_edges_and_tips_of_the_preferred_faces() {
    struct Mask;
    impl AlphaMask for Mask {
        fn alpha(&self, u: f32, _v: f32) -> u8 {
            if u >= 0.7 { 128 } else { 127 }
        }
        fn texel(&self) -> f32 {
            0.125
        }
    }
    let mesh = Mesh(&[QuadKind::Face, QuadKind::Solid, QuadKind::Cover]);
    // Positions observed from the original seeded stream and UV sampling rules.
    for (shape, mask, expected) in [
        (EmitShape::Center, OPAQUE_MASK, [0.5, 0.5, 1.0]),
        (
            EmitShape::Around,
            OPAQUE_MASK,
            [0.055_464_745, 1.456_441_9, 0.965_792_5],
        ),
        (EmitShape::Silhouette, &Mask, [0.953_323, 0.525_099_75, 0.0]),
        (EmitShape::Edge, &Mask, [0.756_554_84, 0.014_685_817, 0.0]),
        (EmitShape::Tip, &Mask, [0.843_007_86, 0.924_849_33, 0.0]),
        (EmitShape::Edge, OPAQUE_MASK, [0.5, 0.5, 1.0]),
    ] {
        let look = look(Emitter {
            particle: "minecraft:dust".into(),
            rate: 10.0,
            shape,
            spread: 0.0,
            ..Emitter::default()
        });
        let mut emitters = Emitters::new(ParticleSim::new(16));
        emitters.begin_frame(0.1, &Performance::default());
        let mut emitted = None;
        let mut spawn = |p: VanillaParticle<'_>, _: &mut ParticleSim| {
            assert!(emitted.is_none());
            emitted = Some(p.position.map(|p| p as f32));
            true
        };
        emitters.emit(
            &look,
            &mesh,
            frame("item", 0.1, &local),
            mask,
            Some(&mut spawn),
        );
        close(emitted.expect("one particle"), expected);
    }
}

#[test]
fn particle_ids_emit_glyphs_custom_textures_and_builtin_sheet_cells() {
    let mut look = Style::default();
    look.particles.enabled = true;
    for id in [
        "jacaranda:glyph",
        "jacaranda:rune",
        "custom:firefly",
        "jacaranda:pixel",
        "jacaranda:unknown",
    ] {
        look.particles.emitters.push(Emitter {
            particle: id.into(),
            shape: EmitShape::Center,
            rate: 10.0,
            ..Emitter::default()
        });
    }
    let mut emitters = Emitters::new(ParticleSim::new(16));
    emitters.begin_frame(0.1, &Performance::default());
    emitters.emit(
        &look,
        &Mesh(&[]),
        frame("item", 0.1, &local),
        OPAQUE_MASK,
        None,
    );
    emitters.sim_mut().step(0.25);
    let mut textures = Vec::new();
    emitters
        .sim_mut()
        .render(CAMERA, &mut |p: ParticleQuad<'_>| {
            textures.push(p.texture.clone());
        });
    assert!(matches!(textures.as_slice(), [
        ParticleTexture::Glyph(0..=25),
        ParticleTexture::Glyph(32..=57),
        ParticleTexture::Custom(name),
        ParticleTexture::Shape(ParticleShape::Pixel),
        ParticleTexture::Shape(ParticleShape::Sparkle),
    ] if &**name == "firefly"));
}

#[test]
fn world_glyphs_rise_and_fade_using_the_selected_alphabet() {
    let perf = Performance::default();
    let mut emitters = Emitters::new(ParticleSim::new(16));
    emitters.begin_frame(0.1, &perf);
    let mut look = Style::default();
    look.glyphs.enabled = true;
    look.glyphs.alphabet = GlyphAlphabet::Greek;
    look.glyphs.count = 32;
    look.glyphs.opacity = 0.5;
    look.glyphs.colors = Gradient::solid(Argb(0xff33_66cc));
    let mesh = Mesh(&[]);
    emitters.emit(&look, &mesh, frame("item", 0.1, &local), OPAQUE_MASK, None);
    assert_eq!(
        emitters.sim().count(),
        0,
        "attached glyphs are not particles"
    );
    look.glyphs.space = Space::World;
    emitters.emit(
        &look,
        &mesh,
        EmissionFrame {
            glyphs: false,
            ..frame("item", 0.1, &local)
        },
        OPAQUE_MASK,
        None,
    );
    assert_eq!(emitters.sim().count(), 0);
    emitters.emit(&look, &mesh, frame("item", 0.1, &local), OPAQUE_MASK, None);
    assert_eq!(emitters.sim().count(), 1);
    emitters.sim_mut().step(1.0);
    emitters
        .sim_mut()
        .render(CAMERA, &mut |p: ParticleQuad<'_>| {
            assert_eq!(p.texture, &ParticleTexture::Glyph(132));
            assert_eq!(p.color, Argb(0x5533_66cc));
            assert!(p.xyz[0][1] > 0.53, "even the bottom edge has risen");
        });
}

fn light(instance: Option<&str>, position: [f64; 3]) -> LightEmission {
    LightEmission {
        instance: instance.map(Arc::from),
        position,
        color: Argb(0xff33_66cc),
        level: 15,
        radius: 2.0,
        flicker: 0.0,
        time: 0.0,
        own_hand: false,
    }
}

#[test]
fn lights_publish_completed_frames_and_choose_closest_sources_in_draw_order() {
    let mut field = LightField::default();
    field.add(light(Some("far"), [6.0, 0.0, 0.0]));
    field.add(LightEmission {
        level: 0,
        ..light(Some("first"), [0.0; 3])
    });
    field.add(LightEmission {
        level: 11,
        own_hand: true,
        ..light(Some("first"), [0.5, 0.0, 0.0])
    });
    field.add(light(Some("first"), [0.0; 3]));
    field.add(LightEmission {
        level: 9,
        ..light(Some("second"), [-0.5, 0.0, 0.0])
    });
    field.add(light(None, [9.0, 0.0, 0.0]));
    field.add(light(None, [-9.0, 0.0, 0.0]));
    assert_eq!(field.level_at([0.0; 3]), 0);
    field.next_frame();
    assert_eq!(field.lights().len(), 5);
    assert_eq!(field.level_at([0.0; 3]), 11);
    let closest: Vec<_> = field
        .nearest([0.0; 3], 2)
        .map(|s| (s.instance.as_deref(), s.own_hand))
        .collect();
    assert_eq!(closest, [(Some("first"), true), (Some("second"), false)]);
    field.add(light(Some("first"), [2.0, 0.0, 0.0]));
    field.next_frame();
    assert_eq!(field.lights().len(), 1);
    assert_eq!(field.level_at([0.0; 3]), 13);
}

#[test]
fn light_flicker_keeps_the_reference_phase_for_unicode_instance_names() {
    let mut field = LightField::default();
    field.add(LightEmission {
        level: 9,
        radius: 5.0,
        flicker: 0.8,
        time: 1.25,
        ..light(Some("手🌧"), [0.0; 3])
    });
    field.next_frame();
    let s = &field.lights()[0];
    close(
        [s.strength, s.radius, s.rgb[2]],
        [0.479_269_33, 4.899_391, 0.8],
    );
    assert_eq!(
        field.level_at([0.0; 3]),
        9,
        "flicker only changes the projected light"
    );
}

#[test]
fn light_splats_subdivide_a_lit_face_with_outward_winding_and_falloff() {
    struct Cube;
    impl Blocks for Cube {
        fn solid(&self, at: [i32; 3]) -> bool {
            at == [0; 3]
        }
        fn ambient(&self, _at: [i32; 3]) -> f32 {
            0.8
        }
        fn brightness(&self, _at: [i32; 3]) -> f32 {
            0.5
        }
    }
    let mut field = LightField::default();
    field.add(light(None, [0.5, 1.25, 0.5]));
    field.next_frame();
    let mut quads: Vec<LightQuad> = Vec::new();
    let faces = LightSplats::build(field.lights(), [0.5, 1.0, 0.5], &Cube, 1.0, 1, &mut |q| {
        quads.push(q)
    });
    assert_eq!((faces, quads.len()), (1, 16));
    let first = quads[0];
    assert_eq!(first.normal, [0, 1, 0]);
    close(first.xyz[0], [-0.5, 0.004, -0.25]);
    close(first.xyz[1], [-0.25, 0.004, -0.25]);
    close(first.xyz[2], [-0.25, 0.004, -0.5]);
    assert_eq!(first.colors[0], Argb(0x2133_66cc));
    assert_eq!(
        quads.iter().flat_map(|q| q.colors).map(Argb::a).max(),
        Some(0x42)
    );
}

#[test]
fn light_splats_omit_covered_block_and_internal_box_faces() {
    struct Stack;
    impl Blocks for Stack {
        fn solid(&self, at: [i32; 3]) -> bool {
            at == [0, 0, 0]
        }
        fn ambient(&self, _at: [i32; 3]) -> f32 {
            0.0
        }
        fn boxes(&self, at: [i32; 3], into: &mut [BlockBox; MAX_BOXES]) -> usize {
            if self.solid(at) {
                into[0] = BlockBox::FULL;
                1
            } else if at == [0, 1, 0] {
                into[0] = BlockBox {
                    max: [1.0, 0.5, 1.0],
                    ..BlockBox::FULL
                };
                into[1] = BlockBox {
                    min: [0.0, 0.5, 0.0],
                    ..BlockBox::FULL
                };
                2
            } else {
                0
            }
        }
    }
    let mut field = LightField::default();
    field.add(LightEmission {
        radius: 4.0,
        ..light(None, [0.5, 2.5, 0.5])
    });
    field.next_frame();
    let faces = LightSplats::build(field.lights(), [0.0; 3], &Stack, 1.0, 10, &mut |q| {
        assert_eq!(q.normal, [0, 1, 0]);
        assert!(q.xyz.iter().all(|p| (p[1] - 2.004).abs() < 1e-6));
    });
    assert_eq!(faces, 1);
    assert_eq!(
        LightSplats::thin_floor([0.0; 3], [1.0, 0.125, 1.0]),
        Some(0.125)
    );
    assert_eq!(LightSplats::thin_floor([0.0; 3], [0.75, 0.125, 1.0]), None);
    assert_eq!(LightSplats::thin_floor([0.0; 3], [1.0, 0.25, 1.0]), None);
}
