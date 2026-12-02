//! Packed entity vertices without a renderer dependency or raw pointers.

use super::super::core::color::Argb;

pub const STRIDE: usize = 36;
pub const BATCH: usize = 1024;

#[derive(Clone, Copy)]
pub struct Vertex {
    pub xyz: [f32; 3],
    pub color: Argb,
    pub uv: [f32; 2],
    pub overlay: u32,
    pub light: u32,
    pub normal: [f32; 3],
}

/// Position, RGBA bytes, UV, packed overlay and light, then xyz SNORM8 and
/// one zero pad byte. Little-endian for both Starling's Android and desktop targets.
#[inline]
pub fn pack(vertex: Vertex) -> [u8; STRIDE] {
    let [x, y, z] = vertex.xyz;
    let [u, v] = vertex.uv;
    let [a, r, g, b] = vertex.color.0.to_be_bytes();
    let snorm = |n: f32| (n.clamp(-1.0, 1.0) * 127.0) as i8 as u8;
    let [nx, ny, nz] = vertex.normal.map(snorm);
    let mut bytes = [0; STRIDE];
    bytes[..4].copy_from_slice(&x.to_le_bytes());
    bytes[4..8].copy_from_slice(&y.to_le_bytes());
    bytes[8..12].copy_from_slice(&z.to_le_bytes());
    bytes[12..16].copy_from_slice(&[r, g, b, a]);
    bytes[16..20].copy_from_slice(&u.to_le_bytes());
    bytes[20..24].copy_from_slice(&v.to_le_bytes());
    bytes[24..28].copy_from_slice(&vertex.overlay.to_le_bytes());
    bytes[28..32].copy_from_slice(&vertex.light.to_le_bytes());
    bytes[32..].copy_from_slice(&[nx, ny, nz, 0]);
    bytes
}

/// Own one scratch per writer. A flush borrows the packed bytes directly;
/// arbitrarily long runs need at most `BATCH * STRIDE` bytes of scratch.
#[derive(Default)]
pub struct FastVertices {
    packed: Vec<[u8; STRIDE]>,
}

impl FastVertices {
    pub fn batches(
        &mut self,
        vertices: impl IntoIterator<Item = Vertex>,
        mut flush: impl FnMut(&[u8], usize),
    ) {
        self.packed.clear();
        for vertex in vertices {
            self.packed.push(pack(vertex));
            if self.packed.len() == BATCH {
                flush(self.packed.as_flattened(), BATCH);
                self.packed.clear();
            }
        }
        if !self.packed.is_empty() {
            flush(self.packed.as_flattened(), self.packed.len());
            self.packed.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_entity_layout_in_reusable_batches() {
        let vertex = Vertex {
            xyz: [1.0, -2.0, 0.5],
            color: Argb(0x7135_19ef),
            uv: [0.25, 0.75],
            overlay: 0x1234_5678,
            light: 0x9abc_def0,
            normal: [1.5, -0.5, -2.0],
        };
        let golden = [
            0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0xc0, 0x00, 0x00, 0x00, 0x3f, 0x35, 0x19,
            0xef, 0x71, 0x00, 0x00, 0x80, 0x3e, 0x00, 0x00, 0x40, 0x3f, 0x78, 0x56, 0x34, 0x12,
            0xf0, 0xde, 0xbc, 0x9a, 0x7f, 0xc1, 0x81, 0x00,
        ];
        let mut writer = FastVertices::default();
        let mut counts = Vec::new();
        writer.batches(std::iter::repeat_n(vertex, 1025), |bytes, count| {
            assert_eq!(bytes.len(), count * 36);
            assert!(bytes.as_chunks::<36>().0.iter().all(|v| *v == golden));
            counts.push(count);
        });
        writer.batches([], |_, _| panic!("flushed an empty batch"));
        writer.batches([vertex], |bytes, count| {
            counts.push(count);
            assert_eq!(bytes, golden);
        });
        assert_eq!(counts, [1024, 1, 1]);
    }
}
