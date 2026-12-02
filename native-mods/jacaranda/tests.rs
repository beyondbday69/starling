//! Standalone test root. This intentionally does not link the game or wgpu.
#![allow(dead_code, unused_imports)]

#[path = "../../crates/horizon-client/src/game/jacaranda/core/mod.rs"]
mod core;

#[path = "../../crates/horizon-client/src/game/jacaranda/geometry/mod.rs"]
mod geometry;

#[test]
fn built_in_particle_sheet_cells_and_premultiplied_texels_match() {
    use core::particle::{ParticleShape, ParticleSheet, ParticleTexture};
    use std::io::Cursor;

    fn decode(bytes: &[u8]) -> Vec<u8> {
        let mut png = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
        let mut pixels = vec![0; png.output_buffer_size().unwrap()];
        let frame = png.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (256, 256));
        assert_eq!(frame.color_type, png::ColorType::Rgba);
        assert_eq!(frame.bit_depth, png::BitDepth::Eight);
        pixels
    }

    let painted = decode(include_bytes!(
        "assets/jacaranda/textures/particle/sheet.png"
    ));
    let light = decode(include_bytes!(
        "assets/jacaranda/textures/particle/sheet_light.png"
    ));
    let (painted, painted_tail) = painted.as_chunks::<4>();
    let (light, light_tail) = light.as_chunks::<4>();
    assert!(painted_tail.is_empty() && light_tail.is_empty());
    assert_eq!(painted.len(), light.len());
    assert_ne!(painted, light);
    for (&[_, _, _, alpha], &light) in painted.iter().zip(light) {
        assert_eq!(light, [alpha; 4]);
    }
    for shape in ParticleShape::all() {
        let texture = ParticleTexture::Shape(shape);
        assert_eq!(texture.sheet(false), Some(ParticleSheet::Painted));
        assert_eq!(texture.sheet(true), Some(ParticleSheet::Light));
        let [[u0, v0], [u1, v1]] = shape
            .uv()
            .map(|pos| pos.map(|coord| (256.0 * coord) as usize));
        assert!((v0..=v1).any(|y| (u0..=u1).any(|x| painted[256 * y + x][3] > 0)));
    }
}
