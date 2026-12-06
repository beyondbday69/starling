//! JOML `Matrix4f`, column-major, with only the operations the animation
//! engine uses: compose from translation/rotation/scale, multiply, invert,
//! and the translation/scale/rotation reads `AnimationPoseMatrices` blends
//! with. Added in Stage 2 for `AnimationPoseMatrices` and `PoseHandler`;
//! Stage 1's data model did not need matrices.

use super::math::{Quat, Vec3};

/// A 4×4 matrix in column-major order (`m[col * 4 + row]`), like JOML.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        m: [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ],
    };

    /// `new Matrix4f().translate(t).rotate(q).scale(s)` — the composition
    /// order the pose code builds local matrices in.
    pub fn from_trs(translation: Vec3, rotation: Quat, scale: Vec3) -> Self {
        let q = rotation.normalize();
        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
        let (xx, yy, zz) = (x * x, y * y, z * z);
        let (xy, xz, yz) = (x * y, x * z, y * z);
        let (wx, wy, wz) = (w * x, w * y, w * z);
        // Rotation basis columns, each scaled by the matching scale axis
        // (JOML applies scale after rotation in this composition).
        let c0 = Vec3::new(
            (1.0 - 2.0 * (yy + zz)) * scale.x,
            2.0 * (xy + wz) * scale.x,
            2.0 * (xz - wy) * scale.x,
        );
        let c1 = Vec3::new(
            2.0 * (xy - wz) * scale.y,
            (1.0 - 2.0 * (xx + zz)) * scale.y,
            2.0 * (yz + wx) * scale.y,
        );
        let c2 = Vec3::new(
            2.0 * (xz + wy) * scale.z,
            2.0 * (yz - wx) * scale.z,
            (1.0 - 2.0 * (xx + yy)) * scale.z,
        );
        Self::from_columns(c0, c1, c2, translation)
    }

    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3, translation: Vec3) -> Self {
        Self {
            m: [
                c0.x,
                c0.y,
                c0.z,
                0.0, //
                c1.x,
                c1.y,
                c1.z,
                0.0, //
                c2.x,
                c2.y,
                c2.z,
                0.0, //
                translation.x,
                translation.y,
                translation.z,
                1.0,
            ],
        }
    }

    pub fn translation(t: Vec3) -> Self {
        Self::from_columns(
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            t,
        )
    }

    pub fn scaling(s: Vec3) -> Self {
        Self::from_columns(
            Vec3::new(s.x, 0.0, 0.0),
            Vec3::new(0.0, s.y, 0.0),
            Vec3::new(0.0, 0.0, s.z),
            Vec3::ZERO,
        )
    }

    /// JOML `Matrix4f.mul`: `self * other` (applies `other` first).
    pub fn mul(self, other: Self) -> Self {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.m[k * 4 + row] * other.m[col * 4 + k];
                }
                out[col * 4 + row] = sum;
            }
        }
        Self { m: out }
    }

    /// The full inverse, or identity for a (near-)singular matrix — JOML
    /// would produce infinities; the engine only inverts well-formed pose
    /// matrices, and a finite fallback keeps a bad pose from poisoning the
    /// frame.
    pub fn invert(self) -> Self {
        let m = &self.m;
        let mut inv = [0.0f32; 16];
        inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
            + m[9] * m[7] * m[14]
            + m[13] * m[6] * m[11]
            - m[13] * m[7] * m[10];
        inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
            - m[8] * m[7] * m[14]
            - m[12] * m[6] * m[11]
            + m[12] * m[7] * m[10];
        inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
            + m[8] * m[7] * m[13]
            + m[12] * m[5] * m[11]
            - m[12] * m[7] * m[9];
        inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
            - m[8] * m[6] * m[13]
            - m[12] * m[5] * m[10]
            + m[12] * m[6] * m[9];
        inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
            - m[9] * m[3] * m[14]
            - m[13] * m[2] * m[11]
            + m[13] * m[3] * m[10];
        inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
            + m[8] * m[3] * m[14]
            + m[12] * m[2] * m[11]
            - m[12] * m[3] * m[10];
        inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
            - m[8] * m[3] * m[13]
            - m[12] * m[1] * m[11]
            + m[12] * m[3] * m[9];
        inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
            + m[8] * m[2] * m[13]
            + m[12] * m[1] * m[10]
            - m[12] * m[2] * m[9];
        inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
            + m[5] * m[3] * m[14]
            + m[13] * m[2] * m[7]
            - m[13] * m[3] * m[6];
        inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
            - m[4] * m[3] * m[14]
            - m[12] * m[2] * m[7]
            + m[12] * m[3] * m[6];
        inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
            + m[4] * m[3] * m[13]
            + m[12] * m[1] * m[7]
            - m[12] * m[3] * m[5];
        inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
            - m[4] * m[2] * m[13]
            - m[12] * m[1] * m[6]
            + m[12] * m[2] * m[5];
        inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
            - m[5] * m[3] * m[10]
            - m[9] * m[2] * m[7]
            + m[9] * m[3] * m[6];
        inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
            + m[4] * m[3] * m[10]
            + m[8] * m[2] * m[7]
            - m[8] * m[3] * m[6];
        inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
            - m[4] * m[3] * m[9]
            - m[8] * m[1] * m[7]
            + m[8] * m[3] * m[5];
        inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
            + m[4] * m[2] * m[9]
            + m[8] * m[1] * m[6]
            - m[8] * m[2] * m[5];
        let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
        if det == 0.0 || !det.is_finite() {
            return Self::IDENTITY;
        }
        let inv_det = 1.0 / det;
        for v in &mut inv {
            *v *= inv_det;
        }
        Self { m: inv }
    }

    /// JOML `transformPosition`: apply the full matrix to a point.
    pub fn transform_position(&self, v: Vec3) -> Vec3 {
        let m = &self.m;
        let w = m[3] * v.x + m[7] * v.y + m[11] * v.z + m[15];
        let inv_w = if w == 0.0 { 1.0 } else { 1.0 / w };
        Vec3::new(
            (m[0] * v.x + m[4] * v.y + m[8] * v.z + m[12]) * inv_w,
            (m[1] * v.x + m[5] * v.y + m[9] * v.z + m[13]) * inv_w,
            (m[2] * v.x + m[6] * v.y + m[10] * v.z + m[14]) * inv_w,
        )
    }

    /// JOML `transformDirection`: apply only the 3×3 part (no
    /// translation, no renormalisation).
    pub fn transform_direction(&self, v: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3::new(
            m[0] * v.x + m[4] * v.y + m[8] * v.z,
            m[1] * v.x + m[5] * v.y + m[9] * v.z,
            m[2] * v.x + m[6] * v.y + m[10] * v.z,
        )
    }

    /// JOML `setTranslation`: replace only the translation column.
    pub fn set_translation(&mut self, t: Vec3) {
        self.m[12] = t.x;
        self.m[13] = t.y;
        self.m[14] = t.z;
    }

    /// JOML `set(translation, quaternion, scale)`: overwrite with a TRS
    /// composition.
    pub fn set_trs(&mut self, translation: Vec3, rotation: Quat, scale: Vec3) {
        *self = Self::from_trs(translation, rotation, scale);
    }

    /// JOML `translate(x, y, z)` (local-space post-multiply).
    pub fn translate_local(self, t: Vec3) -> Self {
        self.mul(Self::translation(t))
    }

    /// JOML `rotate(quaternion)` (local-space post-multiply).
    pub fn rotate_local(self, q: Quat) -> Self {
        self.mul(Self::from_trs(Vec3::ZERO, q, Vec3::ONE))
    }

    /// JOML `rotateX(angle)` (local-space post-multiply).
    pub fn rotate_local_x(self, angle_rad: f32) -> Self {
        self.rotate_local(Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), angle_rad))
    }

    /// JOML `rotateY(angle)` (local-space post-multiply).
    pub fn rotate_local_y(self, angle_rad: f32) -> Self {
        self.rotate_local(Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), angle_rad))
    }

    /// JOML `rotateZ(angle)` (local-space post-multiply).
    pub fn rotate_local_z(self, angle_rad: f32) -> Self {
        self.rotate_local(Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), angle_rad))
    }

    /// JOML `scale(x, y, z)` (local-space post-multiply).
    pub fn scale_local(self, s: Vec3) -> Self {
        self.mul(Self::scaling(s))
    }

    /// JOML `getTranslation`.
    pub fn get_translation(&self) -> Vec3 {
        Vec3::new(self.m[12], self.m[13], self.m[14])
    }

    /// JOML `getScale`: the lengths of the three basis columns.
    pub fn get_scale(&self) -> Vec3 {
        let len = |x: f32, y: f32, z: f32| (x * x + y * y + z * z).sqrt();
        Vec3::new(
            len(self.m[0], self.m[1], self.m[2]),
            len(self.m[4], self.m[5], self.m[6]),
            len(self.m[8], self.m[9], self.m[10]),
        )
    }

    /// The rotation with scale divided out, as JOML's
    /// `getUnnormalizedRotation` followed by `normalize` in
    /// `AnimationPoseMatrices.rotationOf`.
    pub fn get_rotation(&self) -> Quat {
        let scale = self.get_scale();
        if scale.x < 1.0e-6 || scale.y < 1.0e-6 || scale.z < 1.0e-6 {
            return Quat::IDENTITY;
        }
        let c0 = Vec3::new(
            self.m[0] / scale.x,
            self.m[1] / scale.x,
            self.m[2] / scale.x,
        );
        let c1 = Vec3::new(
            self.m[4] / scale.y,
            self.m[5] / scale.y,
            self.m[6] / scale.y,
        );
        let c2 = Vec3::new(
            self.m[8] / scale.z,
            self.m[9] / scale.z,
            self.m[10] / scale.z,
        );
        Quat::from_rotation_columns(c0, c1, c2)
    }

    pub fn is_finite(&self) -> bool {
        self.m.iter().all(|v| v.is_finite())
    }
}
