//! Port of `punchy.client.menu.core.showcase.Quat`: a quaternion
//! for the showcase's pose blending.

//! A quaternion (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Quat = Quat {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    /// From an axis and an angle in degrees.
    pub fn axis_angle(axis: [f32; 3], degrees: f32) -> Quat {
        let half = degrees.to_radians() / 2.0;
        let s = half.sin();
        Quat {
            x: axis[0] * s,
            y: axis[1] * s,
            z: axis[2] * s,
            w: half.cos(),
        }
    }

    pub fn normalized(self) -> Quat {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if len <= f32::EPSILON {
            return Self::IDENTITY;
        }
        Quat {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
            w: self.w / len,
        }
    }

    /// Spherical interpolation.
    pub fn slerp(self, other: Quat, t: f32) -> Quat {
        let mut dot = self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
        let mut b = other;
        if dot < 0.0 {
            dot = -dot;
            b = Quat {
                x: -b.x,
                y: -b.y,
                z: -b.z,
                w: -b.w,
            };
        }
        if dot > 0.9995 {
            return Quat {
                x: self.x + (b.x - self.x) * t,
                y: self.y + (b.y - self.y) * t,
                z: self.z + (b.z - self.z) * t,
                w: self.w + (b.w - self.w) * t,
            }
            .normalized();
        }
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        let a = ((1.0 - t) * theta).sin() / sin_theta;
        let c = (t * theta).sin() / sin_theta;
        Quat {
            x: self.x * a + b.x * c,
            y: self.y * a + b.y * c,
            z: self.z * a + b.z * c,
            w: self.w * a + b.w * c,
        }
    }
}
