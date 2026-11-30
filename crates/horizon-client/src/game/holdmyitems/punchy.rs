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
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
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
        "easeInSine", "easeOutSine", "easeInOutSine",
        "easeInQuad", "easeOutQuad", "easeInOutQuad",
        "easeInCubic", "easeOutCubic", "easeInOutCubic",
        "easeInQuart", "easeOutQuart", "easeInOutQuart",
        "easeInQuint", "easeOutQuint", "easeInOutQuint",
        "easeInExpo", "easeOutExpo", "easeInOutExpo",
        "easeInCirc", "easeOutCirc", "easeInOutCirc",
        "easeInBack", "easeOutBack", "easeInOutBack",
        "easeInElastic", "easeOutElastic", "easeInOutElastic",
        "easeInBounce", "easeOutBounce", "easeInOutBounce",
    ];

    pub const EASING_POINTS: [f32; 4] = [0.0, 0.33333334, 0.6666667, 1.0];

    pub fn easing_named(text: &str) -> Option<usize> {
        let norm: String = text
            .trim()
            .chars()
            .filter(|c| *c != '_' && *c != '-' && *c != ' ')
            .flat_map(|c| c.to_lowercase())
            .collect();
        EASING_NAMES.iter().position(|n| n.eq_ignore_ascii_case(&norm))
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
            5 => if x < 0.5 { 2.0 * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(2) / 2.0 },
            6 => x * x * x,
            7 => 1.0 - (1.0 - x).powi(3),
            8 => if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 },
            9 => x * x * x * x,
            10 => 1.0 - (1.0 - x).powi(4),
            11 => if x < 0.5 { 8.0 * x * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(4) / 2.0 },
            12 => x * x * x * x * x,
            13 => 1.0 - (1.0 - x).powi(5),
            14 => if x < 0.5 { 16.0 * x * x * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(5) / 2.0 },
            15 => if x == 0.0 { 0.0 } else { 2.0f64.powf(10.0 * x - 10.0) },
            16 => if x == 1.0 { 1.0 } else { 1.0 - 2.0f64.powf(-10.0 * x) },
            17 => {
                if x == 0.0 { 0.0 }
                else if x == 1.0 { 1.0 }
                else if x < 0.5 { 2.0f64.powf(20.0 * x - 10.0) / 2.0 }
                else { (2.0 - 2.0f64.powf(-20.0 * x + 10.0)) / 2.0 }
            }
            18 => 1.0 - (1.0 - x * x).sqrt(),
            19 => (1.0 - (x - 1.0).powi(2)).sqrt(),
            20 => if x < 0.5 { (1.0 - (1.0 - (2.0 * x).powi(2)).sqrt()) / 2.0 } else { ((1.0 - (-2.0 * x + 2.0).powi(2)).sqrt() + 1.0) / 2.0 },
            21 => 2.70158 * x * x * x - 1.70158 * x * x,
            22 => 1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2),
            23 => if x < 0.5 {
                (2.0 * x).powi(2) * (7.189819 * x - BACK_IN_OUT) / 2.0
            } else {
                ((2.0 * x - 2.0).powi(2) * (3.5949095 * (x * 2.0 - 2.0) + BACK_IN_OUT) + 2.0) / 2.0
            },
            24 => if x == 0.0 { 0.0 } else if x == 1.0 { 1.0 } else { -(2.0f64.powf(10.0 * x - 10.0) * ((x * 10.0 - 10.75) * ELASTIC).sin()) },
            25 => if x == 0.0 { 0.0 } else if x == 1.0 { 1.0 } else { 2.0f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * ELASTIC).sin() + 1.0 },
            26 => if x == 0.0 { 0.0 } else if x == 1.0 { 1.0 } else if x < 0.5 {
                -(2.0f64.powf(20.0 * x - 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin()) / 2.0
            } else {
                2.0f64.powf(-20.0 * x + 10.0) * ((20.0 * x - 11.125) * ELASTIC_IN_OUT).sin() / 2.0 + 1.0
            },
            27 => 1.0 - bounce_out(1.0 - x),
            28 => bounce_out(x),
            29 => if x < 0.5 { (1.0 - bounce_out(1.0 - 2.0 * x)) / 2.0 } else { (1.0 + bounce_out(2.0 * x - 1.0)) / 2.0 },
            _ => x,
        }
    }

    pub fn carry_on_lagrange(values: &[Vec3; 4], prev_ts: f32, next_ts: f32, eased: f64) -> Option<Vec3> {
        let span = next_ts - prev_ts;
        let mut p = [0.0f64; 4];
        for i in 0..4 {
            let t = prev_ts + EASING_POINTS[i] * span;
            let raw = if span == 0.0 { 0.0 } else { (t - prev_ts) / span };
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
            match self { Self::Object(e) => Some(e), _ => None }
        }
        pub fn as_array(&self) -> Option<&[JsonValue]> {
            match self { Self::Array(a) => Some(a), _ => None }
        }
        pub fn as_str(&self) -> Option<&str> {
            match self { Self::String(s) => Some(s), _ => None }
        }
        pub fn as_f64(&self) -> Option<f64> {
            match self { Self::Number(n) => Some(*n), _ => None }
        }
        pub fn as_f32(&self) -> Option<f32> {
            self.as_f64().map(|v| v as f32)
        }
        pub fn get(&self, key: &str) -> Option<&JsonValue> {
            self.as_obj()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        }
        pub fn is_null(&self) -> bool {
            matches!(self, Self::Null)
        }
    }

    pub fn parse(src: &str) -> Result<JsonValue, String> {
        let mut p = Parser { bytes: src.as_bytes(), pos: 0 };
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
            while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n') {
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
                            return std::str::from_utf8(slice).map(str::to_owned).map_err(|e| e.to_string());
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
            let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
            raw.parse::<f64>().map_err(|e| format!("bad num '{raw}': {e}"))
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
    pub enum CmpOp { Lt, Le, Gt, Ge, Eq, Ne, And, Or }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FnCode {
        Sin, Cos, Tan, Abs, Sqrt, Floor, Ceil, Round,
        Min, Max, Clamp, Lerp, Smoothstep, Step, Sign, Mod, Pow, Exp, Select, Unknown,
    }

    impl FnCode {
        fn from_name(name: &str) -> Self {
            match name {
                "sin" => Self::Sin, "cos" => Self::Cos, "tan" => Self::Tan,
                "abs" => Self::Abs, "sqrt" => Self::Sqrt, "floor" => Self::Floor,
                "ceil" => Self::Ceil, "round" => Self::Round, "min" => Self::Min,
                "max" => Self::Max, "clamp" => Self::Clamp, "lerp" => Self::Lerp,
                "smoothstep" => Self::Smoothstep, "step" => Self::Step, "sign" => Self::Sign,
                "mod" => Self::Mod, "pow" => Self::Pow, "exp" => Self::Exp,
                "select" => Self::Select, _ => Self::Unknown,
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
        Call(FnCode, Vec<Node>),
    }

    impl Node {
        pub fn eval(&self, t: f64) -> f64 {
            match self {
                Self::Const(v) => *v,
                Self::AnimTime => t,
                Self::Neg(n) => -n.eval(t),
                Self::Not(n) => if n.eval(t) == 0.0 { 1.0 } else { 0.0 },
                Self::Bin(op, l, r) => {
                    let (a, b) = (l.eval(t), r.eval(t));
                    match op {
                        '+' => a + b, '-' => a - b, '*' => a * b,
                        '/' => if b == 0.0 { 0.0 } else { a / b },
                        _ => 0.0,
                    }
                }
                Self::Cmp(op, l, r) => {
                    let a = l.eval(t);
                    match op {
                        CmpOp::And => if a != 0.0 && r.eval(t) != 0.0 { 1.0 } else { 0.0 },
                        CmpOp::Or => if a == 0.0 && r.eval(t) == 0.0 { 0.0 } else { 1.0 },
                        _ => {
                            let b = r.eval(t);
                            let ok = match op {
                                CmpOp::Lt => a < b, CmpOp::Le => a <= b,
                                CmpOp::Gt => a > b, CmpOp::Ge => a >= b,
                                CmpOp::Eq => (a - b).abs() < 1.0e-9,
                                CmpOp::Ne => (a - b).abs() >= 1.0e-9,
                                _ => false,
                            };
                            if ok { 1.0 } else { 0.0 }
                        }
                    }
                }
                Self::Call(code, args) => {
                    let arg = |i: usize| args.get(i).map(|n| n.eval(t)).unwrap_or(0.0);
                    match code {
                        FnCode::Sin => if args.is_empty() { 0.0 } else { arg(0).to_radians().sin() },
                        FnCode::Cos => if args.is_empty() { 0.0 } else { arg(0).to_radians().cos() },
                        FnCode::Tan => if args.is_empty() { 0.0 } else { arg(0).to_radians().tan() },
                        FnCode::Abs => if args.is_empty() { 0.0 } else { arg(0).abs() },
                        FnCode::Sqrt => if args.is_empty() { 0.0 } else { arg(0).max(0.0).sqrt() },
                        FnCode::Floor => if args.is_empty() { 0.0 } else { arg(0).floor() },
                        FnCode::Ceil => if args.is_empty() { 0.0 } else { arg(0).ceil() },
                        FnCode::Round => if args.is_empty() { 0.0 } else { arg(0).round_ties_even() },
                        FnCode::Min => args.iter().map(|n| n.eval(t)).reduce(f64::min).unwrap_or(0.0),
                        FnCode::Max => args.iter().map(|n| n.eval(t)).reduce(f64::max).unwrap_or(0.0),
                        FnCode::Clamp => if args.len() < 3 { arg(0) } else { arg(0).max(arg(1)).min(arg(2)) },
                        FnCode::Lerp => { let a = arg(0); a + (arg(1) - a) * arg(2) }
                        FnCode::Smoothstep => {
                            let (e0, e1, x) = (arg(0), arg(1), arg(2));
                            if e1 == e0 { if x < e0 { 0.0 } else { 1.0 } }
                            else { let u = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }
                        }
                        FnCode::Step => if arg(1) < arg(0) { 0.0 } else { 1.0 },
                        FnCode::Sign => { let v = arg(0); if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 } }
                        FnCode::Mod => { let (a, b) = (arg(0), arg(1)); if b == 0.0 { 0.0 } else { a - b * (a / b).floor() } }
                        FnCode::Pow => { let v = arg(0).powf(arg(1)); if v.is_finite() { v } else { 0.0 } }
                        FnCode::Exp => { let v = arg(0).exp(); if v.is_finite() { v } else { 0.0 } }
                        FnCode::Select => if arg(0) != 0.0 { arg(1) } else { arg(2) },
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
            let trimmed = source.trim();
            if trimmed.is_empty() {
                return None;
            }
            let mut p = ExprParser { src: trimmed.as_bytes(), pos: 0 };
            let root = p.parse_or().ok()?;
            p.skip_ws();
            (p.pos == p.src.len()).then_some(Self { root })
        }

        pub fn negated(self) -> Self {
            Self { root: Node::Neg(Box::new(self.root)) }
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
            if let Some(ex) = &self.x { out.x = ex.eval(t) as f32; }
            if let Some(ey) = &self.y { out.y = ey.eval(t) as f32; }
            if let Some(ez) = &self.z { out.z = ez.eval(t) as f32; }
            out
        }

        pub fn mapped(&self, mx: i32, my: i32, mz: i32) -> Self {
            let comps = [&self.x, &self.y, &self.z];
            let pick = |m: i32| -> Option<ExprProgram> {
                let idx = (m.abs() - 1) as usize;
                let base = comps.get(idx).and_then(|c| (*c).clone())?;
                if m < 0 { Some(base.negated()) } else { Some(base) }
            };
            Self { x: pick(mx), y: pick(my), z: pick(mz) }
        }
    }

    struct ExprParser<'a> { src: &'a [u8], pos: usize }

    impl<'a> ExprParser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }
        fn match_char(&mut self, c: u8) -> bool {
            self.skip_ws();
            if self.pos < self.src.len() && self.src[self.pos] == c { self.pos += 1; true } else { false }
        }
        fn match_pair(&mut self, a: u8, b: u8) -> bool {
            if self.pos + 1 < self.src.len() && self.src[self.pos] == a && self.src[self.pos + 1] == b {
                self.pos += 2; true
            } else { false }
        }
        fn parse_or(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_and()?;
            while { self.skip_ws(); self.match_pair(b'|', b'|') } {
                n = Node::Cmp(CmpOp::Or, Box::new(n), Box::new(self.parse_and()?));
            }
            Ok(n)
        }
        fn parse_and(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_eq()?;
            while { self.skip_ws(); self.match_pair(b'&', b'&') } {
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
                if self.match_char(b'+') { n = Node::Bin('+', Box::new(n), Box::new(self.parse_term()?)); }
                else if self.match_char(b'-') { n = Node::Bin('-', Box::new(n), Box::new(self.parse_term()?)); }
                else { return Ok(n); }
            }
        }
        fn parse_term(&mut self) -> Result<Node, ()> {
            let mut n = self.parse_unary()?;
            loop {
                self.skip_ws();
                if self.match_char(b'*') { n = Node::Bin('*', Box::new(n), Box::new(self.parse_unary()?)); }
                else if self.match_char(b'/') { n = Node::Bin('/', Box::new(n), Box::new(self.parse_unary()?)); }
                else { return Ok(n); }
            }
        }
        fn parse_unary(&mut self) -> Result<Node, ()> {
            self.skip_ws();
            if self.match_char(b'+') { self.parse_unary() }
            else if self.match_char(b'-') { Ok(Node::Neg(Box::new(self.parse_unary()?))) }
            else if self.pos < self.src.len() && self.src[self.pos] == b'!' && self.src.get(self.pos + 1) != Some(&b'=') {
                self.pos += 1;
                Ok(Node::Not(Box::new(self.parse_unary()?)))
            } else { self.parse_primary() }
        }
        fn parse_primary(&mut self) -> Result<Node, ()> {
            self.skip_ws();
            if self.match_char(b'(') {
                let inner = self.parse_or()?;
                if !self.match_char(b')') { return Err(()); }
                return Ok(inner);
            }
            if self.pos < self.src.len() && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.') {
                return Ok(Node::Const(self.parse_number()));
            }
            let ident = self.parse_ident().ok_or(())?;
            let mut norm = ident.trim().to_ascii_lowercase();
            if let Some(r) = norm.strip_prefix("q.") { norm = format!("query.{r}"); }
            if let Some(r) = norm.strip_prefix("math.") { if !r.trim().is_empty() { norm = r.to_string(); } }
            self.skip_ws();
            if self.match_char(b'(') {
                let mut args = Vec::new();
                self.skip_ws();
                if self.pos < self.src.len() && self.src[self.pos] != b')' {
                    loop {
                        args.push(self.parse_or()?);
                        if !self.match_char(b',') { break; }
                    }
                }
                if !self.match_char(b')') { return Err(()); }
                return Ok(Node::Call(FnCode::from_name(&norm), args));
            }
            Ok(match norm.as_str() {
                "query.anim_time" | "query.animtime" => Node::AnimTime,
                "pi" | "math.pi" => Node::Const(PI),
                "e" | "math.e" => Node::Const(E),
                _ => Node::Const(0.0),
            })
        }
        fn parse_number(&mut self) -> f64 {
            let start = self.pos;
            while self.pos < self.src.len() {
                let c = self.src[self.pos];
                if c.is_ascii_digit() || c == b'.' { self.pos += 1; }
                else if (c == b'e' || c == b'E') && self.pos + 1 < self.src.len() {
                    self.pos += 1;
                    if matches!(self.src.get(self.pos), Some(b'+') | Some(b'-')) { self.pos += 1; }
                } else { break; }
            }
            std::str::from_utf8(&self.src[start..self.pos]).ok().and_then(|s| s.parse().ok()).unwrap_or(0.0)
        }
        fn parse_ident(&mut self) -> Option<String> {
            self.skip_ws();
            let c0 = *self.src.get(self.pos)?;
            if !c0.is_ascii_alphabetic() && c0 != b'_' { return None; }
            let start = self.pos;
            self.pos += 1;
            while self.pos < self.src.len() {
                let c = self.src[self.pos];
                if !c.is_ascii_alphanumeric() && c != b'_' && c != b'.' { break; }
                self.pos += 1;
            }
            std::str::from_utf8(&self.src[start..self.pos]).ok().map(str::to_owned)
        }
    }
}

// ============================================================================
// 4. Animation Clip Data, Bedrock JSON Loader & Geo Rig
// ============================================================================

pub mod clip {
    use super::json::JsonValue;
    use super::math::{self, DEG_TO_RAD, Quat, Vec3};
    use super::molang::{ExprProgram, VectorExpr};
    use std::collections::{BTreeMap, HashMap, HashSet};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LoopMode { Once, Loop, HoldOnLastFrame }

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
        fn eval_vec(base: Option<Vec3>, expr: Option<&VectorExpr>, anim_time: f32, fallback: Vec3) -> Vec3 {
            let b = base.unwrap_or(fallback);
            match expr {
                Some(e) if e.is_present() => e.evaluate(b, anim_time),
                _ => b,
            }
        }
        pub fn has_position(&self) -> bool { self.position.is_some() || self.position_expr.is_some() || self.position_v2.is_some() }
        pub fn has_rotation(&self) -> bool {
            self.rotation_euler.is_some() || self.rotation_expr.is_some()
                || self.rotation_pre_euler_v2.is_some() || self.rotation_post_euler_v2.is_some()
        }
        pub fn has_scale(&self) -> bool { self.scale.is_some() || self.scale_expr.is_some() }
        pub fn sampled_position(&self, t: f32) -> Vec3 { Self::eval_vec(self.position, self.position_expr.as_ref(), t, Vec3::ZERO) }
        pub fn sampled_position_v2(&self, t: f32) -> Vec3 {
            if self.position_v2.is_none() && self.position_expr_v2.is_none() { self.sampled_position(t) }
            else { Self::eval_vec(self.position_v2, self.position_expr_v2.as_ref(), t, Vec3::ZERO) }
        }
        pub fn sampled_rotation_euler(&self, t: f32) -> Vec3 { Self::eval_vec(self.rotation_euler, self.rotation_expr.as_ref(), t, Vec3::ZERO) }
        pub fn sampled_scale(&self, t: f32) -> Vec3 { Self::eval_vec(self.scale, self.scale_expr.as_ref(), t, Vec3::ONE) }
        pub fn sampled_rotation_pre_v2(&self, t: f32) -> Option<Vec3> {
            if self.rotation_pre_euler_v2.is_none() && self.rotation_pre_expr_v2.is_none() {
                self.rotation_euler.map(|_| self.sampled_rotation_euler(t))
            } else {
                Some(Self::eval_vec(self.rotation_pre_euler_v2, self.rotation_pre_expr_v2.as_ref(), t, Vec3::ZERO))
            }
        }
        pub fn sampled_rotation_post_v2(&self, t: f32) -> Option<Vec3> {
            if self.rotation_post_euler_v2.is_none() && self.rotation_post_expr_v2.is_none() {
                self.rotation_euler.map(|_| self.sampled_rotation_euler(t))
            } else {
                Some(Self::eval_vec(self.rotation_post_euler_v2, self.rotation_post_expr_v2.as_ref(), t, Vec3::ZERO))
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
    }

    impl AnimationClip {
        #[inline]
        fn time_key(time: f32) -> i64 { (time * 10000.0).round() as i64 }
        pub fn is_loop(&self) -> bool { self.loop_mode == LoopMode::Loop }
        pub fn hold_on_last_frame(&self) -> bool { self.loop_mode == LoopMode::HoldOnLastFrame }
        pub fn is_effect_active(&self, effect: &str, time: f32) -> bool {
            if self.effects.contains(effect) { return true; }
            let max_key = Self::time_key(time);
            self.timeline_effects.range(..=max_key).any(|(_, l)| l.iter().any(|e| e == effect))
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
                    if !out.contains(item) { out.push(item.clone()); }
                }
            }
            out
        }
    }

    #[derive(Clone, Debug, Default)]
    struct KfBuilder {
        position: Option<Vec3>, position_v2: Option<Vec3>,
        rotation_euler: Option<Vec3>, rotation: Option<Quat>, scale: Option<Vec3>,
        interpolation: Option<String>,
        rotation_pre_euler_v2: Option<Vec3>, rotation_post_euler_v2: Option<Vec3>,
        position_expr: Option<VectorExpr>, rotation_expr: Option<VectorExpr>, scale_expr: Option<VectorExpr>,
        position_expr_v2: Option<VectorExpr>, rotation_pre_expr_v2: Option<VectorExpr>, rotation_post_expr_v2: Option<VectorExpr>,
    }

    struct ParsedVec { value: Vec3, expr: Option<VectorExpr> }
    impl ParsedVec {
        fn mapped(&self, mx: i32, my: i32, mz: i32) -> Self {
            let axes = [mx, my, mz];
            let mut v = Vec3::ZERO;
            for (i, &ax) in axes.iter().enumerate() {
                let j = (ax.abs() - 1) as usize;
                v.set(i, self.value.get(j) * (ax as f32).signum());
            }
            Self { value: v, expr: self.expr.as_ref().map(|e| e.mapped(mx, my, mz)) }
        }
    }

    fn unwrap_kf<'a>(el: &'a JsonValue) -> Option<&'a JsonValue> {
        if el.is_null() { return None; }
        if el.as_obj().is_some() {
            if let Some(p) = el.get("post") { return Some(p); }
            if let Some(v) = el.get("vector") { return Some(v); }
            if let Some(p) = el.get("pre") { return Some(p); }
        }
        Some(el)
    }

    fn parse_vec(el: &JsonValue, fallback: f32) -> ParsedVec {
        let Some(inner) = unwrap_kf(el) else { return ParsedVec { value: Vec3::splat(fallback), expr: None }; };
        if let Some(s) = inner.as_f32() {
            return ParsedVec { value: Vec3::splat(s), expr: None };
        }
        let Some(arr) = inner.as_array() else { return ParsedVec { value: Vec3::splat(fallback), expr: None }; };
        if arr.len() != 3 { return ParsedVec { value: Vec3::splat(fallback), expr: None }; }
        let mut val = Vec3::ZERO;
        let mut exprs: [Option<ExprProgram>; 3] = [None, None, None];
        for (i, item) in arr.iter().enumerate() {
            if let Some(f) = item.as_f32() { val.set(i, f); }
            else if let Some(s) = item.as_str() {
                if let Some(prog) = ExprProgram::compile(s) {
                    val.set(i, prog.eval(0.0) as f32);
                    exprs[i] = Some(prog);
                } else { val.set(i, fallback); }
            } else { val.set(i, fallback); }
        }
        let ve = VectorExpr { x: exprs[0].take(), y: exprs[1].take(), z: exprs[2].take() };
        ParsedVec { value: val, expr: if ve.is_present() { Some(ve) } else { None } }
    }

    fn read_interp(el: &JsonValue) -> Option<String> {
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
        let mut builders: BTreeMap<i64, (f32, KfBuilder)> = BTreeMap::new();
        let low = bone_name.to_ascii_lowercase();
        let flip_grip_z = low.contains("itemgrip");
        let swap_scale_axes = low.contains("item");

        let mut ingest = |channel: Option<&JsonValue>, apply: &dyn Fn(&mut KfBuilder, &JsonValue)| {
            let Some(ch) = channel else { return };
            if ch.is_null() { return; }
            if ch.as_array().is_some() || ch.as_f32().is_some() {
                let entry = builders.entry(0).or_insert_with(|| (0.0, KfBuilder::default()));
                apply(&mut entry.1, ch);
            } else if let Some(entries) = ch.as_obj() {
                for (t_str, val) in entries {
                    let t = t_str.trim().parse::<f32>().unwrap_or(0.0);
                    let entry = builders.entry(AnimationClip::time_key(t)).or_insert_with(|| (t, KfBuilder::default()));
                    apply(&mut entry.1, val);
                    if let Some(interp) = read_interp(val) { entry.1.interpolation = Some(interp); }
                }
            }
        };

        ingest(data.get("rotation"), &|b, el| {
            let raw = parse_vec(el, 0.0);
            let mapped = raw.mapped(1, -3, 2);
            let e = mapped.value;
            b.rotation_euler = Some(e);
            b.rotation_expr = mapped.expr;
            b.rotation = Some(Quat::from_euler_zyx(e.z * DEG_TO_RAD, e.y * DEG_TO_RAD, e.x * DEG_TO_RAD));
            let pre_el = el.get("pre").filter(|v| !v.is_null());
            let post_el = el.get("post").filter(|v| !v.is_null());
            let pre = pre_el.or(post_el).map(|v| parse_vec(v, 0.0)).unwrap_or_else(|| parse_vec(el, 0.0));
            let post = post_el.or(pre_el).map(|v| parse_vec(v, 0.0)).unwrap_or_else(|| parse_vec(el, 0.0));
            b.rotation_pre_euler_v2 = Some(pre.value);
            b.rotation_pre_expr_v2 = pre.expr;
            b.rotation_post_euler_v2 = Some(post.value);
            b.rotation_post_expr_v2 = post.expr;
        });

        ingest(data.get("position"), &|b, el| {
            let raw = parse_vec(el, 0.0);
            let mapped = if flip_grip_z { raw.mapped(-1, -3, 2) } else { raw.mapped(1, -3, -2) };
            let mapped_v2 = raw.mapped(1, -2, 3);
            b.position = Some(mapped.value);
            b.position_expr = mapped.expr;
            b.position_v2 = Some(mapped_v2.value);
            b.position_expr_v2 = mapped_v2.expr;
        });

        ingest(data.get("scale"), &|b, el| {
            let raw = parse_vec(el, 1.0);
            let mapped = if swap_scale_axes { raw.mapped(1, 3, 2) } else { raw };
            b.scale = Some(mapped.value);
            b.scale_expr = mapped.expr;
        });

        BoneTrack {
            bone_name: bone_name.to_string(),
            keyframes: builders.into_values().map(|(ts, kb)| Keyframe {
                time_stamp: ts, position: kb.position, rotation_euler: kb.rotation_euler,
                rotation: kb.rotation, scale: kb.scale,
                interpolation: kb.interpolation.unwrap_or_else(|| "linear".to_string()),
                position_v2: kb.position_v2, rotation_pre_euler_v2: kb.rotation_pre_euler_v2,
                rotation_post_euler_v2: kb.rotation_post_euler_v2, position_expr: kb.position_expr,
                rotation_expr: kb.rotation_expr, scale_expr: kb.scale_expr,
                position_expr_v2: kb.position_expr_v2, rotation_pre_expr_v2: kb.rotation_pre_expr_v2,
                rotation_post_expr_v2: kb.rotation_post_expr_v2,
            }).collect(),
        }
    }

    fn collect_effects(el: &JsonValue, out: &mut Vec<String>) {
        if let Some(s) = el.as_str() {
            for p in s.split(';') {
                let t = p.trim();
                if !t.is_empty() { out.push(t.to_ascii_lowercase()); }
            }
        } else if let Some(arr) = el.as_array() {
            for i in arr { collect_effects(i, out); }
        } else if let Some(obj) = el.as_obj() {
            for (_, v) in obj { collect_effects(v, out); }
        }
    }

    fn build_clip(name: &str, anim_data: &JsonValue) -> AnimationClip {
        let length = anim_data.get("animation_length").and_then(|v| v.as_f32()).unwrap_or(0.0);
        let loop_mode = match anim_data.get("loop") {
            Some(JsonValue::Bool(true)) => LoopMode::Loop,
            Some(JsonValue::String(s)) => {
                let l = s.trim().to_ascii_lowercase();
                if l == "hold_on_last_frame" { LoopMode::HoldOnLastFrame }
                else if l == "loop" || l == "true" { LoopMode::Loop }
                else { LoopMode::Once }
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
                    timeline_effects.entry(AnimationClip::time_key(t)).or_default().extend(l);
                }
            }
        }
        AnimationClip { name: name.to_string(), length, loop_mode, tracks, effects, timeline_effects }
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
                if clips.contains_key(alias) { continue; }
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
        pub base_pos: Vec3,
        pub base_rot_rad: Vec3,
        pub base_scale: Vec3,
    }

    #[derive(Clone, Debug, Default)]
    pub struct GeoRig {
        pub bones: HashMap<String, GeoBone>,
    }

    impl GeoRig {
        pub fn parse_geo_json(src: &str) -> Result<Self, String> {
            let root = super::json::parse(src)?;
            let geos = root.get("minecraft:geometry").and_then(|v| v.as_array()).ok_or("missing geometry")?;
            let first = geos.first().ok_or("empty geometry")?;
            let bones_arr = first.get("bones").and_then(|v| v.as_array()).ok_or("missing bones")?;
            let mut raw_pivots: HashMap<String, Vec3> = HashMap::new();
            for b in bones_arr {
                if let Some(name) = b.get("name").and_then(|v| v.as_str()) {
                    raw_pivots.insert(name.to_string(), Self::read_vec3(b.get("pivot")));
                }
            }
            let mut bones = HashMap::new();
            for b in bones_arr {
                let Some(name) = b.get("name").and_then(|v| v.as_str()) else { continue };
                let parent = b.get("parent").and_then(|v| v.as_str());
                let piv = raw_pivots.get(name).copied().unwrap_or(Vec3::ZERO);
                let rot_deg = Self::read_vec3(b.get("rotation"));
                let (px, py, pz) = if let Some(p_piv) = parent.and_then(|p| raw_pivots.get(p)) {
                    (piv.x - p_piv.x, p_piv.y - p_piv.y, -(piv.z - p_piv.z))
                } else {
                    (piv.x, 28.0 - piv.y, -piv.z)
                };
                bones.insert(name.to_string(), GeoBone {
                    name: name.to_string(),
                    base_pos: Vec3::new(px, py, pz),
                    base_rot_rad: rot_deg.mul(DEG_TO_RAD),
                    base_scale: Vec3::ONE,
                });
            }
            Ok(Self { bones })
        }
        fn read_vec3(val: Option<&JsonValue>) -> Vec3 {
            let Some(arr) = val.and_then(|v| v.as_array()) else { return Vec3::ZERO };
            if arr.len() != 3 { return Vec3::ZERO; }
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
    use super::clip::{AnimationClip, BoneTrack, GeoBone, Keyframe};
    use super::math::{self, DEG_TO_RAD, Mat4, Quat, RAD_TO_DEG, Vec3};
    use std::collections::HashMap;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Arm { Left, Right }
    impl Arm {
        pub fn opposite(self) -> Self { match self { Self::Left => Self::Right, Self::Right => Self::Left } }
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
            Self { pos: Vec3::ZERO, rot: Quat::IDENTITY, scl: Vec3::ONE, rot_euler_v2: None }
        }
    }

    impl Sample {
        pub fn mirrored_x(&self) -> Self {
            Self {
                pos: Vec3::new(-self.pos.x, self.pos.y, self.pos.z),
                rot: Quat::new(self.rot.x, -self.rot.y, -self.rot.z, self.rot.w),
                scl: self.scl,
                rot_euler_v2: self.rot_euler_v2.map(|e| Vec3::new(e.x, -e.y, -e.z)),
            }
        }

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
                let anim = Mat4::from_translation(self.pos).rotate_quat(self.rot).scale(self.scl);
                base.mul(anim)
            }
        }
    }

    const BLEND_OUT_SECONDS: f32 = 0.28;
    const BLEND_IN_SECONDS: f32 = 0.20;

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
        pub blend_from: HashMap<String, Sample>,
        pub blend_in_from: HashMap<String, Sample>,
        pub blend_in_active: bool,
    }

    impl Default for PoseHandler {
        fn default() -> Self {
            Self {
                current_clip: None, next_loop: None, current_time: 0.0, prev_time: 0.0,
                expression_time: 0.0, prev_expression_time: 0.0,
                is_playing: false, force_loop: false, stop_after_current: false,
                hold_on_last_frame: false, speed_multiplier: 1.0, timeline_speed_scale: 1.0,
                active_arm: None, blend_remaining: 0.0, prev_blend_remaining: 0.0,
                blend_in_remaining: 0.0, prev_blend_in_remaining: 0.0,
                blend_from: HashMap::new(), blend_in_from: HashMap::new(), blend_in_active: false,
            }
        }
    }

    impl PoseHandler {
        pub fn play(&mut self, clip: AnimationClip, speed_multiplier: f32, skip_blend_in: bool, hold: bool) {
            self.hold_on_last_frame = hold || clip.hold_on_last_frame();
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
                self.blend_in_active = false;
                self.blend_in_from.clear();
            } else {
                self.blend_in_remaining = BLEND_IN_SECONDS;
                self.prev_blend_in_remaining = BLEND_IN_SECONDS;
            }
        }

        pub fn play_with_blend_from_current(&mut self, clip: AnimationClip, speed_multiplier: f32, hold: bool, partial: f32) {
            let captured = self.capture_current(partial);
            self.play(clip, speed_multiplier, false, hold);
            if !captured.is_empty() {
                self.blend_in_from = captured;
                self.blend_in_active = true;
            }
        }

        pub fn stop_with_blend_out(&mut self, partial: f32) {
            self.next_loop = None;
            if !self.is_playing { return; }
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
                self.blend_remaining = (self.blend_remaining - base_dt / 1.8).max(0.0);
                if self.blend_remaining == 0.0 { self.blend_from.clear(); }
            }
            let Some(clip) = self.current_clip.as_ref() else { return };
            if !self.is_playing { return; }

            let mut eff_speed = animation_speed;
            let mut eff_mul = self.speed_multiplier;
            if clip.name.starts_with("hand_in") || clip.name.starts_with("hand_out") {
                eff_speed = 1.0; eff_mul = 1.0;
            } else if clip.name.starts_with("eat_") || clip.name.starts_with("drink_") {
                eff_speed = 1.0;
            }
            if let Some(tl) = resolve_timeline_speed(clip, self.current_time) {
                eff_speed = tl * self.timeline_speed_scale;
                eff_mul = 1.0;
            }

            let delta = base_dt * eff_speed * eff_mul;
            if self.blend_in_remaining > 0.0 {
                self.prev_blend_in_remaining = self.blend_in_remaining;
                self.blend_in_remaining = (self.blend_in_remaining - delta).max(0.0);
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
                    self.hold_on_last_frame = next_clip.hold_on_last_frame();
                    self.force_loop = true;
                    self.current_clip = Some(next_clip);
                    self.current_time = 0.0;
                    self.prev_time = 0.0;
                    self.expression_time = 0.0;
                    self.prev_expression_time = 0.0;
                    self.blend_in_remaining = 0.0;
                    self.prev_blend_in_remaining = 0.0;
                    self.blend_in_active = false;
                    self.blend_in_from.clear();
                } else if self.hold_on_last_frame {
                    self.current_time = clip.length;
                    self.prev_time = clip.length;
                } else if looping {
                    self.current_time %= clip.length;
                    self.prev_time = 0.0;
                    self.expression_time = self.current_time;
                    self.prev_expression_time = 0.0;
                } else {
                    let mut tail = HashMap::new();
                    for (n, tr) in &clip.tracks {
                        tail.insert(n.clone(), sample_track(tr, clip.length, self.expression_time, clip));
                    }
                    self.blend_from = tail;
                    self.current_time = clip.length;
                    self.is_playing = false;
                    self.blend_remaining = BLEND_OUT_SECONDS;
                    self.prev_blend_remaining = BLEND_OUT_SECONDS;
                }
            } else if clip.length <= 0.0 && !looping && !self.hold_on_last_frame && self.current_time > 0.0 {
                if let Some(next_clip) = self.next_loop.take() {
                    self.hold_on_last_frame = next_clip.hold_on_last_frame();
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

        pub fn sample_bone(&self, bone_name: &str, partial: f32) -> Option<Sample> {
            let p = partial.clamp(0.0, 1.0);
            if self.is_playing {
                let clip = self.current_clip.as_ref()?;
                let track = clip.tracks.get(bone_name)?;
                let t = math::lerp(self.prev_time, self.current_time, p);
                let et = math::lerp(self.prev_expression_time, self.expression_time, p);
                let mut cur = sample_track(track, t, et, clip);
                if self.blend_in_remaining > 0.0 {
                    let rem = math::lerp(self.prev_blend_in_remaining, self.blend_in_remaining, p);
                    let raw_t = 1.0 - (rem / BLEND_IN_SECONDS).clamp(0.0, 1.0);
                    let eased = math::smooth_step(raw_t);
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
                let progress = 1.0 - (rem / BLEND_OUT_SECONDS).clamp(0.0, 1.0);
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
            let has_right = clip.tracks.contains_key("right_arm");
            let has_left = clip.tracks.contains_key("left_arm");
            if !has_right || !has_left {
                return false;
            }
            // One-hand template clips (`Right or Left` in `Punchy Animations Tool & Hand Guide`)
            // author mirrored `right_arm` and `left_arm` tracks so one clip can drive either hand;
            // never animate both arms unless `dual_handed` (or asymmetric 2H motion) is present.
            let explicit_dual = clip.is_effect_active("dual_handed", time)
                || Self::is_known_asymmetric_dual_clip(&clip.name);
            if !explicit_dual {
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

        pub fn is_dual_handed_now(&self, offhand_has_item: bool, partial: f32) -> bool {
            let Some(clip) = self.current_clip.as_ref() else {
                return false;
            };
            if !self.is_playing && self.blend_remaining <= 0.0 {
                return false;
            }
            let p = partial.clamp(0.0, 1.0);
            let t = if self.is_playing {
                math::lerp(self.prev_time, self.current_time, p)
            } else {
                self.current_time
            };
            Self::is_dual_handed_at(clip, t, offhand_has_item)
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
            let p = partial.clamp(0.0, 1.0);
            let t = if self.is_playing {
                math::lerp(self.prev_time, self.current_time, p)
            } else {
                self.current_time
            };
            let bone_arm = Self::resolve_bone_arm(bone_name);
            if let (Some(owner), Some(b_arm)) = (self.active_arm, bone_arm) {
                if owner != b_arm && !Self::is_dual_handed_at(clip, t, offhand_has_item) {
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
                    if let Some(s) = self.sample_bone(b, partial) { out.insert(b.clone(), s); }
                }
            }
            out
        }
    }

    fn resolve_timeline_speed(clip: &AnimationClip, time: f32) -> Option<f32> {
        let mut found = None;
        for eff in clip.active_effects_at(time) {
            if let Some(rest) = eff.strip_prefix("anim_speed_") {
                let clean: String = rest.chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-' || *c == '+')
                    .map(|c| if c == ',' { '.' } else { c })
                    .collect();
                if let Ok(v) = clean.parse::<f32>() { found = Some(v.clamp(0.5, 5.5)); }
            }
        }
        found
    }

    fn find_prev<'a>(kfs: &'a [Keyframe], time: f32, pred: fn(&Keyframe) -> bool) -> Option<&'a Keyframe> {
        kfs.iter().filter(|kf| kf.time_stamp <= time + 1.0e-5 && pred(kf)).last()
    }
    fn find_next<'a>(kfs: &'a [Keyframe], time: f32, pred: fn(&Keyframe) -> bool) -> Option<&'a Keyframe> {
        kfs.iter().find(|kf| kf.time_stamp >= time - 1.0e-5 && pred(kf))
    }
    fn norm_interp(s: &str) -> &str {
        let t = s.trim();
        t.split('|').next().unwrap_or(t)
    }
    fn interp_curve(prev: &Keyframe, next: &Keyframe) -> Option<usize> {
        if std::ptr::eq(prev, next) { return None; }
        let idx = next.interpolation.find('|')?;
        math::easing_named(&next.interpolation[idx + 1..])
    }
    fn uses_catmull(prev: &Keyframe, next: &Keyframe) -> bool {
        norm_interp(&prev.interpolation).eq_ignore_ascii_case("catmullrom")
            || norm_interp(&next.interpolation).eq_ignore_ascii_case("catmullrom")
    }

    pub fn sample_track(track: &BoneTrack, time: f32, eval_time: f32, clip: &AnimationClip) -> Sample {
        let kfs = &track.keyframes;
        let use_v2 = clip.is_effect_active("use_keyframes_v2", time);
        let prev_p = find_prev(kfs, time, Keyframe::has_position);
        let next_p = find_next(kfs, time, Keyframe::has_position);
        let before_p = prev_p.and_then(|p| find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_position));
        let after_p = next_p.and_then(|n| find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_position));
        let pos = sample_vec(prev_p, next_p, before_p, after_p, time, Vec3::ZERO, |kf| {
            if use_v2 { kf.sampled_position_v2(eval_time) } else { kf.sampled_position(eval_time) }
        });

        let prev_r = find_prev(kfs, time, Keyframe::has_rotation);
        let next_r = find_next(kfs, time, Keyframe::has_rotation);
        let (rot, rot_euler_v2) = if use_v2 {
            let euler = sample_rot_v2_eased(kfs, prev_r, next_r, time, eval_time);
            let q = euler.map(|e| Quat::from_euler_xyz(e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD)).unwrap_or(Quat::IDENTITY);
            (q, Some(euler.unwrap_or(Vec3::ZERO)))
        } else {
            (sample_rot_v1_eased(kfs, prev_r, next_r, time, eval_time, clip), None)
        };

        let prev_s = find_prev(kfs, time, Keyframe::has_scale);
        let next_s = find_next(kfs, time, Keyframe::has_scale);
        let before_s = prev_s.and_then(|p| find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_scale));
        let after_s = next_s.and_then(|n| find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_scale));
        let scl = sample_vec(prev_s, next_s, before_s, after_s, time, Vec3::ONE, |kf| kf.sampled_scale(eval_time));
        Sample { pos, rot, scl, rot_euler_v2 }
    }

    fn sample_vec(
        prev: Option<&Keyframe>, next: Option<&Keyframe>,
        before_prev: Option<&Keyframe>, after_next: Option<&Keyframe>,
        time: f32, fallback: Vec3, getter: impl Fn(&Keyframe) -> Vec3,
    ) -> Vec3 {
        match (prev, next) {
            (None, None) => fallback,
            (None, Some(n)) => getter(n),
            (Some(p), None) => getter(p),
            (Some(p), Some(n)) => {
                let (v0, v1) = (getter(p), getter(n));
                if v0.approx_eq(v1, 1.0e-4) { return v0; }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                if uses_catmull(p, n) {
                    let (vp, vn) = (getter(before_prev.unwrap_or(p)), getter(after_next.unwrap_or(n)));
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

    fn quat_from_euler_v1(e: Vec3, clip: &AnimationClip, time: f32) -> Quat {
        let (rx, ry, rz) = (e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD);
        let force_xyz = clip.is_effect_active("rotation_xyz", time) || clip.is_effect_active("rot_xyz", time);
        let force_zyx = clip.is_effect_active("rotation_zyx", time) || clip.is_effect_active("rot_zyx", time);
        let mut use_xyz = clip.name.contains("mace") || clip.name.contains("trident") || clip.name.contains("crossbow");
        if force_zyx { use_xyz = false; } else if force_xyz { use_xyz = true; }
        if use_xyz { Quat::from_euler_xyz(rx, ry, rz) } else { Quat::from_euler_zyx(rz, ry, rx) }
    }

    fn sample_rot_v1_euler(kfs: &[Keyframe], prev: Option<&Keyframe>, next: Option<&Keyframe>, time: f32, eval_time: f32) -> Option<Vec3> {
        match (prev, next) {
            (None, None) => None,
            (None, Some(n)) => Some(n.sampled_rotation_euler(eval_time)),
            (Some(p), None) => Some(p.sampled_rotation_euler(eval_time)),
            (Some(p), Some(n)) => {
                let (e0, e1) = (p.sampled_rotation_euler(eval_time), n.sampled_rotation_euler(eval_time));
                if e0.approx_eq(e1, 1.0e-4) { return Some(e0); }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                if uses_catmull(p, n) {
                    let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                    let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                    let (ep, en) = (bp.sampled_rotation_euler(eval_time), an.sampled_rotation_euler(eval_time));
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

    fn sample_rot_v1_eased(kfs: &[Keyframe], prev: Option<&Keyframe>, next: Option<&Keyframe>, time: f32, eval_time: f32, clip: &AnimationClip) -> Quat {
        if let (Some(p), Some(n)) = (prev, next) {
            if let Some(curve) = interp_curve(p, n) {
                let span = n.time_stamp - p.time_stamp;
                let prog = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let eased = math::key_ease(curve, prog as f64);
                if !(0.0..=1.0).contains(&eased) {
                    let mut pts = [Vec3::ZERO; 4];
                    let mut ok = true;
                    for i in 0..4 {
                        if let Some(v) = sample_rot_v1_euler(kfs, prev, next, p.time_stamp + math::EASING_POINTS[i] * span, eval_time) { pts[i] = v; }
                        else { ok = false; break; }
                    }
                    if ok && !pts.iter().all(|v| v.approx_eq(pts[0], 1.0e-5)) {
                        if let Some(carried) = math::carry_on_lagrange(&pts, p.time_stamp, n.time_stamp, eased) {
                            return quat_from_euler_v1(carried, clip, time);
                        }
                    }
                } else {
                    let mt = p.time_stamp + (eased as f32) * span;
                    return sample_rot_v1_euler(kfs, prev, next, mt, eval_time).map(|e| quat_from_euler_v1(e, clip, mt)).unwrap_or(Quat::IDENTITY);
                }
            }
        }
        sample_rot_v1_euler(kfs, prev, next, time, eval_time).map(|e| quat_from_euler_v1(e, clip, time)).unwrap_or(Quat::IDENTITY)
    }

    fn quat_v2(e: Vec3) -> Quat { Quat::from_euler_xyz(e.x * DEG_TO_RAD, e.y * DEG_TO_RAD, e.z * DEG_TO_RAD) }

    fn sample_rot_v2_base(kfs: &[Keyframe], prev: Option<&Keyframe>, next: Option<&Keyframe>, time: f32, eval_time: f32) -> Option<Vec3> {
        match (prev, next) {
            (None, None) => None,
            (None, Some(n)) => n.sampled_rotation_pre_v2(eval_time),
            (Some(p), None) => p.sampled_rotation_post_v2(eval_time),
            (Some(p), Some(n)) => {
                if std::ptr::eq(p, n) || (p.time_stamp - n.time_stamp).abs() <= 1.0e-4 {
                    return p.sampled_rotation_pre_v2(eval_time);
                }
                let span = n.time_stamp - p.time_stamp;
                let alpha = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let (s0, s1) = (norm_interp(&p.interpolation), norm_interp(&n.interpolation));
                match (p.sampled_rotation_post_v2(eval_time), n.sampled_rotation_pre_v2(eval_time)) {
                    (None, None) => None,
                    (None, Some(v1)) => Some(v1),
                    (Some(v0), None) => Some(v0),
                    (Some(v0), Some(v1)) => {
                        if v0.approx_eq(v1, 1.0e-4) { return Some(v0); }
                        if s0.eq_ignore_ascii_case("spherical_squad") || s1.eq_ignore_ascii_case("spherical_squad") {
                            let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                            let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                            return Some(Quat::squad(
                                quat_v2(bp.sampled_rotation_post_v2(eval_time).unwrap_or(Vec3::ZERO)),
                                quat_v2(v0), quat_v2(v1),
                                quat_v2(an.sampled_rotation_pre_v2(eval_time).unwrap_or(Vec3::ZERO)),
                                alpha,
                            ).to_euler_xyz().mul(RAD_TO_DEG));
                        }
                        if s0.eq_ignore_ascii_case("spherical_linear") || s1.eq_ignore_ascii_case("spherical_linear") {
                            return Some(quat_v2(v0).slerp(quat_v2(v1), alpha).to_euler_xyz().mul(RAD_TO_DEG));
                        }
                        if s0.eq_ignore_ascii_case("catmullrom") || s1.eq_ignore_ascii_case("catmullrom") {
                            let bp = find_prev(kfs, p.time_stamp - 1.0e-4, Keyframe::has_rotation).unwrap_or(p);
                            let an = find_next(kfs, n.time_stamp + 1.0e-4, Keyframe::has_rotation).unwrap_or(n);
                            let ep = bp.sampled_rotation_post_v2(eval_time).unwrap_or(Vec3::ZERO);
                            let en = an.sampled_rotation_pre_v2(eval_time).unwrap_or(Vec3::ZERO);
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

    fn sample_rot_v2_eased(kfs: &[Keyframe], prev: Option<&Keyframe>, next: Option<&Keyframe>, time: f32, eval_time: f32) -> Option<Vec3> {
        if let (Some(p), Some(n)) = (prev, next) {
            if let Some(curve) = interp_curve(p, n) {
                let span = n.time_stamp - p.time_stamp;
                let prog = if span == 0.0 { 0.0 } else { ((time - p.time_stamp) / span).clamp(0.0, 1.0) };
                let eased = math::key_ease(curve, prog as f64);
                if !(0.0..=1.0).contains(&eased) {
                    let mut pts = [Vec3::ZERO; 4];
                    let mut ok = true;
                    for i in 0..4 {
                        if let Some(v) = sample_rot_v2_base(kfs, prev, next, p.time_stamp + math::EASING_POINTS[i] * span, eval_time) { pts[i] = v; }
                        else { ok = false; break; }
                    }
                    if ok && !pts.iter().all(|v| v.approx_eq(pts[0], 1.0e-5)) {
                        let spherical = norm_interp(&p.interpolation).starts_with("spherical_")
                            || norm_interp(&n.interpolation).starts_with("spherical_");
                        let carried = if spherical { Some(math::carry_on_spherical(pts[0], pts[3], eased)) }
                        else { math::carry_on_lagrange(&pts, p.time_stamp, n.time_stamp, eased) };
                        if let Some(v) = carried { return Some(v); }
                    }
                } else {
                    return sample_rot_v2_base(kfs, prev, next, p.time_stamp + (eased as f32) * span, eval_time);
                }
            }
        }
        sample_rot_v2_base(kfs, prev, next, time, eval_time)
    }
}

// ============================================================================
// 6. Camera Animation State
// ============================================================================

pub mod camera {
    use super::clip::GeoBone;
    use super::math::{Mat4, Quat, RAD_TO_DEG, Vec3};

    #[derive(Clone, Copy, Debug, Default)]
    pub struct CameraAnimState {
        pub offset: Vec3,
        pub pitch_deg: f32,
        pub yaw_deg: f32,
        pub roll_deg: f32,
        pub active: bool,
    }

    impl CameraAnimState {
        pub fn clear(&mut self) { *self = Self::default(); }

        pub fn update_from_bone(&mut self, enabled: bool, bone: Option<&GeoBone>, explicit: Option<Mat4>) {
            if !enabled { self.clear(); return; }
            let (Some(b), Some(exp)) = (bone, explicit) else { self.clear(); return; };
            let base = Mat4::from_translation(b.base_pos)
                .rotate_z(b.base_rot_rad.z)
                .rotate_y(b.base_rot_rad.y)
                .rotate_x(b.base_rot_rad.x)
                .scale(b.base_scale);
            let delta = base.invert().mul(exp);
            let mut offset = delta.translation().mul(0.0625);
            offset.x = -offset.x;
            let q = delta.unnormalized_rotation().normalize();
            let mut e = q.to_euler_zyx();
            e.x = -e.x;
            let y_tmp = e.y;
            e.y = -e.z;
            e.z = -y_tmp;
            self.offset = offset;
            self.pitch_deg = e.x * RAD_TO_DEG;
            self.yaw_deg = e.y * RAD_TO_DEG;
            self.roll_deg = e.z * RAD_TO_DEG;
            self.active = offset.length_sq() > 1.0e-4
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
    None, Food, Drink, Bow, Crossbow, Block, Trident, Spear, Spyglass, TootHorn, Brush,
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
}

impl Default for PunchyUseKind {
    fn default() -> Self { Self::None }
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
            animation_speed: 5.5,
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
        if !self.prev_on_ground && snap.on_ground && self.airborne_ticks > 2 && !snap.touching_water {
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
            let wt = if cfg.custom_walk && !sprinting { 1.0 } else { 0.0 };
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
            while dyaw > 180.0 { dyaw -= 360.0; }
            while dyaw < -180.0 { dyaw += 360.0; }
            let dpitch = snap.pitch - self.last_pitch;
            let max_tilt = 48.0 * math::DEG_TO_RAD;
            let target_y = (-dyaw * 0.03264).clamp(-max_tilt, max_tilt);
            let ay = 64.0 * (target_y - self.cam_tilt_y) - 15.0 * self.cam_tilt_y_vel;
            self.cam_tilt_y_vel += ay * dt;
            self.cam_tilt_y = (self.cam_tilt_y + self.cam_tilt_y_vel * dt).clamp(-max_tilt, max_tilt);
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
            .translate(math::Vec3::new(0.0, (it * 1.35).sin() * 0.0022, (it * 0.9 + 1.2).sin() * 0.003))
            .rotate_x((it * 0.75 + 0.5).sin() * 0.025);

        if self.sprint_blend > 0.005 {
            let ph = self.sprint_phase + if arm == pose::Arm::Left { std::f32::consts::PI } else { 0.0 };
            let w = math::smooth_step(self.sprint_blend);
            out = out
                .rotate_x(ph.sin() * 0.135 * w)
                .rotate_y(ph.cos() * 0.0375 * w * side)
                .rotate_z(ph.sin() * 0.0525 * w * side)
                .translate(math::Vec3::new(0.0, ph.sin().abs() * 0.0075 * w, ph.sin() * 0.22 * w));
        } else if self.walk_blend > 0.005 {
            let ph = self.walk_phase + if arm == pose::Arm::Left { std::f32::consts::PI } else { 0.0 };
            let w = math::smooth_step(self.walk_blend);
            out = out
                .rotate_x(ph.sin() * 0.085 * w)
                .rotate_y(ph.cos() * 0.03 * w * side)
                .rotate_z(ph.sin() * 0.038 * w * side)
                .translate(math::Vec3::new(ph.cos() * 0.115 * w * side, ph.sin().abs() * 0.0038 * w, 0.0));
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
    pub custom_actions: HashMap<String, String>,
    pub custom_item_actions: HashMap<String, HashMap<String, String>>,
    pub custom_speeds: HashMap<String, f32>,
    pub disabled_clips: std::collections::HashSet<String>,
    locomotion: LocomotionState,
    pending: Option<PendingIntent>,
    combo_idx: usize,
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
    fn default() -> Self { Self::new() }
}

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
            custom_actions: HashMap::new(),
            custom_item_actions: HashMap::new(),
            custom_speeds: HashMap::new(),
            disabled_clips: std::collections::HashSet::new(),
            locomotion: LocomotionState::default(),
            pending: None,
            combo_idx: 0,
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

    fn resolve_bound_clip(&self, action: &str, item_id: &str) -> Option<String> {
        let act = action.to_ascii_lowercase();
        let item_lc = item_id.to_ascii_lowercase();
        if let Some(m) = self.custom_item_actions.get(&item_lc) {
            if let Some(c) = m.get(&act) {
                if !self.disabled_clips.contains(c) && self.clips.contains_key(c) {
                    return Some(c.clone());
                }
            }
        }
        if let Some(c) = self.custom_actions.get(&act) {
            if !self.disabled_clips.contains(c) && self.clips.contains_key(c) {
                return Some(c.clone());
            }
        }
        None
    }

    fn clip_speed(&self, clip_name: &str) -> f32 {
        self.custom_speeds.get(clip_name).copied().unwrap_or(1.0).clamp(0.1, 10.0)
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
        let main = if main_hand_right { pose::Arm::Right } else { pose::Arm::Left };
        let arm = if main_hand { main } else { main.opposite() };
        let spd = self.clip_speed(name);
        let handler = if main_hand { &mut self.pose_handler } else { &mut self.offhand_handler };
        handler.active_arm = Some(arm);
        handler.force_loop = looping || c.is_loop();
        handler.play(c, spd, false, false);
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
        if take { self.pending = Some(intent); }
    }

    fn arm_for(&self, snap: &PunchySnapshot, main_hand: bool) -> pose::Arm {
        let main = if snap.main_hand_right { pose::Arm::Right } else { pose::Arm::Left };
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

    pub fn on_swing(&mut self, main_hand: bool, snap: &PunchySnapshot, continuous_hold: bool) {
        if !self.loaded || (continuous_hold && snap.block_breaking) {
            return;
        }
        let item_id = if main_hand { &snap.main_item_id } else { &snap.off_item_id };
        let low = item_id.to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        let is_block = if main_hand { snap.main_is_block } else { snap.off_is_block };
        let is_charged_crossbow = if main_hand {
            snap.main_charged_crossbow
        } else {
            snap.off_charged_crossbow
        };
        let arm = self.arm_for(snap, main_hand);
        let is_right = arm == pose::Arm::Right;
        let is_crit = !snap.on_ground && snap.y_speed < -0.05 && !snap.touching_water && !snap.climbing;
        let other_empty = if main_hand {
            snap.off_item_id.is_empty() || snap.off_item_id == "minecraft:air"
        } else {
            snap.main_item_id.is_empty() || snap.main_item_id == "minecraft:air"
        };

        let bound_act = if snap.use_swing {
            "use"
        } else if main_hand {
            "attack"
        } else {
            "offhand_swing"
        };
        let clip_name = if let Some(bound) = self.resolve_bound_clip(bound_act, item_id) {
            bound
        } else if short == "air" || low.is_empty() {
            // Empty hand (fist): `new_punch_attack` (fallback `punch`), Acting hand only.
            self.first_available_clip(&["new_punch_attack", "punch"])
                .unwrap_or_else(|| "new_punch_attack".to_string())
        } else if short == "flint_and_steel" {
            if snap.use_swing {
                let sf = if is_right { "set_fire_right" } else { "set_fire_left" };
                self.first_available_clip(&[sf, "interact", "new_punch_attack"])
                    .unwrap_or_else(|| sf.to_string())
            } else {
                self.first_available_clip(&["new_punch_attack", "punch"])
                    .unwrap_or_else(|| "new_punch_attack".to_string())
            }
        } else if short.contains("shears") {
            let sh = if is_right { "shears_right" } else { "shears_left" };
            self.first_available_clip(&[sh, "interact", "new_punch_attack"])
                .unwrap_or_else(|| sh.to_string())
        } else if short.contains("fishing_rod") {
            if snap.use_swing {
                let rod = if snap.fishing_hook_out {
                    "throw_fishing_rod"
                } else {
                    "pull_fishing_rod"
                };
                self.first_available_clip(&[rod, "attack_1", "new_punch_attack"])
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
            self.next_from_pool(&["attack_3", "attack_spear_v2"], &["attack_trident", "attack_1"])
                .unwrap_or_else(|| "attack_3".to_string())
        } else if short == "stick" {
            self.next_from_pool(&["attack_1", "attack_3"], &["attack", "new_punch_attack"])
                .unwrap_or_else(|| "attack_1".to_string())
        } else if short.ends_with("_sword") {
            if snap.use_swing {
                self.first_available_clip(&["interact", "attack_1"])
                    .unwrap_or_else(|| "interact".to_string())
            } else if is_crit && self.clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if other_empty {
                self.next_from_pool(
                    &["attack_1", "attack_2", "attack_3", "attack_critical"],
                    &["attack", "new_punch_attack"],
                )
                .unwrap_or_else(|| "attack_1".to_string())
            } else {
                self.next_from_pool(
                    &["attack_1", "attack_3", "attack_critical"],
                    &["attack", "new_punch_attack"],
                )
                .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short.ends_with("_axe") {
            if snap.use_swing {
                self.first_available_clip(&["mining_use_foward", "attack_1"])
                    .unwrap_or_else(|| "mining_use_foward".to_string())
            } else if is_crit && self.clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if other_empty {
                self.next_from_pool(
                    &["attack_1", "attack_2", "attack_critical", "attack_combo_double_1"],
                    &["attack_1", "attack"],
                )
                .unwrap_or_else(|| "attack_1".to_string())
            } else {
                self.next_from_pool(&["attack_1", "attack_critical"], &["attack_3", "attack"])
                    .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short.ends_with("_pickaxe") {
            if snap.use_swing {
                self.first_available_clip(&["interact", "attack_1"])
                    .unwrap_or_else(|| "interact".to_string())
            } else if is_crit && self.clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if other_empty {
                self.next_from_pool(&["attack_1", "attack_2", "attack_critical"], &["attack_1"])
                    .unwrap_or_else(|| "attack_1".to_string())
            } else {
                self.next_from_pool(&["attack_1", "attack_critical"], &["new_punch_attack"])
                    .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short.ends_with("_shovel") {
            if snap.use_swing {
                self.first_available_clip(&["new_mining_use_digging", "mining_use_digging", "interact"])
                    .unwrap_or_else(|| "new_mining_use_digging".to_string())
            } else if is_crit && self.clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if other_empty {
                self.next_from_pool(&["attack_1", "attack_2", "attack_critical"], &["attack_1"])
                    .unwrap_or_else(|| "attack_1".to_string())
            } else {
                self.next_from_pool(&["attack_1", "attack_critical"], &["new_punch_attack"])
                    .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short.ends_with("_hoe") {
            if snap.use_swing {
                self.first_available_clip(&["mining_use_foward_2", "new_useitem_hoe_start", "interact"])
                    .unwrap_or_else(|| "mining_use_foward_2".to_string())
            } else if is_crit && self.clips.contains_key("attack_critical") {
                "attack_critical".to_string()
            } else if other_empty {
                self.next_from_pool(&["attack_1", "attack_2", "attack_3", "attack_critical"], &["attack_1"])
                    .unwrap_or_else(|| "attack_1".to_string())
            } else {
                self.next_from_pool(&["attack_1", "attack_3", "attack_critical"], &["attack_1"])
                    .unwrap_or_else(|| "attack_1".to_string())
            }
        } else if short.contains("punchy_cake") && snap.use_swing {
            self.first_available_clip(&["punchy_cake_place", "interact"])
                .unwrap_or_else(|| "punchy_cake_place".to_string())
        } else if is_block || snap.use_swing {
            // Guide: Any block in hand (and right-click generic interactions) uses `interact` (1H).
            self.first_available_clip(&["interact", "new_punch_attack", "punch"])
                .unwrap_or_else(|| "interact".to_string())
        } else {
            self.first_available_clip(&["new_punch_attack", "attack_1", "punch"])
                .unwrap_or_else(|| "new_punch_attack".to_string())
        };

        if let Some(c) = self.clips.get(&clip_name).cloned() {
            let spd = self.clip_speed(&clip_name);
            let handler = if main_hand {
                &mut self.pose_handler
            } else {
                &mut self.offhand_handler
            };
            handler.active_arm = Some(arm);
            handler.force_loop = false;
            handler.play(c, spd, false, false);
        }
    }

    fn mining_clip_set(snap: &PunchySnapshot, main_arm: pose::Arm) -> (Option<&'static str>, &'static [&'static str], &'static [&'static str]) {
        let low = snap.main_item_id.to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);
        if short == "air" || low.is_empty() {
            (Some("new_punch_start"), &["new_punch_loop", "punch"], &["new_punch_end"])
        } else if short.contains("shears") {
            let sh = if main_arm == pose::Arm::Right { "shears_right" } else { "shears_left" };
            let sh_arr: &'static [&'static str] = if sh == "shears_right" { &["shears_right", "shears_left"] } else { &["shears_left", "shears_right"] };
            (None, sh_arr, &[])
        } else if short.contains("spear") {
            (None, &["attack_spear_v2", "attack_spear"], &[])
        } else if short.ends_with("_sword") || short.contains("trident") || short == "stick" {
            (Some("new_mining_st_start"), &["new_mining_st_loop", "new_mining_forward_loop"], &["new_mining_st_end", "new_mining_forward_end"])
        } else if short.ends_with("_axe") {
            (Some("new_mining_sideways_start"), &["new_mining_sideways_loop", "mining_sideways"], &["new_mining_sideways_end"])
        } else if short.ends_with("_shovel") {
            (Some("new_mining_digging_start"), &["new_mining_digging_loop", "mining_digging"], &["new_mining_digging_end"])
        } else if short.ends_with("_pickaxe") || short.ends_with("_hoe") || short.contains("mace") {
            (Some("new_mining_forward_start"), &["new_mining_forward_loop", "mining_foward"], &["new_mining_forward_end"])
        } else if snap.main_is_block {
            (Some("full_block_mining_start"), &["full_block_mining_loop", "new_mining_forward_loop"], &["full_block_mining_end", "new_mining_forward_end"])
        } else if snap.pitch > 45.0 {
            (Some("new_mining_digging_start"), &["new_mining_digging_loop", "mining_digging"], &["new_mining_digging_end"])
        } else {
            (Some("new_mining_forward_start"), &["new_mining_forward_loop", "mining_foward"], &["new_mining_forward_end"])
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

    pub fn step_frame(&mut self, dt: f32, partial: f32, snap: &PunchySnapshot, cfg: &PunchySettings) {
        if !self.loaded || dt <= 0.0 {
            return;
        }
        self.pending = None;

        // 1. Mining state machine (matched to tool per Punchy Animations Tool & Hand Guide)
        let main_arm = self.arm_for(snap, true);
        if snap.block_breaking {
            if !self.was_mining {
                let (start_opt, loop_cand, _) = Self::mining_clip_set(snap, main_arm);
                if let Some(loop_name) = self.first_available_clip(loop_cand) {
                    let start_name = start_opt.filter(|s| self.clips.contains_key(*s) && !self.disabled_clips.contains(*s));
                    if let Some(sn) = start_name {
                        self.request(PendingIntent {
                            source: IntentSource::Mining,
                            clip_name: sn.to_string(),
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
        } else if self.was_mining {
            let (_, _, end_cand) = Self::mining_clip_set(snap, main_arm);
            if let Some(ec) = self.first_available_clip(end_cand) {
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
        let use_kind = if snap.active_main_hand { snap.main_use_kind } else { snap.off_use_kind };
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
                    if is_right { &["use_bow_right"] } else { &["use_bow_left"] },
                    true,
                    false,
                ),
                PunchyUseKind::Crossbow => (
                    IntentSource::TwoHandedUse,
                    None,
                    if is_right { &["use_crossbow_right"] } else { &["use_crossbow_left"] },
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
                PunchyUseKind::Trident => (IntentSource::SustainedUse, None, &["use_trident"], true, false),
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
                PunchyUseKind::Food => (IntentSource::SustainedUse, Some("eat_start"), &["eat_loop"], false, true),
                PunchyUseKind::Drink => (IntentSource::SustainedUse, Some("drink_start"), &["drink_loop"], false, true),
                PunchyUseKind::TootHorn => (IntentSource::SustainedUse, None, &["use_horn"], true, false),
                PunchyUseKind::Brush | PunchyUseKind::None | PunchyUseKind::Spyglass => {
                    (IntentSource::SustainedUse, None, &["interact"], false, true)
                }
            };
            let active_item = if snap.active_main_hand { &snap.main_item_id } else { &snap.off_item_id };
            let bound = self.resolve_bound_clip("use", active_item);
            let loop_resolved = bound.clone().or_else(|| self.first_available_clip(default_cand));
            let start_resolved = if bound.is_none() {
                start_opt.filter(|s| self.clips.contains_key(*s) && !self.disabled_clips.contains(*s))
            } else {
                None
            };
            if (!self.was_using || self.last_use_kind != use_kind || self.last_use_main != snap.active_main_hand)
                && let Some(resolved) = loop_resolved
            {
                if !snap.active_main_hand && !two_handed {
                    if let Some(sn) = start_resolved
                        && let Some(sc) = self.clips.get(sn).cloned()
                    {
                        let spd = self.clip_speed(sn);
                        self.offhand_handler.active_arm = Some(use_arm);
                        self.offhand_handler.force_loop = false;
                        self.offhand_handler.play_with_blend_from_current(sc, spd, false, partial);
                        self.offhand_handler.next_loop = self.clips.get(&resolved).cloned();
                    } else if let Some(c) = self.clips.get(&resolved).cloned() {
                        let spd = self.clip_speed(&resolved);
                        self.offhand_handler.active_arm = Some(use_arm);
                        self.offhand_handler.force_loop = looping;
                        self.offhand_handler.play_with_blend_from_current(c, spd, hold, partial);
                    }
                } else if let Some(sn) = start_resolved {
                    self.request(PendingIntent {
                        source,
                        clip_name: sn.to_string(),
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
            let two_handed = matches!(self.last_use_kind, PunchyUseKind::Bow | PunchyUseKind::Crossbow);
            let loyalty = if self.last_use_main {
                snap.main_trident_loyalty
            } else {
                snap.off_trident_loyalty
            };
            let rel = match self.last_use_kind {
                PunchyUseKind::Bow => Some(if use_arm == pose::Arm::Right { "use_bow_shoot_right" } else { "use_bow_shoot_left" }),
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
                    self.offhand_handler.force_loop = false;
                    self.offhand_handler.play(c, 1.0, true, false);
                } else {
                    self.offhand_handler.stop_with_blend_out(partial);
                }
            } else if let Some(rc) = rel.filter(|n| self.clips.contains_key(*n)) {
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
                if let Some(cn) = self.first_available_clip(&[preferred, fallback]) {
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
                if let Some(cn) = self.first_available_clip(&[preferred, fallback])
                    && let Some(c) = self.clips.get(&cn).cloned()
                {
                    let off_arm = self.arm_for(snap, false);
                    self.offhand_handler.active_arm = Some(off_arm);
                    self.offhand_handler.force_loop = false;
                    self.offhand_handler.play(c, 1.0, false, false);
                }
            }
        }

        // 4. Inspect key (checks custom binding first, then tool-specific inspect pairs)
        let inspect_edge = snap.inspect_held && !self.was_inspect;
        self.was_inspect = snap.inspect_held;
        if inspect_edge {
            let low = snap.main_item_id.to_ascii_lowercase();
            let short = low.strip_prefix("minecraft:").unwrap_or(&low);
            let is_left = main_arm == pose::Arm::Left;
            let default_cn = if short.ends_with("_sword") {
                if is_left { "sword_inspect_rework_left" } else { "sword_inspect_rework_right" }
            } else if short.ends_with("_pickaxe") || short.ends_with("_axe") {
                if is_left { "new_inspect_pickaxe_left" } else { "new_inspect_pickaxe_right" }
            } else if short.contains("spear") || short.contains("trident") {
                "new_inspect_spear"
            } else if short.contains("golden_dandelion") {
                "golden_dandelion_inspect"
            } else if short.contains("punchy_cake") {
                if is_left { "punchy_cake_inspect_left" } else { "punchy_cake_inspect_right" }
            } else if short.contains("punchy_gift") {
                if is_left { "punchy_gift_inspect_left" } else { "punchy_gift_inspect_right" }
            } else if is_left {
                "new_inspect_left"
            } else {
                "new_inspect_right"
            };
            let cn = self
                .resolve_bound_clip("inspect", &snap.main_item_id)
                .unwrap_or_else(|| default_cn.to_string());
            if self.clips.contains_key(&cn) {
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
                Some(if snap.touching_water { "swiming" } else { "swiming_above" })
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
                    self.swim_handler.force_loop = true;
                    self.swim_handler.timeline_speed_scale = if snap.sprinting || cname != "swiming" {
                        1.0
                    } else {
                        0.6
                    };
                    self.swim_handler.play(c, 1.0 / cfg.animation_speed.max(0.01), false, false);
                    self.last_move_clip = cname.to_string();
                }
            }
        } else if !self.last_move_clip.is_empty() {
            self.swim_handler.stop_with_blend_out(partial);
            self.last_move_clip.clear();
        }

        // Flush pending intent
        if let Some(intent) = self.pending.take() {
            if intent.source == IntentSource::SafetyStop && intent.clip_name.is_empty() {
                self.pose_handler.stop_with_blend_out(partial);
            } else if let Some(c) = self.clips.get(&intent.clip_name).cloned() {
                let spd = (intent.speed_multiplier * self.clip_speed(&intent.clip_name)).max(0.05);
                self.pose_handler.active_arm = intent.arm;
                self.pose_handler.force_loop = intent.looping;
                if intent.blend_from_current {
                    self.pose_handler.play_with_blend_from_current(c, spd, intent.hold, partial);
                } else {
                    self.pose_handler.play(c, spd, intent.skip_blend_in, intent.hold);
                }
                if let Some(next_name) = intent.next_loop_clip {
                    self.pose_handler.next_loop = self.clips.get(&next_name).cloned();
                }
            }
        }

        self.pose_handler.step(dt, cfg.animation_speed);
        self.offhand_handler.step(dt, cfg.animation_speed);
        self.swim_handler.step(dt, cfg.animation_speed);
        self.locomotion.step(dt, snap, cfg);

        let cam_bone = self.geo_rig.bones.get("camera");
        let cam_sample = self.pose_handler.sample_bone("camera", partial)
            .or_else(|| self.pose_handler.sample_bone("camera_animation", partial))
            .or_else(|| self.offhand_handler.sample_bone("camera", partial))
            .or_else(|| self.swim_handler.sample_bone("camera", partial));
        let cam_mat = match (cam_bone, cam_sample) {
            (Some(b), Some(s)) => Some(s.to_local_matrix(b)),
            _ => None,
        };
        self.camera.update_from_bone(cfg.camera_animations, cam_bone, cam_mat);
    }

    pub fn camera_shake(&self, cfg: &PunchySettings) -> (f32, f32, f32, [f32; 3]) {
        if !cfg.camera_animations || !self.camera.active {
            return (0.0, 0.0, 0.0, [0.0, 0.0, 0.0]);
        }
        (
            self.camera.pitch_deg,
            self.camera.yaw_deg,
            self.camera.roll_deg,
            [self.camera.offset.x, self.camera.offset.y, self.camera.offset.z],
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
                .or_else(|| self.swim_handler.sample_bone_for_arm(bone_name, arm, offhand_has_item, partial))
        } else if bone_name == "body" {
            self.offhand_handler
                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                .or_else(|| {
                    self.pose_handler
                        .is_dual_handed_now(offhand_has_item, partial)
                        .then(|| {
                            self.pose_handler
                                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                        })
                        .flatten()
                })
                .or_else(|| self.swim_handler.sample_bone_for_arm(bone_name, arm, offhand_has_item, partial))
        } else {
            self.offhand_handler
                .sample_bone_for_arm(bone_name, arm, offhand_has_item, partial)
                .or_else(|| self.pose_handler.sample_bone_for_arm(bone_name, arm, offhand_has_item, partial))
                .or_else(|| self.swim_handler.sample_bone_for_arm(bone_name, arm, offhand_has_item, partial))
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
        let arm = if right_arm { pose::Arm::Right } else { pose::Arm::Left };
        let is_empty = item_id.is_empty() || item_id == "minecraft:air";
        let offhand_has_item = !snap.off_item_id.is_empty() && snap.off_item_id != "minecraft:air";
        let active_other = snap.using_item && (snap.active_main_hand != main_hand);
        let hide_for_other_use = active_other
            && matches!(other_use_kind, PunchyUseKind::Spyglass | PunchyUseKind::Bow | PunchyUseKind::Crossbow);

        let arm_bone_name = if right_arm { "right_arm" } else { "left_arm" };
        let item_bone_name = if right_arm { "item_right" } else { "item_left" };
        let grip_bone_name = if right_arm { "itemgrip_right" } else { "itemgrip_left" };

        let arm_sample = self.sample_split_bone(arm_bone_name, main_hand, arm, offhand_has_item, partial);
        let item_sample = self.sample_split_bone(item_bone_name, main_hand, arm, offhand_has_item, partial);
        let grip_sample = self.sample_split_bone(grip_bone_name, main_hand, arm, offhand_has_item, partial);
        let body_sample = self.sample_split_bone("body", main_hand, arm, offhand_has_item, partial);

        let offhand_animating = arm_sample.is_some()
            || self.offhand_handler.is_playing
            || self.offhand_handler.blend_remaining > 0.0
            || self.swim_handler.is_playing;
        let render_arm = if !main_hand && is_empty {
            cfg.show_empty_offhand || offhand_animating
        } else {
            true
        };

        // Base view-space scene pose matching Horizon's hand frame
        let mut scene = math::Mat4::IDENTITY
            .translate(math::Vec3::new(0.2 * l + cfg.x_offset * l, cfg.y_offset, cfg.z_offset));
        if !is_empty {
            scene = scene.translate(math::Vec3::new(0.0, -0.35, 0.04));
        } else {
            scene = scene.translate(math::Vec3::new(0.0, 0.0, -0.08));
        }

        if let Some(bs) = body_sample {
            scene = scene.translate(bs.pos.mul(0.0625)).rotate_quat(bs.rot);
        }

        // Apply Bedrock arm bone delta in view-space (1/16 scale)
        if let Some(s) = arm_sample {
            let delta_pos = s.pos.mul(0.0625);
            scene = scene.translate(delta_pos).rotate_quat(s.rot);
        }

        // Apply Punchy locomotion / breathing / look-lag physics
        scene = self.locomotion.apply_matrix(scene, arm, cfg);

        // Arm mesh pose
        let mut arm_mat = scene;
        if !is_empty {
            arm_mat = arm_mat
                .translate(math::Vec3::new(1.5 * l, -0.3, -0.6))
                .rotate_x(15.0 * math::DEG_TO_RAD)
                .rotate_y(35.0 * l * math::DEG_TO_RAD)
                .rotate_z(-65.0 * l * math::DEG_TO_RAD)
                .scale(math::Vec3::splat(0.9));
        }

        // Item + grip pose
        let mut item_mat = scene
            .translate(math::Vec3::new(0.5 * l, -0.15, -0.85))
            .rotate_x(15.0 * math::DEG_TO_RAD)
            .scale(math::Vec3::splat(0.9));
        if let Some(is) = item_sample {
            item_mat = item_mat.translate(is.pos.mul(0.0625)).rotate_quat(is.rot).scale(is.scl);
        }
        if let Some(gs) = grip_sample {
            item_mat = item_mat.translate(gs.pos.mul(0.0625)).rotate_quat(gs.rot).scale(gs.scl);
        }

        PunchyHandOutput {
            arm_pose: arm_mat.m,
            item_pose: item_mat.m,
            render_arm,
            effective_empty: is_empty || hide_for_other_use,
        }
    }

    // ========================================================================
    // Punchy! Custom HUD Overlay UI (styled after Theme.java / BedrockUiStyle)
    // ========================================================================

    pub fn active_clip_label(&self) -> String {
        let main = if self.pose_handler.is_playing {
            self.pose_handler.current_clip.as_ref().map(|c| {
                format!("{} ({:.2}s/{:.2}s)", c.name, self.pose_handler.current_time, c.length)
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
        let data_dir = Path::new("mixins/holdmyitems/data");
        if !data_dir.join("player.animation.json").is_file() {
            return;
        }
        let anim = std::fs::read_to_string(data_dir.join("player.animation.json")).unwrap();
        let geo = std::fs::read_to_string(data_dir.join("player.geo.json")).unwrap();
        let mut engine = PunchyEngine::new();
        let count = engine.load_assets(&anim, &geo).unwrap();
        assert_eq!(count, 229);
        assert!(engine.geo_rig.bones.contains_key("right_arm"));
        assert!(engine.geo_rig.bones.contains_key("camera"));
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

        let right_sample = engine.pose_handler.sample_bone_for_arm("right_arm", pose::Arm::Right, true, 0.0);
        let suppressed_left = engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, true, 0.0);
        let offhand_left = engine.offhand_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, true, 0.0);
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
        assert!(engine.pose_handler.sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0).is_some());
        assert!(engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0).is_none());
        let off_out = engine.evaluate_hand(false, false, "", PunchyUseKind::None, 0.0, &snap, &cfg);
        assert!(!off_out.render_arm, "empty offhand must stay hidden on 1H clip");

        // 2. Same check during blend-out: opposite arm must remain unsampled.
        engine.pose_handler.stop_with_blend_out(0.0);
        assert!(engine.pose_handler.blend_remaining > 0.0);
        assert!(engine.pose_handler.sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0).is_some());
        assert!(engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0).is_none());

        // 3. Explicit `dual_handed` (`attack_4`) animates BOTH arms and renders empty offhand.
        assert!(engine.play_clip_by_name("attack_4", true, true, false));
        assert!(engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0).is_some());
        let off_dual = engine.evaluate_hand(false, false, "", PunchyUseKind::None, 0.0, &snap, &cfg);
        assert!(off_dual.render_arm, "dual_handed clip must animate & show supporting arm");

        // 4. Right-only template (`new_useitem_hoe_loop`) played by a left-handed main arm mirrors onto
        //    Left arm ONLY and never drives the Right offhand.
        assert!(engine.play_clip_by_name("new_useitem_hoe_loop", true, false, false));
        assert!(engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0).is_some());
        assert!(engine.pose_handler.sample_bone_for_arm("right_arm", pose::Arm::Right, false, 0.0).is_none());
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
        let cfg = PunchySettings { animation_speed: 1.0, ..Default::default() };

        // Pickaxe swings with 1H `attack_1` (per Guide), NOT dual-handed `attack_4`.
        let pick_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:diamond_pickaxe".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &pick_snap, false);
        assert_eq!(
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("attack_1")
        );

        // Axe with occupied offhand swings 1H (`attack_1`), avoiding two-handed `attack_2`.
        let axe_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:iron_axe".to_owned(),
            off_item_id: "minecraft:shield".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &axe_snap, false);
        assert_eq!(
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("attack_1")
        );

        // Empty hand swings with `new_punch_attack`.
        let empty_snap = PunchySnapshot {
            main_hand_right: true,
            main_item_id: "minecraft:air".to_owned(),
            ..Default::default()
        };
        engine.on_swing(true, &empty_snap, false);
        assert_eq!(
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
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
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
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
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("eat_start")
        );
        engine.step_frame(0.25, 0.0, &eat_snap, &cfg);
        assert_eq!(
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("eat_loop")
        );
        assert!(engine.pose_handler.sample_bone_for_arm("left_arm", pose::Arm::Left, false, 0.0).is_none());

        let stop_eat = PunchySnapshot { using_item: false, ..eat_snap };
        engine.step_frame(0.05, 0.0, &stop_eat, &cfg);
        assert_eq!(
            engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("eat_end")
        );
    }

    #[test]
    fn bundled_guide_clip_hand_rules_hold_and_all_tools_route_cleanly() {
        let candidates = [
            Path::new("native-data/holdmyitems/player.animation.json"),
            Path::new("../../../native-data/holdmyitems/player.animation.json"),
        ];
        let Some(anim_path) = candidates.iter().find(|p| p.is_file()) else {
            return;
        };
        let anim = std::fs::read_to_string(anim_path).unwrap();
        let parsed_clips = clip::parse_animation_json(&anim).unwrap();
        let mut engine = PunchyEngine::new();
        engine.clips = parsed_clips.clone();
        engine.loaded = true;
        let clips = &parsed_clips;
        for single in [
            "punch", "new_punch_attack", "attack_1", "attack_3", "attack_critical",
            "eat_loop", "drink_loop", "hand_in", "hand_out", "hand_in_sword", "hand_out_sword",
            "hand_in_spear", "new_mining_forward_loop", "new_mining_st_loop",
            "new_mining_sideways_loop", "new_mining_digging_loop", "use_shield", "use_horn",
            "throw_fishing_rod", "pull_fishing_rod", "interact",
        ] {
            let c = &clips[single];
            assert!(!pose::PoseHandler::is_dual_handed_at(c, 0.0, false), "{single} should be 1H");
        }
        for dual in [
            "use_bow_right", "use_bow_shoot_right", "attack_2", "attack_4", "attack_5",
            "attack_combo_double_1", "sword_inspect_old", "swiming", "crawl", "climb",
            "shears_right", "set_fire_right", "throw_item", "golden_dandelion_inspect",
        ] {
            let c = &clips[dual];
            assert!(pose::PoseHandler::is_dual_handed_at(c, 0.0, false), "{dual} should be 2H");
        }

        // Verify empty hand + tool + block + use swings against real clip library
        let cfg = PunchySettings { animation_speed: 1.0, ..Default::default() };
        let swing_cases: &[(&str, bool, bool, bool, &str)] = &[
            ("minecraft:air", false, false, false, "new_punch_attack"),
            ("minecraft:oak_planks", true, false, false, "interact"),
            ("minecraft:oak_planks", true, true, false, "interact"),
            ("minecraft:flint_and_steel", false, true, false, "set_fire_right"),
            ("minecraft:shears", false, true, false, "shears_right"),
            ("minecraft:fishing_rod", false, true, true, "throw_fishing_rod"),
            ("minecraft:fishing_rod", false, true, false, "pull_fishing_rod"),
            ("minecraft:snowball", false, true, false, "throw_item"),
            ("minecraft:iron_spear", false, false, false, "attack_spear_v2"),
            ("minecraft:iron_axe", false, true, false, "mining_use_foward"),
            ("minecraft:iron_shovel", false, true, false, "new_mining_use_digging"),
            ("minecraft:diamond_hoe", false, true, false, "mining_use_foward_2"),
        ];
        for &(item, is_block, use_swing, hook_out, expected) in swing_cases {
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
                engine.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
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
            ("minecraft:diamond_pickaxe", false, "new_mining_forward_start"),
            ("minecraft:stone", true, "full_block_mining_start"),
        ];
        for &(item, is_block, expected_start) in mining_cases {
            let mut e = PunchyEngine::new();
            e.clips = clips.clone();
            e.loaded = true;
            let s = PunchySnapshot {
                main_hand_right: true,
                main_item_id: item.to_owned(),
                main_is_block: is_block,
                block_breaking: true,
                on_ground: true,
                ..Default::default()
            };
            e.step_frame(0.05, 0.0, &s, &cfg);
            assert_eq!(
                e.pose_handler.current_clip.as_ref().map(|c| c.name.as_str()),
                Some(expected_start),
                "unexpected mining start for {item}"
            );
        }

        // Verify climb / crawl movement overlay
        let climb_snap = PunchySnapshot {
            main_hand_right: true,
            climbing: true,
            y_speed: 0.1,
            ..Default::default()
        };
        engine.step_frame(0.05, 0.0, &climb_snap, &cfg);
        assert_eq!(
            engine.swim_handler.current_clip.as_ref().map(|c| c.name.as_str()),
            Some("climb")
        );
    }
}
