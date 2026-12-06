//! The small pieces of JOML's `Vector3f` / `Quaternionf` the animation data
//! model uses, with JOML's conventions (angles in degrees at the API surface,
//! Hamilton products, ZYX/XYZ composition orders as named). Kept dependency-free
//! so the mod's crate builds and tests without the engine, like the other
//! native mods' logic crates.

use std::cmp::Ordering;

/// A key into a time-ordered map, ordered the way Java's `TreeMap<Float, _>`
/// orders its keys (`Float.compareTo`: a total order, `-0.0 < 0.0`, NaN last).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimeKey(pub f32);

impl Eq for TimeKey {}

impl PartialOrd for TimeKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TimeKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl From<f32> for TimeKey {
    fn from(value: f32) -> Self {
        Self(value)
    }
}

/// JOML `Vector3f`: three `f32` components.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::splat(0.0);
    pub const ONE: Self = Self::splat(1.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const fn splat(value: f32) -> Self {
        Self {
            x: value,
            y: value,
            z: value,
        }
    }

    pub fn get(&self, component: usize) -> f32 {
        match component {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    pub fn set(&mut self, component: usize, value: f32) {
        match component {
            0 => self.x = value,
            1 => self.y = value,
            _ => self.z = value,
        }
    }

    pub fn scale(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn mul_components(self, other: Self) -> Self {
        Self::new(self.x * other.x, self.y * other.y, self.z * other.z)
    }

    /// JOML `Vector3f.dot`.
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// JOML `Vector3f.cross`.
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// JOML `Vector3f.length`.
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// JOML `Vector3f.lengthSquared`.
    pub fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// JOML `Vector3f.normalize`: a zero vector stays zero (JOML would
    /// produce NaNs; the boat math only normalizes non-zero directions
    /// and a finite result keeps a degenerate frame from poisoning a
    /// pose).
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len == 0.0 || !len.is_finite() {
            return Self::ZERO;
        }
        self.scale(1.0 / len)
    }

    /// JOML `Vector3f.rotateX`: rotate about the X axis (radians).
    pub fn rotate_x(self, angle_rad: f32) -> Self {
        let (s, c) = angle_rad.sin_cos();
        Self::new(self.x, c * self.y - s * self.z, s * self.y + c * self.z)
    }

    /// JOML `Vector3f.rotateY`: rotate about the Y axis (radians).
    pub fn rotate_y(self, angle_rad: f32) -> Self {
        let (s, c) = angle_rad.sin_cos();
        Self::new(c * self.x + s * self.z, self.y, -s * self.x + c * self.z)
    }

    /// JOML `Vector3f.lerp`: linear interpolation toward `other`.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
            self.z + (other.z - self.z) * t,
        )
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// JOML `Quaternionf`: `(x, y, z, w)`, identity by default.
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

    pub fn from_axis_angle(axis: Vec3, angle_rad: f32) -> Self {
        let half = angle_rad * 0.5;
        let s = half.sin();
        Self {
            x: axis.x * s,
            y: axis.y * s,
            z: axis.z * s,
            w: half.cos(),
        }
    }

    /// Hamilton product `self * other` (JOML `Quaternionf.mul`): the rotation
    /// that applies `other` first, then `self`.
    pub fn mul(self, other: Self) -> Self {
        Self {
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
        }
    }

    pub fn conjugate(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }

    pub fn normalize(self) -> Self {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if len == 0.0 {
            return Self::IDENTITY;
        }
        let inv = 1.0 / len;
        Self {
            x: self.x * inv,
            y: self.y * inv,
            z: self.z * inv,
            w: self.w * inv,
        }
    }

    /// JOML `rotationZYX(angleZ, angleY, angleX)`: rotate about X, then Y, then Z.
    pub fn rotation_zyx(z: f32, y: f32, x: f32) -> Self {
        Self::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), z)
            .mul(Self::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), y))
            .mul(Self::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), x))
    }

    /// JOML `rotationXYZ(angleX, angleY, angleZ)`: rotate about Z, then Y, then X.
    pub fn rotation_xyz(x: f32, y: f32, z: f32) -> Self {
        Self::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), x)
            .mul(Self::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), y))
            .mul(Self::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), z))
    }

    /// JOML `slerp`: spherical interpolation along the shortest arc.
    pub fn slerp(self, other: Self, t: f32) -> Self {
        let mut end = other;
        let mut dot = self.x * end.x + self.y * end.y + self.z * end.z + self.w * end.w;
        if dot < 0.0 {
            dot = -dot;
            end = Self {
                x: -end.x,
                y: -end.y,
                z: -end.z,
                w: -end.w,
            };
        }
        if dot > 0.9995 {
            // Close enough that linear interpolation is indistinguishable.
            return Self {
                x: self.x + t * (end.x - self.x),
                y: self.y + t * (end.y - self.y),
                z: self.z + t * (end.z - self.z),
                w: self.w + t * (end.w - self.w),
            }
            .normalize();
        }
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        let a = ((1.0 - t) * theta).sin() / sin_theta;
        let b = (t * theta).sin() / sin_theta;
        Self {
            x: a * self.x + b * end.x,
            y: a * self.y + b * end.y,
            z: a * self.z + b * end.z,
            w: a * self.w + b * end.w,
        }
    }

    /// JOML `Quaternionf.rotationTo(from, to)`: the shortest-arc
    /// rotation taking direction `from` to direction `to` (both assumed
    /// normalized, as JOML assumes).
    pub fn rotation_to(from: Vec3, to: Vec3) -> Self {
        let dot = from.dot(to);
        if dot >= 1.0 - 1.0e-6 {
            return Self::IDENTITY;
        }
        if dot <= -1.0 + 1.0e-6 {
            // Opposite directions: rotate PI about any perpendicular axis.
            let mut axis = Vec3::new(1.0, 0.0, 0.0).cross(from);
            if axis.length_squared() < 1.0e-6 {
                axis = Vec3::new(0.0, 1.0, 0.0).cross(from);
            }
            return Self::from_axis_angle(axis.normalize(), std::f32::consts::PI);
        }
        let axis = from.cross(to);
        let s = ((1.0 + dot) * 2.0).sqrt();
        let inv_s = 1.0 / s;
        Self {
            x: axis.x * inv_s,
            y: axis.y * inv_s,
            z: axis.z * inv_s,
            w: s * 0.5,
        }
        .normalize()
    }

    /// Builds a quaternion from a pure rotation matrix given by its three
    /// basis columns (already scale-free), the way JOML's
    /// `getUnnormalizedRotation` reads a `Matrix4f`.
    pub fn from_rotation_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        // m[col][row] layout: m00=c0.x, m10=c0.y... trace method.
        let (m00, m01, m02) = (c0.x, c1.x, c2.x);
        let (m10, m11, m12) = (c0.y, c1.y, c2.y);
        let (m20, m21, m22) = (c0.z, c1.z, c2.z);
        let trace = m00 + m11 + m22;
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Self {
                w: 0.25 * s,
                x: (m21 - m12) / s,
                y: (m02 - m20) / s,
                z: (m10 - m01) / s,
            }
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            Self {
                w: (m21 - m12) / s,
                x: 0.25 * s,
                y: (m01 + m10) / s,
                z: (m02 + m20) / s,
            }
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            Self {
                w: (m02 - m20) / s,
                x: (m01 + m10) / s,
                y: 0.25 * s,
                z: (m12 + m21) / s,
            }
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            Self {
                w: (m10 - m01) / s,
                x: (m02 + m20) / s,
                y: (m12 + m21) / s,
                z: 0.25 * s,
            }
        };
        q.normalize()
    }

    /// JOML `getEulerAnglesXYZ`: the XYZ-order Euler angles of this rotation,
    /// in radians.
    pub fn euler_angles_xyz(self) -> Vec3 {
        let q = self.normalize();
        // Rotation matrix elements (column-major use below).
        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
        let m00 = 1.0 - 2.0 * (y * y + z * z);
        let m01 = 2.0 * (x * y - z * w);
        let m02 = 2.0 * (x * z + y * w);
        let m12 = 2.0 * (y * z - x * w);
        let m22 = 1.0 - 2.0 * (x * x + y * y);
        let m11 = 1.0 - 2.0 * (x * x + z * z);
        let m21 = 2.0 * (y * z + x * w);
        let angle_y = m02.clamp(-1.0, 1.0).asin();
        let (angle_x, angle_z) = if angle_y.cos().abs() > 1e-6 {
            ((-m12).atan2(m22), (-m01).atan2(m00))
        } else {
            (m21.atan2(m11), 0.0)
        };
        Vec3::new(angle_x, angle_y, angle_z)
    }
}
