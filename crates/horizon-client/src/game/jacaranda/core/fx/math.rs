//! Model-space vectors used by captured geometry and camera-facing effects.

pub(super) type Vec3 = [f32; 3];

pub(super) fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}

pub(super) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(super) fn scale(v: Vec3, k: f32) -> Vec3 {
    v.map(|x| x * k)
}

pub(super) fn offset<const N: usize>(p: [f32; N], v: [f32; N], k: f32) -> [f32; N] {
    std::array::from_fn(|i| p[i] + v[i] * k)
}

pub(super) fn lerp<const N: usize>(p: [f32; N], q: [f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|i| p[i] + (q[i] - p[i]) * t)
}

pub(super) fn midpoint(quad: [Vec3; 4]) -> Vec3 {
    std::array::from_fn(|i| (quad[0][i] + quad[1][i] + quad[2][i] + quad[3][i]) * 0.25)
}

pub(super) fn bilerp<const N: usize>(p: [[f32; N]; 4], s: f32, t: f32) -> [f32; N] {
    std::array::from_fn(|i| {
        (1.0 - s) * (1.0 - t) * p[0][i]
            + s * (1.0 - t) * p[1][i]
            + s * t * p[2][i]
            + (1.0 - s) * t * p[3][i]
    })
}

pub(super) fn dot([ax, ay, az]: Vec3, [bx, by, bz]: Vec3) -> f32 {
    ax * bx + ay * by + az * bz
}

pub(super) fn cross([ax, ay, az]: Vec3, [bx, by, bz]: Vec3) -> Vec3 {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

pub(super) fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

pub(super) fn round(x: f32) -> i32 {
    (f64::from(x) + 0.5).floor() as i32
}

pub(super) fn float_bits(x: f32) -> i32 {
    if x.is_nan() {
        0x7fc0_0000
    } else {
        x.to_bits() as i32
    }
}
