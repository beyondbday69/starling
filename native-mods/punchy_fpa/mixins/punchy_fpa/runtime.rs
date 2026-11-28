//! Pure-Rust runtime port of Punchy First Person Animations (`punchy-fpa` 3.2b)
//! targeting Horizon's `horizon-mixins` (`native-mods/punchy_fpa/`) layer.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const MOD_ID: &str = "punchy_fpa";
pub const MOD_NAME: &str = "Punchy First Person Animations";
pub const MOD_VERSION: &str = "3.2.0-b";

// ============================================================================
// 1. Math, Quaternions, Matrices, Splines & Easings
// ============================================================================

pub mod math {
    use std::f32::consts::PI;

    pub const DEG_TO_RAD: f32 = PI / 180.0;
    pub const RAD_TO_DEG: f32 = 180.0 / PI;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Vec3 {
        pub x: f32,
        pub y: f32,
        pub z: f32,
    }

    impl Default for Vec3 {
        fn default() -> Self {
            Self::ZERO
        }
    }

    impl Vec3 {
        pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
        pub const ONE: Self = Self::new(1.0, 1.0, 1.0);

        #[inline]
        pub const fn new(x: f32, y: f32, z: f32) -> Self {
            Self { x, y, z }
        }

        #[inline]
        pub fn splat(v: f32) -> Self {
            Self::new(v, v, v)
        }

        #[inline]
        pub fn add(self, o: Self) -> Self {
            Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
        }

        #[inline]
        pub fn sub(self, o: Self) -> Self {
            Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
        }

        #[inline]
        pub fn mul_vec(self, o: Self) -> Self {
            Self::new(self.x * o.x, self.y * o.y, self.z * o.z)
        }

        #[inline]
        pub fn mul(self, s: f32) -> Self {
            Self::new(self.x * s, self.y * s, self.z * s)
        }

        #[inline]
        pub fn lerp(self, to: Self, t: f32) -> Self {
            Self::new(
                self.x + (to.x - self.x) * t,
                self.y + (to.y - self.y) * t,
                self.z + (to.z - self.z) * t,
            )
        }

        #[inline]
        pub fn length_sq(self) -> f32 {
            self.x * self.x + self.y * self.y + self.z * self.z
        }

        #[inline]
        pub fn length(self) -> f32 {
            self.length_sq().sqrt()
        }

        #[inline]
        pub fn approx_eq(self, o: Self, eps: f32) -> bool {
            (self.x - o.x).abs() <= eps && (self.y - o.y).abs() <= eps && (self.z - o.z).abs() <= eps
        }

        #[inline]
        pub fn get(self, idx: usize) -> f32 {
            match idx {
                0 => self.x,
                1 => self.y,
                _ => self.z,
            }
        }

        #[inline]
        pub fn set(&mut self, idx: usize, v: f32) {
            match idx {
                0 => self.x = v,
                1 => self.y = v,
                _ => self.z = v,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Quat {
        pub x: f32,
        pub y: f32,
        pub z: f32,
        pub w: f32,
    }

    impl Default for Quat {
        fn default() -> Self {
            Self::IDENTITY
        }
    }

    impl Quat {
        pub const IDENTITY: Self = Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        };

        #[inline]
        pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
            Self { x, y, z, w }
        }

        #[inline]
        pub fn dot(self, o: Self) -> f32 {
            self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
        }

        #[inline]
        pub fn conjugate(self) -> Self {
            Self::new(-self.x, -self.y, -self.z, self.w)
        }

        #[inline]
        pub fn mul_scalar(self, s: f32) -> Self {
            Self::new(self.x * s, self.y * s, self.z * s, self.w * s)
        }

        #[inline]
        pub fn normalize(self) -> Self {
            let len = self.dot(self).sqrt();
            if len > 1.0e-7 {
                self.mul_scalar(1.0 / len)
            } else {
                Self::IDENTITY
            }
        }

        /// Matches JOML `Quaternionf.mul(Quaternionf)`.
        #[inline]
        pub fn mul(self, q: Self) -> Self {
            Self::new(
                self.w * q.x + self.x * q.w + self.y * q.z - self.z * q.y,
                self.w * q.y - self.x * q.z + self.y * q.w + self.z * q.x,
                self.w * q.z + self.x * q.y - self.y * q.x + self.z * q.w,
                self.w * q.w - self.x * q.x - self.y * q.y - self.z * q.z,
            )
        }

        #[inline]
        pub fn invert(self) -> Self {
            let n = self.dot(self);
            if n > 1.0e-12 {
                self.conjugate().mul_scalar(1.0 / n)
            } else {
                Self::IDENTITY
            }
        }

        /// Matches JOML `Quaternionf.rotationX(angleRad)`.
        #[inline]
        pub fn from_rot_x(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(s, 0.0, 0.0, c)
        }

        /// Matches JOML `Quaternionf.rotationY(angleRad)`.
        #[inline]
        pub fn from_rot_y(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(0.0, s, 0.0, c)
        }

        /// Matches JOML `Quaternionf.rotationZ(angleRad)`.
        #[inline]
        pub fn from_rot_z(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(0.0, 0.0, s, c)
        }

        /// Matches JOML `Quaternionf.rotationXYZ(rx, ry, rz)` = Rx * Ry * Rz.
        pub fn from_euler_xyz(rx: f32, ry: f32, rz: f32) -> Self {
            let (sx, cx) = (rx * 0.5).sin_cos();
            let (sy, cy) = (ry * 0.5).sin_cos();
            let (sz, cz) = (rz * 0.5).sin_cos();
            Self::new(
                sx * cy * cz + cx * sy * sz,
                cx * sy * cz - sx * cy * sz,
                cx * cy * sz + sx * sy * cz,
                cx * cy * cz - sx * sy * sz,
            )
        }

        /// Matches JOML `Quaternionf.rotationZYX(rz, ry, rx)` = Rz * Ry * Rx.
        pub fn from_euler_zyx(rz: f32, ry: f32, rx: f32) -> Self {
            let (sx, cx) = (rx * 0.5).sin_cos();
            let (sy, cy) = (ry * 0.5).sin_cos();
            let (sz, cz) = (rz * 0.5).sin_cos();
            Self::new(
                sx * cy * cz - cx * sy * sz,
                cx * sy * cz + sx * cy * sz,
                cx * cy * sz - sx * sy * cz,
                cx * cy * cz + sx * sy * sz,
            )
        }

        /// Matches JOML `Quaternionf.fromAxisAngleRad(ax, ay, az, angle)`.
        pub fn from_axis_angle(axis: Vec3, rad: f32) -> Self {
            let len = axis.length();
            if len < 1.0e-7 {
                return Self::IDENTITY;
            }
            let (s, c) = (rad * 0.5).sin_cos();
            let inv = s / len;
            Self::new(axis.x * inv, axis.y * inv, axis.z * inv, c)
        }

        pub fn rotate_vec(self, v: Vec3) -> Vec3 {
            let qv = Vec3::new(self.x, self.y, self.z);
            let t = Vec3::new(
                2.0 * (qv.y * v.z - qv.z * v.y),
                2.0 * (qv.z * v.x - qv.x * v.z),
                2.0 * (qv.x * v.y - qv.y * v.x),
            );
            Vec3::new(
                v.x + self.w * t.x + (qv.y * t.z - qv.z * t.y),
                v.y + self.w * t.y + (qv.z * t.x - qv.x * t.z),
                v.z + self.w * t.z + (qv.x * t.y - qv.y * t.x),
            )
        }

        /// Matches JOML `Quaternionf.getEulerAnglesXYZ`.
        pub fn to_euler_xyz(self) -> Vec3 {
            let q = self.normalize();
            let xx = q.x * q.x;
            let yy = q.y * q.y;
            let zz = q.z * q.z;
            let ww = q.w * q.w;
            let m02 = 2.0 * (q.x * q.z + q.w * q.y);
            let y = m02.clamp(-1.0, 1.0).asin();
            let (x, z) = if m02.abs() < 0.999999 {
                (
                    (-2.0 * (q.y * q.z - q.w * q.x)).atan2(ww - xx - yy + zz),
                    (-2.0 * (q.x * q.y - q.w * q.z)).atan2(ww + xx - yy - zz),
                )
            } else {
                (
                    (2.0 * (q.y * q.z + q.w * q.x)).atan2(ww - xx + yy - zz),
                    0.0,
                )
            };
            Vec3::new(x, y, z)
        }

        /// Matches JOML `Quaternionf.getEulerAnglesZYX`.
        pub fn to_euler_zyx(self) -> Vec3 {
            let q = self.normalize();
            let xx = q.x * q.x;
            let yy = q.y * q.y;
            let zz = q.z * q.z;
            let ww = q.w * q.w;
            let sinp = (2.0 * (q.w * q.y - q.z * q.x)).clamp(-1.0, 1.0);
            let y = sinp.asin();
            let (x, z) = if sinp.abs() < 0.999999 {
                (
                    (2.0 * (q.w * q.x + q.y * q.z)).atan2(ww - xx - yy + zz),
                    (2.0 * (q.w * q.z + q.x * q.y)).atan2(ww + xx - yy - zz),
                )
            } else {
                (
                    0.0,
                    (-2.0 * (q.x * q.y - q.w * q.z)).atan2(ww - xx + yy - zz),
                )
            };
            Vec3::new(x, y, z)
        }

        pub fn slerp(self, target: Self, alpha: f32) -> Self {
            let mut dot = self.dot(target);
            let mut b = target;
            if dot < 0.0 {
                dot = -dot;
                b = b.mul_scalar(-1.0);
            }
            if dot > 0.9995 {
                return Self::new(
                    self.x + alpha * (b.x - self.x),
                    self.y + alpha * (b.y - self.y),
                    self.z + alpha * (b.z - self.z),
                    self.w + alpha * (b.w - self.w),
                )
                .normalize();
            }
            let theta_0 = dot.clamp(-1.0, 1.0).acos();
            let theta = theta_0 * alpha;
            let sin_theta = theta.sin();
            let sin_theta_0 = theta_0.sin();
            let s0 = theta.cos() - dot * sin_theta / sin_theta_0;
            let s1 = sin_theta / sin_theta_0;
            Self::new(
                s0 * self.x + s1 * b.x,
                s0 * self.y + s1 * b.y,
                s0 * self.z + s1 * b.z,
                s0 * self.w + s1 * b.w,
            )
            .normalize()
        }

        pub fn log(self) -> Self {
            let d0 = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
            let d1 = d0.atan2(self.w);
            let mut q = self;
            if d0 > 5.0e-4 {
                q = q.mul_scalar(d1 / d0);
            }
            q.w = 0.0;
            q
        }

        pub fn exp(self) -> Self {
            let d0 = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
            let d1 = d0.cos();
            let mut q = self;
            if d1 < 0.9995 && d0 > 1.0e-7 {
                q = q.mul_scalar(d0.sin() / d0);
            }
            q.w = d1;
            q
        }

        fn squad_intermediate(q0: Self, q1: Self, q2: Self) -> Self {
            let qa = if q1.dot(q0) < 0.0 { q0.mul_scalar(-1.0) } else { q0 };
            let qb = if q1.dot(q2) < 0.0 { q2.mul_scalar(-1.0) } else { q2 };
            let l1 = qa.conjugate().mul(q1).log();
            let l2 = q1.conjugate().mul(qb).log();
            let avg = Self::new(
                (l1.x - l2.x) * 0.25,
                (l1.y - l2.y) * 0.25,
                (l1.z - l2.z) * 0.25,
                (l1.w - l2.w) * 0.25,
            );
            q1.mul(avg.exp())
        }

        pub fn squad(q0: Self, q1: Self, q2: Self, q3: Self, t: f32) -> Self {
            let s1 = Self::squad_intermediate(q0, q1, q2);
            let s2 = Self::squad_intermediate(q1, q2, q3);
            let slerp_q = q1.slerp(q2, t);
            let slerp_s = s1.slerp(s2, t);
            slerp_q.slerp(slerp_s, 2.0 * t * (1.0 - t))
        }
    }

    /// Column-major 4x4 matrix matching JOML `Matrix4f`.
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
                1.0, 0.0, 0.0, 0.0, // col 0
                0.0, 1.0, 0.0, 0.0, // col 1
                0.0, 0.0, 1.0, 0.0, // col 2
                0.0, 0.0, 0.0, 1.0, // col 3
            ],
        };

        pub fn mul(self, rhs: Self) -> Self {
            let a = &self.m;
            let b = &rhs.m;
            let mut out = [0.0f32; 16];
            for col in 0..4 {
                let c4 = col * 4;
                for row in 0..4 {
                    out[c4 + row] = a[row] * b[c4]
                        + a[4 + row] * b[c4 + 1]
                        + a[8 + row] * b[c4 + 2]
                        + a[12 + row] * b[c4 + 3];
                }
            }
            Self { m: out }
        }

        pub fn from_translation(v: Vec3) -> Self {
            let mut m = Self::IDENTITY.m;
            m[12] = v.x;
            m[13] = v.y;
            m[14] = v.z;
            Self { m }
        }

        pub fn from_scale(s: Vec3) -> Self {
            let mut m = Self::IDENTITY.m;
            m[0] = s.x;
            m[5] = s.y;
            m[10] = s.z;
            Self { m }
        }

        pub fn from_quat(q: Quat) -> Self {
            let q = q.normalize();
            let xx = q.x * q.x;
            let yy = q.y * q.y;
            let zz = q.z * q.z;
            let xy = q.x * q.y;
            let xz = q.x * q.z;
            let yz = q.y * q.z;
            let wx = q.w * q.x;
            let wy = q.w * q.y;
            let wz = q.w * q.z;
            Self {
                m: [
                    1.0 - 2.0 * (yy + zz),
                    2.0 * (xy + wz),
                    2.0 * (xz - wy),
                    0.0,
                    2.0 * (xy - wz),
                    1.0 - 2.0 * (xx + zz),
                    2.0 * (yz + wx),
                    0.0,
                    2.0 * (xz + wy),
                    2.0 * (yz - wx),
                    1.0 - 2.0 * (xx + yy),
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            }
        }

        pub fn translate(self, v: Vec3) -> Self {
            self.mul(Self::from_translation(v))
        }

        /// Matches JOML `Matrix4f.translateLocal(x, y, z)`.
        pub fn translate_local(self, v: Vec3) -> Self {
            let mut out = self;
            out.m[12] += v.x;
            out.m[13] += v.y;
            out.m[14] += v.z;
            out
        }

        pub fn rotate_quat(self, q: Quat) -> Self {
            self.mul(Self::from_quat(q))
        }

        pub fn rotate_x(self, rad: f32) -> Self {
            self.rotate_quat(Quat::from_rot_x(rad))
        }

        pub fn rotate_y(self, rad: f32) -> Self {
            self.rotate_quat(Quat::from_rot_y(rad))
        }

        pub fn rotate_z(self, rad: f32) -> Self {
            self.rotate_quat(Quat::from_rot_z(rad))
        }

        pub fn rotate_axis_angle(self, rad: f32, axis: Vec3) -> Self {
            self.rotate_quat(Quat::from_axis_angle(axis, rad))
        }

        pub fn scale(self, s: Vec3) -> Self {
            self.mul(Self::from_scale(s))
        }

        pub fn translation(self) -> Vec3 {
            Vec3::new(self.m[12], self.m[13], self.m[14])
        }

        pub fn scale_vec(self) -> Vec3 {
            let sx = Vec3::new(self.m[0], self.m[1], self.m[2]).length();
            let sy = Vec3::new(self.m[4], self.m[5], self.m[6]).length();
            let sz = Vec3::new(self.m[8], self.m[9], self.m[10]).length();
            Vec3::new(sx, sy, sz)
        }

        pub fn unnormalized_rotation(self) -> Quat {
            let s = self.scale_vec();
            let ix = if s.x > 1.0e-7 { 1.0 / s.x } else { 0.0 };
            let iy = if s.y > 1.0e-7 { 1.0 / s.y } else { 0.0 };
            let iz = if s.z > 1.0e-7 { 1.0 / s.z } else { 0.0 };
            let m00 = self.m[0] * ix;
            let m10 = self.m[1] * ix;
            let m20 = self.m[2] * ix;
            let m01 = self.m[4] * iy;
            let m11 = self.m[5] * iy;
            let m21 = self.m[6] * iy;
            let m02 = self.m[8] * iz;
            let m12 = self.m[9] * iz;
            let m22 = self.m[10] * iz;
            let trace = m00 + m11 + m22;
            if trace >= 0.0 {
                let t = (trace + 1.0).sqrt();
                let w = 0.5 * t;
                let s = 0.5 / t;
                Quat::new((m21 - m12) * s, (m02 - m20) * s, (m10 - m01) * s, w)
            } else if m00 >= m11 && m00 >= m22 {
                let t = (m00 - (m11 + m22) + 1.0).sqrt();
                let x = 0.5 * t;
                let s = 0.5 / t;
                Quat::new(x, (m01 + m10) * s, (m20 + m02) * s, (m21 - m12) * s)
            } else if m11 > m22 {
                let t = (m11 - (m22 + m00) + 1.0).sqrt();
                let y = 0.5 * t;
                let s = 0.5 / t;
                Quat::new((m01 + m10) * s, y, (m12 + m21) * s, (m02 - m20) * s)
            } else {
                let t = (m22 - (m00 + m11) + 1.0).sqrt();
                let z = 0.5 * t;
                let s = 0.5 / t;
                Quat::new((m20 + m02) * s, (m12 + m21) * s, z, (m10 - m01) * s)
            }
        }

        pub fn invert(self) -> Self {
            let m = &self.m;
            let a00 = m[0];
            let a01 = m[1];
            let a02 = m[2];
            let a03 = m[3];
            let a10 = m[4];
            let a11 = m[5];
            let a12 = m[6];
            let a13 = m[7];
            let a20 = m[8];
            let a21 = m[9];
            let a22 = m[10];
            let a23 = m[11];
            let a30 = m[12];
            let a31 = m[13];
            let a32 = m[14];
            let a33 = m[15];

            let b00 = a00 * a11 - a01 * a10;
            let b01 = a00 * a12 - a02 * a10;
            let b02 = a00 * a13 - a03 * a10;
            let b03 = a01 * a12 - a02 * a11;
            let b04 = a01 * a13 - a03 * a11;
            let b05 = a02 * a13 - a03 * a12;
            let b06 = a20 * a31 - a21 * a30;
            let b07 = a20 * a32 - a22 * a30;
            let b08 = a20 * a33 - a23 * a30;
            let b09 = a21 * a32 - a22 * a31;
            let b10 = a21 * a33 - a23 * a31;
            let b11 = a22 * a33 - a23 * a32;

            let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
            if det.abs() < 1.0e-12 {
                return Self::IDENTITY;
            }
            let inv = 1.0 / det;
            Self {
                m: [
                    (a11 * b11 - a12 * b10 + a13 * b09) * inv,
                    (-a01 * b11 + a02 * b10 - a03 * b09) * inv,
                    (a31 * b05 - a32 * b04 + a33 * b03) * inv,
                    (-a21 * b05 + a22 * b04 - a23 * b03) * inv,
                    (-a10 * b11 + a12 * b08 - a13 * b07) * inv,
                    (a00 * b11 - a02 * b08 + a03 * b07) * inv,
                    (-a30 * b05 + a32 * b02 - a33 * b01) * inv,
                    (a20 * b05 - a22 * b02 + a23 * b01) * inv,
                    (a10 * b10 - a11 * b08 + a13 * b06) * inv,
                    (-a00 * b10 + a01 * b08 - a03 * b06) * inv,
                    (a30 * b04 - a31 * b02 + a33 * b00) * inv,
                    (-a20 * b04 + a21 * b02 - a23 * b00) * inv,
                    (-a10 * b09 + a11 * b07 - a12 * b06) * inv,
                    (a00 * b09 - a01 * b07 + a02 * b06) * inv,
                    (-a30 * b03 + a31 * b01 - a32 * b00) * inv,
                    (a20 * b03 - a21 * b01 + a22 * b00) * inv,
                ],
            }
        }
    }

    #[inline]
    pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    #[inline]
    pub fn approach(current: f32, target: f32, step: f32) -> f32 {
        let diff = target - current;
        if diff.abs() <= step {
            target
        } else {
            current + step.copysign(diff)
        }
    }

    #[inline]
    pub fn smooth_step(t: f32) -> f32 {
        let c = t.clamp(0.0, 1.0);
        c * c * (3.0 - 2.0 * c)
    }

    #[inline]
    pub fn ease_in_back(t: f32) -> f32 {
        2.9 * t * t * t - 1.9 * t * t
    }

    #[inline]
    pub fn ease_out_back(t: f32) -> f32 {
        let f = t - 1.0;
        1.0 + 2.9 * f * f * f + 1.9 * f * f
    }

    #[inline]
    pub fn ease_out_back_strong(t: f32) -> f32 {
        let f = 2.8f32;
        let f1 = t - 1.0;
        let f2 = f + 1.0;
        1.0 + f2 * f1 * f1 * f1 + f * f1 * f1
    }

    #[inline]
    pub fn spline_curve(y0: f32, y1: f32, y2: f32, y3: f32, alpha: f32) -> f32 {
        let f = (y2 - y0) * 0.5;
        let f1 = (y3 - y1) * 0.5;
        let f2 = alpha * alpha;
        let f3 = alpha * f2;
        let f4 = 2.0 * f3 - 3.0 * f2 + 1.0;
        let f5 = -2.0 * f3 + 3.0 * f2;
        let f6 = f3 - 2.0 * f2 + alpha;
        let f7 = f3 - f2;
        f4 * y1 + f5 * y2 + f6 * f + f7 * f1
    }

    #[inline]
    pub fn lerp_angle_degrees(a: f32, b: f32, t: f32) -> f32 {
        let mut f = b - a;
        let abs = f.abs();
        if abs > 180.0 && abs < 359.9999 {
            f -= f.signum() * 360.0;
        }
        a + f * t
    }

    pub const EASING_NAMES: [&str; 30] = [
        "easeInSine",
        "easeOutSine",
        "easeInOutSine",
        "easeInQuad",
        "easeOutQuad",
        "easeInOutQuad",
        "easeInCubic",
        "easeOutCubic",
        "easeInOutCubic",
        "easeInQuart",
        "easeOutQuart",
        "easeInOutQuart",
        "easeInQuint",
        "easeOutQuint",
        "easeInOutQuint",
        "easeInExpo",
        "easeOutExpo",
        "easeInOutExpo",
        "easeInCirc",
        "easeOutCirc",
        "easeInOutCirc",
        "easeInBack",
        "easeOutBack",
        "easeInOutBack",
        "easeInElastic",
        "easeOutElastic",
        "easeInOutElastic",
        "easeInBounce",
        "easeOutBounce",
        "easeInOutBounce",
    ];

    pub const EASING_POINTS: [f32; 4] = [0.0, 0.33333334, 0.6666667, 1.0];

    pub fn easing_named(text: &str) -> Option<usize> {
        let normalized: String = text
            .trim()
            .chars()
            .filter(|c| *c != '_' && *c != '-' && *c != ' ')
            .flat_map(|c| c.to_lowercase())
            .collect();
        EASING_NAMES
            .iter()
            .position(|name| name.eq_ignore_ascii_case(&normalized))
    }

    fn bounce_out(x: f64) -> f64 {
        let d0 = 7.5625;
        let d1 = 2.75;
        if x < 1.0 / d1 {
            d0 * x * x
        } else if x < 2.0 / d1 {
            let d4 = x - 1.5 / d1;
            d0 * d4 * d4 + 0.75
        } else if x < 2.5 / d1 {
            let d3 = x - 2.25 / d1;
            d0 * d3 * d3 + 0.9375
        } else {
            let d2 = x - 2.625 / d1;
            d0 * d2 * d2 + 0.984375
        }
    }

    pub fn key_ease(curve: usize, x: f64) -> f64 {
        use std::f64::consts::PI;
        const BACK_IN_OUT: f64 = 2.5949095;
        const ELASTIC: f64 = PI * 2.0 / 3.0;
        const ELASTIC_IN_OUT: f64 = PI * 4.0 / 9.0;
        match curve {
            0 => 1.0 - (x * PI / 2.0).cos(),
            1 => (x * PI / 2.0).sin(),
            2 => -((PI * x).cos() - 1.0) / 2.0,
            3 => x * x,
            4 => 1.0 - (1.0 - x) * (1.0 - x),
            5 => {
                if x < 0.5 {
                    2.0 * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(2) / 2.0
                }
            }
            6 => x * x * x,
            7 => 1.0 - (1.0 - x).powi(3),
            8 => {
                if x < 0.5 {
                    4.0 * x * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
                }
            }
            9 => x * x * x * x,
            10 => 1.0 - (1.0 - x).powi(4),
            11 => {
                if x < 0.5 {
                    8.0 * x * x * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(4) / 2.0
                }
            }
            12 => x * x * x * x * x,
            13 => 1.0 - (1.0 - x).powi(5),
            14 => {
                if x < 0.5 {
                    16.0 * x * x * x * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(5) / 2.0
                }
            }
            15 => {
                if x == 0.0 {
                    0.0
                } else {
                    2.0f64.powf(10.0 * x - 10.0)
                }
            }
            16 => {
                if x == 1.0 {
                    1.0
                } else {
                    1.0 - 2.0f64.powf(-10.0 * x)
                }
            }
            17 => {
                if x == 0.0 {
                    0.0
                } else if x == 1.0 {
                    1.0
                } else if x < 0.5 {
                    2.0f64.powf(20.0 * x - 10.0) / 2.0
                } else {
                    (2.0 - 2.0f64.powf(-20.0 * x + 10.0)) / 2.0
                }
            }
            18 => 1.0 - (1.0 - x * x).sqrt(),
            19 => (1.0 - (x - 1.0).powi(2)).sqrt(),
            20 => {
                if x < 0.5 {
                    (1.0 - (1.0 - (2.0 * x).powi(2)).sqrt()) / 2.0
                } else {
                    ((1.0 - (-2.0 * x + 2.0).powi(2)).sqrt() + 1.0) / 2.0
                }
            }
            21 => 2.70158 * x * x * x - 1.70158 * x * x,
            22 => 1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2),
            23 => {
                if x < 0.5 {
                    (2.0 * x).powi(2) * (7.189819 * x - BACK_IN_OUT) / 2.0
                } else {
                    ((2.0 * x - 2.0).powi(2) * (3.5949095 * (x * 2.0 - 2.0) + BACK_IN_OUT) + 2.0)
                        / 2.0
                }
            }
            24 => {
                if x == 0.0 {
                    0.0
                } else if x == 1.0 {
                    1.0
                } else {
                    -(2.0f64.powf(10.0 * x - 10.0) * ((x * 10.0 - 10.75) * ELASTIC).sin())
                }
            }
            25 => {
                if x == 0.0 {
                    0.0
                } else if x == 1.0 {
                    1.0
                } else {
                    2.0f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * ELASTIC).sin() + 1.0
                }
            }
            26 => {
                if x == 0.0 {
                    0.0
                } else if x == 1.0 {
                    1.0
                } else if x < 0.5 {
                    -(2.0f64.powf(20.0 * x - 10.0)
                        * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin())
                        / 2.0
                } else {
                    2.0f64.powf(-20.0 * x + 10.0)
                        * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin()
                        / 2.0
                        + 1.0
                }
            }
            27 => 1.0 - bounce_out(1.0 - x),
            28 => bounce_out(x),
            29 => {
                if x < 0.5 {
                    (1.0 - bounce_out(1.0 - 2.0 * x)) / 2.0
                } else {
                    (1.0 + bounce_out(2.0 * x - 1.0)) / 2.0
                }
            }
            _ => x,
        }
    }

    pub fn carry_on_lagrange(values: &[Vec3; 4], prev_ts: f32, next_ts: f32, eased: f64) -> Option<Vec3> {
        let span = next_ts - prev_ts;
        let mut p = [0.0f64; 4];
        for i in 0..4 {
            let t = prev_ts + EASING_POINTS[i] * span;
            let raw = if span == 0.0 { 0.0 } else { (t - prev_ts) / span };
            p[i] = (raw.clamp(0.0, 1.0)) as f64;
            if i > 0 && !(p[i] > p[i - 1]) {
                return None;
            }
        }
        let mut rx = 0.0;
        let mut ry = 0.0;
        let mut rz = 0.0;
        for j in 0..4 {
            let mut w = 1.0;
            for k in 0..4 {
                if k != j {
                    w *= (eased - p[k]) / (p[j] - p[k]);
                }
            }
            rx += w * values[j].x as f64;
            ry += w * values[j].y as f64;
            rz += w * values[j].z as f64;
        }
        Some(Vec3::new(rx as f32, ry as f32, rz as f32))
    }

    pub fn carry_on_spherical(from: Vec3, to: Vec3, eased: f64) -> Vec3 {
        let q0 = Quat::from_euler_xyz(from.x * DEG_TO_RAD, from.y * DEG_TO_RAD, from.z * DEG_TO_RAD);
        let q1 = Quat::from_euler_xyz(to.x * DEG_TO_RAD, to.y * DEG_TO_RAD, to.z * DEG_TO_RAD);
        q0.slerp(q1, eased as f32).to_euler_xyz().mul(RAD_TO_DEG)
    }
}

// ============================================================================
// 2. Zero-Dependency JSON Parser (RFC 8259)
// ============================================================================

pub mod json {
    #[derive(Clone, Debug, PartialEq)]
    pub enum JsonValue {
        Null,
        Bool(bool),
        Number(f64),
        String(String),
        Array(Vec<JsonValue>),
        Object(Vec<(String, JsonValue)>),
    }

    impl JsonValue {
        pub fn as_obj(&self) -> Option<&[(String, JsonValue)]> {
            match self {
                Self::Object(entries) => Some(entries),
                _ => None,
            }
        }

        pub fn as_array(&self) -> Option<&[JsonValue]> {
            match self {
                Self::Array(arr) => Some(arr),
                _ => None,
            }
        }

        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::String(s) => Some(s),
                _ => None,
            }
        }

        pub fn as_f64(&self) -> Option<f64> {
            match self {
                Self::Number(n) => Some(*n),
                _ => None,
            }
        }

        pub fn as_f32(&self) -> Option<f32> {
            self.as_f64().map(|v| v as f32)
        }

        pub fn as_bool(&self) -> Option<bool> {
            match self {
                Self::Bool(b) => Some(*b),
                _ => None,
            }
        }

        pub fn get(&self, key: &str) -> Option<&JsonValue> {
            self.as_obj()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        }

        pub fn is_null(&self) -> bool {
            matches!(self, Self::Null)
        }
    }

    pub fn parse(src: &str) -> Result<JsonValue, String> {
        let mut p = Parser {
            bytes: src.as_bytes(),
            pos: 0,
        };
        let v = p.parse_value(0)?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err(format!("trailing JSON bytes at {}", p.pos));
        }
        Ok(v)
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }

    impl<'a> Parser<'a> {
        #[inline]
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() {
                match self.bytes[self.pos] {
                    b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                    _ => break,
                }
            }
        }

        fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
            if depth > 256 {
                return Err("JSON nesting too deep".to_string());
            }
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                return Err("unexpected EOF".to_string());
            }
            match self.bytes[self.pos] {
                b'{' => self.parse_object(depth + 1),
                b'[' => self.parse_array(depth + 1),
                b'"' => self.parse_string().map(JsonValue::String),
                b't' => self.expect_literal(b"true", JsonValue::Bool(true)),
                b'f' => self.expect_literal(b"false", JsonValue::Bool(false)),
                b'n' => self.expect_literal(b"null", JsonValue::Null),
                b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
                c => Err(format!("unexpected byte '{}' at {}", c as char, self.pos)),
            }
        }

        fn expect_literal(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
            if self.bytes[self.pos..].starts_with(lit) {
                self.pos += lit.len();
                Ok(val)
            } else {
                Err(format!("invalid literal at {}", self.pos))
            }
        }

        fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
            self.pos += 1; // '{'
            let mut entries = Vec::new();
            self.skip_ws();
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b'}' {
                self.pos += 1;
                return Ok(JsonValue::Object(entries));
            }
            loop {
                self.skip_ws();
                if self.pos >= self.bytes.len() || self.bytes[self.pos] != b'"' {
                    return Err(format!("expected string key at {}", self.pos));
                }
                let key = self.parse_string()?;
                self.skip_ws();
                if self.pos >= self.bytes.len() || self.bytes[self.pos] != b':' {
                    return Err(format!("expected ':' at {}", self.pos));
                }
                self.pos += 1;
                let val = self.parse_value(depth)?;
                entries.push((key, val));
                self.skip_ws();
                if self.pos >= self.bytes.len() {
                    return Err("unterminated object".to_string());
                }
                match self.bytes[self.pos] {
                    b',' => self.pos += 1,
                    b'}' => {
                        self.pos += 1;
                        return Ok(JsonValue::Object(entries));
                    }
                    c => return Err(format!("expected ',' or '}}' at {}, got '{}'", self.pos, c as char)),
                }
            }
        }

        fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
            self.pos += 1; // '['
            let mut items = Vec::new();
            self.skip_ws();
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b']' {
                self.pos += 1;
                return Ok(JsonValue::Array(items));
            }
            loop {
                items.push(self.parse_value(depth)?);
                self.skip_ws();
                if self.pos >= self.bytes.len() {
                    return Err("unterminated array".to_string());
                }
                match self.bytes[self.pos] {
                    b',' => self.pos += 1,
                    b']' => {
                        self.pos += 1;
                        return Ok(JsonValue::Array(items));
                    }
                    c => return Err(format!("expected ',' or ']' at {}, got '{}'", self.pos, c as char)),
                }
            }
        }

        fn parse_string(&mut self) -> Result<String, String> {
            self.pos += 1; // '"'
            let start = self.pos;
            let mut has_escape = false;
            while self.pos < self.bytes.len() {
                match self.bytes[self.pos] {
                    b'"' => {
                        let slice = &self.bytes[start..self.pos];
                        self.pos += 1;
                        if !has_escape {
                            return std::str::from_utf8(slice)
                                .map(str::to_owned)
                                .map_err(|e| e.to_string());
                        }
                        return Self::unescape(slice);
                    }
                    b'\\' => {
                        has_escape = true;
                        self.pos += 2;
                    }
                    _ => self.pos += 1,
                }
            }
            Err("unterminated string".to_string())
        }

        fn unescape(slice: &[u8]) -> Result<String, String> {
            let s = std::str::from_utf8(slice).map_err(|e| e.to_string())?;
            let mut out = String::with_capacity(s.len());
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c != '\\' {
                    out.push(c);
                    continue;
                }
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\x08'),
                    Some('f') => out.push('\x0c'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        let cp = u32::from_str_radix(&hex, 16)
                            .map_err(|_| format!("invalid \\u escape: {hex}"))?;
                        if (0xD800..=0xDBFF).contains(&cp) {
                            if chars.next() == Some('\\') && chars.next() == Some('u') {
                                let lo_hex: String = chars.by_ref().take(4).collect();
                                let lo = u32::from_str_radix(&lo_hex, 16)
                                    .map_err(|_| format!("invalid \\u surrogate: {lo_hex}"))?;
                                let combined = 0x10000 + (((cp - 0xD800) << 10) | (lo - 0xDC00));
                                out.push(char::from_u32(combined).unwrap_or('\u{FFFD}'));
                            }
                        } else {
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                    }
                    Some(other) => out.push(other),
                    None => return Err("dangling escape".to_string()),
                }
            }
            Ok(out)
        }

        fn parse_number(&mut self) -> Result<f64, String> {
            let start = self.pos;
            if self.bytes[self.pos] == b'-' {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() {
                match self.bytes[self.pos] {
                    b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-' => {
                        if (self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-')
                            && self.pos > start
                            && self.bytes[self.pos - 1] != b'e'
                            && self.bytes[self.pos - 1] != b'E'
                        {
                            break;
                        }
                        self.pos += 1;
                    }
                    _ => break,
                }
            }
            let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
            raw.parse::<f64>().map_err(|e| format!("bad number '{raw}': {e}"))
        }
    }
}

// ============================================================================
// 3. Molang Expression Compiler & Evaluator (`Expr` + `AnimationExpression`)
// ============================================================================

pub mod molang {
    use super::math::Vec3;
    use std::collections::HashMap;
    use std::f64::consts::{E, PI};

    #[derive(Clone, Debug, Default)]
    pub struct ExprEnv {
        pub slots: HashMap<String, f64>,
    }

    impl ExprEnv {
        pub fn read(&self, key: &str) -> f64 {
            self.slots.get(key).copied().unwrap_or(0.0)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CmpOp {
        Lt,
        Le,
        Gt,
        Ge,
        Eq,
        Ne,
        And,
        Or,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FnCode {
        Sin,
        Cos,
        Tan,
        Abs,
        Sqrt,
        Floor,
        Ceil,
        Round,
        Min,
        Max,
        Clamp,
        Lerp,
        Smoothstep,
        Step,
        Sign,
        Mod,
        Pow,
        Exp,
        Select,
        Unknown,
    }

    impl FnCode {
        fn from_name(name: &str) -> Self {
            match name {
                "sin" => Self::Sin,
                "cos" => Self::Cos,
                "tan" => Self::Tan,
                "abs" => Self::Abs,
                "sqrt" => Self::Sqrt,
                "floor" => Self::Floor,
                "ceil" => Self::Ceil,
                "round" => Self::Round,
                "min" => Self::Min,
                "max" => Self::Max,
                "clamp" => Self::Clamp,
                "lerp" => Self::Lerp,
                "smoothstep" => Self::Smoothstep,
                "step" => Self::Step,
                "sign" => Self::Sign,
                "mod" => Self::Mod,
                "pow" => Self::Pow,
                "exp" => Self::Exp,
                "select" => Self::Select,
                _ => Self::Unknown,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub enum Node {
        Const(f64),
        AnimTime,
        Slot(String),
        Neg(Box<Node>),
        Not(Box<Node>),
        Bin(char, Box<Node>, Box<Node>),
        Cmp(CmpOp, Box<Node>, Box<Node>),
        Call(FnCode, Vec<Node>),
    }

    impl Node {
        pub fn eval(&self, anim_time: f64, env: Option<&ExprEnv>) -> f64 {
            match self {
                Self::Const(v) => *v,
                Self::AnimTime => anim_time,
                Self::Slot(k) => env.map(|e| e.read(k)).unwrap_or(0.0),
                Self::Neg(n) => -n.eval(anim_time, env),
                Self::Not(n) => {
                    if n.eval(anim_time, env) == 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                }
                Self::Bin(op, l, r) => {
                    let a = l.eval(anim_time, env);
                    let b = r.eval(anim_time, env);
                    match op {
                        '+' => a + b,
                        '-' => a - b,
                        '*' => a * b,
                        '/' => {
                            if b == 0.0 {
                                0.0
                            } else {
                                a / b
                            }
                        }
                        _ => 0.0,
                    }
                }
                Self::Cmp(op, l, r) => {
                    let a = l.eval(anim_time, env);
                    match op {
                        CmpOp::And => {
                            if a != 0.0 && r.eval(anim_time, env) != 0.0 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        CmpOp::Or => {
                            if a == 0.0 && r.eval(anim_time, env) == 0.0 {
                                0.0
                            } else {
                                1.0
                            }
                        }
                        _ => {
                            let b = r.eval(anim_time, env);
                            let ok = match op {
                                CmpOp::Lt => a < b,
                                CmpOp::Le => a <= b,
                                CmpOp::Gt => a > b,
                                CmpOp::Ge => a >= b,
                                CmpOp::Eq => (a - b).abs() < 1.0e-9,
                                CmpOp::Ne => (a - b).abs() >= 1.0e-9,
                                CmpOp::And | CmpOp::Or => unreachable!(),
                            };
                            if ok { 1.0 } else { 0.0 }
                        }
                    }
                }
                Self::Call(fn_code, args) => eval_fn(*fn_code, args, anim_time, env),
            }
        }
    }

    fn eval_fn(code: FnCode, args: &[Node], t: f64, env: Option<&ExprEnv>) -> f64 {
        let arg = |i: usize| args.get(i).map(|n| n.eval(t, env)).unwrap_or(0.0);
        match code {
            FnCode::Sin => {
                if args.is_empty() { 0.0 } else { arg(0).to_radians().sin() }
            }
            FnCode::Cos => {
                if args.is_empty() { 0.0 } else { arg(0).to_radians().cos() }
            }
            FnCode::Tan => {
                if args.is_empty() { 0.0 } else { arg(0).to_radians().tan() }
            }
            FnCode::Abs => {
                if args.is_empty() { 0.0 } else { arg(0).abs() }
            }
            FnCode::Sqrt => {
                if args.is_empty() { 0.0 } else { arg(0).max(0.0).sqrt() }
            }
            FnCode::Floor => {
                if args.is_empty() { 0.0 } else { arg(0).floor() }
            }
            FnCode::Ceil => {
                if args.is_empty() { 0.0 } else { arg(0).ceil() }
            }
            FnCode::Round => {
                if args.is_empty() { 0.0 } else { arg(0).round_ties_even() }
            }
            FnCode::Min => args
                .iter()
                .map(|n| n.eval(t, env))
                .reduce(f64::min)
                .unwrap_or(0.0),
            FnCode::Max => args
                .iter()
                .map(|n| n.eval(t, env))
                .reduce(f64::max)
                .unwrap_or(0.0),
            FnCode::Clamp => {
                if args.len() < 3 {
                    arg(0)
                } else {
                    let v = arg(0);
                    let lo = arg(1);
                    let hi = arg(2);
                    v.max(lo).min(hi)
                }
            }
            FnCode::Lerp => {
                let a = arg(0);
                let b = arg(1);
                a + (b - a) * arg(2)
            }
            FnCode::Smoothstep => {
                let edge0 = arg(0);
                let edge1 = arg(1);
                let x = arg(2);
                if edge1 == edge0 {
                    if x < edge0 { 0.0 } else { 1.0 }
                } else {
                    let u = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            }
            FnCode::Step => {
                if arg(1) < arg(0) { 0.0 } else { 1.0 }
            }
            FnCode::Sign => {
                let v = arg(0);
                if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 }
            }
            FnCode::Mod => {
                let a = arg(0);
                let b = arg(1);
                if b == 0.0 { 0.0 } else { a - b * (a / b).floor() }
            }
            FnCode::Pow => {
                let v = arg(0).powf(arg(1));
                if v.is_finite() { v } else { 0.0 }
            }
            FnCode::Exp => {
                let v = arg(0).exp();
                if v.is_finite() { v } else { 0.0 }
            }
            FnCode::Select => {
                if arg(0) != 0.0 { arg(1) } else { arg(2) }
            }
            FnCode::Unknown => {
                for n in args {
                    let _ = n.eval(t, env);
                }
                0.0
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct ExprProgram {
        root: Node,
    }

    impl ExprProgram {
        pub fn compile(source: &str) -> Option<Self> {
            let trimmed = source.trim();
            if trimmed.is_empty() {
                return None;
            }
            let mut parser = ExprParser {
                src: trimmed.as_bytes(),
                pos: 0,
            };
            let node = parser.parse_or().ok()?;
            parser.skip_ws();
            if parser.pos == parser.src.len() {
                Some(Self { root: node })
            } else {
                None
            }
        }

        pub fn negated(self) -> Self {
            Self {
                root: Node::Neg(Box::new(self.root)),
            }
        }

        pub fn eval(&self, anim_time: f64, env: Option<&ExprEnv>) -> f64 {
            let v = self.root.eval(anim_time, env);
            if v.is_finite() { v } else { 0.0 }
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct VectorExpr {
        pub x: Option<ExprProgram>,
        pub y: Option<ExprProgram>,
        pub z: Option<ExprProgram>,
    }

    impl VectorExpr {
        pub fn is_present(&self) -> bool {
            self.x.is_some() || self.y.is_some() || self.z.is_some()
        }

        pub fn evaluate(&self, base: Vec3, anim_time: f32, env: Option<&ExprEnv>) -> Vec3 {
            let mut out = base;
            let t = anim_time as f64;
            if let Some(ex) = &self.x {
                out.x = ex.eval(t, env) as f32;
            }
            if let Some(ey) = &self.y {
                out.y = ey.eval(t, env) as f32;
            }
            if let Some(ez) = &self.z {
                out.z = ez.eval(t, env) as f32;
            }
            out
        }

        pub fn mapped(&self, mx: i32, my: i32, mz: i32) -> Self {
            let comps = [&self.x, &self.y, &self.z];
            let pick = |m: i32| -> Option<ExprProgram> {
                let idx = (m.abs() - 1) as usize;
                let base = comps.get(idx).and_then(|c| (*c).clone())?;
                if m < 0 { Some(base.negated()) } else { Some(base) }
            };
            Self {
                x: pick(mx),
                y: pick(my),
                z: pick(mz),
            }
        }
    }

    struct ExprParser<'a> {
        src: &'a [u8],
        pos: usize,
    }

    impl<'a> ExprParser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }

        fn match_char(&mut self, c: u8) -> bool {
            self.skip_ws();
            if self.pos < self.src.len() && self.src[self.pos] == c {
                self.pos += 1;
                true
            } else {
                false
            }
        }

        fn match_pair(&mut self, a: u8, b: u8) -> bool {
            if self.pos + 1 < self.src.len() && self.src[self.pos] == a && self.src[self.pos + 1] == b {
                self.pos += 2;
                true
            } else {
                false
            }
        }

        fn parse_or(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_and()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'|', b'|') {
                    node = Node::Cmp(CmpOp::Or, Box::new(node), Box::new(self.parse_and()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_and(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_equality()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'&', b'&') {
                    node = Node::Cmp(CmpOp::And, Box::new(node), Box::new(self.parse_equality()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_equality(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_relation()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'=', b'=') {
                    node = Node::Cmp(CmpOp::Eq, Box::new(node), Box::new(self.parse_relation()?));
                } else if self.match_pair(b'!', b'=') {
                    node = Node::Cmp(CmpOp::Ne, Box::new(node), Box::new(self.parse_relation()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_relation(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_sum()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'<', b'=') {
                    node = Node::Cmp(CmpOp::Le, Box::new(node), Box::new(self.parse_sum()?));
                } else if self.match_pair(b'>', b'=') {
                    node = Node::Cmp(CmpOp::Ge, Box::new(node), Box::new(self.parse_sum()?));
                } else if self.pos < self.src.len() && self.src[self.pos] == b'<' {
                    self.pos += 1;
                    node = Node::Cmp(CmpOp::Lt, Box::new(node), Box::new(self.parse_sum()?));
                } else if self.pos < self.src.len() && self.src[self.pos] == b'>' {
                    self.pos += 1;
                    node = Node::Cmp(CmpOp::Gt, Box::new(node), Box::new(self.parse_sum()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_sum(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_term()?;
            loop {
                self.skip_ws();
                if self.match_char(b'+') {
                    node = Node::Bin('+', Box::new(node), Box::new(self.parse_term()?));
                } else if self.match_char(b'-') {
                    node = Node::Bin('-', Box::new(node), Box::new(self.parse_term()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_term(&mut self) -> Result<Node, ()> {
            let mut node = self.parse_unary()?;
            loop {
                self.skip_ws();
                if self.match_char(b'*') {
                    node = Node::Bin('*', Box::new(node), Box::new(self.parse_unary()?));
                } else if self.match_char(b'/') {
                    node = Node::Bin('/', Box::new(node), Box::new(self.parse_unary()?));
                } else {
                    return Ok(node);
                }
            }
        }

        fn parse_unary(&mut self) -> Result<Node, ()> {
            self.skip_ws();
            if self.match_char(b'+') {
                self.parse_unary()
            } else if self.match_char(b'-') {
                Ok(Node::Neg(Box::new(self.parse_unary()?)))
            } else if self.pos < self.src.len()
                && self.src[self.pos] == b'!'
                && self.src.get(self.pos + 1) != Some(&b'=')
            {
                self.pos += 1;
                Ok(Node::Not(Box::new(self.parse_unary()?)))
            } else {
                self.parse_primary()
            }
        }

        fn parse_primary(&mut self) -> Result<Node, ()> {
            self.skip_ws();
            if self.match_char(b'(') {
                let inner = self.parse_or()?;
                if !self.match_char(b')') {
                    return Err(());
                }
                return Ok(inner);
            }
            if self.pos < self.src.len() && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.') {
                return Ok(Node::Const(self.parse_number()));
            }
            let ident = self.parse_identifier().ok_or(())?;
            let norm = Self::normalize_ident(&ident);
            self.skip_ws();
            if self.match_char(b'(') {
                let mut args = Vec::new();
                self.skip_ws();
                if self.pos < self.src.len() && self.src[self.pos] != b')' {
                    loop {
                        args.push(self.parse_or()?);
                        if !self.match_char(b',') {
                            break;
                        }
                    }
                }
                if !self.match_char(b')') {
                    return Err(());
                }
                return Ok(Node::Call(FnCode::from_name(&norm), args));
            }
            Ok(match norm.as_str() {
                "query.anim_time" | "query.animtime" => Node::AnimTime,
                "pi" | "math.pi" => Node::Const(PI),
                "e" | "math.e" => Node::Const(E),
                _ if norm.starts_with("variable.") || norm.starts_with("v.") || norm.starts_with("query.") => {
                    Node::Slot(norm)
                }
                _ => Node::Const(0.0),
            })
        }

        fn normalize_ident(id: &str) -> String {
            let mut s = id.trim().to_ascii_lowercase();
            if let Some(rest) = s.strip_prefix("q.") {
                s = format!("query.{rest}");
            }
            if let Some(rest) = s.strip_prefix("math.") {
                if !rest.trim().is_empty() {
                    return rest.to_string();
                }
            }
            s
        }

        fn parse_number(&mut self) -> f64 {
            let start = self.pos;
            while self.pos < self.src.len() {
                let c = self.src[self.pos];
                if c.is_ascii_digit() || c == b'.' {
                    self.pos += 1;
                } else if (c == b'e' || c == b'E') && self.pos + 1 < self.src.len() {
                    self.pos += 1;
                    if matches!(self.src.get(self.pos), Some(b'+') | Some(b'-')) {
                        self.pos += 1;
                    }
                } else {
                    break;
                }
            }
            std::str::from_utf8(&self.src[start..self.pos])
                .ok()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.0)
        }

        fn parse_identifier(&mut self) -> Option<String> {
            self.skip_ws();
            if self.pos >= self.src.len() {
                return None;
            }
            let c0 = self.src[self.pos];
            if !c0.is_ascii_alphabetic() && c0 != b'_' {
                return None;
            }
            let start = self.pos;
            self.pos += 1;
            while self.pos < self.src.len() {
                let c = self.src[self.pos];
                if !c.is_ascii_alphanumeric() && c != b'_' && c != b'.' {
                    break;
                }
                self.pos += 1;
            }
            std::str::from_utf8(&self.src[start..self.pos])
                .ok()
                .map(str::to_owned)
        }
    }
}

// ============================================================================
// 4. Animation Clip Data, Bedrock JSON Loader & Geo Rig
// ============================================================================

pub mod clip {
    use super::json::JsonValue;
    use super::math::{self, DEG_TO_RAD, Quat, Vec3};
    use super::molang::{ExprEnv, ExprProgram, VectorExpr};
    use std::collections::{BTreeMap, HashMap, HashSet};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LoopMode {
        Once,
        Loop,
        HoldOnLastFrame,
    }

    #[derive(Clone, Debug)]
    pub struct Keyframe {
        pub time_stamp: f32,
        pub position: Option<Vec3>,
        pub rotation_euler: Option<Vec3>,
        pub rotation: Option<Quat>,
        pub scale: Option<Vec3>,
        pub interpolation: String,
        pub position_v2: Option<Vec3>,
        pub rotation_pre_euler_v2: Option<Vec3>,
        pub rotation_post_euler_v2: Option<Vec3>,
        pub position_expr: Option<VectorExpr>,
        pub rotation_expr: Option<VectorExpr>,
        pub scale_expr: Option<VectorExpr>,
        pub position_expr_v2: Option<VectorExpr>,
        pub rotation_pre_expr_v2: Option<VectorExpr>,
        pub rotation_post_expr_v2: Option<VectorExpr>,
    }

    impl Keyframe {
        #[inline]
        fn eval_vec(
            base: Option<Vec3>,
            expr: Option<&VectorExpr>,
            anim_time: f32,
            fallback: Vec3,
            env: Option<&ExprEnv>,
        ) -> Vec3 {
            let b = base.unwrap_or(fallback);
            match expr {
                Some(e) if e.is_present() => e.evaluate(b, anim_time, env),
                _ => b,
            }
        }

        pub fn has_position(&self) -> bool {
            self.position.is_some() || self.position_expr.is_some() || self.position_v2.is_some()
        }

        pub fn has_rotation(&self) -> bool {
            self.rotation_euler.is_some()
                || self.rotation_expr.is_some()
                || self.rotation_pre_euler_v2.is_some()
                || self.rotation_post_euler_v2.is_some()
        }

        pub fn has_scale(&self) -> bool {
            self.scale.is_some() || self.scale_expr.is_some()
        }

        pub fn sampled_position(&self, anim_time: f32, env: Option<&ExprEnv>) -> Vec3 {
            Self::eval_vec(self.position, self.position_expr.as_ref(), anim_time, Vec3::ZERO, env)
        }

        pub fn sampled_position_v2(&self, anim_time: f32, env: Option<&ExprEnv>) -> Vec3 {
            if self.position_v2.is_none() && self.position_expr_v2.is_none() {
                self.sampled_position(anim_time, env)
            } else {
                Self::eval_vec(self.position_v2, self.position_expr_v2.as_ref(), anim_time, Vec3::ZERO, env)
            }
        }

        pub fn sampled_rotation_euler(&self, anim_time: f32, env: Option<&ExprEnv>) -> Vec3 {
            Self::eval_vec(
                self.rotation_euler,
                self.rotation_expr.as_ref(),
                anim_time,
                Vec3::ZERO,
                env,
            )
        }

        pub fn sampled_scale(&self, anim_time: f32, env: Option<&ExprEnv>) -> Vec3 {
            Self::eval_vec(self.scale, self.scale_expr.as_ref(), anim_time, Vec3::ONE, env)
        }

        pub fn sampled_rotation_pre_v2(&self, anim_time: f32, env: Option<&ExprEnv>) -> Option<Vec3> {
            if self.rotation_pre_euler_v2.is_none() && self.rotation_pre_expr_v2.is_none() {
                self.rotation_euler
                    .map(|_| self.sampled_rotation_euler(anim_time, env))
            } else {
                Some(Self::eval_vec(
                    self.rotation_pre_euler_v2,
                    self.rotation_pre_expr_v2.as_ref(),
                    anim_time,
                    Vec3::ZERO,
                    env,
                ))
            }
        }

        pub fn sampled_rotation_post_v2(&self, anim_time: f32, env: Option<&ExprEnv>) -> Option<Vec3> {
            if self.rotation_post_euler_v2.is_none() && self.rotation_post_expr_v2.is_none() {
                self.rotation_euler
                    .map(|_| self.sampled_rotation_euler(anim_time, env))
            } else {
                Some(Self::eval_vec(
                    self.rotation_post_euler_v2,
                    self.rotation_post_expr_v2.as_ref(),
                    anim_time,
                    Vec3::ZERO,
                    env,
                ))
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct BoneTrack {
        pub bone_name: String,
        pub keyframes: Vec<Keyframe>,
    }

    #[derive(Clone, Debug)]
    pub struct AnimationClip {
        pub name: String,
        pub length: f32,
        pub loop_mode: LoopMode,
        pub tracks: HashMap<String, BoneTrack>,
        pub effects: HashSet<String>,
        pub timeline_effects: BTreeMap<i64, Vec<String>>,
        pub sound_effects: BTreeMap<i64, Vec<String>>,
    }

    impl AnimationClip {
        #[inline]
        fn time_key(time: f32) -> i64 {
            (time * 10000.0).round() as i64
        }

        pub fn is_loop(&self) -> bool {
            self.loop_mode == LoopMode::Loop
        }

        pub fn hold_on_last_frame(&self) -> bool {
            self.loop_mode == LoopMode::HoldOnLastFrame
        }

        pub fn has_effect(&self, effect: &str) -> bool {
            self.effects.contains(effect)
        }

        pub fn is_effect_active(&self, effect: &str, time: f32) -> bool {
            if self.effects.contains(effect) {
                return true;
            }
            let max_key = Self::time_key(time);
            self.timeline_effects
                .range(..=max_key)
                .any(|(_, list)| list.iter().any(|e| e == effect))
        }

        pub fn active_effects_at(&self, time: f32) -> Vec<String> {
            let mut out: Vec<String> = self.effects.iter().cloned().collect();
            let max_key = Self::time_key(time);
            for (_, list) in self.timeline_effects.range(..=max_key) {
                for item in list {
                    if !out.contains(item) {
                        out.push(item.clone());
                    }
                }
            }
            out
        }

        pub fn sound_effects_between(&self, start_exclusive: f32, end_inclusive: f32) -> Vec<String> {
            if self.sound_effects.is_empty() || end_inclusive < start_exclusive {
                return Vec::new();
            }
            let lo = Self::time_key(start_exclusive.max(0.0));
            let hi = Self::time_key(end_inclusive.max(0.0));
            let mut out = Vec::new();
            for (&k, list) in self.sound_effects.range((std::ops::Bound::Excluded(lo), std::ops::Bound::Included(hi))) {
                let _ = k;
                out.extend(list.iter().cloned());
            }
            out
        }
    }

    #[derive(Clone, Debug, Default)]
    struct KeyframeBuilder {
        position: Option<Vec3>,
        position_v2: Option<Vec3>,
        rotation_euler: Option<Vec3>,
        rotation: Option<Quat>,
        scale: Option<Vec3>,
        interpolation: Option<String>,
        rotation_pre_euler_v2: Option<Vec3>,
        rotation_post_euler_v2: Option<Vec3>,
        position_expr: Option<VectorExpr>,
        rotation_expr: Option<VectorExpr>,
        scale_expr: Option<VectorExpr>,
        position_expr_v2: Option<VectorExpr>,
        rotation_pre_expr_v2: Option<VectorExpr>,
        rotation_post_expr_v2: Option<VectorExpr>,
    }

    struct ParsedVector {
        value: Vec3,
        expr: Option<VectorExpr>,
    }

    impl ParsedVector {
        fn mapped(&self, mx: i32, my: i32, mz: i32) -> Self {
            let axes = [mx, my, mz];
            let mut v = Vec3::ZERO;
            for (i, &ax) in axes.iter().enumerate() {
                let j = (ax.abs() - 1) as usize;
                v.set(i, self.value.get(j) * (ax as f32).signum());
            }
            let expr = self.expr.as_ref().map(|e| e.mapped(mx, my, mz));
            Self { value: v, expr }
        }
    }

    fn unwrap_kf_element<'a>(el: &'a JsonValue) -> Option<&'a JsonValue> {
        if el.is_null() {
            return None;
        }
        if el.as_obj().is_some() {
            if let Some(post) = el.get("post") {
                return Some(post);
            }
            if let Some(vec) = el.get("vector") {
                return Some(vec);
            }
            if let Some(pre) = el.get("pre") {
                return Some(pre);
            }
        }
        Some(el)
    }

    fn parse_vector(el: &JsonValue, fallback: f32) -> ParsedVector {
        let Some(inner) = unwrap_kf_element(el) else {
            return ParsedVector {
                value: Vec3::splat(fallback),
                expr: None,
            };
        };
        if let Some(s) = inner.as_f32() {
            return ParsedVector {
                value: Vec3::splat(s),
                expr: None,
            };
        }
        let Some(arr) = inner.as_array() else {
            return ParsedVector {
                value: Vec3::splat(fallback),
                expr: None,
            };
        };
        if arr.len() != 3 {
            return ParsedVector {
                value: Vec3::splat(fallback),
                expr: None,
            };
        }
        let mut val = Vec3::ZERO;
        let mut exprs: [Option<ExprProgram>; 3] = [None, None, None];
        for (i, item) in arr.iter().enumerate() {
            if let Some(f) = item.as_f32() {
                val.set(i, f);
            } else if let Some(s) = item.as_str() {
                if let Some(prog) = ExprProgram::compile(s) {
                    val.set(i, prog.eval(0.0, None) as f32);
                    exprs[i] = Some(prog);
                } else {
                    val.set(i, fallback);
                }
            } else {
                val.set(i, fallback);
            }
        }
        let ve = VectorExpr {
            x: exprs[0].take(),
            y: exprs[1].take(),
            z: exprs[2].take(),
        };
        ParsedVector {
            value: val,
            expr: if ve.is_present() { Some(ve) } else { None },
        }
    }

    fn read_interpolation(el: &JsonValue) -> Option<String> {
        let lerp_mode = el.get("lerp_mode").and_then(|v| v.as_str()).map(|s| s.trim().to_ascii_lowercase());
        let easing_raw = el.get("easing").and_then(|v| v.as_str()).map(|s| s.trim().to_ascii_lowercase());
        let mode = lerp_mode.clone().or_else(|| easing_raw.clone())?;
        if let Some(ref e) = easing_raw {
            if let Some(idx) = math::easing_named(e) {
                let base = lerp_mode.unwrap_or_else(|| "linear".to_string());
                return Some(format!("{base}|{}", math::EASING_NAMES[idx]));
            }
        }
        Some(mode)
    }

    fn parse_bone_track(bone_name: &str, data: &JsonValue) -> BoneTrack {
        let mut builders: BTreeMap<i64, (f32, KeyframeBuilder)> = BTreeMap::new();
        let lower_bone = bone_name.to_ascii_lowercase();
        let flip_grip_z = lower_bone.contains("itemgrip");
        let swap_scale_axes = lower_bone.contains("item");

        let mut ingest_channel = |channel: Option<&JsonValue>, apply: &dyn Fn(&mut KeyframeBuilder, &JsonValue)| {
            let Some(ch) = channel else { return };
            if ch.is_null() {
                return;
            }
            if ch.as_array().is_some() || ch.as_f32().is_some() {
                let entry = builders.entry(0).or_insert_with(|| (0.0, KeyframeBuilder::default()));
                apply(&mut entry.1, ch);
            } else if let Some(entries) = ch.as_obj() {
                for (t_str, val) in entries {
                    let t = t_str.trim().parse::<f32>().unwrap_or(0.0);
                    let key = (t * 10000.0).round() as i64;
                    let entry = builders.entry(key).or_insert_with(|| (t, KeyframeBuilder::default()));
                    apply(&mut entry.1, val);
                    if let Some(interp) = read_interpolation(val) {
                        entry.1.interpolation = Some(interp);
                    }
                }
            }
        };

        ingest_channel(data.get("rotation"), &|b, el| {
            let raw = parse_vector(el, 0.0);
            let mapped = raw.mapped(1, -3, 2);
            let e = mapped.value;
            b.rotation_euler = Some(e);
            b.rotation_expr = mapped.expr;
            b.rotation = Some(Quat::from_euler_zyx(e.z * DEG_TO_RAD, e.y * DEG_TO_RAD, e.x * DEG_TO_RAD));

            let pre_el = el.get("pre").filter(|v| !v.is_null());
            let post_el = el.get("post").filter(|v| !v.is_null());
            let pre_resolved = pre_el.or(post_el).map(|v| parse_vector(v, 0.0));
            let post_resolved = post_el.or(pre_el).map(|v| parse_vector(v, 0.0));
            let pre = pre_resolved.unwrap_or_else(|| parse_vector(el, 0.0));
            let post = post_resolved.unwrap_or_else(|| parse_vector(el, 0.0));
            b.rotation_pre_euler_v2 = Some(pre.value);
            b.rotation_pre_expr_v2 = pre.expr;
            b.rotation_post_euler_v2 = Some(post.value);
            b.rotation_post_expr_v2 = post.expr;
        });

        ingest_channel(data.get("position"), &|b, el| {
            let raw = parse_vector(el, 0.0);
            let mapped = if flip_grip_z {
                raw.mapped(-1, -3, 2)
            } else {
                raw.mapped(1, -3, -2)
            };
            let mapped_v2 = raw.mapped(1, -2, 3);
            b.position = Some(mapped.value);
            b.position_expr = mapped.expr;
            b.position_v2 = Some(mapped_v2.value);
            b.position_expr_v2 = mapped_v2.expr;
        });

        ingest_channel(data.get("scale"), &|b, el| {
            let raw = parse_vector(el, 1.0);
            let mapped = if swap_scale_axes {
                raw.mapped(1, 3, 2)
            } else {
                raw
            };
            b.scale = Some(mapped.value);
            b.scale_expr = mapped.expr;
        });

        let keyframes = builders
            .into_values()
            .map(|(ts, kb)| Keyframe {
                time_stamp: ts,
                position: kb.position,
                rotation_euler: kb.rotation_euler,
                rotation: kb.rotation,
                scale: kb.scale,
                interpolation: kb.interpolation.unwrap_or_else(|| "linear".to_string()),
                position_v2: kb.position_v2,
                rotation_pre_euler_v2: kb.rotation_pre_euler_v2,
                rotation_post_euler_v2: kb.rotation_post_euler_v2,
                position_expr: kb.position_expr,
                rotation_expr: kb.rotation_expr,
                scale_expr: kb.scale_expr,
                position_expr_v2: kb.position_expr_v2,
                rotation_pre_expr_v2: kb.rotation_pre_expr_v2,
                rotation_post_expr_v2: kb.rotation_post_expr_v2,
            })
            .collect();

        BoneTrack {
            bone_name: bone_name.to_string(),
            keyframes,
        }
    }

    fn collect_effect_strings(el: &JsonValue, out: &mut Vec<String>) {
        if let Some(s) = el.as_str() {
            for part in s.split(';') {
                let trimmed = part.trim();
                if !trimmed.is_empty() {
                    out.push(trimmed.to_ascii_lowercase());
                }
            }
        } else if let Some(arr) = el.as_array() {
            for item in arr {
                collect_effect_strings(item, out);
            }
        } else if let Some(obj) = el.as_obj() {
            for (_, v) in obj {
                collect_effect_strings(v, out);
            }
        }
    }

    fn build_clip(name: &str, anim_data: &JsonValue) -> AnimationClip {
        let length = anim_data
            .get("animation_length")
            .and_then(|v| v.as_f32())
            .unwrap_or(0.0);
        let loop_mode = match anim_data.get("loop") {
            Some(JsonValue::Bool(true)) => LoopMode::Loop,
            Some(JsonValue::String(s)) => {
                let low = s.trim().to_ascii_lowercase();
                if low == "hold_on_last_frame" {
                    LoopMode::HoldOnLastFrame
                } else if low == "loop" || low == "true" {
                    LoopMode::Loop
                } else {
                    LoopMode::Once
                }
            }
            _ => LoopMode::Once,
        };

        let mut tracks = HashMap::new();
        if let Some(bones) = anim_data.get("bones").and_then(|v| v.as_obj()) {
            for (bone_name, bone_val) in bones {
                if bone_val.as_obj().is_some() {
                    tracks.insert(bone_name.clone(), parse_bone_track(bone_name, bone_val));
                }
            }
        }

        let mut effects = HashSet::new();
        for key in ["effects", "effect", "events", "event"] {
            if let Some(el) = anim_data.get(key) {
                let mut list = Vec::new();
                collect_effect_strings(el, &mut list);
                effects.extend(list);
            }
        }

        let mut timeline_effects: BTreeMap<i64, Vec<String>> = BTreeMap::new();
        if let Some(tl) = anim_data.get("timeline").and_then(|v| v.as_obj()) {
            for (t_str, val) in tl {
                let t = t_str.trim().parse::<f32>().unwrap_or(0.0);
                let mut list = Vec::new();
                collect_effect_strings(val, &mut list);
                if !list.is_empty() {
                    timeline_effects
                        .entry(AnimationClip::time_key(t))
                        .or_default()
                        .extend(list);
                }
            }
        }

        let mut sound_effects: BTreeMap<i64, Vec<String>> = BTreeMap::new();
        if let Some(se) = anim_data.get("sound_effects").and_then(|v| v.as_obj()) {
            for (t_str, val) in se {
                let t = t_str.trim().parse::<f32>().unwrap_or(0.0);
                let effect_name = val
                    .get("effect")
                    .and_then(|v| v.as_str())
                    .or_else(|| val.as_str());
                if let Some(eff) = effect_name.map(str::trim).filter(|s| !s.is_empty()) {
                    sound_effects
                        .entry(AnimationClip::time_key(t))
                        .or_default()
                        .push(eff.to_string());
                }
            }
        }

        AnimationClip {
            name: name.to_string(),
            length,
            loop_mode,
            tracks,
            effects,
            timeline_effects,
            sound_effects,
        }
    }

    /// Parses a Bedrock `.animation.json` string into a map of clip name -> `AnimationClip`.
    pub fn parse_animation_json(src: &str) -> Result<HashMap<String, AnimationClip>, String> {
        let root = super::json::parse(src)?;
        let Some(anims) = root.get("animations").and_then(|v| v.as_obj()) else {
            return Ok(HashMap::new());
        };
        let mut clips = HashMap::with_capacity(anims.len());
        for (name, val) in anims {
            if val.as_obj().is_some() {
                clips.insert(name.clone(), build_clip(name, val));
            }
        }
        if let Some(aliases) = root.get("aliases").and_then(|v| v.as_obj()) {
            for (alias, target_val) in aliases {
                if clips.contains_key(alias) {
                    continue;
                }
                if let Some(target_name) = target_val.as_str() {
                    if let Some((_, target_obj)) = anims.iter().find(|(k, _)| k == target_name) {
                        clips.insert(alias.clone(), build_clip(alias, target_obj));
                    }
                }
            }
        }
        Ok(clips)
    }

    #[derive(Clone, Debug)]
    pub struct GeoBone {
        pub name: String,
        pub parent: Option<String>,
        pub base_pos: Vec3,
        pub base_rot_rad: Vec3,
        pub base_scale: Vec3,
        pub bedrock_local_pivot: Vec3,
    }

    #[derive(Clone, Debug, Default)]
    pub struct GeoRig {
        pub bones: HashMap<String, GeoBone>,
    }

    impl GeoRig {
        /// Parses `player.geo.json` matching `SimpleBedrockGeo.load`.
        pub fn parse_geo_json(src: &str) -> Result<Self, String> {
            let root = super::json::parse(src)?;
            let geos = root
                .get("minecraft:geometry")
                .and_then(|v| v.as_array())
                .ok_or("missing minecraft:geometry")?;
            let first = geos.first().ok_or("empty minecraft:geometry")?;
            let bones_arr = first
                .get("bones")
                .and_then(|v| v.as_array())
                .ok_or("missing bones")?;

            let mut raw_pivots: HashMap<String, Vec3> = HashMap::new();
            for b in bones_arr {
                if let Some(name) = b.get("name").and_then(|v| v.as_str()) {
                    let piv = Self::read_vec3(b.get("pivot"), Vec3::ZERO);
                    raw_pivots.insert(name.to_string(), piv);
                }
            }

            let mut bones = HashMap::new();
            for b in bones_arr {
                let Some(name) = b.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let parent = b.get("parent").and_then(|v| v.as_str()).map(str::to_owned);
                let piv = raw_pivots.get(name).copied().unwrap_or(Vec3::ZERO);
                let rot_deg = Self::read_vec3(b.get("rotation"), Vec3::ZERO);

                let local_piv = if let Some(p_piv) = parent.as_deref().and_then(|p| raw_pivots.get(p)) {
                    piv.sub(*p_piv)
                } else {
                    piv
                };

                let (px, py, pz) = if let Some(p_piv) = parent.as_deref().and_then(|p| raw_pivots.get(p)) {
                    (piv.x - p_piv.x, p_piv.y - piv.y, -(p_piv.z - piv.z))
                } else {
                    (piv.x, 28.0 - piv.y, -piv.z)
                };

                bones.insert(
                    name.to_string(),
                    GeoBone {
                        name: name.to_string(),
                        parent,
                        base_pos: Vec3::new(px, py, pz),
                        base_rot_rad: rot_deg.mul(DEG_TO_RAD),
                        base_scale: Vec3::ONE,
                        bedrock_local_pivot: local_piv,
                    },
                );
            }
            Ok(Self { bones })
        }

        fn read_vec3(val: Option<&JsonValue>, fallback: Vec3) -> Vec3 {
            let Some(arr) = val.and_then(|v| v.as_array()) else {
                return fallback;
            };
            if arr.len() != 3 {
                return fallback;
            }
            Vec3::new(
                arr[0].as_f32().unwrap_or(fallback.x),
                arr[1].as_f32().unwrap_or(fallback.y),
                arr[2].as_f32().unwrap_or(fallback.z),
            )
        }
    }
}

// ============================================================================
// 5. PoseHandler & Keyframe Interpolation / Blending
// ============================================================================

pub mod pose {
    use super::clip::{AnimationClip, BoneTrack, GeoBone, GeoRig, Keyframe};
    use super::math::{self, DEG_TO_RAD, Mat4, Quat, RAD_TO_DEG, Vec3};
    use super::molang::ExprEnv;
    use std::collections::HashMap;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Arm {
        Left,
        Right,
    }

    impl Arm {
        #[inline]
        pub fn opposite(self) -> Self {
            match self {
                Self::Left => Self::Right,
                Self::Right => Self::Left,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum BlendInEasing {
        Smooth,
        Back,
        StrongOutBack,
    }

    #[derive(Clone, Debug)]
    pub struct Sample {
        pub pos: Vec3,
        pub rot: Quat,
        pub scl: Vec3,
        pub rot_euler_v2: Option<Vec3>,
    }

    impl Default for Sample {
        fn default() -> Self {
            Self {
                pos: Vec3::ZERO,
                rot: Quat::IDENTITY,
                scl: Vec3::ONE,
                rot_euler_v2: None,
            }
        }
    }

    impl Sample {
        pub fn blend(&self, to: &Self, t: f32) -> Self {
            let t = t.clamp(0.0, 1.0);
            Self {
                pos: self.pos.lerp(to.pos, t),
                rot: self.rot.slerp(to.rot, t),
                scl: self.scl.lerp(to.scl, t),
                rot_euler_v2: match (self.rot_euler_v2, to.rot_euler_v2) {
                    (Some(a), Some(b)) => Some(a.lerp(b, t)),
                    (Some(a), None) => Some(a.lerp(Vec3::ZERO, t)),
                    (None, Some(b)) => Some(Vec3::ZERO.lerp(b, t)),
                    (None, None) => None,
                },
            }
        }

        pub fn to_local_matrix(&self, bone: &GeoBone) -> Mat4 {
            if let Some(rot_deg) = self.rot_euler_v2 {
                Mat4::from_translation(bone.base_pos.add(self.pos))
                    .rotate_z(bone.base_rot_rad.z + rot_deg.z * DEG_TO_RAD)
                    .rotate_y(bone.base_rot_rad.y + rot_deg.y * DEG_TO_RAD)
                    .rotate_x(bone.base_rot_rad.x + rot_deg.x * DEG_TO_RAD)
                    .scale(bone.base_scale.mul_vec(self.scl))
            } else {
                let base = Mat4::from_translation(bone.base_pos)
                    .rotate_z(bone.base_rot_rad.z)
                    .rotate_y(bone.base_rot_rad.y)
                    .rotate_x(bone.base_rot_rad.x)
                    .scale(bone.base_scale);
                let anim = Mat4::from_translation(self.pos)
                    .rotate_quat(self.rot)
                    .scale(self.scl);
                base.mul(anim)
            }
        }
    }

    const BLEND_OUT_SECONDS: f32 = 0.28;
    const BLEND_IN_SECONDS: f32 = 0.20;
    const BLEND_OUT_SLOW: f32 = 1.8;
    const BLEND_IN_SLOW: f32 = 1.0;

    #[derive(Clone, Debug)]
    pub struct PoseHandler {
        pub current_clip: Option<AnimationClip>,
        pub current_time: f32,
        pub prev_time: f32,
        pub expression_time: f32,
        pub prev_expression_time: f32,
        pub playback_id: u64,
        pub is_playing: bool,
        pub finished_naturally: bool,
        pub force_loop: bool,
        pub stop_after_current: bool,
        pub hold_on_last_frame: bool,
        pub paused: bool,
        pub frozen: bool,
        pub speed_multiplier: f32,
        pub timeline_speed_scale: f32,
        pub active_arm: Option<Arm>,
        pub blend_remaining: f32,
        pub prev_blend_remaining: f32,
        pub blend_out_duration: f32,
        pub blend_in_remaining: f32,
        pub prev_blend_in_remaining: f32,
        pub blend_in_duration: f32,
        pub blend_in_easing: BlendInEasing,
        pub blend_from: HashMap<String, Sample>,
        pub blend_in_from: HashMap<String, Sample>,
        pub blend_in_active: bool,
        pub has_looped: bool,
    }

    impl Default for PoseHandler {
        fn default() -> Self {
            Self {
                current_clip: None,
                current_time: 0.0,
                prev_time: 0.0,
                expression_time: 0.0,
                prev_expression_time: 0.0,
                playback_id: 0,
                is_playing: false,
                finished_naturally: false,
                force_loop: false,
                stop_after_current: false,
                hold_on_last_frame: false,
                paused: false,
                frozen: false,
                speed_multiplier: 1.0,
                timeline_speed_scale: 1.0,
                active_arm: None,
                blend_remaining: 0.0,
                prev_blend_remaining: 0.0,
                blend_out_duration: BLEND_OUT_SECONDS,
                blend_in_remaining: 0.0,
                prev_blend_in_remaining: 0.0,
                blend_in_duration: BLEND_IN_SECONDS,
                blend_in_easing: BlendInEasing::Smooth,
                blend_from: HashMap::new(),
                blend_in_from: HashMap::new(),
                blend_in_active: false,
                has_looped: false,
            }
        }
    }

    impl PoseHandler {
        pub fn play(&mut self, clip: AnimationClip, speed_multiplier: f32, skip_blend_in: bool, hold: bool) {
            self.play_at_time(clip, speed_multiplier, skip_blend_in, hold, 0.0);
        }

        pub fn play_at_time(
            &mut self,
            clip: AnimationClip,
            speed_multiplier: f32,
            skip_blend_in: bool,
            hold: bool,
            start_time: f32,
        ) {
            self.playback_id = self.playback_id.wrapping_add(1);
            let clamped = if clip.length > 0.0 {
                if clip.is_loop() {
                    start_time.rem_euclid(clip.length)
                } else {
                    start_time.clamp(0.0, clip.length)
                }
            } else {
                0.0
            };
            self.hold_on_last_frame = hold || clip.hold_on_last_frame();
            self.current_clip = Some(clip);
            self.current_time = clamped;
            self.prev_time = clamped;
            self.expression_time = clamped;
            self.prev_expression_time = clamped;
            self.speed_multiplier = speed_multiplier.max(0.01);
            self.is_playing = true;
            self.finished_naturally = false;
            self.stop_after_current = false;
            self.has_looped = false;
            self.blend_remaining = 0.0;
            self.prev_blend_remaining = 0.0;
            self.blend_from.clear();

            if skip_blend_in {
                self.blend_in_remaining = 0.0;
                self.prev_blend_in_remaining = 0.0;
                self.blend_in_active = false;
                self.blend_in_from.clear();
            } else {
                self.blend_in_remaining = self.blend_in_duration;
                self.prev_blend_in_remaining = self.blend_in_duration;
            }
        }

        pub fn play_with_blend_from_current(
            &mut self,
            clip: AnimationClip,
            speed_multiplier: f32,
            hold: bool,
            partial: f32,
            env: Option<&ExprEnv>,
        ) {
            let captured = self.capture_current_samples(partial, env);
            self.play_at_time(clip, speed_multiplier, false, hold, 0.0);
            if !captured.is_empty() {
                self.blend_in_from = captured;
                self.blend_in_active = true;
                self.blend_in_remaining = self.blend_in_duration;
                self.prev_blend_in_remaining = self.blend_in_duration;
            }
        }

        pub fn stop_with_blend_out(&mut self, partial: f32, env: Option<&ExprEnv>) {
            if !self.is_playing {
                return;
            }
            self.blend_from = self.capture_current_samples(partial, env);
            self.is_playing = false;
            self.hold_on_last_frame = false;
            self.force_loop = false;
            self.blend_remaining = self.blend_out_duration;
            self.prev_blend_remaining = self.blend_out_duration;
        }

        pub fn stop_immediate(&mut self) {
            self.is_playing = false;
            self.current_clip = None;
            self.blend_remaining = 0.0;
            self.prev_blend_remaining = 0.0;
            self.blend_in_remaining = 0.0;
            self.prev_blend_in_remaining = 0.0;
            self.blend_from.clear();
            self.blend_in_from.clear();
            self.blend_in_active = false;
            self.hold_on_last_frame = false;
            self.force_loop = false;
        }

        pub fn tick(&mut self, base_dt: f32, animation_speed: f32) {
            if self.blend_remaining > 0.0 {
                self.prev_blend_remaining = self.blend_remaining;
                self.blend_remaining = (self.blend_remaining - base_dt / BLEND_OUT_SLOW).max(0.0);
                if self.blend_remaining == 0.0 {
                    self.blend_from.clear();
                }
            }

            let Some(clip) = self.current_clip.as_ref() else {
                return;
            };
            if !self.is_playing {
                return;
            }

            let mut eff_speed = animation_speed;
            let mut eff_mul = self.speed_multiplier;
            if is_equip_clip_name(&clip.name) {
                eff_speed = 1.0;
                eff_mul = 1.0;
            } else if is_consume_or_fixed_clip_name(&clip.name) {
                eff_speed = 1.0;
            }
            if let Some(tl_speed) = resolve_timeline_speed(clip, self.current_time) {
                eff_speed = tl_speed * self.timeline_speed_scale;
                eff_mul = 1.0;
            }

            let delta = base_dt * eff_speed * eff_mul;

            if self.blend_in_remaining > 0.0 {
                self.prev_blend_in_remaining = self.blend_in_remaining;
                self.blend_in_remaining = (self.blend_in_remaining - delta / BLEND_IN_SLOW).max(0.0);
                if self.blend_in_remaining == 0.0 {
                    self.blend_in_active = false;
                    self.blend_in_from.clear();
                }
            }

            if self.frozen {
                self.prev_time = 0.0;
                self.current_time = 0.0;
                self.prev_expression_time = 0.0;
                self.expression_time = 0.0;
                return;
            }

            let step = if self.paused { 0.0 } else { delta };
            self.prev_time = self.current_time;
            self.current_time += step;
            self.prev_expression_time = self.expression_time;
            self.expression_time += step;

            let looping = (clip.is_loop() || self.force_loop) && !self.stop_after_current;
            if clip.length > 0.0 && self.current_time >= clip.length {
                if self.hold_on_last_frame {
                    self.current_time = clip.length;
                    self.prev_time = clip.length;
                } else if looping {
                    self.current_time %= clip.length;
                    self.prev_time = 0.0;
                    self.expression_time = self.current_time;
                    self.prev_expression_time = 0.0;
                    self.has_looped = true;
                } else {
                    let tail_samples = sample_all_bones(clip, clip.length, self.expression_time, None);
                    self.blend_from = tail_samples;
                    self.current_time = clip.length;
                    self.is_playing = false;
                    self.finished_naturally = true;
                    self.blend_remaining = self.blend_out_duration;
                    self.prev_blend_remaining = self.blend_out_duration;
                }
            } else if clip.length <= 0.0 && !looping && !self.hold_on_last_frame && self.current_time > 0.0 {
                self.is_playing = false;
                self.finished_naturally = true;
            }
        }

        pub fn sample_bone(&self, bone_name: &str, partial: f32, env: Option<&ExprEnv>) -> Option<Sample> {
            let p = partial.clamp(0.0, 1.0);
            if self.is_playing {
                let clip = self.current_clip.as_ref()?;
                let track = clip.tracks.get(bone_name)?;
                let t = math::lerp(self.prev_time, self.current_time, p);
                let et = math::lerp(self.prev_expression_time, self.expression_time, p);
                let mut cur = sample_track(track, t, et, clip, env);

                if self.blend_in_remaining > 0.0 {
                    let rem = math::lerp(self.prev_blend_in_remaining, self.blend_in_remaining, p);
                    let raw_t = 1.0 - (rem / self.blend_in_duration.max(1.0e-4)).clamp(0.0, 1.0);
                    let eased = self.apply_blend_in_easing(raw_t);
                    if self.blend_in_active {
                        let from = self.blend_in_from.get(bone_name).cloned().unwrap_or_default();
                        cur = from.blend(&cur, eased);
                    } else {
                        cur = Sample::default().blend(&cur, eased);
                    }
                }
                Some(cur)
            } else if self.blend_remaining > 0.0 {
                let from = self.blend_from.get(bone_name)?;
                let rem = math::lerp(self.prev_blend_remaining, self.blend_remaining, p);
                let progress = 1.0 - (rem / self.blend_out_duration.max(1.0e-4)).clamp(0.0, 1.0);
                let eased = math::smooth_step(progress);
                Some(from.blend(&Sample::default(), eased))
            } else {
                None
            }
        }

        pub fn capture_current_samples(&self, partial: f32, env: Option<&ExprEnv>) -> HashMap<String, Sample> {
            let mut out = HashMap::new();
            if let Some(clip) = self.current_clip.as_ref() {
                for bone in clip.tracks.keys() {
                    if let Some(s) = self.sample_bone(bone, partial, env) {
                        out.insert(bone.clone(), s);
                    }
                }
            }
            out
        }

        pub fn current_blend_weight(&self, partial: f32) -> f32 {
            let p = partial.clamp(0.0, 1.0);
            if self.is_playing {
                if self.blend_in_remaining <= 0.0 {
                    1.0
                } else {
                    let rem = math::lerp(self.prev_blend_in_remaining, self.blend_in_remaining, p);
                    let raw = 1.0 - (rem / self.blend_in_duration.max(1.0e-4)).clamp(0.0, 1.0);
                    self.apply_blend_in_easing(raw)
                }
            } else if self.blend_remaining > 0.0 {
                let rem = math::lerp(self.prev_blend_remaining, self.blend_remaining, p);
                let progress = 1.0 - (rem / self.blend_out_duration.max(1.0e-4)).clamp(0.0, 1.0);
                1.0 - math::smooth_step(progress)
            } else {
                0.0
            }
        }

        fn apply_blend_in_easing(&self, t: f32) -> f32 {
            match self.blend_in_easing {
                BlendInEasing::Smooth => math::smooth_step(t),
                BlendInEasing::Back => math::ease_out_back(t),
                BlendInEasing::StrongOutBack => math::ease_out_back_strong(t),
            }
        }

        pub fn apply_to_rig(
            &self,
            rig: &GeoRig,
            partial: f32,
            env: Option<&ExprEnv>,
        ) -> HashMap<String, (Sample, Mat4)> {
            let mut out = HashMap::new();
            for (name, bone) in &rig.bones {
                if let Some(sample) = self.sample_bone(name, partial, env) {
                    let mat = sample.to_local_matrix(bone);
                    out.insert(name.clone(), (sample, mat));
                }
            }
            out
        }
    }

    fn is_equip_clip_name(name: &str) -> bool {
        name.starts_with("hand_in") || name.starts_with("hand_out")
    }

    fn is_consume_or_fixed_clip_name(name: &str) -> bool {
        name.starts_with("eat_") || name.starts_with("drink_") || name.starts_with("use_eat") || name.starts_with("use_drink")
    }

    fn resolve_timeline_speed(clip: &AnimationClip, time: f32) -> Option<f32> {
        let mut found = None;
        for eff in clip.active_effects_at(time) {
            if let Some(rest) = eff.strip_prefix("anim_speed_") {
                let clean: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-' || *c == '+')
                    .map(|c| if c == ',' { '.' } else { c })
                    .collect();
                if let Ok(v) = clean.parse::<f32>() {
                    found = Some(v.clamp(0.5, 5.5));
                }
            }
        }
        found
    }

    fn sample_all_bones(clip: &AnimationClip, time: f32, eval_time: f32, env: Option<&ExprEnv>) -> HashMap<String, Sample> {
        let mut out = HashMap::new();
        for (name, track) in &clip.tracks {
            out.insert(name.clone(), sample_track(track, time, eval_time, clip, env));
        }
        out
    }

    fn find_prev<'a>(kfs: &'a [Keyframe], time: f32, pred: fn(&Keyframe) -> bool) -> Option<&'a Keyframe> {
        let mut best: Option<&Keyframe> = None;
        for kf in kfs {
            if kf.time_stamp <= time + 1.0e-5 && pred(kf) {
                best = Some(kf);
            }
        }
        best
    }

    fn find_next<'a>(kfs: &'a [Keyframe], time: f32, pred: fn(&Keyframe) -> bool) -> Option<&'a Keyframe> {
        kfs.iter().find(|kf| kf.time_stamp >= time - 1.0e-5 && pred(kf))
    }

    fn normalize_interp(s: &str) -> String {
        let low = s.trim().to_ascii_lowercase();
        if let Some(idx) = low.find('|') {
            low[..idx].to_string()
        } else {
            low
        }
    }

    fn interp_curve(prev: &Keyframe, next: &Keyframe) -> Option<usize> {
        if std::ptr::eq(prev, next) {
            return None;
        }
        let idx = next.interpolation.find('|')?;
        let name = &next.interpolation[idx + 1..];
        math::easing_named(name)
    }

    fn uses_catmull_rom(prev: &Keyframe, next: &Keyframe) -> bool {
        normalize_interp(&prev.interpolation) == "catmullrom"
            || normalize_interp(&next.interpolation) == "catmullrom"
    }

    pub fn sample_track(
        track: &BoneTrack,
        time: f32,
        eval_time: f32,
        clip: &AnimationClip,
        env: Option<&ExprEnv>,
    ) -> Sample {
        let kfs = &track.keyframes;
        let use_v2 = clip.is_effect_active("use_keyframes_v2", time);

        let prev_p = find_prev(kfs, time, Keyframe::has_position);
        let next_p = find_next(kfs, time, Keyframe::has_position);
        let before_p = prev_p.and_then(|p| find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_position));
        let after_p = next_p.and_then(|n| find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_position));
        let pos = sample_vec_channel(prev_p, next_p, before_p, after_p, time, Vec3::ZERO, |kf| {
            if use_v2 {
                kf.sampled_position_v2(eval_time, env)
            } else {
                kf.sampled_position(eval_time, env)
            }
        });

        let prev_r = find_prev(kfs, time, Keyframe::has_rotation);
        let next_r = find_next(kfs, time, Keyframe::has_rotation);
        let (rot, rot_euler_v2) = if use_v2 {
            let euler = sample_rot_euler_v2_eased(kfs, prev_r, next_r, time, eval_time, env);
            let q = euler
                .map(|e| Quat::from_euler_xyz(e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD))
                .unwrap_or(Quat::IDENTITY);
            (q, Some(euler.unwrap_or(Vec3::ZERO)))
        } else {
            let q = sample_rot_v1_eased(kfs, prev_r, next_r, time, eval_time, clip, env);
            (q, None)
        };

        let prev_s = find_prev(kfs, time, Keyframe::has_scale);
        let next_s = find_next(kfs, time, Keyframe::has_scale);
        let before_s = prev_s.and_then(|p| find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_scale));
        let after_s = next_s.and_then(|n| find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_scale));
        let scl = sample_vec_channel(prev_s, next_s, before_s, after_s, time, Vec3::ONE, |kf| {
            kf.sampled_scale(eval_time, env)
        });

        Sample {
            pos,
            rot,
            scl,
            rot_euler_v2,
        }
    }

    fn sample_vec_channel(
        prev: Option<&Keyframe>,
        next: Option<&Keyframe>,
        before_prev: Option<&Keyframe>,
        after_next: Option<&Keyframe>,
        time: f32,
        fallback: Vec3,
        getter: impl Fn(&Keyframe) -> Vec3,
    ) -> Vec3 {
        match (prev, next) {
            (None, None) => fallback,
            (None, Some(n)) => getter(n),
            (Some(p), None) => getter(p),
            (Some(p), Some(n)) => {
                let v0 = getter(p);
                let v1 = getter(n);
                if v0.approx_eq(v1, 1.0e-4) {
                    return v0;
                }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                if uses_catmull_rom(p, n) {
                    let vp = getter(before_prev.unwrap_or(p));
                    let vn = getter(after_next.unwrap_or(n));
                    return Vec3::new(
                        math::spline_curve(vp.x, v0.x, v1.x, vn.x, alpha),
                        math::spline_curve(vp.y, v0.y, v1.y, vn.y, alpha),
                        math::spline_curve(vp.z, v0.z, v1.z, vn.z, alpha),
                    );
                }
                v0.lerp(v1, alpha)
            }
        }
    }

    fn quat_from_euler_v1(euler_deg: Vec3, clip: &AnimationClip, time: f32) -> Quat {
        let rx = euler_deg.x * DEG_TO_RAD;
        let ry = euler_deg.y * DEG_TO_RAD;
        let rz = euler_deg.z * DEG_TO_RAD;
        let force_xyz = clip.is_effect_active("rotation_xyz", time) || clip.is_effect_active("rot_xyz", time);
        let force_zyx = clip.is_effect_active("rotation_zyx", time) || clip.is_effect_active("rot_zyx", time);
        let mut use_xyz = clip.name.contains("mace") || clip.name.contains("trident") || clip.name.contains("crossbow");
        if force_zyx {
            use_xyz = false;
        } else if force_xyz {
            use_xyz = true;
        }
        if use_xyz {
            Quat::from_euler_xyz(rx, ry, rz)
        } else {
            Quat::from_euler_zyx(rz, ry, rx)
        }
    }

    fn sample_rot_v1_euler(
        kfs: &[Keyframe],
        prev: Option<&Keyframe>,
        next: Option<&Keyframe>,
        time: f32,
        eval_time: f32,
        env: Option<&ExprEnv>,
    ) -> Option<Vec3> {
        match (prev, next) {
            (None, None) => None,
            (None, Some(n)) => Some(n.sampled_rotation_euler(eval_time, env)),
            (Some(p), None) => Some(p.sampled_rotation_euler(eval_time, env)),
            (Some(p), Some(n)) => {
                let e0 = p.sampled_rotation_euler(eval_time, env);
                let e1 = n.sampled_rotation_euler(eval_time, env);
                if e0.approx_eq(e1, 1.0e-4) {
                    return Some(e0);
                }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                if uses_catmull_rom(p, n) {
                    let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                    let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                    let ep = bp.sampled_rotation_euler(eval_time, env);
                    let en = an.sampled_rotation_euler(eval_time, env);
                    return Some(Vec3::new(
                        math::spline_curve(ep.x, e0.x, e1.x, en.x, alpha),
                        math::spline_curve(ep.y, e0.y, e1.y, en.y, alpha),
                        math::spline_curve(ep.z, e0.z, e1.z, en.z, alpha),
                    ));
                }
                Some(Vec3::new(
                    math::lerp_angle_degrees(e0.x, e1.x, alpha),
                    math::lerp_angle_degrees(e0.y, e1.y, alpha),
                    math::lerp_angle_degrees(e0.z, e1.z, alpha),
                ))
            }
        }
    }

    fn sample_rot_v1_eased(
        kfs: &[Keyframe],
        prev: Option<&Keyframe>,
        next: Option<&Keyframe>,
        time: f32,
        eval_time: f32,
        clip: &AnimationClip,
        env: Option<&ExprEnv>,
    ) -> Quat {
        if let (Some(p), Some(n)) = (prev, next) {
            if let Some(curve) = interp_curve(p, n) {
                let span = n.time_stamp - p.time_stamp;
                let prog = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let eased = math::key_ease(curve, prog as f64);
                if !(0.0..=1.0).contains(&eased) {
                    let mut pts = [Vec3::ZERO; 4];
                    let mut ok = true;
                    for i in 0..4 {
                        let pt = p.time_stamp + math::EASING_POINTS[i] * span;
                        if let Some(v) = sample_rot_v1_euler(kfs, prev, next, pt, eval_time, env) {
                            pts[i] = v;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok && !pts.iter().all(|v| v.approx_eq(pts[0], 1.0e-5)) {
                        if let Some(carried) = math::carry_on_lagrange(&pts, p.time_stamp, n.time_stamp, eased) {
                            return quat_from_euler_v1(carried, clip, time);
                        }
                    }
                } else {
                    let mapped_t = p.time_stamp + (eased as f32) * span;
                    return sample_rot_v1_euler(kfs, prev, next, mapped_t, eval_time, env)
                        .map(|e| quat_from_euler_v1(e, clip, mapped_t))
                        .unwrap_or(Quat::IDENTITY);
                }
            }
        }
        sample_rot_v1_euler(kfs, prev, next, time, eval_time, env)
            .map(|e| quat_from_euler_v1(e, clip, time))
            .unwrap_or(Quat::IDENTITY)
    }

    fn quat_from_euler_v2(e: Vec3) -> Quat {
        Quat::from_euler_xyz(e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD)
    }

    fn sample_rot_euler_v2_base(
        kfs: &[Keyframe],
        prev: Option<&Keyframe>,
        next: Option<&Keyframe>,
        time: f32,
        eval_time: f32,
        env: Option<&ExprEnv>,
    ) -> Option<Vec3> {
        match (prev, next) {
            (None, None) => None,
            (None, Some(n)) => n.sampled_rotation_pre_v2(eval_time, env),
            (Some(p), None) => p.sampled_rotation_post_v2(eval_time, env),
            (Some(p), Some(n)) => {
                if std::ptr::eq(p, n) || (p.time_stamp - n.time_stamp).abs() <= 1.0e-4 {
                    return p.sampled_rotation_pre_v2(eval_time, env);
                }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let s0 = normalize_interp(&p.interpolation);
                let s1 = normalize_interp(&n.interpolation);
                let e0 = p.sampled_rotation_post_v2(eval_time, env);
                let e1 = n.sampled_rotation_pre_v2(eval_time, env);
                match (e0, e1) {
                    (None, None) => None,
                    (None, Some(v1)) => Some(v1),
                    (Some(v0), None) => Some(v0),
                    (Some(v0), Some(v1)) => {
                        if v0.approx_eq(v1, 1.0e-4) {
                            return Some(v0);
                        }
                        if s0 == "spherical_squad" || s1 == "spherical_squad" {
                            let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                            let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                            let q0 = quat_from_euler_v2(bp.sampled_rotation_post_v2(eval_time, env).unwrap_or(Vec3::ZERO));
                            let q1 = quat_from_euler_v2(v0);
                            let q2 = quat_from_euler_v2(v1);
                            let q3 = quat_from_euler_v2(an.sampled_rotation_pre_v2(eval_time, env).unwrap_or(Vec3::ZERO));
                            return Some(Quat::squad(q0, q1, q2, q3, alpha).to_euler_xyz().mul(RAD_TO_DEG));
                        }
                        if s0 == "spherical_linear" || s1 == "spherical_linear" {
                            let q0 = quat_from_euler_v2(v0);
                            let q1 = quat_from_euler_v2(v1);
                            return Some(q0.slerp(q1, alpha).to_euler_xyz().mul(RAD_TO_DEG));
                        }
                        if s0 == "catmullrom" || s1 == "catmullrom" {
                            let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                            let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                            let ep = bp.sampled_rotation_post_v2(eval_time, env).unwrap_or(Vec3::ZERO);
                            let en = an.sampled_rotation_pre_v2(eval_time, env).unwrap_or(Vec3::ZERO);
                            return Some(Vec3::new(
                                math::spline_curve(ep.x, v0.x, v1.x, en.x, alpha),
                                math::spline_curve(ep.y, v0.y, v1.y, en.y, alpha),
                                math::spline_curve(ep.z, v0.z, v1.z, en.z, alpha),
                            ));
                        }
                        Some(v0.lerp(v1, alpha))
                    }
                }
            }
        }
    }

    fn sample_rot_euler_v2_eased(
        kfs: &[Keyframe],
        prev: Option<&Keyframe>,
        next: Option<&Keyframe>,
        time: f32,
        eval_time: f32,
        env: Option<&ExprEnv>,
    ) -> Option<Vec3> {
        if let (Some(p), Some(n)) = (prev, next) {
            if let Some(curve) = interp_curve(p, n) {
                let span = n.time_stamp - p.time_stamp;
                let prog = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let eased = math::key_ease(curve, prog as f64);
                if !(0.0..=1.0).contains(&eased) {
                    let mut pts = [Vec3::ZERO; 4];
                    let mut ok = true;
                    for i in 0..4 {
                        let pt = p.time_stamp + math::EASING_POINTS[i] * span;
                        if let Some(v) = sample_rot_euler_v2_base(kfs, prev, next, pt, eval_time, env) {
                            pts[i] = v;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok && !pts.iter().all(|v| v.approx_eq(pts[0], 1.0e-5)) {
                        let s0 = normalize_interp(&p.interpolation);
                        let s1 = normalize_interp(&n.interpolation);
                        let spherical = matches!(
                            s0.as_str(),
                            "spherical_squad" | "spherical_linear"
                        ) || matches!(s1.as_str(), "spherical_squad" | "spherical_linear");
                        let carried = if spherical {
                            Some(math::carry_on_spherical(pts[0], pts[3], eased))
                        } else {
                            math::carry_on_lagrange(&pts, p.time_stamp, n.time_stamp, eased)
                        };
                        if let Some(v) = carried {
                            return Some(v);
                        }
                    }
                } else {
                    let mapped_t = p.time_stamp + (eased as f32) * span;
                    return sample_rot_euler_v2_base(kfs, prev, next, mapped_t, eval_time, env);
                }
            }
        }
        sample_rot_euler_v2_base(kfs, prev, next, time, eval_time, env)
    }
}

// ============================================================================
// 6. Camera Animation State (`CameraAnimationState`)
// ============================================================================

pub mod camera {
    use super::clip::GeoBone;
    use super::math::{DEG_TO_RAD, Mat4, Quat, Vec3};

    pub const CAMERA_POS_SCALE: f32 = 0.0625;
    pub const CAMERA_ROT_SCALE: f32 = 1.0;
    const EPSILON: f32 = 1.0e-4;

    #[derive(Clone, Copy, Debug, Default)]
    pub struct CameraAnimState {
        pub offset: Vec3,
        pub rotation: Quat,
        pub active: bool,
    }

    impl CameraAnimState {
        pub fn clear(&mut self) {
            self.offset = Vec3::ZERO;
            self.rotation = Quat::IDENTITY;
            self.active = false;
        }

        /// Mirrors `CameraAnimationState.original$update` from `CameraAnimationState.java`.
        pub fn update_from_bone(&mut self, enabled: bool, camera_bone: Option<&GeoBone>, animated_local: Option<Mat4>) {
            if !enabled {
                self.clear();
                return;
            }
            let (Some(bone), Some(explicit)) = (camera_bone, animated_local) else {
                self.clear();
                return;
            };
            let base = Mat4::from_translation(bone.base_pos)
                .rotate_z(bone.base_rot_rad.z)
                .rotate_y(bone.base_rot_rad.y)
                .rotate_x(bone.base_rot_rad.x)
                .scale(bone.base_scale);
            let delta = base.invert().mul(explicit);
            let mut offset = delta.translation().mul(CAMERA_POS_SCALE);
            offset.x = -offset.x;

            let q = delta.unnormalized_rotation().normalize();
            let mut euler = q.to_euler_zyx();
            euler.x = -euler.x;
            let y_tmp = euler.y;
            euler.y = -euler.z;
            euler.z = -y_tmp;
            euler = euler.mul(CAMERA_ROT_SCALE);

            self.rotation = Quat::from_euler_zyx(euler.z, euler.y, euler.x);
            self.offset = offset;
            self.active = offset.length_sq() > EPSILON || (self.rotation.w - 1.0).abs() > EPSILON
                || self.rotation.x.abs() > EPSILON
                || self.rotation.y.abs() > EPSILON
                || self.rotation.z.abs() > EPSILON;
        }

        pub fn apply_to_camera(
            &self,
            position: &mut [f64; 3],
            yaw_deg: &mut f32,
            pitch_deg: &mut f32,
        ) {
            if !self.active {
                return;
            }
            let base_q = Quat::from_euler_zyx(
                0.0,
                (-*yaw_deg) * DEG_TO_RAD,
                (*pitch_deg) * DEG_TO_RAD,
            );
            if self.offset.length_sq() > 0.0 {
                let world_off = base_q.rotate_vec(self.offset);
                position[0] += world_off.x as f64;
                position[1] += world_off.y as f64;
                position[2] += world_off.z as f64;
            }
            let combined = base_q.mul(self.rotation).normalize();
            let euler = combined.to_euler_zyx();
            *pitch_deg = euler.x.to_degrees();
            *yaw_deg = -euler.y.to_degrees();
        }
    }
}

// ============================================================================
// 7. Config & Tool/Arm Tuning Profiles
// ============================================================================

pub mod config {
    use super::json::JsonValue;
    use super::math::Vec3;
    use super::pose::Arm;
    use std::collections::HashMap;

    #[derive(Clone, Debug)]
    pub struct PunchyConfig {
        pub enable_mod: bool,
        pub animation_speed: f32,
        pub enable_camera_animations: bool,
        pub enable_custom_walk: bool,
        pub enable_sprint_arm_swing: bool,
        pub sprint_arm_swing_intensity: f32,
        pub sprint_arm_swing_speed: f32,
        pub enable_swim_animation: bool,
        pub enable_elytra_flight_animation: bool,
        pub enable_crawl_animation: bool,
        pub enable_climb_animation: bool,
        pub enable_fall_arm_animation: bool,
        pub show_empty_offhand: bool,
        pub empty_hand_vanilla: bool,
        pub disable_arm_physics: bool,
        pub disable_new_keyframe_moves: bool,
        pub item_blacklist: Vec<String>,
    }

    impl Default for PunchyConfig {
        fn default() -> Self {
            Self {
                enable_mod: true,
                animation_speed: 5.5,
                enable_camera_animations: true,
                enable_custom_walk: true,
                enable_sprint_arm_swing: true,
                sprint_arm_swing_intensity: 1.0,
                sprint_arm_swing_speed: 0.0,
                enable_swim_animation: true,
                enable_elytra_flight_animation: true,
                enable_crawl_animation: true,
                enable_climb_animation: true,
                enable_fall_arm_animation: true,
                show_empty_offhand: false,
                empty_hand_vanilla: false,
                disable_arm_physics: false,
                disable_new_keyframe_moves: true,
                item_blacklist: Vec::new(),
            }
        }
    }

    impl PunchyConfig {
        pub fn is_item_blacklisted(&self, stack_id: &str) -> bool {
            if stack_id.is_empty() {
                return false;
            }
            let low = stack_id.trim().to_ascii_lowercase();
            let ns = low.split(':').next().unwrap_or("");
            self.item_blacklist.iter().any(|entry| {
                let e = entry.trim().trim_end_matches(':').to_ascii_lowercase();
                if e.is_empty() {
                    false
                } else if e.contains(':') {
                    glob_match(&e, &low)
                } else {
                    glob_match(&e, ns)
                }
            })
        }

        pub fn settings_buttons(&self) -> Vec<String> {
            vec![
                format!("Mod Enabled: {}", on_off(self.enable_mod)),
                format!("Animation Speed: {:.1}x", self.animation_speed),
                format!("Camera Animations: {}", on_off(self.enable_camera_animations)),
                format!("Custom Walk Bob: {}", on_off(self.enable_custom_walk)),
                format!("Sprint Arm Swing: {}", on_off(self.enable_sprint_arm_swing)),
                format!("Swim Animations: {}", on_off(self.enable_swim_animation)),
                format!("Elytra Flight Pose: {}", on_off(self.enable_elytra_flight_animation)),
                format!("Show Empty Offhand: {}", on_off(self.show_empty_offhand)),
                format!("Arm Physics: {}", on_off(!self.disable_arm_physics)),
            ]
        }

        pub fn click_setting(&mut self, button: usize) -> Option<(&'static str, String)> {
            match button {
                0 => {
                    self.enable_mod = !self.enable_mod;
                    Some(("enable_mod", self.enable_mod.to_string()))
                }
                1 => {
                    self.animation_speed = if self.animation_speed >= 7.0 {
                        1.0
                    } else {
                        ((self.animation_speed + 0.5) * 10.0).round() / 10.0
                    };
                    Some(("animation_speed", format!("{:.1}", self.animation_speed)))
                }
                2 => {
                    self.enable_camera_animations = !self.enable_camera_animations;
                    Some(("enable_camera_animations", self.enable_camera_animations.to_string()))
                }
                3 => {
                    self.enable_custom_walk = !self.enable_custom_walk;
                    Some(("enable_custom_walk", self.enable_custom_walk.to_string()))
                }
                4 => {
                    self.enable_sprint_arm_swing = !self.enable_sprint_arm_swing;
                    Some(("enable_sprint_arm_swing", self.enable_sprint_arm_swing.to_string()))
                }
                5 => {
                    self.enable_swim_animation = !self.enable_swim_animation;
                    Some(("enable_swim_animation", self.enable_swim_animation.to_string()))
                }
                6 => {
                    self.enable_elytra_flight_animation = !self.enable_elytra_flight_animation;
                    Some(("enable_elytra_flight_animation", self.enable_elytra_flight_animation.to_string()))
                }
                7 => {
                    self.show_empty_offhand = !self.show_empty_offhand;
                    Some(("show_empty_offhand", self.show_empty_offhand.to_string()))
                }
                8 => {
                    self.disable_arm_physics = !self.disable_arm_physics;
                    Some(("disable_arm_physics", self.disable_arm_physics.to_string()))
                }
                _ => None,
            }
        }
    }

    fn on_off(v: bool) -> &'static str {
        if v { "ON" } else { "OFF" }
    }

    fn glob_match(pattern: &str, value: &str) -> bool {
        let p = pattern.as_bytes();
        let v = value.as_bytes();
        let (mut pi, mut vi) = (0, 0);
        let (mut star, mut match_vi) = (None, 0);
        while vi < v.len() {
            if pi < p.len() && (p[pi] == b'?' || p[pi] == v[vi]) {
                pi += 1;
                vi += 1;
            } else if pi < p.len() && p[pi] == b'*' {
                star = Some(pi);
                match_vi = vi;
                pi += 1;
            } else if let Some(s) = star {
                pi = s + 1;
                match_vi += 1;
                vi = match_vi;
            } else {
                return false;
            }
        }
        while pi < p.len() && p[pi] == b'*' {
            pi += 1;
        }
        pi == p.len()
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct TransformProfile {
        pub scale: f32,
        pub off_x: f32,
        pub off_y: f32,
        pub off_z: f32,
        pub rot_x: f32,
        pub rot_y: f32,
        pub rot_z: f32,
        pub pivot_x: f32,
        pub pivot_y: f32,
        pub pivot_z: f32,
    }

    impl TransformProfile {
        pub fn offset_vec(self) -> Vec3 {
            Vec3::new(self.off_x, self.off_y, self.off_z)
        }

        pub fn rot_deg_vec(self) -> Vec3 {
            Vec3::new(self.rot_x, self.rot_y, self.rot_z)
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct CustomAnimRule {
        pub anim_type: String,
        pub single_name: Option<String>,
        pub start_name: Option<String>,
        pub loop_name: Option<String>,
        pub end_name: Option<String>,
        pub critical_name: Option<String>,
        pub variations: Vec<String>,
    }

    #[derive(Clone, Debug, Default)]
    pub struct TuningEntry {
        pub right_arm: Option<TransformProfile>,
        pub left_arm: Option<TransformProfile>,
        pub right_item: Option<TransformProfile>,
        pub left_item: Option<TransformProfile>,
        pub custom_animations: Vec<CustomAnimRule>,
    }

    #[derive(Clone, Debug, Default)]
    pub struct TuningDatabase {
        pub entries: HashMap<String, TuningEntry>,
        pub custom_groups: HashMap<String, Vec<String>>,
    }

    impl TuningDatabase {
        pub fn parse_json(src: &str) -> Result<Self, String> {
            let root = super::json::parse(src)?;
            let mut db = Self::default();
            let Some(obj) = root.as_obj() else {
                return Ok(db);
            };
            for (key, val) in obj {
                if key == "customGroups" {
                    if let Some(arr) = val.as_array() {
                        for grp in arr {
                            if let (Some(name), Some(items)) = (
                                grp.get("name").and_then(|v| v.as_str()),
                                grp.get("items").and_then(|v| v.as_array()),
                            ) {
                                let list = items
                                    .iter()
                                    .filter_map(|i| i.as_str().map(|s| s.to_ascii_lowercase()))
                                    .collect();
                                db.custom_groups.insert(name.to_ascii_lowercase(), list);
                            }
                        }
                    }
                    continue;
                }
                if val.as_obj().is_none() {
                    continue;
                }
                let mut entry = TuningEntry::default();
                if let Some(arms) = val.get("armTransforms") {
                    entry.right_arm = arms.get("right").map(parse_profile);
                    entry.left_arm = arms.get("left").map(parse_profile);
                }
                if let Some(items) = val.get("transforms") {
                    entry.right_item = items.get("right").map(parse_profile);
                    entry.left_item = items.get("left").map(parse_profile);
                }
                if let Some(cas) = val.get("customAnimation").and_then(|v| v.as_array()) {
                    for ca in cas {
                        let anim_type = ca
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if anim_type.is_empty() {
                            continue;
                        }
                        let mut vars = Vec::new();
                        for idx in 1..=8 {
                            let k = format!("var_{idx}");
                            if let Some(v) = ca.get(&k).and_then(|x| x.as_str()) {
                                vars.push(v.to_string());
                            }
                        }
                        entry.custom_animations.push(CustomAnimRule {
                            anim_type,
                            single_name: ca.get("name").and_then(|x| x.as_str()).map(str::to_owned),
                            start_name: ca.get("start").and_then(|x| x.as_str()).map(str::to_owned),
                            loop_name: ca.get("looping").and_then(|x| x.as_str()).map(str::to_owned),
                            end_name: ca.get("end").and_then(|x| x.as_str()).map(str::to_owned),
                            critical_name: ca.get("critical").and_then(|x| x.as_str()).map(str::to_owned),
                            variations: vars,
                        });
                    }
                }
                db.entries.insert(key.to_ascii_lowercase(), entry);
            }
            Ok(db)
        }

        pub fn resolve_arm_profile(&self, item_id: &str, arm: Arm) -> Option<TransformProfile> {
            let key = classify_item_tuning_key(item_id, &self.custom_groups);
            let entry = self.entries.get(key).or_else(|| self.entries.get("emptyhand"))?;
            match arm {
                Arm::Right => entry.right_arm,
                Arm::Left => entry.left_arm,
            }
        }

        pub fn resolve_custom_rule(&self, item_id: &str, anim_type: &str) -> Option<&CustomAnimRule> {
            let key = classify_item_tuning_key(item_id, &self.custom_groups);
            let want = anim_type.to_ascii_lowercase();
            let entry = self.entries.get(key)?;
            entry.custom_animations.iter().find(|r| r.anim_type == want)
        }
    }

    fn parse_profile(v: &JsonValue) -> TransformProfile {
        let f = |k: &str, def: f32| v.get(k).and_then(|x| x.as_f32()).unwrap_or(def);
        TransformProfile {
            scale: f("scale", 1.0),
            off_x: f("offX", 0.0),
            off_y: f("offY", 0.0),
            off_z: f("offZ", 0.0),
            rot_x: f("rotX", 0.0),
            rot_y: f("rotY", 0.0),
            rot_z: f("rotZ", 0.0),
            pivot_x: f("pivotX", 0.0),
            pivot_y: f("pivotY", 0.0),
            pivot_z: f("pivotZ", 0.0),
        }
    }

    pub fn classify_item_tuning_key<'a>(item_id: &str, groups: &'a HashMap<String, Vec<String>>) -> &'a str {
        let low = item_id.trim().to_ascii_lowercase();
        if low.is_empty() || low == "minecraft:air" {
            return "emptyhand";
        }
        for (grp_name, items) in groups {
            if items.iter().any(|it| it == &low) {
                return grp_name.as_str();
            }
        }
        if low.ends_with("_sword") {
            "sword"
        } else if low.ends_with("_pickaxe") {
            "pickaxe"
        } else if low.ends_with("_axe") {
            "axe"
        } else if low.ends_with("_shovel") {
            "shovel"
        } else if low.ends_with("_hoe") {
            "hoe"
        } else if low.ends_with("_spear") || low.contains("spear") {
            "spear"
        } else if low.contains("bow") && !low.contains("crossbow") {
            "bow"
        } else if low.contains("crossbow") {
            "crossbow"
        } else if low.contains("trident") {
            "trident"
        } else if low.contains("shield") {
            "shield"
        } else if low.contains("mace") {
            "mace"
        } else if low.contains("fishing_rod") {
            "fishing_rod"
        } else {
            "emptyhand"
        }
    }
}

// ============================================================================
// 8. State Machines, Action Coordinator & Procedural Movement
// ============================================================================

pub mod state {
    use super::clip::AnimationClip;
    use super::config::{PunchyConfig, TuningDatabase};
    use super::math::{self, DEG_TO_RAD, Mat4, Vec3};
    use super::pose::{Arm, PoseHandler};
    use std::collections::HashMap;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum UseItemKind {
        #[default]
        None,
        Food,
        Drink,
        Bow,
        Crossbow,
        Shield,
        Trident,
        Spear,
        Spyglass,
        Horn,
        Other,
    }

    #[derive(Clone, Debug, Default)]
    pub struct PlayerSnapshot {
        pub first_person: bool,
        pub paused: bool,
        pub main_arm_right: bool,
        pub on_ground: bool,
        pub in_water: bool,
        pub underwater: bool,
        pub swimming: bool,
        pub crawling: bool,
        pub climbing: bool,
        pub fall_flying: bool,
        pub creative_flying: bool,
        pub sleeping: bool,
        pub sprinting: bool,
        pub crouching: bool,
        pub on_vehicle_boat: bool,
        pub on_vehicle_mount: bool,
        pub using_item: bool,
        pub used_hand: u8, // 0 = main, 1 = off
        pub use_item_kind: UseItemKind,
        pub use_ticks: i32,
        pub attack_triggered: bool,
        pub attack_critical: bool,
        pub mining_active: bool,
        pub mining_triggered: bool,
        pub inspect_pressed: bool,
        pub hotbar_slot: i32,
        pub main_hand_item: String,
        pub off_hand_item: String,
        pub delta_movement: Vec3,
        pub walk_anim_speed: f32,
        pub forward_input: f32,
        pub strafe_input: f32,
        pub key_up: bool,
        pub key_left: bool,
        pub key_right: bool,
        pub key_jump: bool,
        pub camera_yaw: f32,
        pub camera_pitch: f32,
        pub fall_distance: f32,
        pub game_time: u64,
    }

    impl PlayerSnapshot {
        pub fn arm_for_hand(&self, hand: u8) -> Arm {
            let main_arm = if self.main_arm_right { Arm::Right } else { Arm::Left };
            if hand == 0 { main_arm } else { main_arm.opposite() }
        }

        pub fn item_for_hand(&self, hand: u8) -> &str {
            if hand == 0 {
                &self.main_hand_item
            } else {
                &self.off_hand_item
            }
        }

        pub fn is_item_empty(stack_id: &str) -> bool {
            stack_id.is_empty() || stack_id == "minecraft:air"
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub enum IntentSource {
        ActionVariation = 10,
        Equip = 20,
        Mining = 60,
        Attack = 70,
        SustainedUse = 80,
        TwoHandedUse = 90,
        SafetyStop = 100,
    }

    #[derive(Clone, Debug)]
    pub struct PendingIntent {
        pub source: IntentSource,
        pub clip_name: String,
        pub arm: Option<Arm>,
        pub speed_multiplier: f32,
        pub skip_blend_in: bool,
        pub hold_on_last_frame: bool,
        pub looping: bool,
        pub blend_from_current: bool,
    }

    #[derive(Default)]
    pub struct ActionCoordinator {
        pending: Option<PendingIntent>,
    }

    impl ActionCoordinator {
        pub fn begin_tick(&mut self) {
            self.pending = None;
        }

        pub fn request(&mut self, intent: PendingIntent) {
            let replace = match &self.pending {
                None => true,
                Some(cur) => intent.source >= cur.source,
            };
            if replace {
                self.pending = Some(intent);
            }
        }

        pub fn discard_for_equip(&mut self) {
            self.pending = None;
        }

        pub fn flush(
            &mut self,
            handler: &mut PoseHandler,
            clips: &HashMap<String, AnimationClip>,
            partial: f32,
        ) {
            let Some(intent) = self.pending.take() else {
                return;
            };
            if intent.source == IntentSource::SafetyStop && intent.clip_name.is_empty() {
                handler.stop_with_blend_out(partial, None);
                return;
            }
            let Some(clip) = clips.get(&intent.clip_name).cloned() else {
                return;
            };
            handler.active_arm = intent.arm;
            handler.force_loop = intent.looping;
            if intent.blend_from_current {
                handler.play_with_blend_from_current(
                    clip,
                    intent.speed_multiplier,
                    intent.hold_on_last_frame,
                    partial,
                    None,
                );
            } else {
                handler.play(
                    clip,
                    intent.speed_multiplier,
                    intent.skip_blend_in,
                    intent.hold_on_last_frame,
                );
            }
        }
    }

    // ---- Procedural Locomotion & Springs (`MovementStateMachine.java`) ----

    const JUMP_IMPULSE: f32 = -2.8;
    const LAND_IMPULSE: f32 = 2.4;
    const JUMP_STIFFNESS: f32 = 75.0;
    const JUMP_DAMPING: f32 = 16.0;
    const JUMP_OFFSET_SCALE: f32 = 0.85;
    const JUMP_ROT_SCALE: f32 = 1.65;

    const SPRINT_BLEND_IN: f32 = 0.07;
    const SPRINT_BLEND_OUT: f32 = 0.35;
    const SPRINT_PHASE_MIN: f32 = 6.63;
    const SPRINT_PHASE_MAX: f32 = 9.69;
    const SPRINT_PITCH_AMP: f32 = 0.135;
    const SPRINT_YAW_AMP: f32 = 0.0375;
    const SPRINT_ROLL_AMP: f32 = 0.0525;
    const SPRINT_FWD_AMP: f32 = 3.6;
    const SPRINT_UP_AMP: f32 = 0.12;

    const WALK_BLEND_IN: f32 = 0.35;
    const WALK_BLEND_OUT: f32 = 0.60;
    const WALK_PHASE_MIN: f32 = 5.31;
    const WALK_PHASE_MAX: f32 = 8.13;
    const WALK_PITCH_AMP: f32 = 0.085;
    const WALK_YAW_AMP: f32 = 0.03;
    const WALK_ROLL_AMP: f32 = 0.038;
    const WALK_SIDE_AMP: f32 = 1.85;
    const WALK_UP_AMP: f32 = 0.06;

    const FALL_ORBIT_BLEND_IN: f32 = 0.16;
    const FALL_ORBIT_BLEND_OUT: f32 = 0.20;
    const FALL_ORBIT_PHASE_SPEED: f32 = -5.4;

    const CAMERA_YAW_ARM_TILT_Y_SCALE: f32 = 0.03264;
    const CAMERA_YAW_ARM_TILT_STIFFNESS: f32 = 64.0;
    const CAMERA_YAW_ARM_TILT_DAMPING: f32 = 15.0;
    const CAMERA_PITCH_OFFSET_SCALE: f32 = 0.01105;
    const CAMERA_PITCH_TILT_X_SCALE: f32 = 0.027625;

    #[derive(Clone, Debug)]
    pub struct MovementStateMachine {
        pub sprint_blend: f32,
        pub sprint_speed_factor: f32,
        pub sprint_phase: f32,
        pub sprint_phase_vel: f32,
        pub walk_blend: f32,
        pub walk_speed_factor: f32,
        pub walk_phase: f32,
        pub walk_phase_vel: f32,
        pub fall_orbit_blend: f32,
        pub fall_orbit_phase: f32,
        pub flight_pose_blend: f32,
        pub underwater_sink_blend: f32,
        pub idle_time: f32,
        pub idle_weight: f32,
        pub jump_value: f32,
        pub jump_velocity: f32,
        pub prev_on_ground: bool,
        pub airborne_ticks: i32,
        pub airborne_min_vy: f32,
        pub last_cam_yaw: f32,
        pub last_cam_pitch: f32,
        pub cam_arm_tilt_y: f32,
        pub cam_arm_tilt_y_vel: f32,
        pub cam_pitch_offset: f32,
        pub cam_pitch_tilt_x: f32,
    }

    impl Default for MovementStateMachine {
        fn default() -> Self {
            Self {
                sprint_blend: 0.0,
                sprint_speed_factor: 0.0,
                sprint_phase: 0.0,
                sprint_phase_vel: 0.0,
                walk_blend: 0.0,
                walk_speed_factor: 0.0,
                walk_phase: 0.0,
                walk_phase_vel: 0.0,
                fall_orbit_blend: 0.0,
                fall_orbit_phase: 0.0,
                flight_pose_blend: 0.0,
                underwater_sink_blend: 0.0,
                idle_time: 0.0,
                idle_weight: 1.0,
                jump_value: 0.0,
                jump_velocity: 0.0,
                prev_on_ground: true,
                airborne_ticks: 0,
                airborne_min_vy: 0.0,
                last_cam_yaw: f32::NAN,
                last_cam_pitch: f32::NAN,
                cam_arm_tilt_y: 0.0,
                cam_arm_tilt_y_vel: 0.0,
                cam_pitch_offset: 0.0,
                cam_pitch_tilt_x: 0.0,
            }
        }
    }

    impl MovementStateMachine {
        pub fn tick(&mut self, snap: &PlayerSnapshot, cfg: &PunchyConfig) {
            let dt = 0.05f32;
            if self.prev_on_ground && !snap.on_ground && snap.delta_movement.y > 0.08 && !snap.in_water {
                self.jump_velocity += JUMP_IMPULSE;
            }
            if !self.prev_on_ground && snap.on_ground && self.airborne_ticks > 2 && !snap.in_water {
                let impact = (self.airborne_min_vy.abs() * 1.4).clamp(0.4, 2.2);
                self.jump_velocity += LAND_IMPULSE * impact;
            }
            if snap.on_ground {
                self.airborne_ticks = 0;
                self.airborne_min_vy = 0.0;
            } else {
                self.airborne_ticks += 1;
                self.airborne_min_vy = self.airborne_min_vy.min(snap.delta_movement.y);
            }
            self.prev_on_ground = snap.on_ground;

            let horiz_input = (snap.forward_input * snap.forward_input + snap.strafe_input * snap.strafe_input).sqrt();
            let walk_spd = horiz_input.max(snap.walk_anim_speed).clamp(0.0, 1.0);

            if snap.on_ground && !snap.in_water {
                let sprinting = cfg.enable_sprint_arm_swing && snap.sprinting && walk_spd > 0.05;
                let s_target = if sprinting { 1.0 } else { 0.0 };
                let s_dur = if s_target > self.sprint_blend { SPRINT_BLEND_IN } else { SPRINT_BLEND_OUT };
                let mut s_step = (dt / s_dur).clamp(0.0, 1.0);
                if s_target < self.sprint_blend {
                    s_step *= s_step;
                }
                self.sprint_blend = (self.sprint_blend + (s_target - self.sprint_blend) * s_step).clamp(0.0, 1.0);
                let s_spd_target = if sprinting { (snap.walk_anim_speed * 1.6).clamp(0.0, 1.0) } else { 0.0 };
                self.sprint_speed_factor = math::lerp(self.sprint_speed_factor, s_spd_target, (dt / s_dur).clamp(0.0, 1.0));
                let phase_rate = math::lerp(SPRINT_PHASE_MIN, SPRINT_PHASE_MAX, self.sprint_speed_factor)
                    * (1.0 + cfg.sprint_arm_swing_speed).max(0.0);
                self.sprint_phase_vel = math::lerp(self.sprint_phase_vel, phase_rate, 1.0 - 0.75f32.powf(dt * 20.0));
                self.sprint_phase += self.sprint_phase_vel * dt;

                let walking = cfg.enable_custom_walk && !sprinting && walk_spd > 0.05;
                let w_target = if walking { 1.0 } else { 0.0 };
                let w_dur = if w_target > self.walk_blend { WALK_BLEND_IN } else { WALK_BLEND_OUT };
                let mut w_step = (dt / w_dur).clamp(0.0, 1.0);
                if w_target < self.walk_blend {
                    w_step *= w_step;
                }
                self.walk_blend = (self.walk_blend + (w_target - self.walk_blend) * w_step).clamp(0.0, 1.0);
                let w_spd_target = if walking { walk_spd } else { 0.0 };
                self.walk_speed_factor = math::lerp(self.walk_speed_factor, w_spd_target, (dt / w_dur).clamp(0.0, 1.0));
                let w_rate = math::lerp(WALK_PHASE_MIN, WALK_PHASE_MAX, self.walk_speed_factor);
                self.walk_phase_vel = math::lerp(self.walk_phase_vel, w_rate, 1.0 - 0.75f32.powf(dt * 20.0));
                self.walk_phase += self.walk_phase_vel * dt;
            } else {
                let fade = (dt / 0.22).clamp(0.0, 1.0);
                self.sprint_blend = math::lerp(self.sprint_blend, 0.0, fade);
                self.walk_blend = math::lerp(self.walk_blend, 0.0, fade);
            }

            let fall_target = if cfg.enable_fall_arm_animation
                && !snap.on_ground
                && !snap.in_water
                && !snap.fall_flying
                && !snap.creative_flying
                && snap.fall_distance > 1.2
            {
                1.0
            } else {
                0.0
            };
            let f_dur = if fall_target > self.fall_orbit_blend { FALL_ORBIT_BLEND_IN } else { FALL_ORBIT_BLEND_OUT };
            self.fall_orbit_blend = math::lerp(self.fall_orbit_blend, fall_target, (dt / f_dur).clamp(0.0, 1.0));
            if self.fall_orbit_blend > 0.001 {
                self.fall_orbit_phase += FALL_ORBIT_PHASE_SPEED * dt;
            }

            let spd_len = snap.delta_movement.length();
            let flight_target = if cfg.enable_elytra_flight_animation && snap.fall_flying && !snap.on_ground && !snap.in_water {
                ((spd_len - 0.55) / 1.2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let fl_dur = if flight_target > self.flight_pose_blend { 0.52 } else { 0.24 };
            self.flight_pose_blend = math::lerp(self.flight_pose_blend, flight_target, (dt / fl_dur).clamp(0.0, 1.0));

            let sink_target = if snap.underwater && !snap.swimming && !snap.on_ground && !snap.key_jump && walk_spd < 0.05 {
                1.0
            } else {
                0.0
            };
            let sk_dur = if sink_target > self.underwater_sink_blend { 2.25 } else { 0.26 };
            self.underwater_sink_blend = math::lerp(self.underwater_sink_blend, sink_target, (dt / sk_dur).clamp(0.0, 1.0));

            self.idle_time += dt;
            let idle_target = if walk_spd < 0.05 && snap.on_ground { 1.0 } else { 0.35 };
            self.idle_weight = math::lerp(self.idle_weight, idle_target, 0.2);

            let j_acc = -JUMP_STIFFNESS * self.jump_value - JUMP_DAMPING * self.jump_velocity;
            self.jump_velocity += j_acc * dt;
            self.jump_value += self.jump_velocity * dt;
            if self.jump_value.abs() < 1.0e-4 && self.jump_velocity.abs() < 1.0e-4 {
                self.jump_value = 0.0;
                self.jump_velocity = 0.0;
            }

            // Camera yaw/pitch look lag spring
            if self.last_cam_yaw.is_finite() {
                let mut dyaw = snap.camera_yaw - self.last_cam_yaw;
                while dyaw > 180.0 {
                    dyaw -= 360.0;
                }
                while dyaw < -180.0 {
                    dyaw += 360.0;
                }
                let dpitch = snap.camera_pitch - self.last_cam_pitch;
                let max_tilt = 48.0 * DEG_TO_RAD;
                let target_yaw = (-dyaw * CAMERA_YAW_ARM_TILT_Y_SCALE).clamp(-max_tilt, max_tilt);
                let acc = CAMERA_YAW_ARM_TILT_STIFFNESS * (target_yaw - self.cam_arm_tilt_y)
                    - CAMERA_YAW_ARM_TILT_DAMPING * self.cam_arm_tilt_y_vel;
                self.cam_arm_tilt_y_vel += acc * dt;
                self.cam_arm_tilt_y = (self.cam_arm_tilt_y + self.cam_arm_tilt_y_vel * dt).clamp(-max_tilt, max_tilt);
                self.cam_pitch_offset = math::lerp(self.cam_pitch_offset, -dpitch * CAMERA_PITCH_OFFSET_SCALE, 0.45);
                self.cam_pitch_tilt_x = math::lerp(self.cam_pitch_tilt_x, dpitch * CAMERA_PITCH_TILT_X_SCALE, 0.45);
            }
            self.last_cam_yaw = snap.camera_yaw;
            self.last_cam_pitch = snap.camera_pitch;
        }

        pub fn apply_to_arm_matrix(&self, mat: Mat4, arm: Arm, cfg: &PunchyConfig) -> Mat4 {
            if cfg.disable_arm_physics {
                return mat;
            }
            let mut m = mat;
            let side_sign = if arm == Arm::Left { 1.0 } else { -1.0 };

            // Jump/land spring
            if self.jump_value != 0.0 {
                m = m
                    .translate(Vec3::new(0.0, self.jump_value * JUMP_OFFSET_SCALE * 0.0625, 0.0))
                    .rotate_x(self.jump_value * JUMP_ROT_SCALE * 0.12);
            }

            // Idle breathing
            if self.idle_weight > 0.0 {
                let it = self.idle_time * 2.0;
                let w = 2.6 * self.idle_weight;
                m = m
                    .translate(Vec3::new(0.0, (it * 1.35).sin() * 0.015 * w * 0.0625, (it * 0.9 + 1.2).sin() * 0.02 * w * 0.0625))
                    .rotate_x((it * 0.75 + 0.5).sin() * 0.012 * w);
            }

            // Walk + Sprint swing
            let s_alpha = math::smooth_step(self.sprint_blend) * math::smooth_step(self.sprint_speed_factor);
            let w_alpha = math::smooth_step(self.walk_blend) * math::smooth_step(self.walk_speed_factor);
            if s_alpha > 0.001 {
                let ph = self.sprint_phase + if arm == Arm::Left { std::f32::consts::PI } else { 0.0 };
                let inten = cfg.sprint_arm_swing_intensity.clamp(-1.0, 1.0) * s_alpha;
                m = m
                    .rotate_x(ph.sin() * SPRINT_PITCH_AMP * inten)
                    .rotate_y(ph.cos() * SPRINT_YAW_AMP * inten * side_sign)
                    .rotate_z(ph.sin() * SPRINT_ROLL_AMP * inten * side_sign)
                    .translate(Vec3::new(
                        0.0,
                        ph.sin().abs() * SPRINT_UP_AMP * inten * 0.0625,
                        ph.sin() * SPRINT_FWD_AMP * inten * 0.0625,
                    ));
            } else if w_alpha > 0.001 {
                let ph = self.walk_phase + if arm == Arm::Left { std::f32::consts::PI } else { 0.0 };
                m = m
                    .rotate_x(ph.sin() * WALK_PITCH_AMP * w_alpha)
                    .rotate_y(ph.cos() * WALK_YAW_AMP * w_alpha * side_sign)
                    .rotate_z(ph.sin() * WALK_ROLL_AMP * w_alpha * side_sign)
                    .translate(Vec3::new(
                        ph.cos() * WALK_SIDE_AMP * w_alpha * side_sign * 0.0625,
                        ph.sin().abs() * WALK_UP_AMP * w_alpha * 0.0625,
                        0.0,
                    ));
            }

            // Fall orbit
            if self.fall_orbit_blend > 0.001 {
                let f = self.fall_orbit_phase + if side_sign < 0.0 { std::f32::consts::PI } else { 0.0 };
                let w = math::smooth_step(self.fall_orbit_blend);
                m = m
                    .rotate_x((f + 0.35).sin() * 0.14 * w)
                    .rotate_z((f + 0.12).cos() * 0.10 * w * side_sign)
                    .translate(Vec3::new(0.0, f.sin() * 1.17 * w * 0.0625, f.cos() * 0.68 * w * 0.0625));
            }

            // Elytra flight pose
            if self.flight_pose_blend > 0.001 {
                let f1 = math::ease_out_back((self.flight_pose_blend * 1.12).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let yaw = 35.0 * DEG_TO_RAD * f1 * if arm == Arm::Left { 1.0 } else { -1.0 };
                m = m
                    .rotate_y(yaw)
                    .translate(Vec3::new(0.0, 5.8 * f1 * 0.0625, -0.55 * f1 * 0.0625));
            }

            // Underwater sink pose
            if self.underwater_sink_blend > 0.001 {
                let u = self.underwater_sink_blend;
                let s = if arm == Arm::Left { -1.0 } else { 1.0 };
                m = m
                    .rotate_y(20.0 * DEG_TO_RAD * u * if arm == Arm::Left { 1.0 } else { -1.0 })
                    .rotate_x(-0.09 * u)
                    .rotate_z(0.03 * u * s)
                    .translate(Vec3::new(-0.6 * u * s * 0.0625, 4.64 * u * 0.0625, -3.168 * u * 0.0625));
            }

            // Look lag
            m.rotate_y(self.cam_arm_tilt_y)
                .rotate_x(self.cam_pitch_tilt_x)
                .translate(Vec3::new(0.0, self.cam_pitch_offset, 0.0))
        }
    }

    // ---- Action State Machines ----

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    enum MiningV2Phase {
        #[default]
        None,
        Start,
        Loop,
        End,
    }

    #[derive(Default)]
    pub struct MiningStateMachine {
        was_mining: bool,
        phase: MiningV2Phase,
    }

    impl MiningStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            tuning: &TuningDatabase,
            clips: &HashMap<String, AnimationClip>,
            coord: &mut ActionCoordinator,
        ) {
            if cfg.is_item_blacklisted(&snap.main_hand_item) {
                if self.was_mining {
                    coord.request(PendingIntent {
                        source: IntentSource::SafetyStop,
                        clip_name: String::new(),
                        arm: None,
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
                self.was_mining = false;
                self.phase = MiningV2Phase::None;
                return;
            }

            let rule = tuning.resolve_custom_rule(&snap.main_hand_item, "mining_v2");
            let active = snap.mining_active || snap.mining_triggered;
            let main_arm = snap.arm_for_hand(0);

            if active {
                if let Some(r) = rule {
                    match self.phase {
                        MiningV2Phase::None | MiningV2Phase::End => {
                            if let Some(start_name) = r.start_name.as_ref().filter(|n| clips.contains_key(*n)) {
                                self.phase = MiningV2Phase::Start;
                                coord.request(PendingIntent {
                                    source: IntentSource::Mining,
                                    clip_name: start_name.clone(),
                                    arm: Some(main_arm),
                                    speed_multiplier: 1.0,
                                    skip_blend_in: false,
                                    hold_on_last_frame: false,
                                    looping: false,
                                    blend_from_current: false,
                                });
                            } else if let Some(loop_name) = r.loop_name.as_ref().filter(|n| clips.contains_key(*n)) {
                                self.phase = MiningV2Phase::Loop;
                                coord.request(PendingIntent {
                                    source: IntentSource::Mining,
                                    clip_name: loop_name.clone(),
                                    arm: Some(main_arm),
                                    speed_multiplier: 1.0,
                                    skip_blend_in: false,
                                    hold_on_last_frame: false,
                                    looping: true,
                                    blend_from_current: false,
                                });
                            }
                        }
                        MiningV2Phase::Start => {
                            if let Some(loop_name) = r.loop_name.as_ref().filter(|n| clips.contains_key(*n)) {
                                self.phase = MiningV2Phase::Loop;
                                coord.request(PendingIntent {
                                    source: IntentSource::Mining,
                                    clip_name: loop_name.clone(),
                                    arm: Some(main_arm),
                                    speed_multiplier: 1.0,
                                    skip_blend_in: true,
                                    hold_on_last_frame: false,
                                    looping: true,
                                    blend_from_current: false,
                                });
                            }
                        }
                        MiningV2Phase::Loop => {}
                    }
                } else if !self.was_mining {
                    let clip_name = if snap.camera_pitch > 45.0 && clips.contains_key("mining_digging") {
                        "mining_digging"
                    } else if clips.contains_key("mining_foward") {
                        "mining_foward"
                    } else {
                        "mining_sideways"
                    };
                    if clips.contains_key(clip_name) {
                        coord.request(PendingIntent {
                            source: IntentSource::Mining,
                            clip_name: clip_name.to_string(),
                            arm: Some(main_arm),
                            speed_multiplier: 1.0,
                            skip_blend_in: false,
                            hold_on_last_frame: false,
                            looping: true,
                            blend_from_current: false,
                        });
                    }
                }
            } else if self.was_mining {
                if let Some(end_name) = rule.and_then(|r| r.end_name.as_ref()).filter(|n| clips.contains_key(*n)) {
                    self.phase = MiningV2Phase::End;
                    coord.request(PendingIntent {
                        source: IntentSource::Mining,
                        clip_name: end_name.clone(),
                        arm: Some(main_arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: true,
                    });
                } else {
                    self.phase = MiningV2Phase::None;
                    coord.request(PendingIntent {
                        source: IntentSource::SafetyStop,
                        clip_name: String::new(),
                        arm: None,
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
            }
            self.was_mining = active;
        }
    }

    #[derive(Default)]
    pub struct AttackStateMachine {
        combo_idx: usize,
        last_attack_tick: u64,
    }

    impl AttackStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            tuning: &TuningDatabase,
            clips: &HashMap<String, AnimationClip>,
            coord: &mut ActionCoordinator,
        ) {
            if !snap.attack_triggered || cfg.is_item_blacklisted(&snap.main_hand_item) {
                return;
            }
            if snap.game_time.saturating_sub(self.last_attack_tick) > 30 {
                self.combo_idx = 0;
            }
            self.last_attack_tick = snap.game_time;
            let main_arm = snap.arm_for_hand(0);
            let low = snap.main_hand_item.to_ascii_lowercase();

            let clip_name = if snap.attack_critical && clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if low.contains("mace") && clips.contains_key("attack_mace") {
                "attack_mace".to_string()
            } else if low.contains("trident") && clips.contains_key("attack_trident") {
                "attack_trident".to_string()
            } else if low.contains("spear") && clips.contains_key("attack_spear") {
                "attack_spear".to_string()
            } else if let Some(rule) = tuning.resolve_custom_rule(&snap.main_hand_item, "attack") {
                if !rule.variations.is_empty() {
                    let pick = &rule.variations[self.combo_idx % rule.variations.len()];
                    self.combo_idx += 1;
                    pick.clone()
                } else if let Some(single) = &rule.single_name {
                    single.clone()
                } else {
                    "attack".to_string()
                }
            } else {
                let candidates = ["attack_1", "attack_2", "attack_3", "attack_4", "attack_5"];
                let available: Vec<&str> = candidates.into_iter().filter(|c| clips.contains_key(*c)).collect();
                if available.is_empty() {
                    "attack".to_string()
                } else {
                    let pick = available[self.combo_idx % available.len()];
                    self.combo_idx += 1;
                    pick.to_string()
                }
            };

            if clips.contains_key(&clip_name) {
                coord.request(PendingIntent {
                    source: IntentSource::Attack,
                    clip_name,
                    arm: Some(main_arm),
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold_on_last_frame: false,
                    looping: false,
                    blend_from_current: false,
                });
            }
        }
    }

    #[derive(Default)]
    pub struct UseItemStateMachine {
        was_using: bool,
        last_kind: Option<UseItemKind>,
        last_hand: u8,
    }

    impl UseItemStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            clips: &HashMap<String, AnimationClip>,
            coord: &mut ActionCoordinator,
        ) {
            let hand = snap.used_hand;
            let item = snap.item_for_hand(hand);
            if snap.using_item && !cfg.is_item_blacklisted(item) {
                let arm = snap.arm_for_hand(hand);
                let is_right = arm == Arm::Right;
                let (source, clip_name, hold, looping) = match snap.use_item_kind {
                    UseItemKind::Bow => (
                        IntentSource::TwoHandedUse,
                        if is_right { "use_bow_right" } else { "use_bow_left" },
                        true,
                        false,
                    ),
                    UseItemKind::Crossbow => (
                        IntentSource::TwoHandedUse,
                        if is_right { "use_crossbow_right" } else { "use_crossbow_left" },
                        true,
                        false,
                    ),
                    UseItemKind::Shield => (IntentSource::SustainedUse, "use_shield", true, false),
                    UseItemKind::Trident => (IntentSource::SustainedUse, "use_trident", true, false),
                    UseItemKind::Spear => (IntentSource::SustainedUse, "use_spear_pose_1", true, false),
                    UseItemKind::Food => (IntentSource::SustainedUse, "eat_loop", false, true),
                    UseItemKind::Drink => (IntentSource::SustainedUse, "drink_loop", false, true),
                    UseItemKind::Horn => (IntentSource::SustainedUse, "use_horn", true, false),
                    UseItemKind::Other => (IntentSource::SustainedUse, "interact", false, false),
                    UseItemKind::None | UseItemKind::Spyglass => {
                        self.was_using = false;
                        return;
                    }
                };
                if (!self.was_using || self.last_kind != Some(snap.use_item_kind) || self.last_hand != hand)
                    && clips.contains_key(clip_name)
                {
                    coord.request(PendingIntent {
                        source,
                        clip_name: clip_name.to_string(),
                        arm: Some(arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: hold,
                        looping,
                        blend_from_current: true,
                    });
                }
                self.was_using = true;
                self.last_kind = Some(snap.use_item_kind);
                self.last_hand = hand;
            } else if self.was_using {
                let arm = snap.arm_for_hand(self.last_hand);
                let release_clip = match self.last_kind {
                    Some(UseItemKind::Bow) => {
                        if arm == Arm::Right { Some("use_bow_shoot_right") } else { Some("use_bow_shoot_left") }
                    }
                    Some(UseItemKind::Crossbow) => Some("use_crossbow_shot"),
                    Some(UseItemKind::Trident) => Some("use_trident_throw"),
                    Some(UseItemKind::Food) => Some("eat_end"),
                    Some(UseItemKind::Drink) => Some("drink_end"),
                    _ => None,
                };
                if let Some(rc) = release_clip.filter(|n| clips.contains_key(*n)) {
                    coord.request(PendingIntent {
                        source: IntentSource::SustainedUse,
                        clip_name: rc.to_string(),
                        arm: Some(arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: true,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                } else {
                    coord.request(PendingIntent {
                        source: IntentSource::SafetyStop,
                        clip_name: String::new(),
                        arm: None,
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
                self.was_using = false;
                self.last_kind = None;
            }
        }
    }

    #[derive(Default)]
    pub struct HandEquipStateMachine {
        initialized: bool,
        last_slot: i32,
        last_main: String,
        last_off: String,
    }

    impl HandEquipStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            clips: &HashMap<String, AnimationClip>,
            coord: &mut ActionCoordinator,
        ) {
            if !self.initialized {
                self.initialized = true;
                self.last_slot = snap.hotbar_slot;
                self.last_main = snap.main_hand_item.clone();
                self.last_off = snap.off_hand_item.clone();
                return;
            }
            let main_changed = self.last_slot != snap.hotbar_slot || self.last_main != snap.main_hand_item;
            let off_changed = self.last_off != snap.off_hand_item;
            self.last_slot = snap.hotbar_slot;
            self.last_main = snap.main_hand_item.clone();
            self.last_off = snap.off_hand_item.clone();

            if main_changed && !cfg.is_item_blacklisted(&snap.main_hand_item) && !snap.using_item {
                let is_empty = PlayerSnapshot::is_item_empty(&snap.main_hand_item);
                let clip_name = if is_empty { "hand_out" } else { "hand_in" };
                if clips.contains_key(clip_name) {
                    coord.request(PendingIntent {
                        source: IntentSource::Equip,
                        clip_name: clip_name.to_string(),
                        arm: Some(snap.arm_for_hand(0)),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
            } else if off_changed && !cfg.is_item_blacklisted(&snap.off_hand_item) && !snap.using_item {
                let is_empty = PlayerSnapshot::is_item_empty(&snap.off_hand_item);
                let clip_name = if is_empty { "hand_out" } else { "hand_in" };
                if clips.contains_key(clip_name) {
                    coord.request(PendingIntent {
                        source: IntentSource::Equip,
                        clip_name: clip_name.to_string(),
                        arm: Some(snap.arm_for_hand(1)),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold_on_last_frame: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
            }
        }
    }

    #[derive(Default)]
    pub struct SwimmingStateMachine {
        was_swimming: bool,
    }

    impl SwimmingStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            clips: &HashMap<String, AnimationClip>,
            swim_handler: &mut PoseHandler,
        ) {
            if !cfg.enable_swim_animation || snap.on_vehicle_boat {
                if self.was_swimming {
                    swim_handler.stop_with_blend_out(0.0, None);
                    self.was_swimming = false;
                }
                return;
            }
            let moving = snap.key_up || snap.key_left || snap.key_right || snap.strafe_input.abs() > 0.01;
            let active = (snap.underwater || (snap.in_water && snap.swimming)) && moving;
            if active {
                let clip_name = if snap.underwater { "swiming" } else { "swiming_above" };
                if !self.was_swimming {
                    if let Some(clip) = clips.get(clip_name).cloned() {
                        let spd = if snap.sprinting { 1.0 } else { 0.6 };
                        swim_handler.force_loop = true;
                        swim_handler.timeline_speed_scale = spd;
                        swim_handler.play(clip, 1.0 / cfg.animation_speed.max(0.01), false, false);
                        self.was_swimming = true;
                    }
                }
            } else if self.was_swimming {
                swim_handler.stop_with_blend_out(0.0, None);
                self.was_swimming = false;
            }
        }
    }

    #[derive(Default)]
    pub struct InspectStateMachine {
        was_pressed: bool,
    }

    impl InspectStateMachine {
        pub fn tick(
            &mut self,
            snap: &PlayerSnapshot,
            cfg: &PunchyConfig,
            clips: &HashMap<String, AnimationClip>,
            coord: &mut ActionCoordinator,
        ) {
            let pressed = snap.inspect_pressed;
            let edge = pressed && !self.was_pressed;
            self.was_pressed = pressed;
            if !edge || cfg.is_item_blacklisted(&snap.main_hand_item) {
                return;
            }
            let arm = snap.arm_for_hand(0);
            let low = snap.main_hand_item.to_ascii_lowercase();
            let candidate = if low.ends_with("_sword") {
                if arm == Arm::Left { "sword_inspect_rework_left" } else { "sword_inspect_rework_right" }
            } else if low.ends_with("_pickaxe") {
                if arm == Arm::Left { "new_inspect_pickaxe_left" } else { "new_inspect_pickaxe_right" }
            } else if low.contains("spear") {
                "new_inspect_spear"
            } else if arm == Arm::Left {
                "new_inspect_left"
            } else {
                "new_inspect_right"
            };
            if clips.contains_key(candidate) {
                coord.request(PendingIntent {
                    source: IntentSource::ActionVariation,
                    clip_name: candidate.to_string(),
                    arm: Some(arm),
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold_on_last_frame: false,
                    looping: false,
                    blend_from_current: true,
                });
            }
        }
    }
}

// ============================================================================
// 9. First-Person Pose Output & Global Bridge for Horizon Hooks
// ============================================================================

#[derive(Clone, Copy, Debug, Default)]
pub struct HandPoseOutput {
    pub visible: bool,
    pub suppress_vanilla_swing: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub pitch_deg: f32,
    pub yaw_deg: f32,
    pub roll_deg: f32,
}

pub struct PunchyFpaRuntime {
    pub config: config::PunchyConfig,
    pub clips: HashMap<String, clip::AnimationClip>,
    pub geo_rig: clip::GeoRig,
    pub tuning: config::TuningDatabase,
    pub pose_handler: pose::PoseHandler,
    pub swim_handler: pose::PoseHandler,
    pub coordinator: state::ActionCoordinator,
    pub movement: state::MovementStateMachine,
    pub mining: state::MiningStateMachine,
    pub attack: state::AttackStateMachine,
    pub use_item: state::UseItemStateMachine,
    pub equip: state::HandEquipStateMachine,
    pub swim: state::SwimmingStateMachine,
    pub inspect: state::InspectStateMachine,
    pub camera: camera::CameraAnimState,
    pub last_snapshot: state::PlayerSnapshot,
    pub inspect_key_down: bool,
    pub resources_loaded: bool,
}

impl Default for PunchyFpaRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl PunchyFpaRuntime {
    pub fn new() -> Self {
        Self {
            config: config::PunchyConfig::default(),
            clips: HashMap::new(),
            geo_rig: clip::GeoRig::default(),
            tuning: config::TuningDatabase::default(),
            pose_handler: pose::PoseHandler::default(),
            swim_handler: pose::PoseHandler::default(),
            coordinator: state::ActionCoordinator::default(),
            movement: state::MovementStateMachine::default(),
            mining: state::MiningStateMachine::default(),
            attack: state::AttackStateMachine::default(),
            use_item: state::UseItemStateMachine::default(),
            equip: state::HandEquipStateMachine::default(),
            swim: state::SwimmingStateMachine::default(),
            inspect: state::InspectStateMachine::default(),
            camera: camera::CameraAnimState::default(),
            last_snapshot: state::PlayerSnapshot::default(),
            inspect_key_down: false,
            resources_loaded: false,
        }
    }

    /// Searches standard Horizon / Punchy FPA asset paths and loads animations, geo rig, and tuning.
    pub fn load_assets_from_roots(&mut self, roots: &[&Path]) -> Result<usize, String> {
        let mut loaded_clips = 0usize;
        for root in roots {
            let anim_path = root.join("animations").join("player.animation.json");
            if anim_path.is_file() {
                let src = std::fs::read_to_string(&anim_path)
                    .map_err(|e| format!("failed reading {}: {e}", anim_path.display()))?;
                let parsed = clip::parse_animation_json(&src)?;
                loaded_clips = parsed.len();
                self.clips.extend(parsed);
            }
            let third_p = root.join("animations").join("player_3_p.animation.json");
            if third_p.is_file() {
                if let Ok(src) = std::fs::read_to_string(&third_p) {
                    if let Ok(parsed) = clip::parse_animation_json(&src) {
                        self.clips.extend(parsed);
                    }
                }
            }
            let geo_path = root.join("geo").join("player.geo.json");
            if geo_path.is_file() {
                let src = std::fs::read_to_string(&geo_path)
                    .map_err(|e| format!("failed reading {}: {e}", geo_path.display()))?;
                self.geo_rig = clip::GeoRig::parse_geo_json(&src)?;
            }
            let tuning_path = root.join("compat").join("tuning_template.json");
            if tuning_path.is_file() {
                let src = std::fs::read_to_string(&tuning_path)
                    .map_err(|e| format!("failed reading {}: {e}", tuning_path.display()))?;
                self.tuning = config::TuningDatabase::parse_json(&src)?;
            }
        }
        self.resources_loaded = !self.clips.is_empty();
        let _ = loaded_clips;
        Ok(self.clips.len())
    }

    pub fn ensure_default_assets_loaded(&mut self) {
        if self.resources_loaded {
            return;
        }
        let candidates = [
            PathBuf::from("native-mods/punchy_fpa/assets/punchy_fpa"),
            PathBuf::from("assets/punchy_fpa"),
            PathBuf::from("resourcepacks/punchy/assets/minecraft/punchy"),
        ];
        let refs: Vec<&Path> = candidates.iter().map(PathBuf::as_path).collect();
        let _ = self.load_assets_from_roots(&refs);
    }

    pub fn on_key(&mut self, key: &str, pressed: bool) {
        if key.eq_ignore_ascii_case("key.keyboard.x") || key.eq_ignore_ascii_case("x") || key.eq_ignore_ascii_case("inspect") {
            self.inspect_key_down = pressed;
        }
    }

    pub fn tick(&mut self, mut snap: state::PlayerSnapshot) {
        self.ensure_default_assets_loaded();
        if self.inspect_key_down {
            snap.inspect_pressed = true;
        }
        self.last_snapshot = snap.clone();
        if !self.config.enable_mod || snap.paused {
            return;
        }
        self.coordinator.begin_tick();
        self.mining.tick(&snap, &self.config, &self.tuning, &self.clips, &mut self.coordinator);
        self.use_item.tick(&snap, &self.config, &self.clips, &mut self.coordinator);
        self.attack.tick(&snap, &self.config, &self.tuning, &self.clips, &mut self.coordinator);
        self.equip.tick(&snap, &self.config, &self.clips, &mut self.coordinator);
        self.inspect.tick(&snap, &self.config, &self.clips, &mut self.coordinator);
        self.swim.tick(&snap, &self.config, &self.clips, &mut self.swim_handler);
        self.coordinator.flush(&mut self.pose_handler, &self.clips, 0.0);

        let speed = self.config.animation_speed;
        self.pose_handler.tick(0.05, speed);
        self.swim_handler.tick(0.05, speed);
        self.movement.tick(&snap, &self.config);
    }

    pub fn update_frame(&mut self, partial: f32) {
        if !self.config.enable_mod || !self.last_snapshot.first_person {
            self.camera.clear();
            return;
        }
        let cam_bone = self.geo_rig.bones.get("camera");
        let cam_sample = self
            .pose_handler
            .sample_bone("camera", partial, None)
            .or_else(|| self.swim_handler.sample_bone("camera", partial, None));
        let cam_mat = match (cam_bone, cam_sample) {
            (Some(b), Some(s)) => Some(s.to_local_matrix(b)),
            _ => None,
        };
        self.camera.update_from_bone(
            self.config.enable_camera_animations,
            cam_bone,
            cam_mat,
        );
    }

    pub fn compute_hand_pose(&self, hand: u8, stack_id: &str, partial: f32) -> HandPoseOutput {
        if !self.config.enable_mod || !self.last_snapshot.first_person {
            return HandPoseOutput::default();
        }
        if self.config.is_item_blacklisted(stack_id) {
            return HandPoseOutput::default();
        }
        let arm = self.last_snapshot.arm_for_hand(hand);
        if hand == 1
            && state::PlayerSnapshot::is_item_empty(stack_id)
            && !self.config.show_empty_offhand
            && !self.pose_handler.is_playing
            && !self.swim_handler.is_playing
        {
            return HandPoseOutput {
                visible: false,
                suppress_vanilla_swing: true,
                ..Default::default()
            };
        }

        let arm_bone_name = match arm {
            pose::Arm::Right => "right_arm",
            pose::Arm::Left => "left_arm",
        };
        let grip_bone_name = match arm {
            pose::Arm::Right => "itemgrip_right",
            pose::Arm::Left => "itemgrip_left",
        };

        let sample = self
            .pose_handler
            .sample_bone(arm_bone_name, partial, None)
            .or_else(|| self.swim_handler.sample_bone(arm_bone_name, partial, None));
        let grip_sample = self
            .pose_handler
            .sample_bone(grip_bone_name, partial, None)
            .or_else(|| self.swim_handler.sample_bone(grip_bone_name, partial, None));

        let mut mat = math::Mat4::IDENTITY;
        if let Some(s) = sample {
            if let Some(bone) = self.geo_rig.bones.get(arm_bone_name) {
                let base = math::Mat4::from_translation(bone.base_pos)
                    .rotate_z(bone.base_rot_rad.z)
                    .rotate_y(bone.base_rot_rad.y)
                    .rotate_x(bone.base_rot_rad.x);
                let anim = s.to_local_matrix(bone);
                mat = base.invert().mul(anim);
            } else {
                mat = math::Mat4::from_translation(s.pos).rotate_quat(s.rot).scale(s.scl);
            }
        }
        if let Some(gs) = grip_sample {
            mat = mat.translate(gs.pos.mul(0.0625)).rotate_quat(gs.rot);
        }

        if let Some(prof) = self.tuning.resolve_arm_profile(stack_id, arm) {
            mat = mat
                .translate(prof.offset_vec())
                .rotate_x(prof.rot_x * math::DEG_TO_RAD)
                .rotate_y(prof.rot_y * math::DEG_TO_RAD)
                .rotate_z(prof.rot_z * math::DEG_TO_RAD);
        }

        mat = self.movement.apply_to_arm_matrix(mat, arm, &self.config);
        let pos = mat.translation();
        let euler_deg = mat.unnormalized_rotation().to_euler_xyz().mul(math::RAD_TO_DEG);

        HandPoseOutput {
            visible: true,
            suppress_vanilla_swing: self.pose_handler.is_playing || self.config.enable_custom_walk,
            x: pos.x * 0.0625,
            y: pos.y * 0.0625,
            z: pos.z * 0.0625,
            pitch_deg: euler_deg.x,
            yaw_deg: euler_deg.y,
            roll_deg: euler_deg.z,
        }
    }
}

static GLOBAL_RUNTIME: OnceLock<Mutex<PunchyFpaRuntime>> = OnceLock::new();

pub fn with_runtime<R>(f: impl FnOnce(&mut PunchyFpaRuntime) -> R) -> R {
    let mtx = GLOBAL_RUNTIME.get_or_init(|| Mutex::new(PunchyFpaRuntime::new()));
    let mut guard = mtx.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

// ============================================================================
// 10. Standalone Unit Tests (`cargo test`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn json_and_real_player_animation_json_load() {
        let anim_path = Path::new("assets/punchy_fpa/animations/player.animation.json");
        assert!(anim_path.is_file(), "missing {}", anim_path.display());
        let src = std::fs::read_to_string(anim_path).expect("read player.animation.json");
        let clips = clip::parse_animation_json(&src).expect("parse player.animation.json");
        assert_eq!(clips.len(), 229);
        assert!(clips.contains_key("attack_1"));
        assert!(clips.contains_key("use_bow_right"));
        assert!(clips.contains_key("swiming"));
        assert!(clips.contains_key("hand_in"));
    }

    #[test]
    fn geo_and_tuning_template_load() {
        let mut rt = PunchyFpaRuntime::new();
        let count = rt
            .load_assets_from_roots(&[Path::new("assets/punchy_fpa")])
            .expect("load assets");
        assert_eq!(count, 230); // 229 + player_3_p say_hi
        assert!(rt.geo_rig.bones.contains_key("camera"));
        assert!(rt.geo_rig.bones.contains_key("right_arm"));
        assert!(rt.geo_rig.bones.contains_key("itemgrip_right"));
        assert!(rt.tuning.entries.contains_key("emptyhand"));
        assert!(rt.tuning.resolve_custom_rule("minecraft:air", "mining_v2").is_some());
    }

    #[test]
    fn molang_degrees_and_operators() {
        let p = molang::ExprProgram::compile("math.sin(90) * 10 + clamp(5, 0, 3)").unwrap();
        let v = p.eval(0.0, None);
        assert!((v - 13.0).abs() < 1e-6);

        let t = molang::ExprProgram::compile("q.anim_time * 2.0 + math.cos(0)").unwrap();
        assert!((t.eval(1.5, None) - 4.0).abs() < 1e-6);

        let cmp = molang::ExprProgram::compile("1 < 2 && !(3 == 4)").unwrap();
        assert_eq!(cmp.eval(0.0, None), 1.0);
    }

    #[test]
    fn keyframe_interpolation_catmull_and_easing() {
        let src = r#"{
            "animations": {
                "test_clip": {
                    "animation_length": 1.0,
                    "loop": false,
                    "bones": {
                        "right_arm": {
                            "rotation": {
                                "0.0": { "vector": [0, 0, 0], "lerp_mode": "linear" },
                                "1.0": { "vector": [90, 0, 0], "easing": "easeOutQuad" }
                            },
                            "position": {
                                "0.0": [0, 0, 0],
                                "1.0": [0, 4, 0]
                            }
                        }
                    }
                }
            }
        }"#;
        let clips = clip::parse_animation_json(src).unwrap();
        let clip = clips.get("test_clip").unwrap();
        let track = clip.tracks.get("right_arm").unwrap();
        let s_mid = pose::sample_track(track, 0.5, 0.5, clip, None);
        // easeOutQuad(0.5) = 0.75 => 67.5 deg rotation around X, linear pos Y mapped (1, -3, -2) => z = -2.0
        let euler = s_mid.rot.to_euler_xyz().mul(math::RAD_TO_DEG);
        assert!((euler.x - 67.5).abs() < 0.1, "got {}", euler.x);
        assert!((s_mid.pos.z - (-2.0)).abs() < 0.01, "got {:?}", s_mid.pos);
    }

    #[test]
    fn attack_and_camera_pipeline_end_to_end() {
        let mut rt = PunchyFpaRuntime::new();
        rt.load_assets_from_roots(&[Path::new("assets/punchy_fpa")]).unwrap();

        let snap = state::PlayerSnapshot {
            first_person: true,
            main_arm_right: true,
            on_ground: true,
            attack_triggered: true,
            main_hand_item: "minecraft:diamond_sword".to_string(),
            ..Default::default()
        };
        rt.tick(snap);
        assert!(rt.pose_handler.is_playing);
        rt.update_frame(0.5);
        let pose = rt.compute_hand_pose(0, "minecraft:diamond_sword", 0.5);
        assert!(pose.visible);
        assert!(pose.suppress_vanilla_swing);
    }
}
