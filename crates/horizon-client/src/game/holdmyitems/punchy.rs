#![allow(warnings)]
#![allow(clippy::all)]

//! Punchy First Person Animations (`punchy-fpa` 3.2b) runtime module for Horizon Hold My Items.
//! Injected as `crate::game::holdmyitems_punchy` via `horizon-mixin.toml`.

use std::collections::{BTreeMap, HashMap, HashSet};

pub const PUNCHY_VERSION: &str = "3.2.0-b";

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
            (self.x - o.x).abs() <= eps
                && (self.y - o.y).abs() <= eps
                && (self.z - o.z).abs() <= eps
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
        pub fn from_rot_x(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(s, 0.0, 0.0, c)
        }

        #[inline]
        pub fn from_rot_y(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(0.0, s, 0.0, c)
        }

        #[inline]
        pub fn from_rot_z(rad: f32) -> Self {
            let (s, c) = (rad * 0.5).sin_cos();
            Self::new(0.0, 0.0, s, c)
        }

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
            let qa = if q1.dot(q0) < 0.0 {
                q0.mul_scalar(-1.0)
            } else {
                q0
            };
            let qb = if q1.dot(q2) < 0.0 {
                q2.mul_scalar(-1.0)
            } else {
                q2
            };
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
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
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

        pub fn rotate_x_at(self, rad: f32, px: f32, py: f32, pz: f32) -> Self {
            self.translate(Vec3::new(px, py, pz))
                .rotate_x(rad)
                .translate(Vec3::new(-px, -py, -pz))
        }

        pub fn rotate_y_at(self, rad: f32, px: f32, py: f32, pz: f32) -> Self {
            self.translate(Vec3::new(px, py, pz))
                .rotate_y(rad)
                .translate(Vec3::new(-px, -py, -pz))
        }

        pub fn rotate_z_at(self, rad: f32, px: f32, py: f32, pz: f32) -> Self {
            self.translate(Vec3::new(px, py, pz))
                .rotate_z(rad)
                .translate(Vec3::new(-px, -py, -pz))
        }

        pub fn scale(self, s: Vec3) -> Self {
            self.mul(Self::from_scale(s))
        }

        pub fn translation(self) -> Vec3 {
            Vec3::new(self.m[12], self.m[13], self.m[14])
        }

        pub fn transform_point(self, v: Vec3) -> Vec3 {
            Vec3::new(
                self.m[0] * v.x + self.m[4] * v.y + self.m[8] * v.z + self.m[12],
                self.m[1] * v.x + self.m[5] * v.y + self.m[9] * v.z + self.m[13],
                self.m[2] * v.x + self.m[6] * v.y + self.m[10] * v.z + self.m[14],
            )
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
            let b00 = m[0] * m[5] - m[1] * m[4];
            let b01 = m[0] * m[6] - m[2] * m[4];
            let b02 = m[0] * m[7] - m[3] * m[4];
            let b03 = m[1] * m[6] - m[2] * m[5];
            let b04 = m[1] * m[7] - m[3] * m[5];
            let b05 = m[2] * m[7] - m[3] * m[6];
            let b06 = m[8] * m[13] - m[9] * m[12];
            let b07 = m[8] * m[14] - m[10] * m[12];
            let b08 = m[8] * m[15] - m[11] * m[12];
            let b09 = m[9] * m[14] - m[10] * m[13];
            let b10 = m[9] * m[15] - m[11] * m[13];
            let b11 = m[10] * m[15] - m[11] * m[14];
            let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
            if det.abs() < 1.0e-12 {
                return Self::IDENTITY;
            }
            let inv = 1.0 / det;
            Self {
                m: [
                    (m[5] * b11 - m[6] * b10 + m[7] * b09) * inv,
                    (-m[1] * b11 + m[2] * b10 - m[3] * b09) * inv,
                    (m[13] * b05 - m[14] * b04 + m[15] * b03) * inv,
                    (-m[9] * b05 + m[10] * b04 - m[11] * b03) * inv,
                    (-m[4] * b11 + m[6] * b08 - m[7] * b07) * inv,
                    (m[0] * b11 - m[2] * b08 + m[3] * b07) * inv,
                    (-m[12] * b05 + m[14] * b02 - m[15] * b01) * inv,
                    (m[8] * b05 - m[10] * b02 + m[11] * b01) * inv,
                    (m[4] * b10 - m[5] * b08 + m[7] * b06) * inv,
                    (-m[0] * b10 + m[1] * b08 - m[3] * b06) * inv,
                    (m[12] * b04 - m[13] * b02 + m[15] * b00) * inv,
                    (-m[8] * b04 + m[9] * b02 - m[11] * b00) * inv,
                    (-m[4] * b09 + m[5] * b07 - m[6] * b06) * inv,
                    (m[0] * b09 - m[1] * b07 + m[2] * b06) * inv,
                    (-m[12] * b03 + m[13] * b01 - m[14] * b00) * inv,
                    (m[8] * b03 - m[9] * b01 + m[10] * b00) * inv,
                ],
            }
        }
    }

    #[inline]
    pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    #[inline]
    pub fn smooth_step(t: f32) -> f32 {
        let c = t.clamp(0.0, 1.0);
        c * c * (3.0 - 2.0 * c)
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
        1.0 + (f + 1.0) * f1 * f1 * f1 + f * f1 * f1
    }

    #[inline]
    pub fn spline_curve(y0: f32, y1: f32, y2: f32, y3: f32, alpha: f32) -> f32 {
        let f = (y2 - y0) * 0.5;
        let f1 = (y3 - y1) * 0.5;
        let f2 = alpha * alpha;
        let f3 = alpha * f2;
        (2.0 * f3 - 3.0 * f2 + 1.0) * y1
            + (-2.0 * f3 + 3.0 * f2) * y2
            + (f3 - 2.0 * f2 + alpha) * f
            + (f3 - f2) * f1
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
        let norm: String = text
            .trim()
            .chars()
            .filter(|c| *c != '_' && *c != '-' && *c != ' ')
            .flat_map(|c| c.to_lowercase())
            .collect();
        EASING_NAMES
            .iter()
            .position(|n| n.eq_ignore_ascii_case(&norm))
    }

    fn bounce_out(x: f64) -> f64 {
        let d0 = 7.5625;
        let d1 = 2.75;
        if x < 1.0 / d1 {
            d0 * x * x
        } else if x < 2.0 / d1 {
            let d = x - 1.5 / d1;
            d0 * d * d + 0.75
        } else if x < 2.5 / d1 {
            let d = x - 2.25 / d1;
            d0 * d * d + 0.9375
        } else {
            let d = x - 2.625 / d1;
            d0 * d * d + 0.984375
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
                    -(2.0f64.powf(20.0 * x - 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin())
                        / 2.0
                } else {
                    2.0f64.powf(-20.0 * x + 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin()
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

    pub fn carry_on_lagrange(
        values: &[Vec3; 4],
        prev_ts: f32,
        next_ts: f32,
        eased: f64,
    ) -> Option<Vec3> {
        let span = next_ts - prev_ts;
        let mut p = [0.0f64; 4];
        for i in 0..4 {
            let t = prev_ts + EASING_POINTS[i] * span;
            let raw = if span == 0.0 {
                0.0
            } else {
                (t - prev_ts) / span
            };
            p[i] = raw.clamp(0.0, 1.0) as f64;
            if i > 0 && !(p[i] > p[i - 1]) {
                return None;
            }
        }
        let (mut rx, mut ry, mut rz) = (0.0, 0.0, 0.0);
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
        let q0 = Quat::from_euler_xyz(
            from.x * DEG_TO_RAD,
            from.y * DEG_TO_RAD,
            from.z * DEG_TO_RAD,
        );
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
                Self::Object(e) => Some(e),
                _ => None,
            }
        }
        pub fn as_array(&self) -> Option<&[JsonValue]> {
            match self {
                Self::Array(a) => Some(a),
                _ => None,
            }
        }
        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::String(s) => Some(s),
                _ => None,
            }
        }
        pub fn as_bool(&self) -> Option<bool> {
            match self {
                Self::Bool(b) => Some(*b),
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
        pub fn get(&self, key: &str) -> Option<&JsonValue> {
            self.as_obj()?
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v)
        }
        pub fn is_null(&self) -> bool {
            matches!(self, Self::Null)
        }
    }

    pub fn parse(src: &str) -> Result<JsonValue, String> {
        let clean = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        let mut p = Parser {
            bytes: clean.as_bytes(),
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
            while self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
            {
                self.pos += 1;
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
                b't' => self.expect_lit(b"true", JsonValue::Bool(true)),
                b'f' => self.expect_lit(b"false", JsonValue::Bool(false)),
                b'n' => self.expect_lit(b"null", JsonValue::Null),
                b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
                c => Err(format!("unexpected '{}' at {}", c as char, self.pos)),
            }
        }

        fn expect_lit(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
            if self.bytes[self.pos..].starts_with(lit) {
                self.pos += lit.len();
                Ok(val)
            } else {
                Err(format!("bad literal at {}", self.pos))
            }
        }

        fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
            self.pos += 1;
            let mut entries = Vec::new();
            self.skip_ws();
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b'}' {
                self.pos += 1;
                return Ok(JsonValue::Object(entries));
            }
            loop {
                self.skip_ws();
                if self.pos >= self.bytes.len() || self.bytes[self.pos] != b'"' {
                    return Err(format!("expected key at {}", self.pos));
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
                match self.bytes.get(self.pos) {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(JsonValue::Object(entries));
                    }
                    _ => return Err(format!("expected ',' or '}}' at {}", self.pos)),
                }
            }
        }

        fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
            self.pos += 1;
            let mut items = Vec::new();
            self.skip_ws();
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b']' {
                self.pos += 1;
                return Ok(JsonValue::Array(items));
            }
            loop {
                items.push(self.parse_value(depth)?);
                self.skip_ws();
                match self.bytes.get(self.pos) {
                    Some(b',') => self.pos += 1,
                    Some(b']') => {
                        self.pos += 1;
                        return Ok(JsonValue::Array(items));
                    }
                    _ => return Err(format!("expected ',' or ']' at {}", self.pos)),
                }
            }
        }

        fn parse_string(&mut self) -> Result<String, String> {
            self.pos += 1;
            let start = self.pos;
            let mut esc = false;
            while self.pos < self.bytes.len() {
                match self.bytes[self.pos] {
                    b'"' => {
                        let slice = &self.bytes[start..self.pos];
                        self.pos += 1;
                        if !esc {
                            return std::str::from_utf8(slice)
                                .map(str::to_owned)
                                .map_err(|e| e.to_string());
                        }
                        return Self::unescape(slice);
                    }
                    b'\\' => {
                        esc = true;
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
                        if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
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
            let raw =
                std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
            raw.parse::<f64>()
                .map_err(|e| format!("bad num '{raw}': {e}"))
        }
    }
}

// ============================================================================
// 3. Molang Expression Compiler & Evaluator
// ============================================================================

pub mod molang {
    use super::math::Vec3;
    use std::f64::consts::{E, PI};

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
        Asin,
        Acos,
        Atan,
        Atan2,
        Abs,
        Sqrt,
        Floor,
        Ceil,
        Round,
        Trunc,
        Ln,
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
        Random,
        Unknown,
    }

    impl FnCode {
        fn from_name(name: &str) -> Self {
            match name {
                "sin" => Self::Sin,
                "cos" => Self::Cos,
                "tan" => Self::Tan,
                "asin" => Self::Asin,
                "acos" => Self::Acos,
                "atan" => Self::Atan,
                "atan2" => Self::Atan2,
                "abs" => Self::Abs,
                "sqrt" => Self::Sqrt,
                "floor" => Self::Floor,
                "ceil" => Self::Ceil,
                "round" => Self::Round,
                "trunc" => Self::Trunc,
                "ln" => Self::Ln,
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
                "random" => Self::Random,
                _ => Self::Unknown,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub enum Node {
        Const(f64),
        AnimTime,
        Neg(Box<Node>),
        Not(Box<Node>),
        Bin(char, Box<Node>, Box<Node>),
        Cmp(CmpOp, Box<Node>, Box<Node>),
        Ternary(Box<Node>, Box<Node>, Box<Node>),
        Call(FnCode, Vec<Node>),
    }

    impl Node {
        pub fn eval(&self, t: f64) -> f64 {
            match self {
                Self::Const(v) => *v,
                Self::AnimTime => t,
                Self::Neg(n) => -n.eval(t),
                Self::Not(n) => {
                    if n.eval(t) == 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                }
                Self::Bin(op, l, r) => {
                    let (a, b) = (l.eval(t), r.eval(t));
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
                    let a = l.eval(t);
                    match op {
                        CmpOp::And => {
                            if a != 0.0 && r.eval(t) != 0.0 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        CmpOp::Or => {
                            if a == 0.0 && r.eval(t) == 0.0 {
                                0.0
                            } else {
                                1.0
                            }
                        }
                        _ => {
                            let b = r.eval(t);
                            let ok = match op {
                                CmpOp::Lt => a < b,
                                CmpOp::Le => a <= b,
                                CmpOp::Gt => a > b,
                                CmpOp::Ge => a >= b,
                                CmpOp::Eq => (a - b).abs() < 1.0e-9,
                                CmpOp::Ne => (a - b).abs() >= 1.0e-9,
                                _ => false,
                            };
                            if ok { 1.0 } else { 0.0 }
                        }
                    }
                }
                Self::Ternary(cond, t_br, f_br) => {
                    if cond.eval(t) != 0.0 {
                        t_br.eval(t)
                    } else {
                        f_br.eval(t)
                    }
                }
                Self::Call(code, args) => {
                    let arg = |i: usize| args.get(i).map(|n| n.eval(t)).unwrap_or(0.0);
                    match code {
                        FnCode::Sin => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).to_radians().sin()
                            }
                        }
                        FnCode::Cos => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).to_radians().cos()
                            }
                        }
                        FnCode::Tan => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).to_radians().tan()
                            }
                        }
                        FnCode::Asin => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).clamp(-1.0, 1.0).asin().to_degrees()
                            }
                        }
                        FnCode::Acos => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).clamp(-1.0, 1.0).acos().to_degrees()
                            }
                        }
                        FnCode::Atan => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).atan().to_degrees()
                            }
                        }
                        FnCode::Atan2 => arg(0).atan2(arg(1)).to_degrees(),
                        FnCode::Abs => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).abs()
                            }
                        }
                        FnCode::Sqrt => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).max(0.0).sqrt()
                            }
                        }
                        FnCode::Floor => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).floor()
                            }
                        }
                        FnCode::Ceil => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).ceil()
                            }
                        }
                        FnCode::Round => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).round_ties_even()
                            }
                        }
                        FnCode::Trunc => {
                            if args.is_empty() {
                                0.0
                            } else {
                                arg(0).trunc()
                            }
                        }
                        FnCode::Ln => {
                            if args.is_empty() {
                                0.0
                            } else {
                                let v = arg(0);
                                if v > 0.0 { v.ln() } else { 0.0 }
                            }
                        }
                        FnCode::Min => args
                            .iter()
                            .map(|n| n.eval(t))
                            .reduce(f64::min)
                            .unwrap_or(0.0),
                        FnCode::Max => args
                            .iter()
                            .map(|n| n.eval(t))
                            .reduce(f64::max)
                            .unwrap_or(0.0),
                        FnCode::Clamp => {
                            if args.len() < 3 {
                                arg(0)
                            } else {
                                arg(0).max(arg(1)).min(arg(2))
                            }
                        }
                        FnCode::Lerp => {
                            let a = arg(0);
                            a + (arg(1) - a) * arg(2)
                        }
                        FnCode::Smoothstep => {
                            let (e0, e1, x) = (arg(0), arg(1), arg(2));
                            if e1 == e0 {
                                if x < e0 { 0.0 } else { 1.0 }
                            } else {
                                let u = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                                u * u * (3.0 - 2.0 * u)
                            }
                        }
                        FnCode::Step => {
                            if arg(1) < arg(0) {
                                0.0
                            } else {
                                1.0
                            }
                        }
                        FnCode::Sign => {
                            let v = arg(0);
                            if v > 0.0 {
                                1.0
                            } else if v < 0.0 {
                                -1.0
                            } else {
                                0.0
                            }
                        }
                        FnCode::Mod => {
                            let (a, b) = (arg(0), arg(1));
                            if b == 0.0 {
                                0.0
                            } else {
                                a - b * (a / b).floor()
                            }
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
                            if arg(0) != 0.0 {
                                arg(1)
                            } else {
                                arg(2)
                            }
                        }
                        FnCode::Random => {
                            let a = arg(0);
                            let b = if args.len() >= 2 { arg(1) } else { 1.0 };
                            0.5 * (a + b)
                        }
                        FnCode::Unknown => 0.0,
                    }
                }
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct ExprProgram {
        root: Node,
    }

    impl ExprProgram {
        pub fn compile(source: &str) -> Option<Self> {
            let mut trimmed = source.trim();
            while let Some(s) = trimmed.strip_suffix(';') {
                trimmed = s.trim();
            }
            if let Some(last_semi) = trimmed.rfind(';') {
                trimmed = trimmed[last_semi + 1..].trim();
            }
            if let Some(rest) = trimmed.strip_prefix("return")
                && rest.starts_with(char::is_whitespace)
            {
                trimmed = rest.trim();
            }
            if trimmed.is_empty() {
                return None;
            }
            let mut p = ExprParser {
                src: trimmed.as_bytes(),
                pos: 0,
            };
            let root = p.parse_ternary().ok()?;
            p.skip_ws();
            (p.pos == p.src.len()).then_some(Self { root })
        }

        pub fn negated(self) -> Self {
            Self {
                root: Node::Neg(Box::new(self.root)),
            }
        }

        pub fn eval(&self, anim_time: f64) -> f64 {
            let v = self.root.eval(anim_time);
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

        pub fn evaluate(&self, base: Vec3, anim_time: f32) -> Vec3 {
            let mut out = base;
            let t = anim_time as f64;
            if let Some(ex) = &self.x {
                out.x = ex.eval(t) as f32;
            }
            if let Some(ey) = &self.y {
                out.y = ey.eval(t) as f32;
            }
            if let Some(ez) = &self.z {
                out.z = ez.eval(t) as f32;
            }
            out
        }

        pub fn mapped(&self, mx: i32, my: i32, mz: i32) -> Self {
            let comps = [&self.x, &self.y, &self.z];
            let pick = |m: i32| -> Option<ExprProgram> {
                let idx = (m.abs() - 1) as usize;
                let base = comps.get(idx).and_then(|c| (*c).clone())?;
                if m < 0 {
                    Some(base.negated())
                } else {
                    Some(base)
                }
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
            if self.pos + 1 < self.src.len()
                && self.src[self.pos] == a
                && self.src[self.pos + 1] == b
            {
                self.pos += 2;
                true
            } else {
                false
            }
        }
        fn parse_ternary(&mut self) -> Result<Node, ()> {
            let cond = self.parse_or()?;
            self.skip_ws();
            if self.match_char(b'?') {
                let t_br = self.parse_ternary()?;
                if !self.match_char(b':') {
                    return Err(());
                }
                let f_br = self.parse_ternary()?;
                return Ok(Node::Ternary(
                    Box::new(cond),
                    Box::new(t_br),
                    Box::new(f_br),
                ));
            }
            Ok(cond)
        }
        fn parse_or(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_and()?;
            while {
                self.skip_ws();
                self.match_pair(b'|', b'|')
            } {
                n = Node::Cmp(CmpOp::Or, Box::new(n), Box::new(self.parse_and()?));
            }
            Ok(n)
        }
        fn parse_and(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_eq()?;
            while {
                self.skip_ws();
                self.match_pair(b'&', b'&')
            } {
                n = Node::Cmp(CmpOp::And, Box::new(n), Box::new(self.parse_eq()?));
            }
            Ok(n)
        }
        fn parse_eq(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_rel()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'=', b'=') {
                    n = Node::Cmp(CmpOp::Eq, Box::new(n), Box::new(self.parse_rel()?));
                } else if self.match_pair(b'!', b'=') {
                    n = Node::Cmp(CmpOp::Ne, Box::new(n), Box::new(self.parse_rel()?));
                } else {
                    return Ok(n);
                }
            }
        }
        fn parse_rel(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_sum()?;
            loop {
                self.skip_ws();
                if self.match_pair(b'<', b'=') {
                    n = Node::Cmp(CmpOp::Le, Box::new(n), Box::new(self.parse_sum()?));
                } else if self.match_pair(b'>', b'=') {
                    n = Node::Cmp(CmpOp::Ge, Box::new(n), Box::new(self.parse_sum()?));
                } else if self.pos < self.src.len() && self.src[self.pos] == b'<' {
                    self.pos += 1;
                    n = Node::Cmp(CmpOp::Lt, Box::new(n), Box::new(self.parse_sum()?));
                } else if self.pos < self.src.len() && self.src[self.pos] == b'>' {
                    self.pos += 1;
                    n = Node::Cmp(CmpOp::Gt, Box::new(n), Box::new(self.parse_sum()?));
                } else {
                    return Ok(n);
                }
            }
        }
        fn parse_sum(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_term()?;
            loop {
                self.skip_ws();
                if self.match_char(b'+') {
                    n = Node::Bin('+', Box::new(n), Box::new(self.parse_term()?));
                } else if self.match_char(b'-') {
                    n = Node::Bin('-', Box::new(n), Box::new(self.parse_term()?));
                } else {
                    return Ok(n);
                }
            }
        }
        fn parse_term(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_unary()?;
            loop {
                self.skip_ws();
                if self.match_char(b'*') {
                    n = Node::Bin('*', Box::new(n), Box::new(self.parse_unary()?));
                } else if self.match_char(b'/') {
                    n = Node::Bin('/', Box::new(n), Box::new(self.parse_unary()?));
                } else {
                    return Ok(n);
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
                let inner = self.parse_ternary()?;
                if !self.match_char(b')') {
                    return Err(());
                }
                return Ok(inner);
            }
            if self.pos < self.src.len()
                && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.')
            {
                return Ok(Node::Const(self.parse_number()));
            }
            let ident = self.parse_ident().ok_or(())?;
            let mut norm = ident.trim().to_ascii_lowercase();
            if let Some(r) = norm.strip_prefix("q.") {
                norm = format!("query.{r}");
            }
            if let Some(r) = norm.strip_prefix("math.") {
                if !r.trim().is_empty() {
                    norm = r.to_string();
                }
            }
            self.skip_ws();
            if self.match_char(b'(') {
                let mut args = Vec::new();
                self.skip_ws();
                if self.pos < self.src.len() && self.src[self.pos] != b')' {
                    loop {
                        args.push(self.parse_ternary()?);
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
                "query.anim_time" | "query.animtime" | "query.life_time" | "query.lifetime" => {
                    Node::AnimTime
                }
                "pi" | "math.pi" => Node::Const(PI),
                "e" | "math.e" => Node::Const(E),
                _ => Node::Const(0.0),
            })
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
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0)
        }
        fn parse_ident(&mut self) -> Option<String> {
            self.skip_ws();
            let c0 = *self.src.get(self.pos)?;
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
    use super::math::{DEG_TO_RAD, Mat4, Quat, Vec3};
    use super::molang::{ExprProgram, VectorExpr};
    use std::collections::{BTreeMap, HashMap, HashSet};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LoopMode {
        Once,
        Loop,
        HoldOnLastFrame,
    }

    #[derive(Clone, Debug)]
    pub struct VecKeyframe {
        pub time_stamp: f32,
        pub pre: Vec3,
        pub post: Vec3,
        pub pre_expr: Option<VectorExpr>,
        pub post_expr: Option<VectorExpr>,
        pub interpolation: String,
    }

    impl VecKeyframe {
        #[inline]
        fn eval_vec(base: Vec3, expr: Option<&VectorExpr>, anim_time: f32) -> Vec3 {
            match expr {
                Some(e) if e.is_present() => e.evaluate(base, anim_time),
                _ => base,
            }
        }
        pub fn sampled_pre(&self, t: f32) -> Vec3 {
            Self::eval_vec(self.pre, self.pre_expr.as_ref(), t)
        }
        pub fn sampled_post(&self, t: f32) -> Vec3 {
            Self::eval_vec(self.post, self.post_expr.as_ref(), t)
        }
    }

    #[derive(Clone, Debug)]
    pub struct BoneTrack {
        pub bone_name: String,
        pub position: Vec<VecKeyframe>,
        pub rotation: Vec<VecKeyframe>,
        pub scale: Vec<VecKeyframe>,
    }

    #[derive(Clone, Debug)]
    pub struct AnimationClip {
        pub name: String,
        pub length: f32,
        pub loop_mode: LoopMode,
        pub tracks: HashMap<String, BoneTrack>,
        pub effects: HashSet<String>,
        pub timeline_effects: BTreeMap<i64, Vec<String>>,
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
        pub fn is_effect_active(&self, effect: &str, time: f32) -> bool {
            if self.effects.contains(effect) {
                return true;
            }
            let max_key = Self::time_key(time);
            self.timeline_effects
                .range(..=max_key)
                .any(|(_, l)| l.iter().any(|e| e == effect))
        }
        pub fn last_effect_time(&self, effect: &str, time: f32) -> Option<f32> {
            let max_key = Self::time_key(time);
            let mut found = None;
            for (k, list) in self.timeline_effects.range(..=max_key) {
                if list.iter().any(|e| e == effect) {
                    found = Some((*k as f32) / 10000.0);
                }
            }
            if found.is_none() && self.effects.contains(effect) {
                found = Some(0.0);
            }
            found
        }
        pub fn active_effects_at(&self, time: f32) -> Vec<String> {
            let mut out: Vec<String> = self.effects.iter().cloned().collect();
            for (_, list) in self.timeline_effects.range(..=Self::time_key(time)) {
                for item in list {
                    if !out.contains(item) {
                        out.push(item.clone());
                    }
                }
            }
            out
        }
    }

    struct ParsedVec {
        value: Vec3,
        expr: Option<VectorExpr>,
    }

    fn parse_vec_value(inner: &JsonValue, fallback: f32) -> ParsedVec {
        if inner.is_null() {
            return ParsedVec {
                value: Vec3::splat(fallback),
                expr: None,
            };
        }
        if let Some(s) = inner.as_f32() {
            return ParsedVec {
                value: Vec3::splat(s),
                expr: None,
            };
        }
        if let Some(s) = inner.as_str() {
            if let Some(prog) = ExprProgram::compile(s) {
                let v = prog.eval(0.0) as f32;
                let ve = VectorExpr {
                    x: Some(prog.clone()),
                    y: Some(prog.clone()),
                    z: Some(prog),
                };
                return ParsedVec {
                    value: Vec3::splat(v),
                    expr: Some(ve),
                };
            }
            return ParsedVec {
                value: Vec3::splat(fallback),
                expr: None,
            };
        }
        let Some(arr) = inner.as_array() else {
            return ParsedVec {
                value: Vec3::splat(fallback),
                expr: None,
            };
        };
        if arr.is_empty() {
            return ParsedVec {
                value: Vec3::splat(fallback),
                expr: None,
            };
        }
        if arr.len() == 1 {
            return parse_vec_value(&arr[0], fallback);
        }
        if arr.len() != 3 {
            return ParsedVec {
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
                    val.set(i, prog.eval(0.0) as f32);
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
        ParsedVec {
            value: val,
            expr: if ve.is_present() { Some(ve) } else { None },
        }
    }

    fn read_interp(el: &JsonValue) -> String {
        let lerp_mode = el
            .get("lerp_mode")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase());
        let easing_raw = el
            .get("easing")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase());
        let Some(mode) = lerp_mode.clone().or_else(|| easing_raw.clone()) else {
            return "linear".to_string();
        };
        if let Some(ref e) = easing_raw {
            if let Some(idx) = super::math::easing_named(e) {
                let base = lerp_mode.unwrap_or_else(|| "linear".to_string());
                return format!("{base}|{}", super::math::EASING_NAMES[idx]);
            }
        }
        mode
    }

    fn parse_channel(channel: Option<&JsonValue>, fallback: f32) -> Vec<VecKeyframe> {
        let Some(ch) = channel else { return Vec::new() };
        if ch.is_null() {
            return Vec::new();
        }

        if ch.as_array().is_some() || ch.as_f32().is_some() || ch.as_str().is_some() {
            let v = parse_vec_value(ch, fallback);
            return vec![VecKeyframe {
                time_stamp: 0.0,
                pre: v.value,
                post: v.value,
                pre_expr: v.expr.clone(),
                post_expr: v.expr,
                interpolation: "linear".to_string(),
            }];
        }

        let Some(entries) = ch.as_obj() else {
            return Vec::new();
        };
        let mut by_time: BTreeMap<i64, VecKeyframe> = BTreeMap::new();
        for (t_str, val) in entries {
            let Ok(t) = t_str.trim().parse::<f32>() else {
                continue;
            };
            let kf = if val.as_obj().is_some() {
                let pre_el = val.get("pre").filter(|v| !v.is_null());
                let post_el = val.get("post").filter(|v| !v.is_null());
                let vec_el = val.get("vector").filter(|v| !v.is_null());
                let pre = pre_el
                    .or(post_el)
                    .or(vec_el)
                    .map(|v| parse_vec_value(v, fallback))
                    .unwrap_or_else(|| parse_vec_value(val, fallback));
                let post = post_el
                    .or(pre_el)
                    .or(vec_el)
                    .map(|v| parse_vec_value(v, fallback))
                    .unwrap_or_else(|| parse_vec_value(val, fallback));
                VecKeyframe {
                    time_stamp: t,
                    pre: pre.value,
                    post: post.value,
                    pre_expr: pre.expr,
                    post_expr: post.expr,
                    interpolation: read_interp(val),
                }
            } else {
                let v = parse_vec_value(val, fallback);
                VecKeyframe {
                    time_stamp: t,
                    pre: v.value,
                    post: v.value,
                    pre_expr: v.expr.clone(),
                    post_expr: v.expr,
                    interpolation: "linear".to_string(),
                }
            };
            by_time.insert(AnimationClip::time_key(t), kf);
        }
        by_time.into_values().collect()
    }

    fn parse_bone_track(bone_name: &str, data: &JsonValue) -> BoneTrack {
        BoneTrack {
            bone_name: bone_name.to_string(),
            position: parse_channel(data.get("position"), 0.0),
            rotation: parse_channel(data.get("rotation"), 0.0),
            scale: parse_channel(data.get("scale"), 1.0),
        }
    }

    fn collect_effects(el: &JsonValue, out: &mut Vec<String>) {
        if let Some(s) = el.as_str() {
            for p in s.split([';', '\n']) {
                let t = p.trim();
                if !t.is_empty() {
                    out.push(t.to_ascii_lowercase());
                }
            }
        } else if let Some(arr) = el.as_array() {
            for i in arr {
                collect_effects(i, out);
            }
        } else if let Some(obj) = el.as_obj() {
            for (_, v) in obj {
                collect_effects(v, out);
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
                let l = s.trim().to_ascii_lowercase();
                if l == "hold_on_last_frame" {
                    LoopMode::HoldOnLastFrame
                } else if l == "loop" || l == "true" {
                    LoopMode::Loop
                } else {
                    LoopMode::Once
                }
            }
            _ => LoopMode::Once,
        };
        let mut tracks = HashMap::new();
        if let Some(bones) = anim_data.get("bones").and_then(|v| v.as_obj()) {
            for (bname, bval) in bones {
                if bval.as_obj().is_some() {
                    tracks.insert(bname.clone(), parse_bone_track(bname, bval));
                }
            }
        }
        let mut effects = HashSet::new();
        for k in ["effects", "effect", "events", "event"] {
            if let Some(el) = anim_data.get(k) {
                let mut l = Vec::new();
                collect_effects(el, &mut l);
                effects.extend(l);
            }
        }
        let mut timeline_effects: BTreeMap<i64, Vec<String>> = BTreeMap::new();
        if let Some(tl) = anim_data.get("timeline").and_then(|v| v.as_obj()) {
            for (t_str, val) in tl {
                let t = t_str.trim().parse::<f32>().unwrap_or(0.0);
                let mut l = Vec::new();
                collect_effects(val, &mut l);
                if !l.is_empty() {
                    timeline_effects
                        .entry(AnimationClip::time_key(t))
                        .or_default()
                        .extend(l);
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
        }
    }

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
        pub pivot: Vec3,
        /// Parent-relative offset in Bedrock->Three/view coordinates (`disp(p) = [-p.x, p.y, p.z]`) in model units (1/16 block).
        pub base_pos: Vec3,
        /// Raw Bedrock bind rotation in degrees `[rx, ry, rz]`.
        pub bind_rot_deg: Vec3,
        /// View-space bind rotation in radians `[-rx, -ry, rz]`.
        pub base_rot_rad: Vec3,
        pub base_scale: Vec3,
    }

    #[derive(Clone, Debug, Default)]
    pub struct GeoRig {
        pub bones: HashMap<String, GeoBone>,
    }

    impl GeoRig {
        #[inline]
        pub fn disp_vec(p: Vec3) -> Vec3 {
            Vec3::new(-p.x, p.y, p.z)
        }

        #[inline]
        fn disp(p: Vec3) -> Vec3 {
            Self::disp_vec(p)
        }

        pub fn chain_bind_rot(&self, chain: &[&str]) -> Mat4 {
            let mut rot = Mat4::IDENTITY;
            for &bname in chain {
                let Some(b) = self.bones.get(bname) else {
                    continue;
                };
                rot = rot
                    .rotate_z(b.base_rot_rad.z)
                    .rotate_y(b.base_rot_rad.y)
                    .rotate_x(b.base_rot_rad.x);
            }
            rot
        }

        pub fn parse_geo_json(src: &str) -> Result<Self, String> {
            let root = super::json::parse(src)?;
            let geos = root
                .get("minecraft:geometry")
                .and_then(|v| v.as_array())
                .ok_or("missing geometry")?;
            let first = geos.first().ok_or("empty geometry")?;
            let bones_arr = first
                .get("bones")
                .and_then(|v| v.as_array())
                .ok_or("missing bones")?;
            let mut raw_pivots: HashMap<String, Vec3> = HashMap::new();
            for b in bones_arr {
                if let Some(name) = b.get("name").and_then(|v| v.as_str()) {
                    raw_pivots.insert(name.to_string(), Self::read_vec3(b.get("pivot")));
                }
            }
            let mut bones = HashMap::new();
            for b in bones_arr {
                let Some(name) = b.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let parent = b.get("parent").and_then(|v| v.as_str()).map(str::to_owned);
                let piv = raw_pivots.get(name).copied().unwrap_or(Vec3::ZERO);
                let rot_deg = Self::read_vec3(b.get("rotation"));
                let pd = Self::disp(piv);
                let ppd = parent
                    .as_deref()
                    .and_then(|p| raw_pivots.get(p))
                    .copied()
                    .map(Self::disp)
                    .unwrap_or(Vec3::ZERO);
                let base_pos = Vec3::new(pd.x - ppd.x, pd.y - ppd.y, pd.z - ppd.z);
                let base_rot_rad = Vec3::new(-rot_deg.x, -rot_deg.y, rot_deg.z).mul(DEG_TO_RAD);
                bones.insert(
                    name.to_string(),
                    GeoBone {
                        name: name.to_string(),
                        parent,
                        pivot: piv,
                        base_pos,
                        bind_rot_deg: rot_deg,
                        base_rot_rad,
                        base_scale: Vec3::ONE,
                    },
                );
            }
            Ok(Self { bones })
        }

        /// Computes the camera-relative delta matrix `W_anim * W_bind^-1` (in blocks, 1/16 model scale)
        /// by walking the Bedrock bone chain from `body` down to `target_bone`.
        /// Falls back gracefully if `GeoRig` has no bones (e.g. unit tests without geo JSON).
        pub fn chain_delta(
            &self,
            chain: &[&str],
            pos_rot_scl: &[Option<(Vec3, Vec3, Vec3)>],
        ) -> Mat4 {
            let mut w_bind = Mat4::IDENTITY;
            let mut w_anim = Mat4::IDENTITY;
            for (i, &bname) in chain.iter().enumerate() {
                let (base_pos, bind_deg) = if let Some(b) = self.bones.get(bname) {
                    (b.base_pos, b.bind_rot_deg)
                } else {
                    (Vec3::ZERO, Vec3::ZERO)
                };
                let bind_rad = Vec3::new(-bind_deg.x, -bind_deg.y, bind_deg.z).mul(DEG_TO_RAD);
                let l_bind = Mat4::from_translation(base_pos.mul(0.0625))
                    .rotate_z(bind_rad.z)
                    .rotate_y(bind_rad.y)
                    .rotate_x(bind_rad.x);

                let (pos, rot_deg, scl) = pos_rot_scl.get(i).and_then(|x| *x).unwrap_or((
                    Vec3::ZERO,
                    Vec3::ZERO,
                    Vec3::ONE,
                ));
                let disp_pos = Self::disp(pos);
                let anim_rad = Vec3::new(
                    -(bind_deg.x + rot_deg.x),
                    -(bind_deg.y + rot_deg.y),
                    bind_deg.z + rot_deg.z,
                )
                .mul(DEG_TO_RAD);
                let l_anim = Mat4::from_translation(base_pos.add(disp_pos).mul(0.0625))
                    .rotate_z(anim_rad.z)
                    .rotate_y(anim_rad.y)
                    .rotate_x(anim_rad.x)
                    .scale(scl);

                w_bind = w_bind.mul(l_bind);
                w_anim = w_anim.mul(l_anim);
            }
            w_anim.mul(w_bind.invert())
        }

        pub fn chain_rot_and_translation(
            &self,
            chain: &[&str],
            pos_rot_scl: &[Option<(Vec3, Vec3, Vec3)>],
        ) -> (Vec3, Mat4) {
            let mut r_bind = Mat4::IDENTITY;
            let mut r_anim = Mat4::IDENTITY;
            let mut t_cam = Vec3::ZERO;
            for (i, &bname) in chain.iter().enumerate() {
                let bind_deg = self
                    .bones
                    .get(bname)
                    .map(|b| b.bind_rot_deg)
                    .unwrap_or(Vec3::ZERO);
                let bind_rad = Vec3::new(-bind_deg.x, -bind_deg.y, bind_deg.z).mul(DEG_TO_RAD);
                let (pos, rot_deg, _scl) = pos_rot_scl.get(i).and_then(|x| *x).unwrap_or((
                    Vec3::ZERO,
                    Vec3::ZERO,
                    Vec3::ONE,
                ));
                t_cam = t_cam.add(r_anim.transform_point(Self::disp_vec(pos).mul(0.0625)));
                let anim_rad = Vec3::new(
                    -(bind_deg.x + rot_deg.x),
                    -(bind_deg.y + rot_deg.y),
                    bind_deg.z + rot_deg.z,
                )
                .mul(DEG_TO_RAD);
                r_bind = r_bind
                    .rotate_z(bind_rad.z)
                    .rotate_y(bind_rad.y)
                    .rotate_x(bind_rad.x);
                r_anim = r_anim
                    .rotate_z(anim_rad.z)
                    .rotate_y(anim_rad.y)
                    .rotate_x(anim_rad.x);
            }
            (t_cam, r_anim.mul(r_bind.invert()))
        }

        fn read_vec3(val: Option<&JsonValue>) -> Vec3 {
            let Some(arr) = val.and_then(|v| v.as_array()) else {
                return Vec3::ZERO;
            };
            if arr.len() != 3 {
                return Vec3::ZERO;
            }
            Vec3::new(
                arr[0].as_f32().unwrap_or(0.0),
                arr[1].as_f32().unwrap_or(0.0),
                arr[2].as_f32().unwrap_or(0.0),
            )
        }
    }
}

// ============================================================================
// 5. PoseHandler & Keyframe Sampling
// ============================================================================

pub mod pose {
    use super::clip::{AnimationClip, BoneTrack, GeoBone, VecKeyframe};
    use super::math::{self, DEG_TO_RAD, Mat4, Quat, RAD_TO_DEG, Vec3};
    use std::collections::HashMap;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Arm {
        Left,
        Right,
    }
    impl Arm {
        pub fn opposite(self) -> Self {
            match self {
                Self::Left => Self::Right,
                Self::Right => Self::Left,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Sample {
        pub pos: Vec3,
        pub rot_deg: Vec3,
        pub rot: Quat,
        pub scl: Vec3,
    }

    impl Default for Sample {
        fn default() -> Self {
            Self {
                pos: Vec3::ZERO,
                rot_deg: Vec3::ZERO,
                rot: Quat::IDENTITY,
                scl: Vec3::ONE,
            }
        }
    }

    impl Sample {
        #[inline]
        pub fn view_quat_from_bedrock_deg(rot_deg: Vec3) -> Quat {
            Quat::from_euler_zyx(
                rot_deg.z * DEG_TO_RAD,
                -rot_deg.y * DEG_TO_RAD,
                -rot_deg.x * DEG_TO_RAD,
            )
        }

        pub fn mirrored_x(&self) -> Self {
            let mirrored_deg = Vec3::new(self.rot_deg.x, -self.rot_deg.y, -self.rot_deg.z);
            Self {
                pos: Vec3::new(-self.pos.x, self.pos.y, self.pos.z),
                rot_deg: mirrored_deg,
                rot: Self::view_quat_from_bedrock_deg(mirrored_deg),
                scl: self.scl,
            }
        }

        pub fn blend(&self, to: &Self, t: f32) -> Self {
            let t = t.clamp(0.0, 1.0);
            // Per-axis shortest path: clips such as `attack_3` end at e.g. -360 deg (a full flourish). A plain lerp
            // to the rest pose would replay that whole turn backwards during blend-in/out.
            let shortest = |a: f32, b: f32| {
                let d = b - a;
                a + (d - 360.0 * (d / 360.0).round()) * t
            };
            let rot_deg = Vec3::new(
                shortest(self.rot_deg.x, to.rot_deg.x),
                shortest(self.rot_deg.y, to.rot_deg.y),
                shortest(self.rot_deg.z, to.rot_deg.z),
            );
            Self {
                pos: self.pos.lerp(to.pos, t),
                rot_deg,
                rot: self.rot.slerp(to.rot, t),
                scl: self.scl.lerp(to.scl, t),
            }
        }

        pub fn to_local_matrix(&self, bone: &GeoBone) -> Mat4 {
            let disp_pos = Vec3::new(-self.pos.x, self.pos.y, self.pos.z);
            let rx = -(bone.bind_rot_deg.x + self.rot_deg.x) * DEG_TO_RAD;
            let ry = -(bone.bind_rot_deg.y + self.rot_deg.y) * DEG_TO_RAD;
            let rz = (bone.bind_rot_deg.z + self.rot_deg.z) * DEG_TO_RAD;
            Mat4::from_translation(bone.base_pos.add(disp_pos))
                .rotate_z(rz)
                .rotate_y(ry)
                .rotate_x(rx)
                .scale(bone.base_scale.mul_vec(self.scl))
        }
    }

    const BLEND_OUT_SECONDS: f32 = 0.22;
    const BLEND_IN_SECONDS: f32 = 0.14;
    const SEQUENCE_CROSSFADE_SECONDS: f32 = 0.08;

    #[derive(Clone, Debug)]
    pub struct PoseHandler {
        pub current_clip: Option<AnimationClip>,
        pub next_loop: Option<AnimationClip>,
        pub current_time: f32,
        pub prev_time: f32,
        pub expression_time: f32,
        pub prev_expression_time: f32,
        pub is_playing: bool,
        pub force_loop: bool,
        pub stop_after_current: bool,
        pub hold_on_last_frame: bool,
        pub speed_multiplier: f32,
        pub timeline_speed_scale: f32,
        pub active_arm: Option<Arm>,
        pub blend_remaining: f32,
        pub prev_blend_remaining: f32,
        pub blend_in_remaining: f32,
        pub prev_blend_in_remaining: f32,
        pub blend_in_duration: f32,
        pub blend_from: HashMap<String, Sample>,
        pub blend_in_from: HashMap<String, Sample>,
        pub blend_in_active: bool,
    }

    impl Default for PoseHandler {
        fn default() -> Self {
            Self {
                current_clip: None,
                next_loop: None,
                current_time: 0.0,
                prev_time: 0.0,
                expression_time: 0.0,
                prev_expression_time: 0.0,
                is_playing: false,
                force_loop: false,
                stop_after_current: false,
                hold_on_last_frame: false,
                speed_multiplier: 1.0,
                timeline_speed_scale: 1.0,
                active_arm: None,
                blend_remaining: 0.0,
                prev_blend_remaining: 0.0,
                blend_in_remaining: 0.0,
                prev_blend_in_remaining: 0.0,
                blend_in_duration: BLEND_IN_SECONDS,
                blend_from: HashMap::new(),
                blend_in_from: HashMap::new(),
                blend_in_active: false,
            }
        }
    }

    impl PoseHandler {
        pub fn play(
            &mut self,
            clip: AnimationClip,
            speed_multiplier: f32,
            skip_blend_in: bool,
            hold: bool,
        ) {
            self.hold_on_last_frame = hold;
            self.current_clip = Some(clip);
            self.next_loop = None;
            self.current_time = 0.0;
            self.prev_time = 0.0;
            self.expression_time = 0.0;
            self.prev_expression_time = 0.0;
            self.speed_multiplier = speed_multiplier.max(0.01);
            self.is_playing = true;
            self.stop_after_current = false;
            self.blend_remaining = 0.0;
            self.prev_blend_remaining = 0.0;
            self.blend_from.clear();
            if skip_blend_in {
                self.blend_in_remaining = 0.0;
                self.prev_blend_in_remaining = 0.0;
                self.blend_in_duration = BLEND_IN_SECONDS;
                self.blend_in_active = false;
                self.blend_in_from.clear();
            } else {
                self.blend_in_duration = BLEND_IN_SECONDS;
                self.blend_in_remaining = BLEND_IN_SECONDS;
                self.prev_blend_in_remaining = BLEND_IN_SECONDS;
            }
        }

        pub fn play_with_blend_from_current(
            &mut self,
            clip: AnimationClip,
            speed_multiplier: f32,
            hold: bool,
            partial: f32,
        ) {
            let captured = self.capture_current(partial);
            self.play(clip, speed_multiplier, false, hold);
            if !captured.is_empty() {
                self.blend_in_from = captured;
                self.blend_in_active = true;
            }
        }

        pub fn stop_with_blend_out(&mut self, partial: f32) {
            self.next_loop = None;
            if !self.is_playing {
                return;
            }
            self.blend_from = self.capture_current(partial);
            self.is_playing = false;
            self.hold_on_last_frame = false;
            self.force_loop = false;
            self.blend_remaining = BLEND_OUT_SECONDS;
            self.prev_blend_remaining = BLEND_OUT_SECONDS;
        }

        pub fn step(&mut self, base_dt: f32, animation_speed: f32) {
            if self.blend_remaining > 0.0 {
                self.prev_blend_remaining = self.blend_remaining;
                self.blend_remaining = (self.blend_remaining - base_dt).max(0.0);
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

            let tl_speed = resolve_timeline_speed(clip, self.current_time).unwrap_or(1.0);
            let eff_speed = animation_speed.max(0.05)
                * self.speed_multiplier
                * tl_speed
                * self.timeline_speed_scale;

            let delta = base_dt * eff_speed;
            if self.blend_in_remaining > 0.0 {
                self.prev_blend_in_remaining = self.blend_in_remaining;
                self.blend_in_remaining = (self.blend_in_remaining - base_dt).max(0.0);
                if self.blend_in_remaining == 0.0 {
                    self.blend_in_active = false;
                    self.blend_in_from.clear();
                }
            }

            self.prev_time = self.current_time;
            self.current_time += delta;
            self.prev_expression_time = self.expression_time;
            self.expression_time += delta;

            let looping = (clip.is_loop() || self.force_loop) && !self.stop_after_current;
            if clip.length > 0.0 && self.current_time >= clip.length {
                if let Some(next_clip) = self.next_loop.take() {
                    let overshoot = (self.current_time - clip.length).max(0.0);
                    let mut captured = HashMap::new();
                    for (n, tr) in &clip.tracks {
                        captured.insert(
                            n.clone(),
                            sample_track(tr, clip.length, self.expression_time, clip),
                        );
                    }
                    self.hold_on_last_frame = false;
                    self.force_loop = next_clip.is_loop() || !self.stop_after_current;
                    let next_len = next_clip.length;
                    let wrapped = if next_len > 0.0 {
                        overshoot % next_len
                    } else {
                        0.0
                    };
                    self.current_clip = Some(next_clip);
                    self.current_time = wrapped;
                    self.prev_time = wrapped;
                    self.expression_time = wrapped;
                    self.prev_expression_time = wrapped;
                    self.blend_in_from = captured;
                    self.blend_in_active = !self.blend_in_from.is_empty();
                    self.blend_in_duration = SEQUENCE_CROSSFADE_SECONDS;
                    self.blend_in_remaining = SEQUENCE_CROSSFADE_SECONDS;
                    self.prev_blend_in_remaining = SEQUENCE_CROSSFADE_SECONDS;
                } else if looping {
                    self.current_time %= clip.length;
                    self.prev_time = self.current_time;
                    self.expression_time = self.current_time;
                    self.prev_expression_time = self.current_time;
                } else if self.hold_on_last_frame {
                    self.current_time = clip.length;
                    self.prev_time = clip.length;
                } else {
                    let mut tail = HashMap::new();
                    for (n, tr) in &clip.tracks {
                        tail.insert(
                            n.clone(),
                            sample_track(tr, clip.length, self.expression_time, clip),
                        );
                    }
                    self.blend_from = tail;
                    self.current_time = clip.length;
                    self.prev_time = clip.length;
                    self.is_playing = false;
                    self.blend_remaining = BLEND_OUT_SECONDS;
                    self.prev_blend_remaining = BLEND_OUT_SECONDS;
                }
            } else if clip.length <= 0.0
                && !looping
                && !self.hold_on_last_frame
                && self.current_time > 0.0
            {
                if let Some(next_clip) = self.next_loop.take() {
                    self.hold_on_last_frame = false;
                    self.force_loop = true;
                    self.current_clip = Some(next_clip);
                    self.current_time = 0.0;
                    self.prev_time = 0.0;
                    self.expression_time = 0.0;
                    self.prev_expression_time = 0.0;
                } else {
                    self.is_playing = false;
                }
            }
        }

        pub fn sample_bone(&self, bone_name: &str, _partial: f32) -> Option<Sample> {
            if self.is_playing {
                let clip = self.current_clip.as_ref()?;
                let track = clip.tracks.get(bone_name)?;
                let mut cur = sample_track(track, self.current_time, self.expression_time, clip);
                if self.blend_in_remaining > 0.0 {
                    let dur = self.blend_in_duration.max(1.0e-4);
                    let raw_t = 1.0 - (self.blend_in_remaining / dur).clamp(0.0, 1.0);
                    let eased = math::smooth_step(raw_t);
                    if self.blend_in_active {
                        let from = self
                            .blend_in_from
                            .get(bone_name)
                            .cloned()
                            .unwrap_or_default();
                        cur = from.blend(&cur, eased);
                    } else {
                        cur = Sample::default().blend(&cur, eased);
                    }
                }
                Some(cur)
            } else if self.blend_remaining > 0.0 {
                let from = self.blend_from.get(bone_name)?;
                let progress = 1.0 - (self.blend_remaining / BLEND_OUT_SECONDS).clamp(0.0, 1.0);
                Some(from.blend(&Sample::default(), math::smooth_step(progress)))
            } else {
                None
            }
        }

        pub fn resolve_bone_arm(bone_name: &str) -> Option<Arm> {
            let is_l = bone_name.starts_with("left_") || bone_name.ends_with("_left");
            let is_r = bone_name.starts_with("right_") || bone_name.ends_with("_right");
            match (is_l, is_r) {
                (true, false) => Some(Arm::Left),
                (false, true) => Some(Arm::Right),
                _ => None,
            }
        }

        pub fn opposite_bone_name(bone_name: &str) -> String {
            if let Some(rest) = bone_name.strip_prefix("left_") {
                format!("right_{rest}")
            } else if let Some(rest) = bone_name.strip_prefix("right_") {
                format!("left_{rest}")
            } else if let Some(stem) = bone_name.strip_suffix("_left") {
                format!("{stem}_right")
            } else if let Some(stem) = bone_name.strip_suffix("_right") {
                format!("{stem}_left")
            } else {
                bone_name.to_owned()
            }
        }

        pub fn is_known_asymmetric_dual_clip(name: &str) -> bool {
            matches!(
                name,
                "attack_2"
                    | "sword_inspect_old"
                    | "throw_item"
                    | "use_bow_shoot_right"
                    | "use_bow_shoot_left"
                    | "use_trident_throw_riptide"
                    | "use_crossbow_shot"
                    | "pet_inspect"
                    | "hamster_pet"
            )
        }

        pub fn is_dual_handed_at(clip: &AnimationClip, time: f32, offhand_has_item: bool) -> bool {
            let explicit_dual = clip.is_effect_active("dual_handed", time)
                || (offhand_has_item && clip.is_effect_active("dual_handed_if_has_off_item", time))
                || Self::is_known_asymmetric_dual_clip(&clip.name);
            if !explicit_dual {
                return false;
            }
            let has_both = (clip.tracks.contains_key("right_arm")
                && clip.tracks.contains_key("left_arm"))
                || clip.is_effect_active("dual_handed", time);
            if !has_both {
                return false;
            }
            if !offhand_has_item {
                return true;
            }
            let start_t = clip
                .last_effect_time("start_here_if_off_hand_item", time)
                .or_else(|| clip.last_effect_time("start_if_offhand_item", time));
            let stop_t = clip.last_effect_time("stop_if_offhand_item", time);
            match (start_t, stop_t) {
                (None, Some(_)) => false,
                (Some(s), Some(e)) => s > e,
                _ => true,
            }
        }

        pub fn is_dual_handed_now(&self, offhand_has_item: bool, _partial: f32) -> bool {
            let Some(clip) = self.current_clip.as_ref() else {
                return false;
            };
            if !self.is_playing && self.blend_remaining <= 0.0 {
                return false;
            }
            Self::is_dual_handed_at(clip, self.current_time, offhand_has_item)
        }

        /// Samples `bone_name` respecting arm ownership (`active_arm`), explicit `dual_handed` /
        /// `stop_if_offhand_item` timeline gating, and X-mirroring when retargeting single-sided
        /// (`RightOnly` / `LeftOnly`) clips onto the acting arm.
        pub fn sample_bone_for_arm(
            &self,
            bone_name: &str,
            target_arm: Arm,
            offhand_has_item: bool,
            partial: f32,
        ) -> Option<Sample> {
            let clip = self.current_clip.as_ref()?;
            if !self.is_playing && self.blend_remaining <= 0.0 {
                return None;
            }
            let bone_arm = Self::resolve_bone_arm(bone_name);
            if let (Some(owner), Some(b_arm)) = (self.active_arm, bone_arm) {
                if owner != b_arm
                    && !Self::is_dual_handed_at(clip, self.current_time, offhand_has_item)
                {
                    return None;
                }
            }

            if clip.tracks.contains_key(bone_name) {
                return self.sample_bone(bone_name, partial);
            }

            // Mirror single-sided animation tracks onto the active arm if authored on the opposite side
            if bone_arm.is_some() && self.active_arm == Some(target_arm) {
                let opp = Self::opposite_bone_name(bone_name);
                if opp != bone_name && clip.tracks.contains_key(&opp) {
                    return self.sample_bone(&opp, partial).map(|s| s.mirrored_x());
                }
            }
            None
        }

        fn capture_current(&self, partial: f32) -> HashMap<String, Sample> {
            let mut out = HashMap::new();
            if let Some(c) = self.current_clip.as_ref() {
                for b in c.tracks.keys() {
                    if let Some(owner) = self.active_arm
                        && let Some(b_arm) = Self::resolve_bone_arm(b)
                        && owner != b_arm
                        && !Self::is_dual_handed_at(c, self.current_time, false)
                    {
                        continue;
                    }
                    if let Some(s) = self.sample_bone(b, partial) {
                        out.insert(b.clone(), s);
                    }
                }
            }
            out
        }
    }

    fn resolve_timeline_speed(clip: &AnimationClip, time: f32) -> Option<f32> {
        let mut found = None;
        for eff in clip.active_effects_at(time) {
            if let Some(rest) = eff.strip_prefix("anim_speed_") {
                let clean: String = rest
                    .chars()
                    .take_while(|c| {
                        c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-' || *c == '+'
                    })
                    .map(|c| if c == ',' { '.' } else { c })
                    .collect();
                if let Ok(v) = clean.parse::<f32>()
                    && v > 0.0
                {
                    found = Some(v.clamp(0.05, 10.0));
                }
            }
        }
        found
    }

    fn norm_interp(s: &str) -> &str {
        let t = s.trim();
        t.split('|').next().unwrap_or(t)
    }

    fn interp_curve(prev: &VecKeyframe, next: &VecKeyframe) -> Option<usize> {
        let idx = next.interpolation.find('|')?;
        math::easing_named(&next.interpolation[idx + 1..])
    }

    fn uses_catmull(prev: &VecKeyframe, next: &VecKeyframe) -> bool {
        norm_interp(&prev.interpolation).eq_ignore_ascii_case("catmullrom")
            || norm_interp(&next.interpolation).eq_ignore_ascii_case("catmullrom")
    }

    fn find_segment(keys: &[VecKeyframe], time: f32) -> Option<(usize, usize)> {
        let n = keys.len();
        if n == 0 {
            return None;
        }
        if n == 1 || time <= keys[0].time_stamp {
            return Some((0, 0));
        }
        if time >= keys[n - 1].time_stamp {
            return Some((n - 1, n - 1));
        }
        let mut i = 0;
        while i < n - 2 && keys[i + 1].time_stamp <= time {
            i += 1;
        }
        Some((i, i + 1))
    }

    fn sample_vec_channel(keys: &[VecKeyframe], time: f32, eval_time: f32, fallback: Vec3) -> Vec3 {
        let Some((i0, i1)) = find_segment(keys, time) else {
            return fallback;
        };
        if i0 == i1 {
            return keys[i0].sampled_post(eval_time);
        }
        let k0 = &keys[i0];
        let k1 = &keys[i1];
        let span = k1.time_stamp - k0.time_stamp;
        let raw_alpha = if span <= 1.0e-6 {
            0.0
        } else {
            ((time - k0.time_stamp) / span).clamp(0.0, 1.0)
        };
        let alpha = if let Some(curve) = interp_curve(k0, k1) {
            math::key_ease(curve, raw_alpha as f64) as f32
        } else {
            raw_alpha
        };
        let v0 = k0.sampled_post(eval_time);
        let v1 = k1.sampled_pre(eval_time);
        if uses_catmull(k0, k1) {
            let vp = if i0 > 0 {
                keys[i0 - 1].sampled_post(eval_time)
            } else {
                v0
            };
            let vn = if i1 + 1 < keys.len() {
                keys[i1 + 1].sampled_pre(eval_time)
            } else {
                v1
            };
            return Vec3::new(
                math::spline_curve(vp.x, v0.x, v1.x, vn.x, alpha),
                math::spline_curve(vp.y, v0.y, v1.y, vn.y, alpha),
                math::spline_curve(vp.z, v0.z, v1.z, vn.z, alpha),
            );
        }
        v0.lerp(v1, alpha)
    }

    fn sample_rot_channel(keys: &[VecKeyframe], time: f32, eval_time: f32) -> Vec3 {
        let Some((i0, i1)) = find_segment(keys, time) else {
            return Vec3::ZERO;
        };
        if i0 == i1 {
            return keys[i0].sampled_post(eval_time);
        }
        let k0 = &keys[i0];
        let k1 = &keys[i1];
        let span = k1.time_stamp - k0.time_stamp;
        let raw_alpha = if span <= 1.0e-6 {
            0.0
        } else {
            ((time - k0.time_stamp) / span).clamp(0.0, 1.0)
        };
        let alpha = if let Some(curve) = interp_curve(k0, k1) {
            math::key_ease(curve, raw_alpha as f64) as f32
        } else {
            raw_alpha
        };
        let v0 = k0.sampled_post(eval_time);
        let v1 = k1.sampled_pre(eval_time);
        let s0 = norm_interp(&k0.interpolation);
        let s1 = norm_interp(&k1.interpolation);

        let quat_e =
            |e: Vec3| Quat::from_euler_xyz(e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD);
        if s0.eq_ignore_ascii_case("spherical_squad") || s1.eq_ignore_ascii_case("spherical_squad")
        {
            let vp = if i0 > 0 {
                keys[i0 - 1].sampled_post(eval_time)
            } else {
                v0
            };
            let vn = if i1 + 1 < keys.len() {
                keys[i1 + 1].sampled_pre(eval_time)
            } else {
                v1
            };
            return Quat::squad(quat_e(vp), quat_e(v0), quat_e(v1), quat_e(vn), alpha)
                .to_euler_xyz()
                .mul(RAD_TO_DEG);
        }
        if s0.eq_ignore_ascii_case("spherical_linear")
            || s1.eq_ignore_ascii_case("spherical_linear")
        {
            return quat_e(v0)
                .slerp(quat_e(v1), alpha)
                .to_euler_xyz()
                .mul(RAD_TO_DEG);
        }
        if uses_catmull(k0, k1) {
            let vp = if i0 > 0 {
                keys[i0 - 1].sampled_post(eval_time)
            } else {
                v0
            };
            let vn = if i1 + 1 < keys.len() {
                keys[i1 + 1].sampled_pre(eval_time)
            } else {
                v1
            };
            return Vec3::new(
                math::spline_curve(vp.x, v0.x, v1.x, vn.x, alpha),
                math::spline_curve(vp.y, v0.y, v1.y, vn.y, alpha),
                math::spline_curve(vp.z, v0.z, v1.z, vn.z, alpha),
            );
        }
        v0.lerp(v1, alpha)
    }

    pub fn sample_track(
        track: &BoneTrack,
        time: f32,
        eval_time: f32,
        _clip: &AnimationClip,
    ) -> Sample {
        let pos = sample_vec_channel(&track.position, time, eval_time, Vec3::ZERO);
        let rot_deg = sample_rot_channel(&track.rotation, time, eval_time);
        let rot = Sample::view_quat_from_bedrock_deg(rot_deg);
        let scl = sample_vec_channel(&track.scale, time, eval_time, Vec3::ONE);
        Sample {
            pos,
            rot_deg,
            rot,
            scl,
        }
    }
}

// ============================================================================
// 6. Camera Animation State
// ============================================================================

pub mod camera {
    use super::clip::GeoBone;
    use super::math::{Mat4, RAD_TO_DEG, Vec3};
    use super::pose::Sample;

    #[derive(Clone, Copy, Debug, Default)]
    pub struct CameraAnimState {
        pub offset: Vec3,
        pub pitch_deg: f32,
        pub yaw_deg: f32,
        pub roll_deg: f32,
        pub active: bool,
    }

    impl CameraAnimState {
        pub fn clear(&mut self) {
            *self = Self::default();
        }

        pub fn update_from_sample(&mut self, enabled: bool, sample: Option<&Sample>) {
            if !enabled {
                self.clear();
                return;
            }
            let Some(s) = sample else {
                self.clear();
                return;
            };
            let offset = Vec3::new(-s.pos.x, s.pos.y, s.pos.z).mul(0.0625);
            self.offset = offset;
            self.pitch_deg = -s.rot_deg.x;
            self.yaw_deg = -s.rot_deg.y;
            self.roll_deg = s.rot_deg.z;
            self.active = offset.length_sq() > 1.0e-5
                || self.pitch_deg.abs() > 0.01
                || self.yaw_deg.abs() > 0.01
                || self.roll_deg.abs() > 0.01;
        }

        pub fn update_from_bone(
            &mut self,
            enabled: bool,
            bone: Option<&GeoBone>,
            explicit: Option<Mat4>,
        ) {
            if !enabled {
                self.clear();
                return;
            }
            let (Some(b), Some(exp)) = (bone, explicit) else {
                self.clear();
                return;
            };
            let base = Mat4::from_translation(b.base_pos)
                .rotate_z(b.base_rot_rad.z)
                .rotate_y(b.base_rot_rad.y)
                .rotate_x(b.base_rot_rad.x)
                .scale(b.base_scale);
            let delta = base.invert().mul(exp);
            let offset = delta.translation().mul(0.0625);
            let q = delta.unnormalized_rotation().normalize();
            let e = q.to_euler_zyx();
            self.offset = offset;
            self.pitch_deg = e.x * RAD_TO_DEG;
            self.yaw_deg = e.y * RAD_TO_DEG;
            self.roll_deg = e.z * RAD_TO_DEG;
            self.active = offset.length_sq() > 1.0e-5
                || self.pitch_deg.abs() > 0.01
                || self.yaw_deg.abs() > 0.01
                || self.roll_deg.abs() > 0.01;
        }
    }
}

// ============================================================================
// 7. Punchy FPA Snapshot, State Machines, Pose Output & Custom UI Overlay
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PunchyUseKind {
    None,
    Food,
    Drink,
    Bow,
    Crossbow,
    Block,
    Trident,
    Spear,
    Spyglass,
    TootHorn,
    Brush,
}

#[derive(Clone, Debug, Default)]
pub struct PunchySnapshot {
    pub main_hand_right: bool,
    pub speed: f32,
    pub y_speed: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub on_ground: bool,
    pub sneaking: bool,
    pub sprinting: bool,
    pub swimming: bool,
    pub crawling: bool,
    pub climbing: bool,
    pub touching_water: bool,
    pub using_item: bool,
    pub active_main_hand: bool,
    pub inspect_held: bool,
    pub block_breaking: bool,
    pub main_item_id: String,
    pub off_item_id: String,
    pub main_use_kind: PunchyUseKind,
    pub off_use_kind: PunchyUseKind,
    pub main_is_block: bool,
    pub off_is_block: bool,
    pub main_equip: f32,
    pub off_equip: f32,
    pub use_swing: bool,
    pub fishing_hook_out: bool,
    pub main_trident_loyalty: bool,
    pub off_trident_loyalty: bool,
    pub main_charged_crossbow: bool,
    pub off_charged_crossbow: bool,
    pub main_should_translate: bool,
    pub off_should_translate: bool,
    pub main_render_as_block: bool,
    pub off_render_as_block: bool,
    pub main_apply_block_rot: bool,
    pub off_apply_block_rot: bool,
}

impl Default for PunchyUseKind {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PunchySettings {
    pub animation_speed: f32,
    pub camera_animations: bool,
    pub custom_walk: bool,
    pub sprint_swing: bool,
    pub swim_animations: bool,
    pub show_empty_offhand: bool,
    pub arm_physics: bool,
    pub block_render_3d: bool,
    pub x_offset: f32,
    pub y_offset: f32,
    pub z_offset: f32,
}

impl Default for PunchySettings {
    fn default() -> Self {
        Self {
            animation_speed: 1.0,
            camera_animations: true,
            custom_walk: true,
            sprint_swing: true,
            swim_animations: true,
            show_empty_offhand: false,
            arm_physics: true,
            block_render_3d: true,
            x_offset: 0.0,
            y_offset: 0.0,
            z_offset: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemTransformSpec {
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

impl ItemTransformSpec {
    fn parse(val: &json::JsonValue) -> Option<Self> {
        if val.as_obj().is_none() {
            return None;
        }
        let f = |k: &str, d: f32| val.get(k).and_then(|v| v.as_f32()).unwrap_or(d);
        Some(Self {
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
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct TuningRuleSet {
    pub disable_mining_animation: bool,
    pub attack_variants: Vec<String>,
    pub attack_crit: Option<String>,
    pub mining_start: Option<String>,
    pub mining_loop: Option<String>,
    pub mining_end: Option<String>,
    pub mining_single: Option<String>,
    pub use_item: Option<String>,
    pub use_start: Option<String>,
    pub use_loop: Option<String>,
    pub use_end: Option<String>,
    pub inspect: Option<String>,
    pub hand_in: Option<String>,
    pub hand_out: Option<String>,
    pub fishing_throw: Option<String>,
    pub fishing_pull: Option<String>,
    pub interaction: Option<String>,
    pub transform_right: Option<ItemTransformSpec>,
    pub transform_left: Option<ItemTransformSpec>,
}

impl TuningRuleSet {
    fn ingest_custom_animations(&mut self, arr: &[json::JsonValue]) {
        for entry in arr {
            if entry.as_obj().is_none() {
                continue;
            }
            let obj = entry;
            let kind = obj
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let s = |k: &str| {
                obj.get(k)
                    .and_then(|v| v.as_str())
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
            };
            match kind.as_str() {
                "attack" => {
                    let mut vars = Vec::new();
                    for k in ["var_1", "var_2", "var_3", "var_4", "var_5", "var_6", "name"] {
                        if let Some(c) = s(k)
                            && !vars.contains(&c)
                        {
                            vars.push(c);
                        }
                    }
                    if !vars.is_empty() {
                        self.attack_variants = vars;
                    }
                    if let Some(crit) = s("critical_hit") {
                        self.attack_crit = Some(crit);
                    }
                }
                "mining_v2" => {
                    if let Some(v) = s("start") {
                        self.mining_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.mining_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.mining_end = Some(v);
                    }
                }
                "mining" => {
                    if let Some(v) = s("name") {
                        self.mining_single = Some(v);
                    }
                }
                "useitem" | "use_item" | "use_shield" | "use_bow" | "use_crossbow" => {
                    if let Some(v) = s("name") {
                        self.use_item = Some(v);
                    }
                    if let Some(v) = s("start") {
                        self.use_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.use_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.use_end = Some(v);
                    }
                }
                "use_crossbow_shot" => {
                    if let Some(v) = s("name") {
                        self.use_end = Some(v);
                    }
                }
                "eating" | "drinking" => {
                    if let Some(v) = s("start") {
                        self.use_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.use_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.use_end = Some(v);
                    }
                }
                "inspect" => {
                    if let Some(v) = s("name") {
                        self.inspect = Some(v);
                    }
                }
                "hand_in" => {
                    if let Some(v) = s("var_1").or_else(|| s("name")) {
                        self.hand_in = Some(v);
                    }
                }
                "hand_out" => {
                    if let Some(v) = s("var_1").or_else(|| s("name")) {
                        self.hand_out = Some(v);
                    }
                }
                "fishingrod" => {
                    if let Some(v) = s("throw") {
                        self.fishing_throw = Some(v);
                    }
                    if let Some(v) = s("pull") {
                        self.fishing_pull = Some(v);
                    }
                }
                "interaction" => {
                    if let Some(v) = s("animation").or_else(|| s("name")) {
                        self.interaction = Some(v);
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_from_obj(val: &json::JsonValue) -> Self {
        let mut r = Self::default();
        if let Some(b) = val
            .get("disable_mining_animation")
            .and_then(|v| v.as_bool())
        {
            r.disable_mining_animation = b;
        }
        if let Some(arr) = val.get("customAnimation").and_then(|v| v.as_array()) {
            r.ingest_custom_animations(arr);
        }
        if let Some(tr) = val.get("transforms") {
            if let Some(rv) = tr.get("right") {
                r.transform_right = ItemTransformSpec::parse(rv);
            }
            if let Some(lv) = tr.get("left") {
                r.transform_left = ItemTransformSpec::parse(lv);
            }
        }
        r
    }

    fn merge_from(&mut self, other: &Self) {
        if other.disable_mining_animation {
            self.disable_mining_animation = true;
        }
        if !other.attack_variants.is_empty() {
            self.attack_variants = other.attack_variants.clone();
        }
        if other.attack_crit.is_some() {
            self.attack_crit = other.attack_crit.clone();
        }
        if other.mining_start.is_some() {
            self.mining_start = other.mining_start.clone();
        }
        if other.mining_loop.is_some() {
            self.mining_loop = other.mining_loop.clone();
        }
        if other.mining_end.is_some() {
            self.mining_end = other.mining_end.clone();
        }
        if other.mining_single.is_some() {
            self.mining_single = other.mining_single.clone();
        }
        if other.use_item.is_some() {
            self.use_item = other.use_item.clone();
        }
        if other.use_start.is_some() {
            self.use_start = other.use_start.clone();
        }
        if other.use_loop.is_some() {
            self.use_loop = other.use_loop.clone();
        }
        if other.use_end.is_some() {
            self.use_end = other.use_end.clone();
        }
        if other.inspect.is_some() {
            self.inspect = other.inspect.clone();
        }
        if other.hand_in.is_some() {
            self.hand_in = other.hand_in.clone();
        }
        if other.hand_out.is_some() {
            self.hand_out = other.hand_out.clone();
        }
        if other.fishing_throw.is_some() {
            self.fishing_throw = other.fishing_throw.clone();
        }
        if other.fishing_pull.is_some() {
            self.fishing_pull = other.fishing_pull.clone();
        }
        if other.interaction.is_some() {
            self.interaction = other.interaction.clone();
        }
        if other.transform_right.is_some() {
            self.transform_right = other.transform_right;
        }
        if other.transform_left.is_some() {
            self.transform_left = other.transform_left;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TuningDb {
    pub item_groups: HashMap<String, Vec<String>>,
    pub categories: HashMap<String, TuningRuleSet>,
    pub item_specific: HashMap<String, TuningRuleSet>,
    pub empty_hand: TuningRuleSet,
    pub defaults: TuningRuleSet,
}

impl TuningDb {
    pub fn ingest_json(&mut self, src: &str) -> Result<usize, String> {
        let root = json::parse(src)?;
        let mut loaded = 0usize;
        if let Some(groups) = root.get("customGroups").and_then(|v| v.as_array()) {
            for g in groups {
                let Some(gname) = g.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let gkey = gname.trim().to_ascii_uppercase();
                if let Some(items) = g.get("items").and_then(|v| v.as_array()) {
                    for it in items {
                        if let Some(id) = it.as_str() {
                            let id_lc = id.trim().to_ascii_lowercase();
                            let list = self.item_groups.entry(id_lc).or_default();
                            if !list.contains(&gkey) {
                                list.push(gkey.clone());
                            }
                            loaded += 1;
                        }
                    }
                }
            }
        }
        if let Some(empty) = root.get("emptyHand") {
            if empty.as_obj().is_some() {
                self.empty_hand
                    .merge_from(&TuningRuleSet::parse_from_obj(empty));
                loaded += 1;
            }
        }
        if let Some(defs) = root.get("default_animations").and_then(|v| v.as_array()) {
            self.defaults.ingest_custom_animations(defs);
            loaded += defs.len();
        }
        if let Some(items) = root.get("item").and_then(|v| v.as_obj()) {
            for (cat, val) in items {
                if val.as_obj().is_some() {
                    self.categories
                        .entry(cat.trim().to_ascii_uppercase())
                        .or_default()
                        .merge_from(&TuningRuleSet::parse_from_obj(val));
                    loaded += 1;
                }
            }
        }
        if let Some(spec) = root.get("itemSpecific").and_then(|v| v.as_obj()) {
            for (raw_id, val) in spec {
                if val.as_obj().is_some() {
                    let base = raw_id
                        .trim()
                        .split('[')
                        .next()
                        .unwrap_or(raw_id)
                        .trim()
                        .to_ascii_lowercase();
                    self.item_specific
                        .entry(base)
                        .or_default()
                        .merge_from(&TuningRuleSet::parse_from_obj(val));
                    loaded += 1;
                }
            }
        }
        if let Some(acts) = root.get("actions").and_then(|v| v.as_obj()) {
            for (cat, val) in acts {
                if let Some(cobj) = val.as_obj() {
                    let mut r = TuningRuleSet::default();
                    for (act, clip_val) in cobj {
                        if let Some(cname) = clip_val.as_str() {
                            match act.trim().to_ascii_lowercase().as_str() {
                                "attack" => r.attack_variants = vec![cname.to_string()],
                                "use" | "useitem" => r.use_item = Some(cname.to_string()),
                                "inspect" => r.inspect = Some(cname.to_string()),
                                "hand_in" => r.hand_in = Some(cname.to_string()),
                                "hand_out" => r.hand_out = Some(cname.to_string()),
                                "interact" => r.interaction = Some(cname.to_string()),
                                _ => {}
                            }
                        }
                    }
                    self.categories
                        .entry(cat.trim().to_ascii_uppercase())
                        .or_default()
                        .merge_from(&r);
                    loaded += 1;
                }
            }
        }
        Ok(loaded)
    }

    pub fn resolve(&self, item_id: &str, is_block: bool) -> TuningRuleSet {
        let mut out = self.defaults.clone();
        let low = item_id.trim().to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        if low.is_empty() || short == "air" {
            out.merge_from(&self.empty_hand);
            return out;
        }
        let mut cat: Option<&'static str> = None;
        if short.ends_with("_sword") {
            cat = Some("SWORD");
        } else if short.ends_with("_pickaxe") {
            cat = Some("PICKAXE");
        } else if short.ends_with("_axe") {
            cat = Some("AXE");
        } else if short.ends_with("_shovel") {
            cat = Some("SHOVEL");
        } else if short.ends_with("_hoe") {
            cat = Some("HOE");
        } else if short == "shield" {
            cat = Some("SHIELD");
        } else if short == "bow" {
            cat = Some("BOW");
        } else if short == "crossbow" {
            cat = Some("CROSSBOW");
        } else if short.contains("trident") {
            cat = Some("TRIDENT");
        } else if short.contains("mace") {
            cat = Some("MACE");
        } else if short.contains("spear") {
            cat = Some("SPEAR");
        } else if short.contains("fishing_rod") {
            cat = Some("FISHING_ROD");
        } else if short.contains("shears") {
            cat = Some("SHEARS");
        } else if is_block {
            cat = Some("BLOCKS");
        }
        if let Some(c) = cat
            && let Some(cr) = self.categories.get(c)
        {
            out.merge_from(cr);
        }
        let no_prefix = short;
        let with_prefix = if low.contains(':') {
            low.clone()
        } else {
            format!("minecraft:{low}")
        };
        for id_key in [&with_prefix, no_prefix] {
            if let Some(groups) = self.item_groups.get(id_key) {
                for g in groups {
                    if let Some(gr) = self.categories.get(g) {
                        out.merge_from(gr);
                    }
                }
            }
        }
        for id_key in [&with_prefix, no_prefix] {
            if let Some(sr) = self.item_specific.get(id_key) {
                out.merge_from(sr);
            }
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct PunchyHandOutput {
    pub arm_pose: [f32; 16],
    pub item_pose: [f32; 16],
    pub render_arm: bool,
    pub effective_empty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum IntentSource {
    ActionVariation = 10,
    Equip = 20,
    Mining = 60,
    Attack = 70,
    SustainedUse = 80,
    TwoHandedUse = 90,
    SafetyStop = 100,
}

#[derive(Clone, Debug)]
struct PendingIntent {
    source: IntentSource,
    clip_name: String,
    next_loop_clip: Option<String>,
    arm: Option<pose::Arm>,
    speed_multiplier: f32,
    skip_blend_in: bool,
    hold: bool,
    looping: bool,
    blend_from_current: bool,
}

#[derive(Default)]
struct LocomotionState {
    sprint_blend: f32,
    sprint_phase: f32,
    walk_blend: f32,
    walk_phase: f32,
    idle_time: f32,
    jump_value: f32,
    jump_velocity: f32,
    prev_on_ground: bool,
    airborne_ticks: i32,
    airborne_min_vy: f32,
    last_yaw: f32,
    last_pitch: f32,
    cam_tilt_y: f32,
    cam_tilt_y_vel: f32,
    cam_pitch_off: f32,
    cam_pitch_tilt_x: f32,
    angles_init: bool,
}

impl LocomotionState {
    fn step(&mut self, dt: f32, snap: &PunchySnapshot, cfg: &PunchySettings) {
        if self.prev_on_ground && !snap.on_ground && snap.y_speed > 0.08 && !snap.touching_water {
            self.jump_velocity += -2.8;
        }
        if !self.prev_on_ground && snap.on_ground && self.airborne_ticks > 2 && !snap.touching_water
        {
            let impact = (self.airborne_min_vy.abs() * 1.4).clamp(0.4, 2.2);
            self.jump_velocity += 2.4 * impact;
        }
        if snap.on_ground {
            self.airborne_ticks = 0;
            self.airborne_min_vy = 0.0;
        } else {
            self.airborne_ticks += 1;
            self.airborne_min_vy = self.airborne_min_vy.min(snap.y_speed);
        }
        self.prev_on_ground = snap.on_ground;

        let moving = snap.speed > 0.04;
        if snap.on_ground && !snap.touching_water && moving {
            let sprinting = cfg.sprint_swing && snap.sprinting;
            let st = if sprinting { 1.0 } else { 0.0 };
            self.sprint_blend = math::lerp(self.sprint_blend, st, (dt / 0.12).clamp(0.0, 1.0));
            self.sprint_phase += 7.8 * dt;
            let wt = if cfg.custom_walk && !sprinting {
                1.0
            } else {
                0.0
            };
            self.walk_blend = math::lerp(self.walk_blend, wt, (dt / 0.25).clamp(0.0, 1.0));
            self.walk_phase += 6.2 * dt;
        } else {
            self.sprint_blend = math::lerp(self.sprint_blend, 0.0, (dt / 0.22).clamp(0.0, 1.0));
            self.walk_blend = math::lerp(self.walk_blend, 0.0, (dt / 0.22).clamp(0.0, 1.0));
        }

        self.idle_time += dt;
        let acc = -75.0 * self.jump_value - 16.0 * self.jump_velocity;
        self.jump_velocity += acc * dt;
        self.jump_value += self.jump_velocity * dt;
        if self.jump_value.abs() < 1.0e-4 && self.jump_velocity.abs() < 1.0e-4 {
            self.jump_value = 0.0;
            self.jump_velocity = 0.0;
        }

        if self.angles_init {
            let mut dyaw = snap.yaw - self.last_yaw;
            while dyaw > 180.0 {
                dyaw -= 360.0;
            }
            while dyaw < -180.0 {
                dyaw += 360.0;
            }
            let dpitch = snap.pitch - self.last_pitch;
            let max_tilt = 48.0 * math::DEG_TO_RAD;
            let target_y = (-dyaw * 0.03264).clamp(-max_tilt, max_tilt);
            let ay = 64.0 * (target_y - self.cam_tilt_y) - 15.0 * self.cam_tilt_y_vel;
            self.cam_tilt_y_vel += ay * dt;
            self.cam_tilt_y =
                (self.cam_tilt_y + self.cam_tilt_y_vel * dt).clamp(-max_tilt, max_tilt);
            self.cam_pitch_off = math::lerp(self.cam_pitch_off, -dpitch * 0.01105, 0.45);
            self.cam_pitch_tilt_x = math::lerp(self.cam_pitch_tilt_x, dpitch * 0.027625, 0.45);
        }
        self.last_yaw = snap.yaw;
        self.last_pitch = snap.pitch;
        self.angles_init = true;
    }

    fn apply_matrix(&self, m: math::Mat4, arm: pose::Arm, cfg: &PunchySettings) -> math::Mat4 {
        if !cfg.arm_physics {
            return m;
        }
        let side = if arm == pose::Arm::Left { 1.0 } else { -1.0 };
        let mut out = m;

        if self.jump_value != 0.0 {
            out = out
                .translate(math::Vec3::new(0.0, self.jump_value * 0.85 * 0.0625, 0.0))
                .rotate_x(self.jump_value * 0.18);
        }

        // Idle breathing
        let it = self.idle_time * 2.0;
        out = out
            .translate(math::Vec3::new(
                0.0,
                (it * 1.35).sin() * 0.0022,
                (it * 0.9 + 1.2).sin() * 0.003,
            ))
            .rotate_x((it * 0.75 + 0.5).sin() * 0.025);

        if self.sprint_blend > 0.005 {
            let ph = self.sprint_phase
                + if arm == pose::Arm::Left {
                    std::f32::consts::PI
                } else {
                    0.0
                };
            let w = math::smooth_step(self.sprint_blend);
            out = out
                .rotate_x(ph.sin() * 0.135 * w)
                .rotate_y(ph.cos() * 0.0375 * w * side)
                .rotate_z(ph.sin() * 0.0525 * w * side)
                .translate(math::Vec3::new(
                    0.0,
                    ph.sin().abs() * 0.0075 * w,
                    ph.sin() * 0.22 * w,
                ));
        } else if self.walk_blend > 0.005 {
            let ph = self.walk_phase
                + if arm == pose::Arm::Left {
                    std::f32::consts::PI
                } else {
                    0.0
                };
            let w = math::smooth_step(self.walk_blend);
            out = out
                .rotate_x(ph.sin() * 0.085 * w)
                .rotate_y(ph.cos() * 0.03 * w * side)
                .rotate_z(ph.sin() * 0.038 * w * side)
                .translate(math::Vec3::new(
                    ph.cos() * 0.115 * w * side,
                    ph.sin().abs() * 0.0038 * w,
                    0.0,
                ));
        }

        out.rotate_y(self.cam_tilt_y)
            .rotate_x(self.cam_pitch_tilt_x)
            .translate(math::Vec3::new(0.0, self.cam_pitch_off, 0.0))
    }
}

pub struct PunchyEngine {
    pub loaded: bool,
    pub clips: HashMap<String, clip::AnimationClip>,
    pub geo_rig: clip::GeoRig,
    pub pose_handler: pose::PoseHandler,
    pub offhand_handler: pose::PoseHandler,
    pub swim_handler: pose::PoseHandler,
    pub camera: camera::CameraAnimState,
    pub tuning: TuningDb,
    pub custom_actions: HashMap<String, String>,
    pub custom_item_actions: HashMap<String, HashMap<String, String>>,
    pub custom_speeds: HashMap<String, f32>,
    pub disabled_clips: std::collections::HashSet<String>,
    locomotion: LocomotionState,
    pending: Option<PendingIntent>,
    combo_idx: usize,
    /// Seconds left before the melee combo restarts at its first swing.
    combo_timer: f32,
    /// Item the running combo belongs to (switching items restarts it).
    combo_item: String,
    swing_just_started: bool,
    was_mining: bool,
    was_using: bool,
    last_use_kind: PunchyUseKind,
    last_use_main: bool,
    last_move_clip: String,
    was_inspect: bool,
    equip_init: bool,
    last_main_id: String,
    last_off_id: String,
    pub ui_open: bool,
    pub ui_tab: usize,
    pub ui_cursor: usize,
}

impl Default for PunchyEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Seconds after a swing during which the next swing continues the melee combo.
const COMBO_WINDOW: f32 = 1.0;

impl PunchyEngine {
    pub fn new() -> Self {
        Self {
            loaded: false,
            clips: HashMap::new(),
            geo_rig: clip::GeoRig::default(),
            pose_handler: pose::PoseHandler::default(),
            offhand_handler: pose::PoseHandler::default(),
            swim_handler: pose::PoseHandler::default(),
            camera: camera::CameraAnimState::default(),
            tuning: TuningDb::default(),
            custom_actions: HashMap::new(),
            custom_item_actions: HashMap::new(),
            custom_speeds: HashMap::new(),
            disabled_clips: std::collections::HashSet::new(),
            locomotion: LocomotionState::default(),
            pending: None,
            combo_idx: 0,
            combo_timer: 0.0,
            combo_item: String::new(),
            swing_just_started: false,
            was_mining: false,
            was_using: false,
            last_use_kind: PunchyUseKind::None,
            last_use_main: true,
            last_move_clip: String::new(),
            was_inspect: false,
            equip_init: false,
            last_main_id: String::new(),
            last_off_id: String::new(),
            ui_open: false,
            ui_tab: 0,
            ui_cursor: 0,
        }
    }

    pub fn reset_assets(&mut self) {
        self.loaded = false;
        self.clips.clear();
        self.geo_rig = clip::GeoRig::default();
        self.pose_handler = pose::PoseHandler::default();
        self.offhand_handler = pose::PoseHandler::default();
        self.swim_handler = pose::PoseHandler::default();
        self.camera.clear();
        self.tuning = TuningDb::default();
        self.custom_actions.clear();
        self.custom_item_actions.clear();
        self.custom_speeds.clear();
        self.disabled_clips.clear();
        self.pending = None;
        self.swing_just_started = false;
        self.was_mining = false;
        self.was_using = false;
        self.last_use_kind = PunchyUseKind::None;
        self.last_use_main = true;
        self.last_move_clip.clear();
        self.equip_init = false;
    }

    pub fn load_assets(&mut self, anim_json: &str, geo_json: &str) -> Result<usize, String> {
        self.clips = clip::parse_animation_json(anim_json)?;
        self.geo_rig = clip::GeoRig::parse_geo_json(geo_json)?;
        self.loaded = !self.clips.is_empty();
        Ok(self.clips.len())
    }

    /// Merges additional custom `.animation.json` clips into the loaded library (overriding by clip name).
    pub fn merge_animation_json(&mut self, anim_json: &str) -> Result<usize, String> {
        let extra = clip::parse_animation_json(anim_json)?;
        let n = extra.len();
        for (k, v) in extra {
            self.clips.insert(k, v);
        }
        self.loaded = !self.clips.is_empty();
        Ok(n)
    }

    pub fn ingest_tuning_json(&mut self, src: &str) -> Result<usize, String> {
        self.tuning.ingest_json(src)
    }

    pub fn set_custom_bindings(
        &mut self,
        actions: HashMap<String, String>,
        items: HashMap<String, HashMap<String, String>>,
        speeds: HashMap<String, f32>,
        disabled: std::collections::HashSet<String>,
    ) {
        self.custom_actions = actions;
        self.custom_item_actions = items;
        self.custom_speeds = speeds;
        self.disabled_clips = disabled;
    }

    fn resolve_clip_for_arm(&self, name: &str, is_right: bool) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let dir = format!("{}_{}", trimmed, if is_right { "right" } else { "left" });
        if self.clips.contains_key(&dir) && !self.disabled_clips.contains(&dir) {
            return Some(dir);
        }
        if self.clips.contains_key(trimmed) && !self.disabled_clips.contains(trimmed) {
            return Some(trimmed.to_string());
        }
        None
    }

    fn resolve_bound_clip(&self, action: &str, item_id: &str, is_right: bool) -> Option<String> {
        let act = action.to_ascii_lowercase();
        let item_lc = item_id.trim().to_ascii_lowercase();
        let short = item_lc.strip_prefix("minecraft:").unwrap_or(&item_lc);
        let with_prefix = if item_lc.contains(':') {
            item_lc.clone()
        } else {
            format!("minecraft:{short}")
        };
        for key in [&item_lc, &with_prefix, short] {
            if let Some(m) = self.custom_item_actions.get(key)
                && let Some(c) = m.get(&act)
                && let Some(resolved) = self.resolve_clip_for_arm(c, is_right)
            {
                return Some(resolved);
            }
        }
        if let Some(c) = self.custom_actions.get(&act) {
            return self.resolve_clip_for_arm(c, is_right);
        }
        None
    }

    fn clip_speed(&self, clip_name: &str) -> f32 {
        self.custom_speeds
            .get(clip_name)
            .copied()
            .unwrap_or(1.0)
            .clamp(0.1, 10.0)
    }

    /// Plays any loaded clip by exact name on Main or Off hand (great for `/hmi anim play <clip>`).
    pub fn play_clip_by_name(
        &mut self,
        name: &str,
        main_hand: bool,
        main_hand_right: bool,
        looping: bool,
    ) -> bool {
        let Some(c) = self.clips.get(name).cloned() else {
            return false;
        };
        let main = if main_hand_right {
            pose::Arm::Right
        } else {
            pose::Arm::Left
        };
        let arm = if main_hand { main } else { main.opposite() };
        let spd = self.clip_speed(name);
        let handler = if main_hand {
            &mut self.pose_handler
        } else {
            &mut self.offhand_handler
        };
        handler.active_arm = Some(arm);
        handler.play(c, spd, false, false);
        handler.force_loop = looping || handler.current_clip.as_ref().is_some_and(|x| x.is_loop());
        true
    }

    pub fn stop_all_clips(&mut self, partial: f32) {
        self.pose_handler.stop_with_blend_out(partial);
        self.offhand_handler.stop_with_blend_out(partial);
        self.swim_handler.stop_with_blend_out(partial);
    }

    fn request(&mut self, intent: PendingIntent) {
        let take = match &self.pending {
            None => true,
            Some(cur) => intent.source >= cur.source,
        };
        if take {
            self.pending = Some(intent);
        }
    }

    fn arm_for(&self, snap: &PunchySnapshot, main_hand: bool) -> pose::Arm {
        let main = if snap.main_hand_right {
            pose::Arm::Right
        } else {
            pose::Arm::Left
        };
        if main_hand { main } else { main.opposite() }
    }

    fn first_available_clip(&self, candidates: &[&str]) -> Option<String> {
        candidates
            .iter()
            .find(|n| self.clips.contains_key(**n) && !self.disabled_clips.contains(**n))
            .map(|n| (*n).to_string())
    }

    fn is_throwable_id(low: &str) -> bool {
        let short = low.strip_prefix("minecraft:").unwrap_or(low);
        matches!(
            short,
            "snowball"
                | "egg"
                | "blue_egg"
                | "brown_egg"
                | "ender_pearl"
                | "ender_eye"
                | "splash_potion"
                | "lingering_potion"
                | "experience_bottle"
                | "wind_charge"
                | "firework_rocket"
                | "fire_charge"
        )
    }

    fn next_from_pool(&mut self, pool: &[&str], fallback: &[&str]) -> Option<String> {
        let avail: Vec<&str> = pool
            .iter()
            .copied()
            .filter(|n| self.clips.contains_key(*n) && !self.disabled_clips.contains(*n))
            .collect();
        if avail.is_empty() {
            self.first_available_clip(fallback)
        } else {
            let pick = avail[self.combo_idx % avail.len()];
            self.combo_idx += 1;
            Some(pick.to_string())
        }
    }

    /// Ordered melee combo over `seq`. Restarts from the first clip after `COMBO_WINDOW` seconds
    /// without a swing or when the held item changes.
    fn next_combo(&mut self, item: &str, seq: &[String]) -> Option<String> {
        if seq.is_empty() {
            return None;
        }
        if self.combo_item != item || self.combo_timer <= 0.0 {
            self.combo_idx = 0;
            self.combo_item = item.to_owned();
        }
        self.combo_timer = COMBO_WINDOW;
        let pick = seq[self.combo_idx % seq.len()].clone();
        self.combo_idx += 1;
        Some(pick)
    }

    pub fn on_swing(&mut self, main_hand: bool, snap: &PunchySnapshot, continuous_hold: bool) {
        if !self.loaded || (continuous_hold && main_hand && snap.block_breaking) {
            return;
        }
        let item_id = if main_hand {
            &snap.main_item_id
        } else {
            &snap.off_item_id
        };
        let low = item_id.to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        let is_block = if main_hand {
            snap.main_is_block
        } else {
            snap.off_is_block
        };
        let is_charged_crossbow = if main_hand {
            snap.main_charged_crossbow
        } else {
            snap.off_charged_crossbow
        };
        let is_pickaxe = short.ends_with("_pickaxe");
        let arm = self.arm_for(snap, main_hand);
        let is_right = arm == pose::Arm::Right;
        let is_crit =
            !snap.on_ground && snap.y_speed < -0.05 && !snap.touching_water && !snap.climbing;
        let other_empty = if main_hand {
            snap.off_item_id.is_empty() || snap.off_item_id == "minecraft:air"
        } else {
            snap.main_item_id.is_empty() || snap.main_item_id == "minecraft:air"
        };

        let rule = self.tuning.resolve(item_id, is_block);
        if main_hand && snap.block_breaking && !rule.disable_mining_animation {
            // While mining a block with pickaxe/axe/shovel/hoe/fist/block, let `step_frame`'s
            // dedicated `Mining` state machine drive `new_mining_*` so sword slashes never flash.
            return;
        }
        let bound_act = if snap.use_swing {
            "use"
        } else if main_hand {
            "attack"
        } else {
            "offhand_swing"
        };
        let mut swing_followup: Option<String> = None;

        let clip_name = if let Some(bound) = self.resolve_bound_clip(bound_act, item_id, is_right) {
            bound
        } else if short == "air" || low.is_empty() {
            // Empty hand (fist): `new_punch_attack` (fallback `punch`), Acting hand only.
            if snap.use_swing {
                rule.interaction
                    .as_deref()
                    .and_then(|n| self.resolve_clip_for_arm(n, is_right))
                    .or_else(|| {
                        self.first_available_clip(&["interact", "new_punch_attack", "punch"])
                    })
                    .unwrap_or_else(|| "interact".to_string())
            } else {
                self.first_available_clip(&["new_punch_attack", "punch"])
                    .or_else(|| {
                        rule.attack_variants
                            .first()
                            .and_then(|n| self.resolve_clip_for_arm(n, is_right))
                    })
                    .unwrap_or_else(|| "new_punch_attack".to_string())
            }
        } else if short == "flint_and_steel" {
            if snap.use_swing {
                let sf = if is_right {
                    "set_fire_right"
                } else {
                    "set_fire_left"
                };
                self.first_available_clip(&[sf, "interact", "new_punch_attack"])
                    .unwrap_or_else(|| sf.to_string())
            } else {
                self.first_available_clip(&["new_punch_attack", "punch"])
                    .unwrap_or_else(|| "new_punch_attack".to_string())
            }
        } else if short.contains("shears") {
            let sh = if is_right {
                "shears_right"
            } else {
                "shears_left"
            };
            self.first_available_clip(&[sh, "interact", "new_punch_attack"])
                .unwrap_or_else(|| sh.to_string())
        } else if short.contains("fishing_rod") {
            if snap.use_swing {
                let rod = if snap.fishing_hook_out {
                    rule.fishing_throw.as_deref().unwrap_or("throw_fishing_rod")
                } else {
                    rule.fishing_pull.as_deref().unwrap_or("pull_fishing_rod")
                };
                self.resolve_clip_for_arm(rod, is_right)
                    .or_else(|| {
                        self.first_available_clip(&[
                            "throw_fishing_rod",
                            "pull_fishing_rod",
                            "attack_1",
                        ])
                    })
                    .unwrap_or_else(|| rod.to_string())
            } else {
                self.first_available_clip(&["attack_1", "new_punch_attack"])
                    .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short == "crossbow" && snap.use_swing && is_charged_crossbow {
            self.first_available_clip(&["use_crossbow_shot", "attack_1"])
                .unwrap_or_else(|| "use_crossbow_shot".to_string())
        } else if Self::is_throwable_id(&low) {
            self.first_available_clip(&["throw_item", "throwing_in_right", "new_punch_attack"])
                .unwrap_or_else(|| "throw_item".to_string())
        } else if short == "shield" || short == "bow" || short == "crossbow" {
            self.first_available_clip(&["new_punch_attack", "punch"])
                .unwrap_or_else(|| "new_punch_attack".to_string())
        } else if short.contains("mace") {
            self.first_available_clip(&["attack_mace", "attack_1", "punch"])
                .unwrap_or_else(|| "attack_mace".to_string())
        } else if short.contains("spear") {
            self.first_available_clip(&["attack_spear_v2", "attack_spear", "attack_1"])
                .unwrap_or_else(|| "attack_spear_v2".to_string())
        } else if short.contains("trident") {
            self.next_from_pool(
                &["attack_3", "attack_spear_v2"],
                &["attack_trident", "attack_1"],
            )
            .unwrap_or_else(|| "attack_3".to_string())
        } else if short == "stick" {
            self.next_from_pool(&["attack_1", "attack_3"], &["attack", "new_punch_attack"])
                .unwrap_or_else(|| "attack_1".to_string())
        } else if short.ends_with("_sword") || is_pickaxe {
            if snap.use_swing {
                self.first_available_clip(&["interact", "attack_1"])
                    .unwrap_or_else(|| "interact".to_string())
            } else if is_crit
                && !snap.sprinting
                && let Some(crit) = rule
                    .attack_crit
                    .as_deref()
                    .and_then(|c| self.resolve_clip_for_arm(c, is_right))
                    .or_else(|| self.first_available_clip(&["attack_critical"]))
            {
                // Vanilla critical = falling, not sprinting. Keeps the combo alive but does not advance it.
                self.combo_timer = COMBO_WINDOW;
                crit
            } else {
                // The default pickaxe combo has two strikes; swords also use attack_3.
                let defaults: &[&str] = if !rule.attack_variants.is_empty() {
                    &[]
                } else if is_pickaxe {
                    &["attack_1", "attack_2"]
                } else {
                    &["attack_1", "attack_2", "attack_3"]
                };
                let mut seq: Vec<_> = defaults
                    .iter()
                    .copied()
                    .chain(rule.attack_variants.iter().map(String::as_str))
                    .filter_map(|n| self.resolve_clip_for_arm(n, is_right))
                    .collect();
                if !other_empty {
                    // Keep two-arm strikes out of the combo when the other hand holds an item.
                    let one_arm = |name: &String| {
                        self.clips.get(name).is_some_and(|clip| {
                            !pose::PoseHandler::is_dual_handed_at(clip, 0.0, true)
                        })
                    };
                    if is_pickaxe || seq.iter().any(&one_arm) {
                        seq.retain(one_arm);
                    }
                }
                let Some(attack) = self.next_combo(&low, &seq).or_else(|| {
                    self.first_available_clip(&["attack", "new_punch_attack", "attack_1"])
                }) else {
                    return;
                };
                attack
            }
        } else if short.ends_with("_axe") {
            if snap.use_swing {
                self.first_available_clip(&[
                    "mining_use_foward",
                    "new_mining_sideways_start",
                    "interact",
                ])
                .unwrap_or_else(|| "mining_use_foward".to_string())
            } else if is_crit {
                self.first_available_clip(&[
                    "attack_mace",
                    "mining_use_foward",
                    "new_mining_sideways_start",
                ])
                .unwrap_or_else(|| "attack_mace".to_string())
            } else {
                let pick = self
                    .next_from_pool(
                        &[
                            "mining_use_foward",
                            "new_mining_sideways_start",
                            "mining_sideways",
                        ],
                        &["mining_use_foward", "attack_mace", "attack_1"],
                    )
                    .unwrap_or_else(|| "mining_use_foward".to_string());
                if pick == "new_mining_sideways_start" {
                    swing_followup = self.first_available_clip(&["new_mining_sideways_end"]);
                }
                pick
            }
        } else if short.ends_with("_shovel") {
            if snap.use_swing {
                self.first_available_clip(&[
                    "new_mining_use_digging",
                    "mining_use_digging",
                    "interact",
                ])
                .unwrap_or_else(|| "new_mining_use_digging".to_string())
            } else {
                self.next_from_pool(
                    &[
                        "new_mining_use_digging",
                        "new_mining_digging_start",
                        "mining_digging",
                    ],
                    &["new_mining_use_digging", "mining_digging", "attack_1"],
                )
                .unwrap_or_else(|| "new_mining_use_digging".to_string())
            }
        } else if short.ends_with("_hoe") {
            if snap.use_swing {
                let pick = self
                    .first_available_clip(&[
                        "mining_use_foward_2",
                        "new_useitem_hoe_start",
                        "interact",
                    ])
                    .unwrap_or_else(|| "mining_use_foward_2".to_string());
                if pick == "new_useitem_hoe_start" {
                    swing_followup = self.first_available_clip(&["new_useitem_hoe_loop"]);
                }
                pick
            } else {
                let pick = self
                    .next_from_pool(
                        &[
                            "new_mining_forward_start",
                            "mining_use_foward_2",
                            "mining_foward",
                        ],
                        &["new_mining_forward_start", "mining_foward", "attack_1"],
                    )
                    .unwrap_or_else(|| "new_mining_forward_start".to_string());
                if pick == "new_mining_forward_start" {
                    swing_followup = self.first_available_clip(&["new_mining_forward_end"]);
                }
                pick
            }
        } else if short.contains("punchy_cake") && snap.use_swing {
            self.first_available_clip(&["punchy_cake_place", "interact"])
                .unwrap_or_else(|| "punchy_cake_place".to_string())
        } else if is_block || snap.use_swing {
            if snap.use_swing {
                if let Some(u) = rule
                    .use_item
                    .as_deref()
                    .or(rule.interaction.as_deref())
                    .and_then(|n| self.resolve_clip_for_arm(n, is_right))
                {
                    u
                } else {
                    self.first_available_clip(&["interact", "new_punch_attack", "punch"])
                        .unwrap_or_else(|| "interact".to_string())
                }
            } else {
                self.first_available_clip(&["interact", "new_punch_attack", "punch"])
                    .unwrap_or_else(|| "interact".to_string())
            }
        } else if is_crit
            && let Some(crit) = rule
                .attack_crit
                .as_deref()
                .and_then(|c| self.resolve_clip_for_arm(c, is_right))
        {
            crit
        } else if !rule.attack_variants.is_empty() {
            let mut avail: Vec<String> =
                rule.attack_variants
                    .iter()
                    .filter_map(|v| self.resolve_clip_for_arm(v, is_right))
                    .filter(|cname| {
                        other_empty
                            || self.clips.get(cname).is_some_and(|c| {
                                !pose::PoseHandler::is_dual_handed_at(c, 0.0, true)
                            })
                    })
                    .collect();
            if avail.is_empty() {
                avail = rule
                    .attack_variants
                    .iter()
                    .filter_map(|v| self.resolve_clip_for_arm(v, is_right))
                    .collect();
            }
            if !avail.is_empty() {
                let pick = avail[self.combo_idx % avail.len()].clone();
                self.combo_idx += 1;
                pick
            } else {
                self.first_available_clip(&["new_punch_attack", "attack_1", "punch"])
                    .unwrap_or_else(|| "new_punch_attack".to_string())
            }
        } else {
            self.first_available_clip(&["new_punch_attack", "attack_1", "punch"])
                .unwrap_or_else(|| "new_punch_attack".to_string())
        };

        if let Some(c) = self.clips.get(&clip_name).cloned() {
            let spd = self.clip_speed(&clip_name);
            let next_clip = swing_followup.and_then(|n| self.clips.get(&n).cloned());
            let handler = if main_hand {
                self.swing_just_started = true;
                &mut self.pose_handler
            } else {
                &mut self.offhand_handler
            };
            handler.active_arm = Some(arm);
            // Chained swings (sword combo 1 -> 2 -> 3) start from the pose on screen instead of snapping to rest.
            if handler.is_playing || handler.blend_remaining > 0.0 {
                handler.play_with_blend_from_current(c, spd, false, 0.0);
            } else {
                handler.play(c, spd, false, false);
            }
            handler.force_loop = false;
            handler.next_loop = next_clip;
        }
    }

    fn mining_clip_set(
        snap: &PunchySnapshot,
        main_arm: pose::Arm,
    ) -> (
        Option<&'static str>,
        &'static [&'static str],
        &'static [&'static str],
    ) {
        let low = snap.main_item_id.to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        if short == "air" || low.is_empty() {
            (
                Some("new_punch_start"),
                &["new_punch_loop", "punch"],
                &["new_punch_end"],
            )
        } else if short.contains("shears") {
            let sh = if main_arm == pose::Arm::Right {
                "shears_right"
            } else {
                "shears_left"
            };
            let sh_arr: &'static [&'static str] = if sh == "shears_right" {
                &["shears_right", "shears_left"]
            } else {
                &["shears_left", "shears_right"]
            };
            (None, sh_arr, &[])
        } else if short.contains("spear") {
            (None, &["attack_spear_v2", "attack_spear"], &[])
        } else if short.ends_with("_sword") || short.contains("trident") || short == "stick" {
            (
                Some("new_mining_st_start"),
                &["new_mining_st_loop", "new_mining_forward_loop"],
                &["new_mining_st_end", "new_mining_forward_end"],
            )
        } else if short.ends_with("_axe") {
            (
                Some("new_mining_sideways_start"),
                &["new_mining_sideways_loop", "mining_sideways"],
                &["new_mining_sideways_end"],
            )
        } else if short.ends_with("_shovel") {
            (
                Some("new_mining_digging_start"),
                &["new_mining_digging_loop", "mining_digging"],
                &["new_mining_digging_end"],
            )
        } else if short.ends_with("_pickaxe") || short.ends_with("_hoe") || short.contains("mace") {
            (
                Some("new_mining_forward_start"),
                &["new_mining_forward_loop", "mining_foward"],
                &["new_mining_forward_end"],
            )
        } else if snap.main_is_block {
            (
                Some("full_block_mining_start"),
                &["full_block_mining_loop", "new_mining_forward_loop"],
                &["full_block_mining_end", "new_mining_forward_end"],
            )
        } else if snap.pitch > 45.0 {
            (
                Some("new_mining_digging_start"),
                &["new_mining_digging_loop", "mining_digging"],
                &["new_mining_digging_end"],
            )
        } else {
            (
                Some("new_mining_forward_start"),
                &["new_mining_forward_loop", "mining_foward"],
                &["new_mining_forward_end"],
            )
        }
    }

    fn equip_clip_name(item_id: &str, prev_id: &str, empty: bool) -> &'static str {
        let low = if empty { prev_id } else { item_id }.to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        if empty {
            if short.ends_with("_sword") {
                "hand_out_sword"
            } else if short.contains("punchy_cake") {
                "hand_out_punchy_cake"
            } else if short.contains("punchy_gift") {
                "hand_out_punchy_gift"
            } else {
                "hand_out"
            }
        } else if short.ends_with("_sword") {
            "hand_in_sword"
        } else if short.contains("spear") {
            "hand_in_spear"
        } else if short.contains("punchy_cake") {
            "hand_in_punchy_cake"
        } else if short.contains("punchy_gift") {
            "hand_in_punchy_gift"
        } else {
            "hand_in"
        }
    }

    pub fn step_frame(
        &mut self,
        dt: f32,
        partial: f32,
        snap: &PunchySnapshot,
        cfg: &PunchySettings,
    ) {
        if !self.loaded || dt <= 0.0 {
            return;
        }
        self.pending = None;
        self.combo_timer = (self.combo_timer - dt).max(0.0);

        // 1. Mining state machine (matched to tool per Punchy Animations Tool & Hand Guide + tuning)
        let main_arm = self.arm_for(snap, true);
        let main_right = main_arm == pose::Arm::Right;
        let main_rule = self.tuning.resolve(&snap.main_item_id, snap.main_is_block);
        if snap.block_breaking {
            if !self.was_mining && !main_rule.disable_mining_animation {
                let (start_opt, loop_cand, _) = Self::mining_clip_set(snap, main_arm);
                let tuned_loop = main_rule
                    .mining_loop
                    .as_deref()
                    .or(main_rule.mining_single.as_deref())
                    .and_then(|n| self.resolve_clip_for_arm(n, main_right));
                let loop_resolved = self.first_available_clip(loop_cand).or(tuned_loop);
                if let Some(loop_name) = loop_resolved {
                    let start_name = start_opt
                        .filter(|s| {
                            self.clips.contains_key(*s) && !self.disabled_clips.contains(*s)
                        })
                        .map(str::to_string)
                        .or_else(|| {
                            main_rule
                                .mining_start
                                .as_deref()
                                .and_then(|n| self.resolve_clip_for_arm(n, main_right))
                        });
                    if let Some(sn) = start_name {
                        self.request(PendingIntent {
                            source: IntentSource::Mining,
                            clip_name: sn,
                            next_loop_clip: Some(loop_name),
                            arm: Some(main_arm),
                            speed_multiplier: 1.0,
                            skip_blend_in: false,
                            hold: false,
                            looping: false,
                            blend_from_current: false,
                        });
                    } else {
                        self.request(PendingIntent {
                            source: IntentSource::Mining,
                            clip_name: loop_name,
                            next_loop_clip: None,
                            arm: Some(main_arm),
                            speed_multiplier: 1.0,
                            skip_blend_in: false,
                            hold: false,
                            looping: true,
                            blend_from_current: false,
                        });
                    }
                }
            }
        } else if self.was_mining && !self.swing_just_started {
            // A fresh swing already took over the mining pose. Only play the release clip on its own.
            let (_, _, end_cand) = Self::mining_clip_set(snap, main_arm);
            let end_resolved = self.first_available_clip(end_cand).or_else(|| {
                main_rule
                    .mining_end
                    .as_deref()
                    .and_then(|n| self.resolve_clip_for_arm(n, main_right))
            });
            if let Some(ec) = end_resolved {
                self.request(PendingIntent {
                    source: IntentSource::Mining,
                    clip_name: ec,
                    next_loop_clip: None,
                    arm: Some(main_arm),
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold: false,
                    looping: false,
                    blend_from_current: true,
                });
            } else {
                self.request(PendingIntent {
                    source: IntentSource::SafetyStop,
                    clip_name: String::new(),
                    next_loop_clip: None,
                    arm: None,
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold: false,
                    looping: false,
                    blend_from_current: false,
                });
            }
        }
        self.was_mining = snap.block_breaking;

        // 2. Use item state machine (bow, crossbow, shield, eat, drink, trident, spear, horn)
        //    One-handed offhand uses (`use_shield`, offhand `eat_loop`, etc.) route to `offhand_handler`
        //    so main-hand swings/mining stay completely independent from offhand actions.
        let use_kind = if snap.active_main_hand {
            snap.main_use_kind
        } else {
            snap.off_use_kind
        };
        if snap.using_item && !matches!(use_kind, PunchyUseKind::None | PunchyUseKind::Spyglass) {
            let use_arm = self.arm_for(snap, snap.active_main_hand);
            let is_right = use_arm == pose::Arm::Right;
            let two_handed = matches!(use_kind, PunchyUseKind::Bow | PunchyUseKind::Crossbow);
            let (source, start_opt, default_cand, hold, looping): (
                IntentSource,
                Option<&str>,
                &[&str],
                bool,
                bool,
            ) = match use_kind {
                PunchyUseKind::Bow => (
                    IntentSource::TwoHandedUse,
                    None,
                    if is_right {
                        &["use_bow_right"]
                    } else {
                        &["use_bow_left"]
                    },
                    true,
                    false,
                ),
                PunchyUseKind::Crossbow => (
                    IntentSource::TwoHandedUse,
                    None,
                    if is_right {
                        &["use_crossbow_right"]
                    } else {
                        &["use_crossbow_left"]
                    },
                    true,
                    false,
                ),
                PunchyUseKind::Block => (
                    IntentSource::SustainedUse,
                    None,
                    &["use_shield"],
                    true,
                    false,
                ),
                PunchyUseKind::Trident => (
                    IntentSource::SustainedUse,
                    None,
                    &["use_trident"],
                    true,
                    false,
                ),
                PunchyUseKind::Spear => (
                    IntentSource::SustainedUse,
                    None,
                    if snap.sprinting {
                        &["use_spear_pose_2", "use_spear_pose_1"]
                    } else {
                        &["use_spear_pose_1", "use_spear_pose_3"]
                    },
                    true,
                    false,
                ),
                PunchyUseKind::Food => (
                    IntentSource::SustainedUse,
                    Some("eat_start"),
                    &["eat_loop"],
                    false,
                    true,
                ),
                PunchyUseKind::Drink => (
                    IntentSource::SustainedUse,
                    Some("drink_start"),
                    &["drink_loop"],
                    false,
                    true,
                ),
                PunchyUseKind::TootHorn => {
                    (IntentSource::SustainedUse, None, &["use_horn"], true, false)
                }
                PunchyUseKind::Brush | PunchyUseKind::None | PunchyUseKind::Spyglass => {
                    (IntentSource::SustainedUse, None, &["interact"], false, true)
                }
            };
            let active_item = if snap.active_main_hand {
                &snap.main_item_id
            } else {
                &snap.off_item_id
            };
            let active_is_block = if snap.active_main_hand {
                snap.main_is_block
            } else {
                snap.off_is_block
            };
            let use_rule = self.tuning.resolve(active_item, active_is_block);
            let bound = self.resolve_bound_clip("use", active_item, is_right);
            let tuned_use = if matches!(use_kind, PunchyUseKind::Brush) {
                use_rule
                    .use_loop
                    .as_deref()
                    .or(use_rule.use_item.as_deref())
            } else {
                use_rule.use_loop.as_deref()
            }
            .and_then(|n| self.resolve_clip_for_arm(n, is_right));
            let loop_resolved = bound
                .clone()
                .or_else(|| self.first_available_clip(default_cand))
                .or(tuned_use);
            let start_resolved = if bound.is_none() {
                start_opt
                    .filter(|s| self.clips.contains_key(*s) && !self.disabled_clips.contains(*s))
                    .map(str::to_string)
                    .or_else(|| {
                        use_rule
                            .use_start
                            .as_deref()
                            .and_then(|n| self.resolve_clip_for_arm(n, is_right))
                    })
            } else {
                None
            };
            if (!self.was_using
                || self.last_use_kind != use_kind
                || self.last_use_main != snap.active_main_hand)
                && let Some(resolved) = loop_resolved
            {
                if !snap.active_main_hand && !two_handed {
                    if let Some(sn) = start_resolved
                        && let Some(sc) = self.clips.get(&sn).cloned()
                    {
                        let spd = self.clip_speed(&sn);
                        self.offhand_handler
                            .play_with_blend_from_current(sc, spd, false, partial);
                        self.offhand_handler.active_arm = Some(use_arm);
                        self.offhand_handler.force_loop = false;
                        self.offhand_handler.next_loop = self.clips.get(&resolved).cloned();
                    } else if let Some(c) = self.clips.get(&resolved).cloned() {
                        let spd = self.clip_speed(&resolved);
                        self.offhand_handler
                            .play_with_blend_from_current(c, spd, hold, partial);
                        self.offhand_handler.active_arm = Some(use_arm);
                        self.offhand_handler.force_loop = looping;
                    }
                } else if let Some(sn) = start_resolved {
                    self.request(PendingIntent {
                        source,
                        clip_name: sn,
                        next_loop_clip: Some(resolved),
                        arm: Some(use_arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold: false,
                        looping: false,
                        blend_from_current: true,
                    });
                } else {
                    self.request(PendingIntent {
                        source,
                        clip_name: resolved,
                        next_loop_clip: None,
                        arm: Some(use_arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold,
                        looping,
                        blend_from_current: true,
                    });
                }
            }
            self.was_using = true;
            self.last_use_kind = use_kind;
            self.last_use_main = snap.active_main_hand;
        } else if self.was_using {
            let use_arm = self.arm_for(snap, self.last_use_main);
            let two_handed = matches!(
                self.last_use_kind,
                PunchyUseKind::Bow | PunchyUseKind::Crossbow
            );
            let loyalty = if self.last_use_main {
                snap.main_trident_loyalty
            } else {
                snap.off_trident_loyalty
            };
            let rel = match self.last_use_kind {
                PunchyUseKind::Bow => Some(if use_arm == pose::Arm::Right {
                    "use_bow_shoot_right"
                } else {
                    "use_bow_shoot_left"
                }),
                PunchyUseKind::Crossbow => Some("use_crossbow_shot"),
                PunchyUseKind::Trident => Some(if snap.swimming || snap.touching_water {
                    "use_trident_throw_riptide"
                } else if loyalty {
                    "use_trident_throw_loyalty"
                } else {
                    "use_trident_throw"
                }),
                PunchyUseKind::Food => Some("eat_end"),
                PunchyUseKind::Drink => Some("drink_end"),
                _ => None,
            };
            if !self.last_use_main && !two_handed {
                if let Some(c) = rel.and_then(|n| self.clips.get(n).cloned()) {
                    self.offhand_handler.active_arm = Some(use_arm);
                    self.offhand_handler.play(c, 1.0, true, false);
                    self.offhand_handler.force_loop = false;
                } else {
                    self.offhand_handler.stop_with_blend_out(partial);
                }
            } else if let Some(rc) =
                rel.filter(|n| self.clips.contains_key(*n) && !self.disabled_clips.contains(*n))
            {
                self.request(PendingIntent {
                    source: IntentSource::SustainedUse,
                    clip_name: rc.to_string(),
                    next_loop_clip: None,
                    arm: Some(use_arm),
                    speed_multiplier: 1.0,
                    skip_blend_in: true,
                    hold: false,
                    looping: false,
                    blend_from_current: false,
                });
            } else if !self.swing_just_started {
                self.request(PendingIntent {
                    source: IntentSource::SafetyStop,
                    clip_name: String::new(),
                    next_loop_clip: None,
                    arm: None,
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold: false,
                    looping: false,
                    blend_from_current: false,
                });
            }
            self.was_using = false;
            self.last_use_kind = PunchyUseKind::None;
        }

        // 3. Hand equip (`hand_in` / `hand_out` + item-specific `hand_in_sword` / `hand_in_spear` / `hand_out_sword`...)
        if !self.equip_init {
            self.equip_init = true;
            self.last_main_id = snap.main_item_id.clone();
            self.last_off_id = snap.off_item_id.clone();
        } else {
            let prev_main = self.last_main_id.clone();
            let prev_off = self.last_off_id.clone();
            let main_changed = prev_main != snap.main_item_id;
            let off_changed = prev_off != snap.off_item_id;
            self.last_main_id = snap.main_item_id.clone();
            self.last_off_id = snap.off_item_id.clone();
            if main_changed && !snap.using_item {
                let empty = snap.main_item_id.is_empty() || snap.main_item_id == "minecraft:air";
                let preferred = Self::equip_clip_name(&snap.main_item_id, &prev_main, empty);
                let fallback = if empty { "hand_out" } else { "hand_in" };
                let tuned = if empty {
                    main_rule.hand_out.as_deref()
                } else {
                    main_rule.hand_in.as_deref()
                }
                .and_then(|n| self.resolve_clip_for_arm(n, main_right));
                if let Some(cn) =
                    tuned.or_else(|| self.first_available_clip(&[preferred, fallback]))
                {
                    self.request(PendingIntent {
                        source: IntentSource::Equip,
                        clip_name: cn,
                        next_loop_clip: None,
                        arm: Some(main_arm),
                        speed_multiplier: 1.0,
                        skip_blend_in: false,
                        hold: false,
                        looping: false,
                        blend_from_current: false,
                    });
                }
            } else if off_changed && !snap.using_item {
                let empty = snap.off_item_id.is_empty() || snap.off_item_id == "minecraft:air";
                let preferred = Self::equip_clip_name(&snap.off_item_id, &prev_off, empty);
                let fallback = if empty { "hand_out" } else { "hand_in" };
                let off_arm = self.arm_for(snap, false);
                let off_rule = self.tuning.resolve(&snap.off_item_id, snap.off_is_block);
                let tuned = if empty {
                    off_rule.hand_out.as_deref()
                } else {
                    off_rule.hand_in.as_deref()
                }
                .and_then(|n| self.resolve_clip_for_arm(n, off_arm == pose::Arm::Right));
                if let Some(cn) =
                    tuned.or_else(|| self.first_available_clip(&[preferred, fallback]))
                    && let Some(c) = self.clips.get(&cn).cloned()
                {
                    self.offhand_handler.active_arm = Some(off_arm);
                    self.offhand_handler.play(c, 1.0, false, false);
                    self.offhand_handler.force_loop = false;
                }
            }
        }

        // 4. Inspect key (checks custom binding first, then tuning rule, then tool-specific inspect pairs)
        let inspect_edge = snap.inspect_held && !self.was_inspect;
        self.was_inspect = snap.inspect_held;
        if inspect_edge {
            let low = snap.main_item_id.to_ascii_lowercase();
            let short = low.strip_prefix("minecraft:").unwrap_or(&low);
            let is_left = main_arm == pose::Arm::Left;
            let default_cn = if short.ends_with("_sword") {
                if is_left {
                    "new_inspect_left"
                } else {
                    "new_inspect_right"
                }
            } else if short.ends_with("_pickaxe") || short.ends_with("_axe") {
                if is_left {
                    "new_inspect_pickaxe_left"
                } else {
                    "new_inspect_pickaxe_right"
                }
            } else if short.contains("spear") || short.contains("trident") {
                "new_inspect_spear"
            } else if short.contains("golden_dandelion") {
                "golden_dandelion_inspect"
            } else if short.contains("punchy_cake") {
                if is_left {
                    "punchy_cake_inspect_left"
                } else {
                    "punchy_cake_inspect_right"
                }
            } else if short.contains("punchy_gift") {
                if is_left {
                    "punchy_gift_inspect_left"
                } else {
                    "punchy_gift_inspect_right"
                }
            } else if is_left {
                "new_inspect_left"
            } else {
                "new_inspect_right"
            };
            let cn = self
                .resolve_bound_clip("inspect", &snap.main_item_id, main_right)
                .or_else(|| {
                    main_rule
                        .inspect
                        .as_deref()
                        .and_then(|n| self.resolve_clip_for_arm(n, main_right))
                })
                .or_else(|| {
                    self.first_available_clip(&[
                        default_cn,
                        if is_left {
                            "sword_inspect_rework_left"
                        } else {
                            "sword_inspect_rework_right"
                        },
                    ])
                })
                .unwrap_or_else(|| default_cn.to_string());
            if self.clips.contains_key(&cn) && !self.disabled_clips.contains(&cn) {
                self.request(PendingIntent {
                    source: IntentSource::ActionVariation,
                    clip_name: cn,
                    next_loop_clip: None,
                    arm: Some(main_arm),
                    speed_multiplier: 1.0,
                    skip_blend_in: false,
                    hold: false,
                    looping: false,
                    blend_from_current: true,
                });
            }
        }

        // 5. Swim, crawl & climb movement overlay
        let desired_move = if cfg.swim_animations {
            if snap.swimming && snap.speed > 0.02 {
                Some(if snap.touching_water {
                    "swiming"
                } else {
                    "swiming_above"
                })
            } else if snap.crawling && snap.speed > 0.02 {
                Some("crawl")
            } else if snap.climbing && (snap.y_speed.abs() > 0.02 || snap.speed > 0.02) {
                Some("climb")
            } else {
                None
            }
        } else {
            None
        };
        if let Some(cname) = desired_move {
            if self.last_move_clip != cname {
                if let Some(c) = self.clips.get(cname).cloned() {
                    self.swim_handler.active_arm = Some(main_arm);
                    self.swim_handler.timeline_speed_scale = if snap.sprinting || cname != "swiming"
                    {
                        1.0
                    } else {
                        0.6
                    };
                    self.swim_handler.play(c, 1.0, false, false);
                    self.swim_handler.force_loop = true;
                    self.last_move_clip = cname.to_string();
                }
            } else {
                self.swim_handler.active_arm = Some(main_arm);
            }
        } else if !self.last_move_clip.is_empty() {
            self.swim_handler.stop_with_blend_out(partial);
            self.last_move_clip.clear();
        }

        // Flush pending intent
        if let Some(intent) = self.pending.take() {
            if intent.source == IntentSource::SafetyStop && intent.clip_name.is_empty() {
                if !self.swing_just_started {
                    self.pose_handler.stop_with_blend_out(partial);
                }
            } else if let Some(c) = self.clips.get(&intent.clip_name).cloned() {
                let spd = (intent.speed_multiplier * self.clip_speed(&intent.clip_name)).max(0.05);
                if intent.blend_from_current {
                    self.pose_handler
                        .play_with_blend_from_current(c, spd, intent.hold, partial);
                } else {
                    self.pose_handler
                        .play(c, spd, intent.skip_blend_in, intent.hold);
                }
                self.pose_handler.active_arm = intent.arm;
                self.pose_handler.force_loop = intent.looping;
                if let Some(next_name) = intent.next_loop_clip {
                    self.pose_handler.next_loop = self.clips.get(&next_name).cloned();
                }
            }
        }
        self.swing_just_started = false;

        self.pose_handler.step(dt, cfg.animation_speed);
        self.offhand_handler.step(dt, cfg.animation_speed);
        self.swim_handler.step(dt, cfg.animation_speed);
        self.locomotion.step(dt, snap, cfg);

        let cam_sample = self
            .pose_handler
            .sample_bone("camera", partial)
            .or_else(|| self.pose_handler.sample_bone("camera_animation", partial))
            .or_else(|| self.offhand_handler.sample_bone("camera", partial))
            .or_else(|| self.swim_handler.sample_bone("camera", partial));
        self.camera
            .update_from_sample(cfg.camera_animations, cam_sample.as_ref());
    }

    pub fn camera_shake(&self, cfg: &PunchySettings) -> (f32, f32, f32, [f32; 3]) {
        if !cfg.camera_animations || !self.camera.active {
            return (0.0, 0.0, 0.0, [0.0, 0.0, 0.0]);
        }
        (
            self.camera.pitch_deg,
            self.camera.yaw_deg,
            self.camera.roll_deg,
            [
                self.camera.offset.x,
                self.camera.offset.y,
                self.camera.offset.z,
            ],
        )
    }

    fn sample_split_bone(
        &self,
        bone_name: &str,
        main_hand: bool,
        arm: pose::Arm,
        offhand_has_item: bool,
        partial: f32,
    ) -> Option<pose::Sample> {
        if main_hand {
            self.pose_handler
                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                .or_else(|| {
                    self.swim_handler
                        .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                })
        } else if bone_name == "body" {
            self.offhand_handler
                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                .or_else(|| {
                    self.pose_handler
                        .is_dual_handed_now(offhand_has_item, partial)
                        .then(|| {
                            self.pose_handler.sample_bone_for_arm(
                                bone_name,
                                arm,
                                offhand_has_item,
                                partial,
                            )
                        })
                        .flatten()
                })
                .or_else(|| {
                    self.swim_handler
                        .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                })
        } else {
            self.offhand_handler
                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                .or_else(|| {
                    self.pose_handler
                        .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                })
                .or_else(|| {
                    self.swim_handler
                        .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                })
        }
    }

    pub fn evaluate_hand(
        &self,
        main_hand: bool,
        right_arm: bool,
        item_id: &str,
        other_use_kind: PunchyUseKind,
        partial: f32,
        snap: &PunchySnapshot,
        cfg: &PunchySettings,
    ) -> PunchyHandOutput {
        let l = if right_arm { 1.0f32 } else { -1.0f32 };
        let arm = if right_arm {
            pose::Arm::Right
        } else {
            pose::Arm::Left
        };
        let is_empty = item_id.is_empty() || item_id == "minecraft:air";
        let offhand_has_item = !snap.off_item_id.is_empty() && snap.off_item_id != "minecraft:air";
        let active_other = snap.using_item && (snap.active_main_hand != main_hand);
        let other_charged_crossbow = if main_hand {
            snap.off_charged_crossbow
        } else {
            snap.main_charged_crossbow
        };
        let hide_for_other_use = active_other
            && match other_use_kind {
                PunchyUseKind::Spyglass | PunchyUseKind::Bow => true,
                PunchyUseKind::Crossbow => !other_charged_crossbow,
                _ => false,
            };
        let effective_empty = is_empty || hide_for_other_use;

        let arm_bone_name = if right_arm { "right_arm" } else { "left_arm" };
        let item_bone_name = if right_arm { "item_right" } else { "item_left" };
        let grip_bone_name = if right_arm {
            "itemgrip_right"
        } else {
            "itemgrip_left"
        };

        let arm_sample =
            self.sample_split_bone(arm_bone_name, main_hand, arm, offhand_has_item, partial);
        let item_sample =
            self.sample_split_bone(item_bone_name, main_hand, arm, offhand_has_item, partial);
        let grip_sample =
            self.sample_split_bone(grip_bone_name, main_hand, arm, offhand_has_item, partial);
        let body_sample = self.sample_split_bone("body", main_hand, arm, offhand_has_item, partial);

        let hide_empty_effect = !main_hand
            && is_empty
            && self.pose_handler.is_playing
            && self.pose_handler.current_clip.as_ref().is_some_and(|c| {
                c.is_effect_active("hide_offhand_if_empty", self.pose_handler.current_time)
            });
        let offhand_animating = arm_sample.is_some()
            || self.offhand_handler.is_playing
            || self.offhand_handler.blend_remaining > 0.0
            || self.swim_handler.is_playing;
        let render_arm = if hide_for_other_use || hide_empty_effect {
            false
        } else if !main_hand && is_empty {
            cfg.show_empty_offhand || offhand_animating
        } else {
            true
        };

        // Base view-space scene pose matching Horizon HMI's exact hand frame
        let low_item = item_id.to_ascii_lowercase();
        let short_item = low_item.strip_prefix("minecraft:").unwrap_or(&low_item);
        let this_use_kind = if main_hand {
            snap.main_use_kind
        } else {
            snap.off_use_kind
        };
        let is_block_item = if main_hand {
            snap.main_is_block
        } else {
            snap.off_is_block
        };
        let should_translate = if main_hand {
            snap.main_should_translate
        } else {
            snap.off_should_translate
        };
        let render_as_block = if main_hand {
            snap.main_render_as_block
        } else {
            snap.off_render_as_block
        };
        let apply_block_rot = if main_hand {
            snap.main_apply_block_rot
        } else {
            snap.off_apply_block_rot
        };

        let is_lantern = short_item == "lantern" || short_item == "soul_lantern";
        let is_bell = short_item == "bell";
        let is_hanging_sign = short_item.ends_with("_hanging_sign");
        let is_flower_litter = matches!(short_item, "pink_petals" | "wildflowers" | "leaf_litter");
        let is_end_crystal = short_item == "end_crystal";
        let is_painting_or_frame =
            matches!(short_item, "painting" | "item_frame" | "glow_item_frame");
        let is_door = short_item.ends_with("_door");
        let is_bed = short_item.ends_with("_bed");
        let is_filled_map = short_item == "filled_map";
        let is_totem = short_item == "totem_of_undying";
        let is_shears = short_item == "shears";
        let is_skull = short_item.ends_with("_skull") || short_item.ends_with("_head");
        let is_dragon_head = short_item == "dragon_head";
        let is_milk_bucket = short_item == "milk_bucket";
        let is_bucket = matches!(
            short_item,
            "bucket"
                | "water_bucket"
                | "lava_bucket"
                | "powder_snow_bucket"
                | "axolotl_bucket"
                | "pufferfish_bucket"
                | "tadpole_bucket"
                | "salmon_bucket"
                | "cod_bucket"
                | "tropical_fish_bucket"
        ) || short_item.starts_with("frog_bucket_");
        let is_hangable_special = is_bell
            || is_lantern
            || is_hanging_sign
            || is_flower_litter
            || is_end_crystal
            || is_painting_or_frame;

        let mut scene_offset = math::Mat4::IDENTITY.translate(math::Vec3::new(
            0.2 * l + cfg.x_offset * l,
            cfg.y_offset,
            cfg.z_offset,
        ));
        if !effective_empty {
            scene_offset = scene_offset.translate(math::Vec3::new(0.0, 0.0, -0.16));
            if is_hangable_special {
                if is_flower_litter {
                    scene_offset = scene_offset.translate(math::Vec3::new(0.0, 0.25, -0.05));
                } else if is_end_crystal {
                    scene_offset = scene_offset
                        .translate(math::Vec3::new(0.0, 0.0, -0.12))
                        .rotate_x(-10.0 * math::DEG_TO_RAD);
                } else {
                    scene_offset = scene_offset
                        .translate(math::Vec3::new(0.0, -0.1, 0.05))
                        .rotate_x(25.0 * math::DEG_TO_RAD);
                }
            } else if this_use_kind != PunchyUseKind::Crossbow {
                scene_offset = scene_offset
                    .translate(math::Vec3::new(0.0, -0.12, 0.0))
                    .rotate_z(-6.0 * l * math::DEG_TO_RAD)
                    .rotate_x(6.0 * math::DEG_TO_RAD);
            }
            scene_offset = scene_offset.translate(math::Vec3::new(0.0, -0.35, 0.2));
        } else {
            scene_offset = scene_offset.translate(math::Vec3::new(0.0, 0.0, -0.08));
        }
        let scene_prefix = self.locomotion.apply_matrix(scene_offset, arm, cfg);

        // Bedrock hierarchy delta for `body -> arm` using exact bone bind orientation (`chain_rot_and_translation`)
        // pivoted around Horizon's hand/wrist point so arm & tool stay locked together on every swing.
        let body_tup = body_sample.as_ref().map(|s| (s.pos, s.rot_deg, s.scl));
        let arm_tup = arm_sample.as_ref().map(|s| (s.pos, s.rot_deg, s.scl));
        let (arm_t_cam, arm_r_delta) = self
            .geo_rig
            .chain_rot_and_translation(&["body", arm_bone_name], &[body_tup, arm_tup]);
        let wrist_pivot = if !effective_empty {
            math::Vec3::new(0.3 * l, -0.05, -0.2)
        } else {
            math::Vec3::new(0.3 * l, -0.4, 0.0)
        };
        let base_scene = scene_prefix
            .translate(arm_t_cam)
            .translate(wrist_pivot)
            .mul(arm_r_delta)
            .translate(wrist_pivot.mul(-1.0));

        // Arm mesh pose
        let mut arm_mat = base_scene;
        if !effective_empty {
            arm_mat = arm_mat
                .translate(math::Vec3::new(1.5 * l, -0.3, -0.6))
                .rotate_x_at(15.0 * math::DEG_TO_RAD, 0.5 * l, 0.5, 0.5)
                .rotate_y_at(35.0 * l * math::DEG_TO_RAD, 0.5 * l, 0.5, 0.5)
                .rotate_z_at(-65.0 * l * math::DEG_TO_RAD, 0.5 * l, 0.5, 0.5)
                .scale(math::Vec3::splat(0.9));
        }

        // Item base rest pose + Horizon per-item/per-tool alignment
        let mut item_mat = base_scene
            .translate(math::Vec3::new(0.5 * l, -0.15, -0.85))
            .rotate_x_at(15.0 * math::DEG_TO_RAD, 0.5, 0.5, 0.5)
            .scale(math::Vec3::splat(0.9));

        let is_sword = short_item.ends_with("_sword");
        let is_axe = short_item.ends_with("_axe");
        let is_pickaxe = short_item.ends_with("_pickaxe");
        let is_shovel = short_item.ends_with("_shovel");
        let is_hoe = short_item.ends_with("_hoe");
        let is_spear = this_use_kind == PunchyUseKind::Spear || short_item.ends_with("_spear");
        let is_trident = this_use_kind == PunchyUseKind::Trident || short_item == "trident";
        let is_mace = short_item == "mace";
        let is_fishing_rod = short_item.contains("fishing_rod");
        let is_tool_or_weapon = is_sword
            || is_axe
            || is_pickaxe
            || is_shovel
            || is_hoe
            || is_mace
            || is_spear
            || is_trident;
        let item_rule = self.tuning.resolve(item_id, is_block_item);
        let tuning_tx = if is_block_item
            || render_as_block
            || is_filled_map
            || is_hangable_special
            || is_door
            || is_bed
        {
            None
        } else if right_arm {
            item_rule.transform_right.or(item_rule.transform_left)
        } else {
            item_rule.transform_left.or(item_rule.transform_right)
        };
        let has_tuning_tx = tuning_tx.is_some();

        let base_grip_y = if is_tool_or_weapon || is_fishing_rod || is_shears {
            0.28
        } else {
            0.5
        };
        let item_pivot = if let Some(tx) = tuning_tx {
            math::Vec3::new(0.5 + tx.pivot_x, base_grip_y + tx.pivot_y, 0.5 + tx.pivot_z)
        } else {
            math::Vec3::new(0.5, base_grip_y, 0.5)
        };

        if is_spear {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, 0.0, -0.1))
                .rotate_y(10.0 * l * math::DEG_TO_RAD);
        }
        if is_bed {
            item_mat = item_mat
                .translate(math::Vec3::new(0.13 * l, 0.0, 0.37))
                .rotate_y_at(180.0 * l * math::DEG_TO_RAD, -0.15 * l, -0.4, 0.0);
        }
        if is_hangable_special {
            if !is_end_crystal {
                item_mat = item_mat.translate(math::Vec3::new(0.0, -0.62, 0.0));
            }
            if is_hanging_sign {
                item_mat = item_mat.translate(math::Vec3::new(0.0, -0.07, 0.0));
            }
            if is_flower_litter {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.0, 0.4, 0.0))
                    .rotate_x(-70.0 * math::DEG_TO_RAD);
            } else {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.0, 0.0, 0.2))
                    .rotate_x(-25.0 * math::DEG_TO_RAD);
            }
            if is_end_crystal {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.0, 0.25, 0.0))
                    .scale(math::Vec3::splat(0.7));
            } else if is_bell {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.15 * l, -0.05, -0.1))
                    .scale(math::Vec3::splat(1.2));
            }
        } else if is_painting_or_frame {
            item_mat = item_mat
                .rotate_x(-25.0 * math::DEG_TO_RAD)
                .translate(math::Vec3::new(0.0, -0.65, 0.0));
        } else if is_block_item && render_as_block {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, -0.025, -0.025))
                .rotate_x(-5.0 * math::DEG_TO_RAD);
        }

        if is_door {
            item_mat = item_mat
                .translate(math::Vec3::new(0.1 * l, -0.35, 0.25))
                .rotate_z(-10.0 * l * math::DEG_TO_RAD)
                .rotate_y(-90.0 * l * math::DEG_TO_RAD);
        } else if is_bed {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, 0.0, 0.17))
                .rotate_y_at(-35.0 * l * math::DEG_TO_RAD, 0.3 * l, -0.4, 0.0)
                .scale(math::Vec3::splat(0.9));
        }
        if is_shovel && !has_tuning_tx {
            item_mat = item_mat
                .translate(math::Vec3::new(-0.09 * l, 0.0, 0.0))
                .rotate_y(80.0 * l * math::DEG_TO_RAD);
        }
        if is_filled_map {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, -0.05, -0.05))
                .rotate_x(-40.0 * math::DEG_TO_RAD)
                .rotate_y(-10.0 * l * math::DEG_TO_RAD)
                .rotate_z(5.0 * l * math::DEG_TO_RAD);
        } else if is_totem {
            item_mat = item_mat.translate(math::Vec3::new(-0.02 * l, 0.04, 0.0));
        } else if !has_tuning_tx
            && (should_translate
                || (!is_block_item
                    && !is_tool_or_weapon
                    && !matches!(
                        this_use_kind,
                        PunchyUseKind::Bow
                            | PunchyUseKind::Crossbow
                            | PunchyUseKind::Block
                            | PunchyUseKind::Trident
                            | PunchyUseKind::Spear
                    )
                    && short_item != "bone"
                    && !is_filled_map
                    && !is_totem))
        {
            item_mat = item_mat
                .translate(math::Vec3::new(-0.05 * l, 0.0, 0.0))
                .rotate_x(-8.0 * math::DEG_TO_RAD)
                .rotate_y(-10.0 * l * math::DEG_TO_RAD)
                .rotate_z(6.0 * l * math::DEG_TO_RAD);
        }
        if is_shears {
            if !right_arm {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.0, 0.0, 0.1))
                    .rotate_y(180.0 * math::DEG_TO_RAD);
            }
            item_mat = item_mat.rotate_z(45.0 * math::DEG_TO_RAD);
        }
        if is_skull && !is_dragon_head {
            item_mat = item_mat
                .translate(math::Vec3::new(-0.1 * l, 0.11, 0.0))
                .rotate_z(15.0 * l * math::DEG_TO_RAD)
                .rotate_y(-85.0 * l * math::DEG_TO_RAD)
                .rotate_x(-55.0 * math::DEG_TO_RAD);
        } else if is_dragon_head {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, 0.25, 0.0))
                .rotate_z(6.0 * l * math::DEG_TO_RAD)
                .rotate_y(160.0 * l * math::DEG_TO_RAD);
        }
        if is_bucket || is_milk_bucket {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, 0.025, -0.1))
                .rotate_y(180.0 * math::DEG_TO_RAD)
                .rotate_x(-82.5 * math::DEG_TO_RAD)
                .rotate_z(-20.0 * l * math::DEG_TO_RAD);
        }
        if is_trident && !has_tuning_tx {
            item_mat = item_mat
                .translate(math::Vec3::new(0.0, 0.0, -0.1))
                .rotate_y(40.0 * l * math::DEG_TO_RAD);
        }
        let tuning_mat = tuning_tx.map(|tx| {
            math::Mat4::IDENTITY
                .translate(math::Vec3::new(tx.off_x, tx.off_y, tx.off_z))
                .translate(item_pivot)
                .rotate_z(tx.rot_z * math::DEG_TO_RAD)
                .rotate_y(tx.rot_y * math::DEG_TO_RAD)
                .rotate_x(tx.rot_x * math::DEG_TO_RAD)
                .scale(math::Vec3::splat(tx.scale))
                .translate(item_pivot.mul(-1.0))
        });
        if let Some(tune) = tuning_mat {
            item_mat = item_mat.mul(tune);
        }
        if is_block_item
            && render_as_block
            && apply_block_rot
            && !is_flower_litter
            && short_item != "redstone"
            && !is_bell
        {
            item_mat = item_mat.translate(math::Vec3::new(0.0, 0.0, -0.05));
            if !is_lantern {
                item_mat = item_mat
                    .translate(math::Vec3::new(0.0, -0.15, 0.0))
                    .rotate_z(6.0 * l * math::DEG_TO_RAD)
                    .rotate_x(-8.0 * math::DEG_TO_RAD);
            }
            item_mat = item_mat
                .rotate_y(25.0 * l * math::DEG_TO_RAD)
                .scale(math::Vec3::splat(1.1));
        }

        if item_sample.is_some() || grip_sample.is_some() {
            // The display transform puts the handle at the item-frame origin for swords and
            // pickaxes. Express that point in the tuned frame so bone rotations don't move it.
            let grip_pivot = if is_sword || is_pickaxe {
                tuning_mat.map_or(math::Vec3::ZERO, |tune| {
                    tune.invert().transform_point(math::Vec3::ZERO)
                })
            } else {
                item_pivot
            };

            let arm_bind_rot = self.geo_rig.chain_bind_rot(&["body", arm_bone_name]);
            let arm_bind_inv = arm_bind_rot.invert();
            for s in [item_sample, grip_sample].into_iter().flatten() {
                let d_cam = arm_bind_rot.transform_point(clip::GeoRig::disp_vec(s.pos).mul(0.0625));
                let local_rot = math::Mat4::IDENTITY
                    .rotate_z(s.rot_deg.z * math::DEG_TO_RAD)
                    .rotate_y(-s.rot_deg.y * math::DEG_TO_RAD)
                    .rotate_x(-s.rot_deg.x * math::DEG_TO_RAD);
                let cam_rot = arm_bind_rot.mul(local_rot).mul(arm_bind_inv);
                item_mat = item_mat
                    .translate(d_cam)
                    .translate(grip_pivot)
                    .mul(cam_rot)
                    .scale(s.scl)
                    .translate(grip_pivot.mul(-1.0));
            }
        }

        PunchyHandOutput {
            arm_pose: arm_mat.m,
            item_pose: item_mat.m,
            render_arm,
            effective_empty,
        }
    }

    // ========================================================================
    // Punchy! Custom HUD Overlay UI (styled after Theme.java / BedrockUiStyle)
    // ========================================================================

    pub fn active_clip_label(&self) -> String {
        let main = if self.pose_handler.is_playing {
            self.pose_handler.current_clip.as_ref().map(|c| {
                format!(
                    "{} ({:.2}s/{:.2}s)",
                    c.name, self.pose_handler.current_time, c.length
                )
            })
        } else {
            None
        };
        let off = if self.offhand_handler.is_playing {
            self.offhand_handler
                .current_clip
                .as_ref()
                .map(|c| format!("off:{}", c.name))
        } else {
            None
        };
        match (main, off) {
            (Some(m), Some(o)) => format!("{m} | {o}"),
            (Some(m), None) => m,
            (None, Some(o)) => o,
            (None, None) => {
                if self.swim_handler.is_playing
                    && let Some(c) = &self.swim_handler.current_clip
                {
                    return format!("swim: {}", c.name);
                }
                "procedural-idle".to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn loads_bundled_punchy_data_files() {
        let candidates = [
            Path::new("mixins/holdmyitems/data"),
            Path::new("../../../mixins/holdmyitems/data"),
        ];
        let Some(data_dir) = candidates
            .iter()
            .find(|p| p.join("player.animation.json").is_file())
        else {
            return;
        };
        let anim = std::fs::read_to_string(data_dir.join("player.animation.json")).unwrap();
        let geo = std::fs::read_to_string(data_dir.join("player.geo.json")).unwrap();
        let mut engine = PunchyEngine::new();
        let count = engine.load_assets(&anim, &geo).unwrap();
        assert!(count >= 220, "expected >= 220 clips, got {count}");
        assert!(engine.geo_rig.bones.contains_key("right_arm"));
        assert!(engine.geo_rig.bones["right_arm"].bind_rot_deg.x < -90.0);
        assert!(engine.geo_rig.bones.contains_key("camera"));
        if data_dir.join("tuning_template.json").is_file() {
            let tuning = std::fs::read_to_string(data_dir.join("tuning_template.json")).unwrap();
            let loaded_rules = engine.ingest_tuning_json(&tuning).unwrap();
            assert!(loaded_rules > 0);
        }
    }

    #[test]
    fn swing_and_dual_hand_split_and_mirror_work() {
        let custom = r#"{
          "format_version": "1.8.0",
          "animations": {
            "custom_slash": {
              "animation_length": 0.5,
              "timeline": { "0.0": ["stop_if_offhand_item;"] },
              "bones": {
                "right_arm": { "rotation": [15, 25, -10] },
                "left_arm": { "rotation": [-40, 0, 0] }
              }
            },
            "shield_raise": {
              "animation_length": 0.3,
              "loop": "hold_on_last_frame",
              "bones": {
                "left_arm": { "rotation": [20, 30, 0] }
              }
            }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.clips = clip::parse_animation_json(custom).unwrap();
        engine.loaded = true;

        // With an offhand shield held, main hand `custom_slash` (`stop_if_offhand_item`) must NOT
        // sample `left_arm` from `custom_slash`, while `shield_raise` plays independently on offhand.
        assert!(engine.play_clip_by_name("custom_slash", true, true, false));
        assert!(engine.play_clip_by_name("shield_raise", false, true, true));

        let right_sample =
            engine
                .pose_handler
                .sample_bone_for_arm("right_arm", pose::Arm::Right, true, 0.0);
        let suppressed_left =
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, true, 0.0);
        let offhand_left =
            engine
                .offhand_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, true, 0.0);
        assert!(right_sample.is_some());
        assert!(suppressed_left.is_none());
        assert!(offhand_left.is_some());
    }

    #[test]
    fn single_hand_templates_never_animate_opposite_hand_or_leak_body_or_blend_out() {
        let custom = r#"{
          "format_version": "1.8.0",
          "animations": {
            "punch": {
              "animation_length": 0.4,
              "bones": {
                "right_arm": { "rotation": [30, 5, -5] },
                "left_arm": { "rotation": [30, -5, 5] },
                "body": { "position": [0, 1, 0] }
              }
            },
            "attack_1": {
              "animation_length": 0.4,
              "bones": {
                "right_arm": { "rotation": [45, 0, 0] },
                "left_arm": { "rotation": [45, 0, 0] }
              }
            },
            "attack_4": {
              "animation_length": 0.5,
              "timeline": { "0.0": ["dual_handed;"] },
              "bones": {
                "right_arm": { "rotation": [20, 10, 0] },
                "left_arm": { "rotation": [-15, -20, 0] },
                "body": { "position": [0, 0.5, 0] }
              }
            },
            "new_useitem_hoe_loop": {
              "animation_length": 0.4,
              "bones": {
                "right_arm": { "rotation": [-25, 12, -8] }
              }
            }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.clips = clip::parse_animation_json(custom).unwrap();
        engine.loaded = true;

        // 1. One-handed `punch` played on main Right hand with EMPTY offhand:
        //    only right_arm animates; left_arm and empty offhand render_arm remain false.
        let snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:air".to_owned(),
            off_item_id: "minecraft:air".to_owned(),
            ..Default::default()
        };
        let cfg = PunchySettings::default();
        assert!(engine.play_clip_by_name("punch", true, true, false));
        engine.pose_handler.step(0.05, 1.0);
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0)
                .is_some()
        );
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0)
                .is_none()
        );
        let off_out = engine.evaluate_hand(false, false, "", PunchyUseKind::None, 0.0, &snap, &cfg);
        assert!(
            !off_out.render_arm,
            "empty offhand must stay hidden on 1H clip"
        );

        // 2. Same check during blend-out: opposite arm must remain unsampled.
        engine.pose_handler.stop_with_blend_out(0.0);
        assert!(engine.pose_handler.blend_remaining > 0.0);
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0)
                .is_some()
        );
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0)
                .is_none()
        );

        // 3. Explicit `dual_handed` (`attack_4`) animates BOTH arms and renders empty offhand.
        assert!(engine.play_clip_by_name("attack_4", true, true, false));
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0)
                .is_some()
        );
        let off_dual =
            engine.evaluate_hand(false, false, "", PunchyUseKind::None, 0.0, &snap, &cfg);
        assert!(
            off_dual.render_arm,
            "dual_handed clip must animate & show supporting arm"
        );

        // 4. Right-only template (`new_useitem_hoe_loop`) played by a left-handed main arm mirrors onto
        //    Left arm ONLY and never drives the Right offhand.
        assert!(engine.play_clip_by_name("new_useitem_hoe_loop", true, false, false));
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0)
                .is_some()
        );
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0)
                .is_none()
        );
    }

    #[test]
    fn tool_clip_routing_and_eat_start_loop_chain() {
        let custom = r#"{
          "format_version": "1.8.0",
          "animations": {
            "new_punch_attack": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [10, 0, 0] }, "left_arm": { "rotation": [10, 0, 0] } } },
            "attack_1": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [20, 0, 0] }, "left_arm": { "rotation": [20, 0, 0] } } },
            "attack_2": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [25, 0, 0] }, "left_arm": { "rotation": [10, 5, 0] } } },
            "attack_3": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [30, 0, 0] }, "left_arm": { "rotation": [30, 0, 0] } } },
            "attack_4": { "animation_length": 0.4, "timeline": { "0.0": ["dual_handed;"] }, "bones": { "right_arm": { "rotation": [40, 0, 0] }, "left_arm": { "rotation": [40, 0, 0] } } },
            "attack_mace": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [50, 0, 0] } } },
            "eat_start": { "animation_length": 0.2, "bones": { "right_arm": { "rotation": [15, 0, 0] }, "left_arm": { "rotation": [15, 0, 0] } } },
            "eat_loop": { "animation_length": 0.3, "loop": true, "bones": { "right_arm": { "rotation": [25, 0, 0] }, "left_arm": { "rotation": [25, 0, 0] } } },
            "eat_end": { "animation_length": 0.2, "bones": { "right_arm": { "rotation": [5, 0, 0] }, "left_arm": { "rotation": [5, 0, 0] } } }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.clips = clip::parse_animation_json(custom).unwrap();
        engine.loaded = true;
        let cfg = PunchySettings {
            animation_speed: 1.0,
            ..Default::default()
        };

        // Pickaxe swings with 1H `attack_1` (per Guide), NOT dual-handed `attack_4`.
        let pick_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:diamond_pickaxe".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &pick_snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_1")
        );

        // Axe falls back to 1H `attack_mace` when `mining_use_foward` is absent from mock clips.
        let axe_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:iron_axe".to_owned(),
            off_item_id: "minecraft:shield".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &axe_snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_mace")
        );

        // Empty hand swings with `new_punch_attack`.
        let empty_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:air".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &empty_snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("new_punch_attack")
        );

        // Mace picks `attack_mace`.
        let mace_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:mace".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &mace_snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_mace")
        );

        // Eating chains `eat_start` -> `eat_loop` -> `eat_end` cleanly without animating left hand.
        let eat_snap = PunchySnapshot {
            main_hand_right: true,
            using_item: true,
            active_main_hand: true,
            main_item_id: "minecraft:cooked_beef".to_owned(),
            main_use_kind: PunchyUseKind::Food,
            ..Default::default()
        };
        engine.step_frame(0.05, 0.0, &eat_snap, &cfg);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("eat_start")
        );
        engine.step_frame(0.25, 0.0, &eat_snap, &cfg);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("eat_loop")
        );
        assert!(
            engine
                .pose_handler
                .sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0)
                .is_none()
        );

        let stop_eat = PunchySnapshot {
            using_item: false,
            ..eat_snap
        };
        engine.step_frame(0.05, 0.0, &stop_eat, &cfg);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("eat_end")
        );
    }

    #[test]
    fn bundled_guide_clip_hand_rules_hold_and_all_tools_route_cleanly() {
        let candidates = [
            Path::new("mixins/holdmyitems/data/player.animation.json"),
            Path::new("../../../mixins/holdmyitems/data/player.animation.json"),
            Path::new("native-data/holdmyitems/player.animation.json"),
            Path::new("../../../native-data/holdmyitems/player.animation.json"),
        ];
        let Some(anim_path) = candidates.iter().find(|p| p.is_file()) else {
            return;
        };
        let anim = std::fs::read_to_string(anim_path).unwrap();
        let clips = clip::parse_animation_json(&anim).unwrap();
        let new_engine = |clips| PunchyEngine {
            clips,
            loaded: true,
            ..Default::default()
        };
        for single in [
            "punch",
            "new_punch_attack",
            "attack_1",
            "attack_3",
            "attack_critical",
            "eat_loop",
            "drink_loop",
            "hand_in",
            "hand_out",
            "hand_in_sword",
            "hand_out_sword",
            "hand_in_spear",
            "new_mining_forward_loop",
            "new_mining_st_loop",
            "new_mining_sideways_loop",
            "new_mining_digging_loop",
            "use_shield",
            "use_horn",
            "throw_fishing_rod",
            "pull_fishing_rod",
            "interact",
        ] {
            let c = &clips[single];
            assert!(
                !pose::PoseHandler::is_dual_handed_at(c, 0.0, false),
                "{single} should be 1H"
            );
        }
        for dual in [
            "use_bow_right",
            "use_bow_shoot_right",
            "attack_2",
            "attack_4",
            "attack_5",
            "attack_combo_double_1",
            "sword_inspect_old",
            "swiming",
            "crawl",
            "climb",
            "shears_right",
            "set_fire_right",
            "throw_item",
            "golden_dandelion_inspect",
        ] {
            let c = &clips[dual];
            assert!(
                pose::PoseHandler::is_dual_handed_at(c, 0.0, false),
                "{dual} should be 2H"
            );
        }

        // Verify empty hand + tool + block + use swings against real clip library
        let mut engine = new_engine(clips);
        let cfg = PunchySettings {
            animation_speed: 1.0,
            ..Default::default()
        };
        let swing_cases: &[(&str, bool, bool, bool, &str)] = &[
            ("minecraft:air", false, false, false, "new_punch_attack"),
            ("minecraft:oak_planks", true, false, false, "interact"),
            ("minecraft:oak_planks", true, true, false, "interact"),
            (
                "minecraft:flint_and_steel",
                false,
                true,
                false,
                "set_fire_right",
            ),
            ("minecraft:shears", false, true, false, "shears_right"),
            (
                "minecraft:fishing_rod",
                false,
                true,
                true,
                "throw_fishing_rod",
            ),
            (
                "minecraft:fishing_rod",
                false,
                true,
                false,
                "pull_fishing_rod",
            ),
            ("minecraft:snowball", false, true, false, "throw_item"),
            (
                "minecraft:iron_spear",
                false,
                false,
                false,
                "attack_spear_v2",
            ),
            (
                "minecraft:iron_axe",
                false,
                true,
                false,
                "mining_use_foward",
            ),
            (
                "minecraft:iron_shovel",
                false,
                true,
                false,
                "new_mining_use_digging",
            ),
            (
                "minecraft:diamond_hoe",
                false,
                true,
                false,
                "mining_use_foward_2",
            ),
            ("minecraft:diamond_sword", false, false, false, "attack_1"),
            (
                "minecraft:iron_axe",
                false,
                false,
                false,
                "mining_use_foward",
            ),
            ("minecraft:diamond_pickaxe", false, false, false, "attack_1"),
            (
                "minecraft:iron_shovel",
                false,
                false,
                false,
                "new_mining_use_digging",
            ),
        ];
        for &(item, is_block, use_swing, hook_out, expected) in swing_cases {
            engine = new_engine(std::mem::take(&mut engine.clips));
            let s = PunchySnapshot {
                main_hand_right: true,
                main_item_id: item.to_owned(),
                main_is_block: is_block,
                use_swing,
                fishing_hook_out: hook_out,
                on_ground: true,
                ..Default::default()
            };
            engine.on_swing(true, &s, false);
            assert_eq!(
                engine
                    .pose_handler
                    .current_clip
                    .as_ref()
                    .map(|c| c.name.as_str()),
                Some(expected),
                "unexpected swing clip for {item} (use_swing={use_swing}, hook_out={hook_out})"
            );
        }

        // Verify mining loops match tool sets in Guide
        let mining_cases: &[(&str, bool, &str)] = &[
            ("minecraft:air", false, "new_punch_start"),
            ("minecraft:diamond_sword", false, "new_mining_st_start"),
            ("minecraft:iron_axe", false, "new_mining_sideways_start"),
            ("minecraft:iron_shovel", false, "new_mining_digging_start"),
            (
                "minecraft:diamond_pickaxe",
                false,
                "new_mining_forward_start",
            ),
            ("minecraft:stone", true, "full_block_mining_start"),
        ];
        for &(item, is_block, expected_start) in mining_cases {
            engine = new_engine(std::mem::take(&mut engine.clips));
            let s = PunchySnapshot {
                main_hand_right: true,
                main_item_id: item.to_owned(),
                main_is_block: is_block,
                block_breaking: true,
                on_ground: true,
                ..Default::default()
            };
            engine.step_frame(0.05, 0.0, &s, &cfg);
            assert_eq!(
                engine
                    .pose_handler
                    .current_clip
                    .as_ref()
                    .map(|c| c.name.as_str()),
                Some(expected_start),
                "unexpected mining start for {item}"
            );
        }

        // Verify climb / crawl movement overlay
        let mut engine = new_engine(engine.clips);
        let climb_snap = PunchySnapshot {
            main_hand_right: true,
            climbing: true,
            y_speed: 0.1,
            ..Default::default()
        };
        engine.step_frame(0.05, 0.0, &climb_snap, &cfg);
        assert_eq!(
            engine
                .swim_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("climb")
        );
    }

    #[test]
    fn molang_ternary_pre_post_and_full_spin_work() {
        let expr = molang::ExprProgram::compile("return q.anim_time >= 0.5 ? 90 : -90;").unwrap();
        assert!((expr.eval(0.1) - (-90.0)).abs() < 1.0e-4);
        assert!((expr.eval(0.5) - 90.0).abs() < 1.0e-4);

        let src = r#"{
          "format_version": "1.8.0",
          "animations": {
            "spin_test": {
              "animation_length": 1.0,
              "bones": {
                "right_arm": {
                  "rotation": {
                    "0.0": { "pre": [0, 0, 0], "post": [0, 0, 0] },
                    "1.0": [0, 360, 0]
                  },
                  "position": {
                    "0.0": { "pre": [1, 0, 0], "post": [3, 0, 0] },
                    "1.0": [5, 0, 0]
                  }
                }
              }
            }
          }
        }"#;
        let clips = clip::parse_animation_json(src).unwrap();
        let clip = &clips["spin_test"];
        let tr = &clip.tracks["right_arm"];
        let mid = pose::sample_track(tr, 0.5, 0.5, clip);
        assert!(
            (mid.rot_deg.y - 180.0).abs() < 1.0e-2,
            "expected 180 deg spin, got {}",
            mid.rot_deg.y
        );
        assert!(
            (mid.pos.x - 4.0).abs() < 1.0e-2,
            "expected post->next interp = 4.0, got {}",
            mid.pos.x
        );
    }

    #[test]
    fn hold_on_last_frame_clears_on_release_and_single_arm_dual_handed_works() {
        let src = r#"{
          "format_version": "1.8.0",
          "animations": {
            "use_shield": {
              "animation_length": 0.2,
              "loop": "hold_on_last_frame",
              "bones": { "right_arm": { "position": [3, 0, 0] } }
            },
            "drink_end": {
              "animation_length": 0.2,
              "loop": "hold_on_last_frame",
              "bones": { "right_arm": { "rotation": [10, 0, 0] } }
            },
            "newhorse_riding_mount": {
              "animation_length": 0.5,
              "timeline": { "0.0": ["dual_handed;"] },
              "bones": { "left_arm": { "rotation": [-15, 0, 0] } }
            }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.clips = clip::parse_animation_json(src).unwrap();
        engine.loaded = true;

        let shield_clip = engine.clips["use_shield"].clone();
        assert!(pose::PoseHandler::is_dual_handed_at(
            &engine.clips["newhorse_riding_mount"],
            0.1,
            false
        ));

        // 1. `play(..., hold=true)` holds after completion; subsequent `play(..., hold=false)` releases!
        engine.pose_handler.active_arm = Some(pose::Arm::Right);
        engine.pose_handler.play(shield_clip, 1.0, false, true);
        engine.pose_handler.step(0.5, 1.0);
        assert!(engine.pose_handler.is_playing);
        assert!(engine.pose_handler.hold_on_last_frame);

        let drink_end = engine.clips["drink_end"].clone();
        engine.pose_handler.play(drink_end, 1.0, true, false);
        assert!(!engine.pose_handler.hold_on_last_frame);
        engine.pose_handler.step(0.3, 1.0);
        assert!(
            !engine.pose_handler.is_playing,
            "drink_end must finish instead of freezing"
        );
    }

    #[test]
    fn swing_on_mining_release_is_not_killed_by_safety_stop_and_georig_chain_works() {
        let anim = r#"{
          "format_version": "1.8.0",
          "animations": {
            "attack_1": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [30, 0, 0] } } },
            "new_punch_attack": { "animation_length": 0.4, "bones": { "right_arm": { "rotation": [20, 0, 0] } } }
          }
        }"#;
        let geo = r#"{
          "format_version": "1.12.0",
          "minecraft:geometry": [{
            "description": { "identifier": "geometry.player" },
            "bones": [
              { "name": "body", "pivot": [0, 12, 0] },
              { "name": "right_arm", "parent": "body", "pivot": [-11, 16.6, -7], "rotation": [-100, 0, 0] },
              { "name": "item_right", "parent": "right_arm", "pivot": [-12, 8.5, -6] },
              { "name": "itemgrip_right", "parent": "item_right", "pivot": [-12, 8.5, -6] }
            ]
          }]
        }"#;
        let mut engine = PunchyEngine::new();
        engine.load_assets(anim, geo).unwrap();

        let id = engine
            .geo_rig
            .chain_delta(&["body", "right_arm"], &[None, None]);
        for i in 0..16 {
            let expected = if i % 5 == 0 { 1.0 } else { 0.0 };
            assert!(
                (id.m[i] - expected).abs() < 1.0e-5,
                "identity mismatch at {i}: {}",
                id.m[i]
            );
        }

        // Start mining with no end clip, stop breaking, swing on same frame -> swing survives!
        let cfg = PunchySettings::default();
        let mine_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:diamond_sword".to_owned(),
            block_breaking: true,
            ..Default::default()
        };
        engine.step_frame(0.05, 0.0, &mine_snap, &cfg);
        let release_snap = PunchySnapshot {
            block_breaking: false,
            ..mine_snap
        };
        engine.on_swing(true, &release_snap, false);
        engine.step_frame(0.05, 0.0, &release_snap, &cfg);
        assert!(engine.pose_handler.is_playing);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_1")
        );
    }

    #[test]
    fn pickaxe_swings_use_the_melee_combo_and_respect_the_other_hand() {
        let anim = r#"{
          "animations": {
            "attack_1": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [30, 0, 0] } } },
            "attack_2": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [10, 0, 0] }, "left_arm": { "rotation": [-20, 0, 0] } } },
            "attack_3": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [20, 0, 0] } } },
            "attack_critical": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [-30, 0, 0] } } },
            "new_mining_forward_start": { "animation_length": 0.25, "bones": {} },
            "interact": { "animation_length": 0.5, "bones": {} }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.merge_animation_json(anim).unwrap();
        let ground = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:diamond_pickaxe".to_owned(),
            on_ground: true,
            ..Default::default()
        };
        let fall = PunchySnapshot {
            on_ground: false,
            y_speed: -0.2,
            ..ground.clone()
        };
        let sprint_fall = PunchySnapshot {
            sprinting: true,
            ..fall.clone()
        };
        let use_swing = PunchySnapshot {
            use_swing: true,
            ..ground.clone()
        };
        for (snap, expected) in [
            (&ground, "attack_1"),
            (&fall, "attack_critical"),
            (&use_swing, "interact"),
            (&sprint_fall, "attack_2"),
            (&ground, "attack_1"),
        ] {
            engine.on_swing(true, snap, false);
            assert!(engine.active_clip_label().starts_with(expected));
        }
        engine.step_frame(1.1, 0.0, &ground, &PunchySettings::default());
        engine.on_swing(true, &ground, false);
        assert!(engine.active_clip_label().starts_with("attack_1"));

        let shield = PunchySnapshot {
            off_item_id: "minecraft:shield".to_owned(),
            ..ground
        };
        engine.on_swing(true, &shield, false);
        assert!(engine.active_clip_label().starts_with("attack_1"));
    }

    #[test]
    fn pickaxe_mining_uses_the_holding_arm_and_yields_to_a_new_swing() {
        let anim = r#"{
          "animations": {
            "new_mining_forward_start": { "animation_length": 0.25, "bones": { "right_arm": { "rotation": [10, 0, 0] }, "left_arm": { "rotation": [10, 0, 0] } } },
            "new_mining_forward_loop": { "loop": true, "animation_length": 0.5, "bones": { "right_arm": { "rotation": [40, 0, 0] }, "left_arm": { "rotation": [40, 0, 0] } } },
            "new_mining_forward_end": { "animation_length": 0.3, "bones": { "right_arm": { "rotation": [20, 0, 0] }, "left_arm": { "rotation": [20, 0, 0] } } },
            "attack_1": { "animation_length": 0.5, "bones": { "left_arm": { "rotation": [-30, 0, 0] } } }
          }
        }"#;
        let cfg = PunchySettings {
            arm_physics: false,
            ..Default::default()
        };
        let mut engine = PunchyEngine::new();
        engine.merge_animation_json(anim).unwrap();
        let idle = PunchySnapshot {
            main_hand_right: false,
            main_item_id: "minecraft:iron_pickaxe".to_owned(),
            off_item_id: "minecraft:shield".to_owned(),
            on_ground: true,
            ..Default::default()
        };
        let mining = PunchySnapshot {
            block_breaking: true,
            ..idle.clone()
        };
        let hand = |engine: &PunchyEngine, main_hand, snap: &PunchySnapshot| {
            let id = if main_hand {
                &snap.main_item_id
            } else {
                &snap.off_item_id
            };
            engine.evaluate_hand(
                main_hand,
                !main_hand,
                id,
                PunchyUseKind::None,
                0.0,
                snap,
                &cfg,
            )
        };
        let idle_main = hand(&engine, true, &idle);
        let idle_off = hand(&engine, false, &idle);

        engine.step_frame(0.05, 0.0, &mining, &cfg);
        assert!(
            engine
                .active_clip_label()
                .starts_with("new_mining_forward_start")
        );
        engine.on_swing(true, &mining, true);
        engine.step_frame(0.25, 0.0, &mining, &cfg);
        engine.step_frame(0.7, 0.0, &mining, &cfg);
        assert!(
            engine
                .active_clip_label()
                .starts_with("new_mining_forward_loop")
        );
        assert_ne!(hand(&engine, true, &mining).arm_pose, idle_main.arm_pose);
        let mining_off = hand(&engine, false, &mining);
        assert_eq!(mining_off.arm_pose, idle_off.arm_pose);
        assert_eq!(mining_off.item_pose, idle_off.item_pose);

        engine.step_frame(0.05, 0.0, &idle, &cfg);
        assert!(
            engine
                .active_clip_label()
                .starts_with("new_mining_forward_end")
        );
        engine.step_frame(0.3, 0.0, &idle, &cfg);
        assert_eq!(engine.active_clip_label(), "procedural-idle");

        engine.step_frame(0.05, 0.0, &mining, &cfg);
        engine.on_swing(true, &idle, false);
        engine.step_frame(0.05, 0.0, &idle, &cfg);
        assert!(engine.active_clip_label().starts_with("attack_1"));
    }

    #[test]
    fn pickaxe_grip_rotations_keep_the_handle_in_the_fist() {
        let anim = r#"{
          "animations": {
            "attack_1": {
              "animation_length": 0.5,
              "bones": {
                "item_right": { "rotation": [45, 0, 0] },
                "item_left": { "rotation": [45, 0, 0] },
                "itemgrip_right": { "rotation": [0, 50, 0] },
                "itemgrip_left": { "rotation": [0, -50, 0] }
              }
            }
          }
        }"#;
        let tuning = r#"{
          "item": {
            "PICKAXE": {
              "transforms": {
                "left": { "scale": 0.5, "offX": 0.25, "offY": -0.125, "offZ": 0.375, "rotZ": 90, "pivotX": -0.5, "pivotY": -0.28, "pivotZ": -0.5 }
              }
            }
          }
        }"#;
        let cfg = PunchySettings {
            arm_physics: false,
            ..Default::default()
        };
        let pickaxe = "minecraft:diamond_pickaxe";
        // The left-hand tuning puts its pivot at zero and maps (x,y,z) to
        // (0.25 - y/2, -0.125 + x/2, 0.375 + z/2). Its grip point maps to zero.
        for (main_hand, handle) in [
            (true, math::Vec3::ZERO),
            (false, math::Vec3::new(0.25, 0.5, -0.75)),
        ] {
            let mut engine = PunchyEngine::new();
            engine.merge_animation_json(anim).unwrap();
            if !main_hand {
                engine.ingest_tuning_json(tuning).unwrap();
            }
            let (main_item, off_item) = if main_hand {
                (pickaxe, "")
            } else {
                ("minecraft:shield", pickaxe)
            };
            let snap = PunchySnapshot {
                main_hand_right: true,
                main_item_id: main_item.to_owned(),
                off_item_id: off_item.to_owned(),
                on_ground: true,
                ..Default::default()
            };
            let hand = |engine: &PunchyEngine| {
                engine.evaluate_hand(
                    main_hand,
                    main_hand,
                    pickaxe,
                    PunchyUseKind::None,
                    0.0,
                    &snap,
                    &cfg,
                )
            };
            let rest = hand(&engine);
            engine.on_swing(main_hand, &snap, false);
            engine.step_frame(0.25, 0.0, &snap, &cfg);
            let swing = hand(&engine);
            let rest_item = math::Mat4 { m: rest.item_pose };
            let swing_item = math::Mat4 { m: swing.item_pose };
            assert_eq!(
                swing.arm_pose, rest.arm_pose,
                "grip animation must not move the arm"
            );
            assert!(
                rest_item
                    .transform_point(handle)
                    .sub(swing_item.transform_point(handle))
                    .length_sq()
                    < 1.0e-6,
                "handle drifted in the {} hand",
                if main_hand { "right" } else { "left" }
            );
            let tip = handle.add(math::Vec3::new(0.0, 1.0, 0.0));
            assert!(
                rest_item
                    .transform_point(tip)
                    .sub(swing_item.transform_point(tip))
                    .length_sq()
                    > 1.0e-2
            );
        }
    }

    #[test]
    fn sword_transforms_and_hilt_pivot_keep_grip_anchored_on_attack_1_2_3_critical() {
        let tuning = r#"{
          "item": {
            "SWORD": {
              "customAnimation": [{ "type": "attack", "var_1": "attack_1", "var_2": "attack_2", "var_3": "attack_3", "critical_hit": "attack_critical" }],
              "transforms": {
                "right": { "scale": 1.0, "offX": 0.0, "offY": 0.0, "offZ": 0.0, "rotX": 12.256821, "rotY": 2.8015594, "rotZ": 0.0, "pivotX": 0.0, "pivotY": 0.03891051, "pivotZ": 0.019455194 },
                "left":  { "scale": 1.0, "offX": 0.0, "offY": 0.0, "offZ": 0.0, "rotX": 12.256821, "rotY": -2.8015594, "rotZ": 0.0, "pivotX": 0.0, "pivotY": 0.03891051, "pivotZ": 0.019455194 }
              }
            }
          }
        }"#;
        let anim = r#"{
          "format_version": "1.8.0",
          "animations": {
            "attack_1": {
              "animation_length": 0.5,
              "bones": {
                "itemgrip_right": { "rotation": { "0.0": [0, 0, 0], "0.25": [68.4, 0, 0] } }
              }
            },
            "attack_2": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [10, 0, 0] } } },
            "attack_3": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [10, 0, 0] } } },
            "attack_critical": { "animation_length": 0.5, "bones": { "right_arm": { "rotation": [-40, 0, 0] } } }
          }
        }"#;
        let mut engine = PunchyEngine::new();
        engine.merge_animation_json(anim).unwrap();
        engine.ingest_tuning_json(tuning).unwrap();
        let cfg = PunchySettings {
            arm_physics: false,
            ..Default::default()
        };
        let snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:diamond_sword".to_owned(),
            on_ground: true,
            ..Default::default()
        };

        // Rest sword output
        let rest_out = engine.evaluate_hand(
            true,
            true,
            "minecraft:diamond_sword",
            PunchyUseKind::None,
            0.0,
            &snap,
            &cfg,
        );
        // The fist stays put: the frame origin seen through the sword tuning transform.
        let piv = math::Vec3::new(0.5, 0.28 + 0.03891051, 0.5 + 0.019455194);
        let hilt = math::Mat4::IDENTITY
            .translate(piv)
            .rotate_y(2.8015594 * math::DEG_TO_RAD)
            .rotate_x(12.256821 * math::DEG_TO_RAD)
            .translate(piv.mul(-1.0))
            .invert()
            .transform_point(math::Vec3::ZERO);
        let rest_hilt = math::Mat4 {
            m: rest_out.item_pose,
        }
        .transform_point(hilt);

        // During `attack_1` (at t=0.25 where `itemgrip_right` pitches +68.4 deg), the sword hilt stays anchored!
        engine.on_swing(true, &snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_1")
        );
        engine.pose_handler.step(0.25, 1.0);
        let swing_out = engine.evaluate_hand(
            true,
            true,
            "minecraft:diamond_sword",
            PunchyUseKind::None,
            0.0,
            &snap,
            &cfg,
        );
        let swing_hilt = math::Mat4 {
            m: swing_out.item_pose,
        }
        .transform_point(hilt);
        assert!(
            rest_hilt.sub(swing_hilt).length_sq() < 1.0e-5,
            "sword hilt drifted during itemgrip_right rotation"
        );

        // Next swings cycle through attack_2, attack_3, and airborne crit hits attack_critical
        engine.on_swing(true, &snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_2")
        );
        engine.on_swing(true, &snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_3")
        );
        let crit_snap = PunchySnapshot {
            on_ground: false,
            y_speed: -0.2,
            ..snap
        };
        engine.on_swing(true, &crit_snap, false);
        assert_eq!(
            engine
                .pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("attack_critical")
        );
    }

    #[test]
    fn sword_combo_cycles_in_order_resets_and_crits_only_when_falling() {
        let mk = |n: &str| {
            format!(
                r#""{n}": {{ "animation_length": 0.4, "bones": {{ "right_arm": {{ "rotation": [10, 0, 0] }}, "left_arm": {{ "rotation": [10, 0, 0] }} }} }}"#
            )
        };
        let json = format!(
            r#"{{ "format_version": "1.8.0", "animations": {{ {}, {}, {}, {} }} }}"#,
            mk("attack_1"),
            mk("attack_2"),
            mk("attack_3"),
            mk("attack_critical")
        );
        let mut e = PunchyEngine::new();
        e.merge_animation_json(&json).unwrap();
        let cfg = PunchySettings {
            animation_speed: 1.0,
            ..Default::default()
        };
        let ground = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:iron_sword".to_owned(),
            off_item_id: "minecraft:air".to_owned(),
            on_ground: true,
            ..Default::default()
        };
        let cur = |e: &PunchyEngine| {
            e.pose_handler
                .current_clip
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap()
        };
        let mut seen = Vec::new();
        for _ in 0..4 {
            e.on_swing(true, &ground, false);
            seen.push(cur(&e));
            e.step_frame(0.05, 0.0, &ground, &cfg);
        }
        assert_eq!(seen, ["attack_1", "attack_2", "attack_3", "attack_1"]);
        let fall = PunchySnapshot {
            on_ground: false,
            y_speed: -0.4,
            ..ground.clone()
        };
        e.on_swing(true, &fall, false);
        assert_eq!(cur(&e), "attack_critical");
        e.on_swing(true, &ground, false);
        assert_eq!(cur(&e), "attack_2");
        let sprint_fall = PunchySnapshot {
            sprinting: true,
            ..fall.clone()
        };
        e.on_swing(true, &sprint_fall, false);
        assert_eq!(cur(&e), "attack_3");
        for _ in 0..30 {
            e.step_frame(0.05, 0.0, &ground, &cfg);
        }
        e.on_swing(true, &ground, false);
        assert_eq!(cur(&e), "attack_1");
        let shield = PunchySnapshot {
            off_item_id: "minecraft:shield".to_owned(),
            ..ground.clone()
        };
        for _ in 0..30 {
            e.step_frame(0.05, 0.0, &shield, &cfg);
        }
        let mut seen = Vec::new();
        for _ in 0..4 {
            e.on_swing(true, &shield, false);
            seen.push(cur(&e));
            e.step_frame(0.05, 0.0, &shield, &cfg);
        }
        // attack_2 is a known two-arm clip, so with an occupied offhand only 1 and 3 are used.
        assert_eq!(seen, ["attack_1", "attack_3", "attack_1", "attack_3"]);
        let other = PunchySnapshot {
            main_item_id: "minecraft:diamond_sword".to_owned(),
            ..ground.clone()
        };
        e.on_swing(true, &other, false);
        assert_eq!(cur(&e), "attack_1");
    }

    #[test]
    fn blend_takes_shortest_euler_path_so_full_turn_clips_do_not_rewind() {
        let full = pose::Sample {
            rot_deg: math::Vec3::new(-360.0, 0.0, 0.0),
            ..Default::default()
        };
        let rest = pose::Sample::default();
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            // -360 deg is the rest pose: the blend must stay put (mod 360), not sweep a full turn.
            assert!(
                (full.blend(&rest, t).rot_deg.x + 360.0).abs() < 1.0e-3,
                "-360 -> 0 must not spin at t={t}"
            );
            assert!(rest.blend(&full, t).rot_deg.x.abs() < 1.0e-3);
        }
        let mid = pose::Sample {
            rot_deg: math::Vec3::new(-193.0, 0.0, 0.0),
            ..Default::default()
        };
        // -193 and 0 are 167 deg apart the short way: keep turning the same direction.
        assert!((mid.blend(&rest, 0.5).rot_deg.x - (-276.5)).abs() < 1.0e-3);
    }

    #[test]
    fn chained_sword_swing_blends_from_current_pose_instead_of_snapping_to_rest() {
        let mk = |n: &str, x: f32| {
            format!(
                r#""{n}": {{ "animation_length": 1.0, "bones": {{ "right_arm": {{ "rotation": [{x}, 0, 0] }} }} }}"#
            )
        };
        let json = format!(
            r#"{{ "format_version": "1.8.0", "animations": {{ {}, {}, {}, {} }} }}"#,
            mk("attack_1", 60.0),
            mk("attack_2", 0.0),
            mk("attack_3", 0.0),
            mk("attack_critical", 0.0)
        );
        let mut e = PunchyEngine::new();
        e.merge_animation_json(&json).unwrap();
        let cfg = PunchySettings {
            animation_speed: 1.0,
            ..Default::default()
        };
        let snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:iron_sword".to_owned(),
            off_item_id: "minecraft:air".to_owned(),
            on_ground: true,
            ..Default::default()
        };
        e.on_swing(true, &snap, false);
        for _ in 0..10 {
            e.step_frame(0.02, 0.0, &snap, &cfg);
        }
        let before = e
            .pose_handler
            .sample_bone("right_arm", 0.0)
            .unwrap()
            .rot_deg
            .x;
        assert!(before > 30.0);
        e.on_swing(true, &snap, false);
        let after = e
            .pose_handler
            .sample_bone("right_arm", 0.0)
            .unwrap()
            .rot_deg
            .x;
        assert!(
            (after - before).abs() < 1.0,
            "pose popped from {before} to {after} on chained swing"
        );
    }
}
