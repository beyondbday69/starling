//! Port of `punchy.client.api.ArmMix`: blend two arm matrices —
//! translation and scale lerp, rotation slerps — falling back to a
//! plain element-wise lerp when either matrix flips handedness
//! (non-positive 3×3 determinant), where a TRS decomposition would
//! be meaningless.
//!
//! Java used thread-confined scratch vectors/quaternions; the port
//! is allocation-free value math instead, with the same results.
//! One divergence: JOML's `getScale` can return a negative axis for
//! a flipped matrix, but such matrices always take the fallback
//! branch here (their determinant is ≤ 0), so the port's
//! length-based `Mat4::get_scale` is never observed on them.

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Quat;

/// Java's `ArmMix.mix`: write the `w`-blend of `a` and `b` into
/// `dest`.
pub fn mix(a: &Mat4, b: &Mat4, w: f32, dest: &mut Mat4) {
    if determinant3x3(a) <= 0.0 || determinant3x3(b) <= 0.0 {
        let mut out = [0.0f32; 16];
        for i in 0..16 {
            out[i] = a.m[i] + (b.m[i] - a.m[i]) * w;
        }
        *dest = Mat4 { m: out };
        return;
    }
    let translation = a.get_translation().lerp(b.get_translation(), w);
    let scale = a.get_scale().lerp(b.get_scale(), w);
    let rotation = a.get_rotation().slerp(b.get_rotation(), w);
    *dest = Mat4::from_trs(translation, rotation, scale);
}

/// JOML's `Matrix4f.determinant3x3` (the upper 3×3, column-major
/// storage: `m[col * 4 + row]`).
fn determinant3x3(m: &Mat4) -> f32 {
    let (m00, m01, m02) = (m.m[0], m.m[4], m.m[8]);
    let (m10, m11, m12) = (m.m[1], m.m[5], m.m[9]);
    let (m20, m21, m22) = (m.m[2], m.m[6], m.m[10]);
    m00 * (m11 * m22 - m12 * m21) - m01 * (m10 * m22 - m12 * m20) + m02 * (m10 * m21 - m11 * m20)
}

/// The rotation `ArmMix` slerps: JOML's `getNormalizedRotation`
/// (columns divided by their scale, then read as a quaternion) —
/// exactly what `Mat4::get_rotation` computes.
pub fn normalized_rotation(m: &Mat4) -> Quat {
    m.get_rotation()
}
