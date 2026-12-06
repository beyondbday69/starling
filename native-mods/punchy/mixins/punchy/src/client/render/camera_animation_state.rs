//! Port of `punchy.client.render.CameraAnimationState`: the
//! camera bone's pose turned into a camera shake/offset the host
//! applies. Java reads the camera part's explicit transform,
//! divides it by the part's own pose (`base⁻¹ · explicit`), then
//! converts: translation × 0.0625 (Bedrock units → blocks) with x
//! negated; rotation as ZYX euler with x negated and the y/z
//! components swapped and negated. This port takes the camera
//! bone's pose matrix directly (the engine's matrices are already
//! relative to the bone's bind pose, which is the identity-base
//! case of Java's division) and applies the same conversion.

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};

/// Bedrock units → blocks for camera translations (Java's
/// `CAMERA_POS_SCALE`).
pub const CAMERA_POS_SCALE: f32 = 0.0625;
/// Java's `CAMERA_ROT_SCALE`.
pub const CAMERA_ROT_SCALE: f32 = 1.0;
const EPSILON: f32 = 1.0e-4;

/// The converted camera pose for one frame.
#[derive(Clone, Copy, Debug)]
pub struct CameraPose {
    pub rotation: Quat,
    pub offset: Vec3,
    pub active: bool,
}

impl Default for CameraPose {
    fn default() -> Self {
        Self {
            rotation: Quat::IDENTITY,
            offset: Vec3::ZERO,
            active: false,
        }
    }
}

impl CameraPose {
    /// Convert a camera-bone pose matrix (identity = no camera
    /// animation this frame).
    pub fn from_pose_matrix(matrix: Mat4) -> Self {
        let mut offset = matrix.get_translation().scale(CAMERA_POS_SCALE);
        offset.x = -offset.x;
        // Java: euler ZYX of the relative rotation, x negated, then
        // the y/z components swapped, then y and z negated, scaled.
        let euler = quat_to_zyx(matrix.get_rotation());
        let angles = Vec3::new(-euler.x, -euler.z, -euler.y).scale(CAMERA_ROT_SCALE);
        let rotation = Quat::rotation_zyx(angles.z, angles.y, angles.x);
        let active = offset.x * offset.x + offset.y * offset.y + offset.z * offset.z > EPSILON
            || (rotation.w - 1.0).abs() > EPSILON;
        Self {
            rotation,
            offset,
            active,
        }
    }

    /// The shake angles (pitch, yaw, roll) in degrees, for the
    /// host's `native_camera_shake`.
    pub fn shake_degrees(&self) -> (f32, f32, f32) {
        let euler = quat_to_zyx(self.rotation.normalize());
        (
            euler.x.to_degrees(),
            euler.y.to_degrees(),
            euler.z.to_degrees(),
        )
    }
}

/// ZYX-order euler angles of a quaternion (JOML
/// `getEulerAnglesZYX`): the rotation is `Rz(z) · Ry(y) · Rx(x)`.
pub fn quat_to_zyx(q: Quat) -> Vec3 {
    let q = q.normalize();
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    // Rotation matrix elements, R[row][col] named m<row><col>.
    let m00 = 1.0 - 2.0 * (y * y + z * z);
    let m01 = 2.0 * (x * y - z * w);
    let m10 = 2.0 * (x * y + z * w);
    let m11 = 1.0 - 2.0 * (x * x + z * z);
    let m21 = 2.0 * (y * z + x * w);
    let m22 = 1.0 - 2.0 * (x * x + y * y);
    let m20 = 2.0 * (x * z - y * w);
    let angle_y = (-m20).clamp(-1.0, 1.0).asin();
    let (angle_x, angle_z) = if angle_y.cos().abs() > 1e-6 {
        (m21.atan2(m22), m10.atan2(m00))
    } else {
        // Gimbal lock: z is unrecoverable; take x from the
        // remaining elements, as JOML's extraction does.
        ((-m01).atan2(m11), 0.0)
    };
    Vec3::new(angle_x, angle_y, angle_z)
}
