//! Port of `punchy.client.tuning.PoseShift`: a small positional /
//! rotational offset applied to a hand pose by the tuning editor.

//! A pose offset: translation (blocks) and rotation (degrees).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PoseShift {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
}

impl PoseShift {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Compose two shifts (translations and rotations add; the editor
    /// works in small angles, as Java's additive model does).
    pub fn then(self, other: PoseShift) -> PoseShift {
        PoseShift {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
            rot_x: self.rot_x + other.rot_x,
            rot_y: self.rot_y + other.rot_y,
            rot_z: self.rot_z + other.rot_z,
        }
    }

    /// One editor step on an axis (0=x, 1=y, 2=z), Java's step size.
    pub fn step(&mut self, axis: usize, direction: f32, rotation: bool) {
        let delta = direction * if rotation { 5.0 } else { 0.0625 };
        match (axis, rotation) {
            (0, false) => self.x += delta,
            (1, false) => self.y += delta,
            (2, false) => self.z += delta,
            (0, true) => self.rot_x += delta,
            (1, true) => self.rot_y += delta,
            (_, true) => self.rot_z += delta,
            _ => {}
        }
    }
}
