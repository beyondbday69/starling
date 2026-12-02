use super::super::super::core::{
    color::Gradient,
    particle::{EmissionMesh, QuadKind},
};
use super::super::{PictureId, RgbaImage, SpritePixels};
use super::*;

const ITEMS: QuadMaterial = QuadMaterial {
    atlas: AtlasKind::Items,
    sheet: QuadSheet::CutoutItem,
};

fn quad(sprite: u64, path: &str, lo: f32, hi: f32, inside_out: bool) -> QuadCapture<'_> {
    QuadCapture {
        xyz: [[lo, lo, 0.0], [hi, lo, 0.0], [hi, hi, 0.0], [lo, hi, 0.0]],
        uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        normal: [0.0, 0.0, 1.0],
        sprite: SpriteId(sprite),
        sprite_path: path,
        material: ITEMS,
        inside_out,
    }
}

struct Textures<'a>(&'a [SpritePixels<'a>]);
impl SpriteSource for Textures<'_> {
    fn pixels(&self, id: SpriteId) -> SpritePixels<'_> {
        self.0[id.0 as usize]
    }
}

fn sprite_line(pixels: &[[u8; 4]]) -> SpritePixels<'_> {
    let size = [pixels.len(), 1];
    SpritePixels::from_sheet(
        size,
        RgbaImage::new(size, pixels.as_flattened()).unwrap(),
        0,
    )
}

#[test]
fn pack_outlines_preserve_a_substantially_translucent_body() {
    assert!(inside_out_cuboid([16.0; 3], [0.0; 3]));
    assert!(!inside_out_cuboid([16.0, 0.0, 16.0], [0.0; 3]));
    assert!(!inside_out_cuboid([16.0, -1.0, 16.0], [0.0; 3]));
    let source = Textures(&[
        SpritePixels::missing([16, 16]),
        sprite_line(&[[255, 0, 0, 180]]),
        sprite_line(&[[255, 64, 0, 255], [255, 0, 0, 255], [255, 0, 255, 255]]),
    ]);
    assert!(QuadSet::new([], false, &source).is_none());
    let quads = [
        quad(0, "item/solid", 0.0, 1.0, false),
        quad(1, "item/glass", 0.0, 1.0, false),
        quad(2, "item/textured", 0.0, 1.0, true), // Inside out, but not plain.
        quad(0, "item/solid", 0.0, 1.0, false),
        quad(0, "item/rim", -0.01, 1.01, true),
    ];
    let style = Style::default();
    let settings = Contexts::default();
    let options = LayerOptions {
        gui: false,
        foil: ItemFoil::None,
        shader_pack_world: false,
        improved_transparency: false,
        tint_texture_available: false,
    };
    let mut set = QuadSet::new(quads, false, &source).unwrap();
    assert_eq!(
        set.outlines,
        PackOutlines {
            present: true,
            kept: true
        }
    );
    let plan = set.layer(&style, &settings, options);
    assert!(!plan.restyle.drawn);
    assert!(!set.outlines.allows_effect(&settings, false, false));
    assert_eq!(set.restyled(plan.restyle).all().len(), 5);
    let mut atlas = Silhouettes::default();
    assert_eq!(set.faces(&mut atlas, &source).unwrap().prepared.count(), 4);

    // One translucent face out of five is below the pack keep threshold.
    let set = QuadSet::new(quads.into_iter().chain([quads[0]]), false, &source).unwrap();
    assert_eq!(
        set.outlines,
        PackOutlines {
            present: true,
            kept: false
        }
    );
    assert!(set.outlines.allows_effect(&settings, false, false));
}

#[test]
fn overriding_a_mob_bucket_strips_only_outlines_near_its_bucket_shape() {
    let source = Textures(&[SpritePixels::missing([16, 16])]);
    let quads = [
        quad(0, "custom:item/mob_bucket", 0.0, 1.0, false),
        quad(0, "bucketpack:item/fish", 0.3, 0.7, false), // Namespace is not the sprite path.
        quad(0, "item/rim", -0.09, 1.09, true),
        quad(0, "item/rim", 0.0, 1.11, true),
    ];
    let options = RestyleOptions {
        drawn: true,
        ..RestyleOptions::default()
    };
    let mut bucket = QuadSet::new(quads, true, &source).unwrap();
    assert_eq!(
        bucket
            .restyled(options)
            .all()
            .iter()
            .map(|q| q.index)
            .collect::<Vec<_>>(),
        [0, 1, 3]
    );
    let mut atlas = Silhouettes::default();
    assert_eq!(
        bucket.faces(&mut atlas, &source).unwrap().prepared.count(),
        1
    );
    let mut normal = QuadSet::new(quads, false, &source).unwrap();
    assert_eq!(
        normal
            .restyled(options)
            .all()
            .iter()
            .map(|q| q.index)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(
        normal.faces(&mut atlas, &source).unwrap().prepared.count(),
        2
    );
    let mut no_bucket_shape = QuadSet::new([quads[1], quads[2]], true, &source).unwrap();
    assert_eq!(no_bucket_shape.restyled(options).all().len(), 2);
    assert_eq!(
        no_bucket_shape
            .faces(&mut atlas, &source)
            .unwrap()
            .prepared
            .count(),
        0
    );
}

#[test]
fn restyling_uses_only_eligible_sheets_preserving_glint_fallbacks_and_transparency() {
    let source = Textures(&[SpritePixels::missing([16, 16])]);
    let materials = [
        ITEMS,
        QuadMaterial {
            sheet: QuadSheet::TranslucentItem,
            ..ITEMS
        },
        QuadMaterial {
            atlas: AtlasKind::Blocks,
            sheet: QuadSheet::CutoutBlockItem,
        },
        QuadMaterial {
            atlas: AtlasKind::Blocks,
            sheet: QuadSheet::TranslucentBlockItem,
        },
        QuadMaterial {
            atlas: AtlasKind::Other,
            ..ITEMS
        },
        QuadMaterial {
            sheet: QuadSheet::Other { blended: true },
            ..ITEMS
        },
    ];
    let mut set = QuadSet::new(
        materials.map(|material| QuadCapture {
            material,
            ..quad(0, "item/solid", 0.0, 1.0, false)
        }),
        false,
        &source,
    )
    .unwrap();
    let tint = Argb(0xff13_d5bb);
    let options = RestyleOptions {
        drawn: true, // No pack outlines: fall back to the full list.
        unshaded: true,
        fullbright: true,
        glint_tint: tint,
        improved_transparency: true,
        tint_texture_available: true,
    };
    let unshaded = |atlas, translucent, glint_tint| Restyling::Unshaded {
        atlas,
        fullbright: true,
        translucent,
        glint_tint,
    };
    let plan = set.restyled(options);
    assert_eq!(
        plan.opaque().map(|q| q.index).collect::<Vec<_>>(),
        [0, 2, 4]
    );
    assert_eq!(
        plan.translucent().map(|q| q.index).collect::<Vec<_>>(),
        [1, 3, 5]
    );
    assert_eq!(
        plan.all().iter().map(|q| q.restyling).collect::<Vec<_>>(),
        [
            unshaded(AtlasKind::Items, false, Some(tint)),
            Restyling::TintedGlint(tint),
            unshaded(AtlasKind::Blocks, false, Some(tint)),
            Restyling::TintedGlint(tint),
            Restyling::Original,
            Restyling::Original,
        ]
    );
    let no_picture = RestyleOptions {
        tint_texture_available: false,
        ..options
    };
    let plan = set.restyled(no_picture);
    assert_eq!(
        plan.all()[0].restyling,
        unshaded(AtlasKind::Items, false, None)
    );
    assert_eq!(plan.all()[1].restyling, Restyling::Original);
    let legacy = set.restyled(RestyleOptions {
        improved_transparency: false,
        ..no_picture
    });
    assert_eq!(
        legacy.all()[3].restyling,
        unshaded(AtlasKind::Blocks, true, None)
    );
    assert_eq!(
        set.restyled(options).all()[3].restyling,
        Restyling::TintedGlint(tint)
    );
}

#[test]
fn layer_decisions_honor_gui_pack_world_fullbright_and_foil_gates() {
    let source = Textures(&[SpritePixels::missing([16, 16])]);
    let set = QuadSet::new(
        [
            quad(0, "item/sword", 0.0, 1.0, false),
            quad(0, "item/rim", 0.0, 1.0, true),
        ],
        false,
        &source,
    )
    .unwrap();
    let mut style = Style {
        shade_item: false,
        ..Style::default()
    };
    style.outline.enabled = true;
    style.outline.opacity = 0.5;
    style.glint.mode = GlintMode::Tinted;
    style.glint.match_outline = false;
    style.glint.colors = Gradient::of(&[Argb(0xffff_0000)]);
    let mut contexts = Contexts {
        gui_shading: false,
        gui_outline: false,
        ..Contexts::default()
    };
    let mut options = LayerOptions {
        gui: true,
        shader_pack_world: false,
        improved_transparency: false,
        tint_texture_available: true,
        foil: ItemFoil::Standard,
    };
    let gui = set.layer(&style, &contexts, options);
    assert!(!gui.restyle.drawn && !gui.restyle.unshaded && !gui.fullbright_light);
    assert_eq!(gui.restyle.glint_tint, Argb(0xffff_0000));
    assert_eq!(gui.foil, ItemFoil::Standard);
    assert!(!set.outlines.allows_effect(&contexts, true, false));
    contexts.gui_outline = true;
    options.foil = ItemFoil::Special;
    style.fullbright_item = true;
    let special = set.layer(&style, &contexts, options);
    assert!(
        special.restyle.drawn
            && special.restyle.unshaded
            && special.restyle.fullbright
            && special.fullbright_light
    );
    assert_eq!(special.foil, ItemFoil::Special);
    assert_eq!(special.restyle.glint_tint, Argb::TRANSPARENT);
    assert!(!set.outlines.allows_effect(&contexts, false, true));
    style.glint.mode = GlintMode::Off;
    options.gui = false;
    options.shader_pack_world = true;
    options.foil = ItemFoil::Standard;
    let world = set.layer(&style, &contexts, options);
    assert!(world.restyle.drawn && world.fullbright_light);
    assert!(!world.restyle.unshaded && !world.restyle.fullbright);
    assert_eq!(world.foil, ItemFoil::None);
    assert_eq!(world.restyle.glint_tint, Argb::TRANSPARENT);
    style.outline.opacity = 0.0;
    assert!(!set.layer(&style, &contexts, options).restyle.drawn);
}

#[test]
fn animation_moves_silhouette_uvs_but_tests_quad_pixels_and_vivid_color_in_frame_zero() {
    struct Animated<'a> {
        sheet: RgbaImage<'a>,
        index: usize,
    }
    impl SpriteSource for Animated<'_> {
        fn pixels(&self, _: SpriteId) -> SpritePixels<'_> {
            SpritePixels::from_sheet([2, 1], self.sheet, self.index)
        }
    }
    // Four frames arranged in two columns and rows; two padding bytes per row.
    let image = [
        255, 0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 0, 0, 17, 17, 255, 0, 0, 64, 0, 0, 0, 0,
        0, 0, 255, 96, 0, 0, 255, 255,
    ];
    let mut source = Animated {
        sheet: RgbaImage::strided([4, 2], 18, &image).unwrap(),
        index: 0,
    };
    let q = quad(0, "item/animated", 0.0, 1.0, false);
    let q_left = QuadCapture {
        uv: q.uv.map(|[u, v]| [u * 0.5, v]),
        ..q
    };
    let mut set = QuadSet::new([q, q_left], false, &source).unwrap();
    let mut atlas = Silhouettes::default();
    let faces = set.faces(&mut atlas, &source).unwrap();
    let initial = faces.prepared.shape_hash();
    assert_eq!(faces.vivid, Argb(0xffff_0000));
    let [u, v] = faces.prepared.surface(0).uv[0];
    let before = atlas.snapshot();
    assert_eq!(before.alpha(u, v), 255);
    let revision = atlas.pixels().revision;
    assert_eq!(
        set.faces(&mut atlas, &source)
            .unwrap()
            .prepared
            .shape_hash(),
        initial
    );
    assert_eq!(atlas.pixels().revision, revision);

    source.index = 3;
    let faces = set.faces(&mut atlas, &source).unwrap();
    assert_ne!(faces.prepared.shape_hash(), initial);
    assert_eq!(faces.vivid, Argb(0xffff_0000));
    assert_eq!(faces.prepared.quad_kind(0), QuadKind::Face);
    assert_eq!(faces.prepared.quad_kind(1), QuadKind::Solid); // Left pixel is opaque in frame zero.
    let [u, v] = faces.prepared.surface(0).uv[0];
    assert_eq!(before.alpha(u, v), 0);
    assert_eq!(atlas.snapshot().alpha(u, v), 96);

    source.index = usize::MAX;
    let faces = set.faces(&mut atlas, &source).unwrap();
    let [u, v] = faces.prepared.surface(0).uv[0];
    assert_eq!(atlas.snapshot().alpha(u, v), 255); // Invalid animation origin falls back to frame zero.
    source.index = 0;
    assert_eq!(
        set.faces(&mut atlas, &source)
            .unwrap()
            .prepared
            .shape_hash(),
        initial
    );
}

#[test]
fn rollover_rebuilds_the_entire_mesh_in_one_generation_or_leaves_the_atlas_alone() {
    let sprites = [SpritePixels::missing([256, 256]); 10];
    let source = Textures(&sprites);
    let mut atlas = Silhouettes::default();
    atlas.cell(SpriteId(0), source.pixels(SpriteId(0))).unwrap();
    for i in 0..8 {
        atlas.picture(PictureId(i), [256, 256], |_, _| 123).unwrap();
    }
    let make = |i| quad(i, "item/block", 0.0, 1.0, false);
    let mut set = QuadSet::new((0..2).map(make), false, &source).unwrap();
    let faces = set.faces(&mut atlas, &source).unwrap();
    assert_eq!(faces.generation, 1);
    assert_eq!(faces.prepared.count(), 2);
    let mask = atlas.snapshot();
    for i in 0..2 {
        let [u, v] = faces.prepared.surface(i).uv[0];
        assert_eq!(mask.alpha(u, v), 255);
    }
    let mut oversized = QuadSet::new((0..10).map(make), false, &source).unwrap();
    assert!(oversized.faces(&mut atlas, &source).is_none());
    assert_eq!(atlas.generation(), 1);
}
