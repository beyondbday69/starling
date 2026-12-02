use std::sync::Arc;

use super::super::super::{color::Gradient, particle::AlphaMask};
use super::*;

const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

#[derive(Clone, Copy)]
enum Mask {
    Hole,
    Gap,
}

impl AlphaMask for Mask {
    fn alpha(&self, u: f32, v: f32) -> u8 {
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return 0;
        }
        let [x, y] = [u, v].map(|p| (p / self.texel()) as i32);
        match self {
            Self::Hole => {
                let inside = (1..=6).contains(&x) && (1..=6).contains(&y);
                let cut = (3..=4).contains(&x) && (3..=4).contains(&y) || x >= 5 && y <= 2;
                if !inside || cut {
                    0
                } else if x == 1 {
                    26
                } else {
                    255
                }
            }
            Self::Gap => {
                if (3..=12).contains(&y) && ((2..=6).contains(&x) || (8..=13).contains(&x)) {
                    255
                } else {
                    0
                }
            }
        }
    }

    fn texel(&self) -> f32 {
        match self {
            Self::Hole => 0.125,
            Self::Gap => 0.0625,
        }
    }
}

fn frame(mask: Option<Mask>) -> FxFrame {
    FxFrame {
        time: 0.875,
        mask: mask.map(|mask| Arc::new(mask) as Arc<dyn AlphaMask>),
        ..FxFrame::default()
    }
}

fn perspective(mask: Option<Mask>, eye: Vec3, pixel: f32) -> FxFrame {
    let mut f = frame(mask);
    f.eye_known = true;
    f.eye = eye;
    f.pixel = pixel;
    f.near = 0.1;
    f.view(sub([0.5; 3], eye), [0.0, 1.0, 0.0]);
    f
}

fn sheet(slab: bool) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.add(
        [
            [0.0, 0.0, 0.5],
            [1.0, 0.0, 0.5],
            [1.0, 1.0, 0.5],
            [0.0, 1.0, 0.5],
        ],
        UV,
        [0.0, 0.0, 1.0],
        true,
        1,
    );
    if slab {
        let z = 0.4375;
        mesh.add(
            [[1.0, 0.0, z], [0.0, 0.0, z], [0.0, 1.0, z], [1.0, 1.0, z]],
            UV,
            [0.0, 0.0, -1.0],
            true,
            1,
        );
        mesh.add(
            [
                [0.0, 0.0, z],
                [0.0, 0.0, 0.5],
                [0.0, 1.0, 0.5],
                [0.0, 1.0, z],
            ],
            UV,
            [-1.0, 0.0, 0.0],
            true,
            2,
        );
    }
    mesh
}

fn shell() -> Mesh {
    let mut mesh = Mesh::default();
    let (lo, hi, a, b) = (0.125, 0.875, 0.25, 0.75);
    for xyz in [
        [[lo, lo, b], [hi, lo, b], [hi, hi, b], [lo, hi, b]],
        [[hi, lo, a], [lo, lo, a], [lo, hi, a], [hi, hi, a]],
        [[hi, lo, b], [hi, lo, a], [hi, hi, a], [hi, hi, b]],
        [[lo, lo, a], [lo, lo, b], [lo, hi, b], [lo, hi, a]],
        [[lo, hi, b], [hi, hi, b], [hi, hi, a], [lo, hi, a]],
        [[lo, lo, a], [hi, lo, a], [hi, lo, b], [lo, lo, b]],
    ] {
        mesh.add(xyz, UV, [0.0, 0.0, 1.0], false, 0);
    }
    mesh
}

fn style() -> Style {
    let mut look = Style::default();
    look.outline.mode = OutlineMode::Gradient;
    look.outline.glint = true;
    look.outline.width = 0.75;
    look.outline.depth = 0.6;
    look.outline.opacity = 0.8;
    look.outline.colors = Gradient::of(&[Argb(0xffe0_7020), Argb(0x9020_30e0), Argb(0xff40_bb30)]);
    look.outline.animation = ColorAnimation::Shimmer;
    look.glow.radius = 1.5;
    look.glow.intensity = 0.9;
    look.glow.quality = 4;
    look.glow.pulse = 0.25;
    look
}

fn draw(mesh: &mut Mesh, frame: &FxFrame, parts: FxParts) -> Vec<FxQuad> {
    let mut quads = Vec::new();
    ItemFx::default().draw_parts(mesh, &style(), frame, &mut |quad| quads.push(quad), parts);
    quads
}

fn materials(quads: &[FxQuad]) -> impl Iterator<Item = Material> + '_ {
    quads.iter().map(|q| q.material)
}

fn pass(material: Material, count: usize) -> impl Iterator<Item = Material> {
    std::iter::repeat_n(material, count)
}

// Captured from the Fabric 1.0.7 CPU emitter. The weighted sums include the
// per-pass vertex order, but tolerate float differences in projection math.
fn check(
    quads: &[FxQuad],
    material: Material,
    count: usize,
    expected_color: u64,
    expected: [f64; 5],
) {
    let (mut n, mut color, mut sums) = (0, 0_u64, [0.0; 5]);
    for quad in quads.iter().filter(|q| q.material == material) {
        for i in 0..4 {
            color = color
                .wrapping_mul(31)
                .wrapping_add(u64::from(quad.colors[i].0));
            let weight = (1 + (n * 4 + i) % 11) as f64;
            for (sum, value) in sums
                .iter_mut()
                .zip(quad.xyz[i].into_iter().chain(quad.uv[i]))
            {
                *sum += weight * f64::from(value);
            }
        }
        assert!((length(quad.normal) - 1.0).abs() < 1.0e-5);
        n += 1;
    }
    assert_eq!(n, count, "{material:?}");
    assert_eq!(color, expected_color, "{material:?} packed colors");
    for (actual, expect) in sums.into_iter().zip(expected) {
        assert!(
            (actual - expect).abs() < 0.002,
            "{material:?}: sums {sums:?} != {expected:?}"
        );
    }
}

#[test]
fn cutout_rim_follows_the_outer_edge_and_keeps_glint_uvs() {
    use Material::*;
    let mut mesh = sheet(false);
    let quads = draw(&mut mesh, &frame(Some(Mask::Hole)), FxParts::ALL);
    assert_eq!(mesh.shape_hash(), 3_891_432_128_153_748_206);
    assert!(
        materials(&quads).eq(pass(Outline, 29)
            .chain(pass(OutlineGlint, 29))
            .chain(pass(GlowDisc, 100)))
    );
    check(
        &quads,
        Outline,
        29,
        0x1001_59fb_8840_6dec,
        [368.59847, 309.46459, 339.06991, 340.5, 340.5],
    );
    check(
        &quads,
        OutlineGlint,
        29,
        0x1001_59fb_8840_6dec,
        [368.59847, 309.46459, 339.06991, 368.59847, 309.46459],
    );
    check(
        &quads,
        GlowDisc,
        100,
        0xe20e_7bdc_1158_0b00,
        [1121.0, 1272.625, 1188.22799, 1193.0, 1191.0],
    );
}

#[test]
fn worn_item_closes_the_narrow_gap_in_its_rim() {
    let mut f = frame(Some(Mask::Gap));
    f.worn = true;
    let quads = draw(&mut sheet(false), &f, FxParts::ALL);
    check(
        &quads,
        Material::Outline,
        20,
        0x70eb_9574_a597_0823,
        [233.34691, 244.96530, 233.01720, 234.0, 234.0],
    );
    check(
        &quads,
        Material::GlowDisc,
        216,
        0x344d_26bb_086d_2200,
        [2548.90625, 2584.875, 2574.16198, 2590.0, 2587.0],
    );
}

#[test]
fn framed_cutout_slab_keeps_front_rim_and_back_glow() {
    let mut f = frame(Some(Mask::Hole));
    f.framed = true;
    let mut mesh = sheet(true);
    let quads = draw(&mut mesh, &f, FxParts::ALL);
    assert_eq!(mesh.shape_hash(), -7_752_725_999_026_149_027);
    check(
        &quads,
        Material::Outline,
        29,
        0x1001_59fb_8840_6dec,
        [368.59847, 309.46459, 340.5, 340.5, 340.5],
    );
    check(
        &quads,
        Material::GlowDisc,
        100,
        0xe20e_7bdc_1158_0b00,
        [1121.0, 1272.625, 1039.10299, 1193.0, 1191.0],
    );
}

#[test]
fn perspective_glow_fits_the_emitted_ribbons_and_caps() {
    use Material::*;
    let f = perspective(None, [1.75, 1.35, 3.75], 0.004);
    let mut mesh = shell();
    let quads = draw(&mut mesh, &f, FxParts::ALL);
    assert_eq!(mesh.shape_hash(), 1_063_242_376_674_352_358);
    let order = (0..22).flat_map(|_| [Outline, OutlineEdge]);
    assert!(
        materials(&quads).eq(order
            .chain(pass(Outline, 6))
            .chain(pass(OutlineEdge, 6))
            .chain(pass(OutlineGlint, 28))
            .chain(pass(GlowDisc, 58)))
    );
    check(
        &quads,
        Outline,
        28,
        0x363e_69a9_f8e9_82c0,
        [269.66486, 327.07424, 226.57296, 331.5, 331.5],
    );
    check(
        &quads,
        OutlineGlint,
        28,
        0x363e_69a9_f8e9_82c0,
        [269.66486, 327.07424, 226.57296, 262.91667, 287.58333],
    );
    check(
        &quads,
        OutlineEdge,
        28,
        0xd9ea_56bc_78e9_82c0,
        [289.86321, 338.85220, 273.39918, 331.5, 331.5],
    );
    check(
        &quads,
        GlowDisc,
        58,
        0xc153_3669_5861_3080,
        [533.39568, 579.52099, 278.99311, 699.0, 693.0],
    );

    let glow_only = draw(&mut mesh, &f, FxParts::GLOW);
    check(
        &glow_only,
        GlowDisc,
        58,
        0xc153_3669_5861_3080,
        [498.95139, 556.23317, 189.24925, 699.0, 693.0],
    );
}

#[test]
fn cover_geometry_occludes_rims_without_producing_an_outline() {
    use Material::*;
    let mut mesh = sheet(true);
    mesh.add_cover(
        [
            [-0.12, 0.1, 0.7],
            [0.4, 0.1, 0.7],
            [0.4, 0.85, 0.7],
            [-0.12, 0.85, 0.7],
        ],
        [0.0, 0.0, 1.0],
    );
    let f = perspective(Some(Mask::Hole), [0.85, 0.25, 2.45], 0.0025);
    let quads = draw(&mut mesh, &f, FxParts::ALL);
    assert_eq!(mesh.shape_hash(), 3_235_998_651_182_362_162);
    assert!(
        materials(&quads).eq(pass(Outline, 47)
            .chain(pass(OutlineEdge, 56))
            .chain(pass(OutlineGlint, 47))
            .chain(pass(GlowDisc, 100)))
    );
    check(
        &quads,
        Outline,
        47,
        0xbfde_4da3_b8e9_48ed,
        [736.20689, 524.20243, 425.94078, 561.5, 561.5],
    );
    check(
        &quads,
        OutlineEdge,
        56,
        0x0489_5302_c3c8_e8fe,
        [920.36911, 612.24225, 519.14797, 665.0, 665.0],
    );
    check(
        &quads,
        GlowDisc,
        100,
        0xe20e_7bdc_1158_0b00,
        [1022.81445, 1367.58718, 533.74234, 1193.0, 1191.0],
    );
}

#[test]
fn near_and_edge_on_geometry_is_rejected() {
    let mut near = perspective(None, [0.5, 0.5, 0.84], 0.012);
    near.near = 0.11;
    assert!(draw(&mut shell(), &near, FxParts::ALL).is_empty());

    let mut edge_on = frame(Some(Mask::Hole));
    edge_on.view([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(draw(&mut sheet(false), &edge_on, FxParts::ALL).is_empty());
}
