// Minimal 3D vector math for panel placement and projection.
// Kept dependency-free so the engine tree tests anywhere.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len <= f32::EPSILON {
            Self::ZERO
        } else {
            self.scale(1.0 / len)
        }
    }
}

/// Camera orientation basis derived from yaw/pitch, Minecraft convention:
/// yaw 0 faces +Z (south), pitch 0 is level, positive pitch looks down.
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

impl Basis {
    pub fn from_yaw_pitch(yaw_deg: f32, pitch_deg: f32) -> Self {
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let forward = Vec3::new(
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        )
        .normalized();
        let right = Vec3::new(-yaw.cos(), 0.0, -yaw.sin()).normalized();
        let up = right.cross(forward).normalized();
        Self {
            forward,
            right,
            up,
        }
    }

    /// Rotate this basis by extra tilt angles (degrees): pitch about the
    /// right axis, yaw about the up axis. This is how the panel gets its
    /// styled lean on top of the camera direction.
    pub fn tilted(self, tilt_x_deg: f32, tilt_y_deg: f32) -> Self {
        let rotate = |v: Vec3, axis: Vec3, deg: f32| {
            let a = deg.to_radians();
            let (s, c) = (a.sin(), a.cos());
            // Rodrigues' rotation formula.
            v.scale(c)
                .add(axis.cross(v).scale(s))
                .add(axis.scale(axis.dot(v) * (1.0 - c)))
        };
        let after_yaw = Self {
            forward: rotate(self.forward, self.up, tilt_y_deg),
            right: rotate(self.right, self.up, tilt_y_deg),
            up: self.up,
        };
        Self {
            forward: rotate(after_yaw.forward, after_yaw.right, tilt_x_deg),
            right: after_yaw.right,
            up: rotate(after_yaw.up, after_yaw.right, tilt_x_deg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Vec3, b: Vec3) -> bool {
        (a.x - b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5 && (a.z - b.z).abs() < 1e-5
    }

    #[test]
    fn level_camera_faces_south() {
        let b = Basis::from_yaw_pitch(0.0, 0.0);
        assert!(approx(b.forward, Vec3::new(0.0, 0.0, 1.0)));
        assert!(approx(b.up, Vec3::new(0.0, 1.0, 0.0)));
    }

    #[test]
    fn basis_stays_orthonormal_under_tilt() {
        let b = Basis::from_yaw_pitch(137.0, -22.0).tilted(6.0, -11.0);
        assert!((b.forward.length() - 1.0).abs() < 1e-4);
        assert!((b.right.length() - 1.0).abs() < 1e-4);
        assert!((b.up.length() - 1.0).abs() < 1e-4);
        assert!(b.forward.dot(b.right).abs() < 1e-4);
        assert!(b.forward.dot(b.up).abs() < 1e-4);
    }
}
