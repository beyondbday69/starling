//! Port of `punchy.client.menu.core.showcase.Mat4`: the showcase's
//! own 4×4 matrix (the menu draws its preview with these, separate
//! from the animation engine's `Mat4`).

//! A column-major 4×4 matrix.
pub type Mat4 = [f32; 16];

/// The identity matrix.
pub const IDENTITY: Mat4 = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// A translation matrix.
pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

/// `a · b`.
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    out
}

/// Transform a point.
pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    let inv = if w.abs() > f32::EPSILON { 1.0 / w } else { 1.0 };
    [
        (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * inv,
        (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * inv,
        (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * inv,
    ]
}
