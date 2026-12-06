//! Port of `punchy.client.api.HandPoints`: where a point on the
//! arm (or on the held item) sits — in world space, or on screen.
//! The frame's matrices flow in as data, per the task's boundary:
//! the render glue stores the world view×projection and the hand
//! projection with [`set_world`] / [`set_hand`], and each query
//! takes the arm/item eye matrix (from `arm_poses`), the camera
//! position and the GUI size as parameters instead of Java's
//! `GameFacts` reads. The projection math itself — clip-space
//! transform through the arm matrix and the hand projection, the
//! perspective divide, the un-projection through the inverse
//! world matrix — is Java's, step for step.

use std::cell::RefCell;

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

struct State {
    /// `projection * view` (Java's `WORLD`).
    world: Mat4,
    /// The hand pass's projection (Java's `HAND`).
    hand: Mat4,
    world_ready: bool,
    hand_ready: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        world: Mat4::IDENTITY,
        hand: Mat4::IDENTITY,
        world_ready: false,
        hand_ready: false,
    });
}

/// Java's `HandPoints.world`: store `projection * view` for the
/// frame.
pub fn set_world(view: &Mat4, projection: &Mat4) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.world = projection.mul(*view);
        state.world_ready = true;
    });
}

/// Java's `HandPoints.hand`: store the hand projection.
pub fn set_hand(projection: &Mat4) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.hand = *projection;
        state.hand_ready = true;
    });
}

/// Java's `HandPoints.clear`.
pub fn clear() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.world_ready = false;
        state.hand_ready = false;
    });
}

/// A point run through `matrix` as a homogeneous vector (JOML's
/// `Matrix4f.transform(Vector4f)` — no perspective divide).
fn transform4(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    let m = &m.m;
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12] * v[3],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13] * v[3],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14] * v[3],
        m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15] * v[3],
    ]
}

/// Java's `clip`: transform the point by the arm/item eye matrix
/// and the hand projection, keeping it when it lands in front of
/// the camera with finite coordinates. Returns the clip-space
/// vector (Java's shared `V`).
fn clip(eye: &Mat4, hand: &Mat4, x: f32, y: f32, z: f32) -> Option<[f32; 4]> {
    let v = transform4(hand, transform4(eye, [x, y, z, 1.0]));
    if v[3] > 1.0e-6 && v[0].is_finite() && v[1].is_finite() && v[2].is_finite() {
        Some(v)
    } else {
        None
    }
}

/// Java's `HandPoints.inWorld`: the world position of the arm /
/// item point `(x, y, z)`. `eye` is the matrix
/// `arm_poses::arm_matrix` / `item_matrix` would return for the
/// arm (the query fails without one, as Java's did), and
/// `camera` is the camera's world position (Java's
/// `GameFacts.cameraPosition`).
pub fn in_world(eye: Option<&Mat4>, x: f32, y: f32, z: f32, camera: [f64; 3]) -> Option<[f64; 3]> {
    let eye = eye?;
    STATE.with(|state| {
        let state = state.borrow();
        if !state.world_ready || !state.hand_ready {
            return None;
        }
        let v = clip(eye, &state.hand, x, y, z)?;
        if determinant(&state.world).abs() < 1.0e-8 {
            return None;
        }
        let inverse = state.world.invert();
        // JOML `transformProject`: apply the inverse to the NDC
        // point with a perspective divide.
        let ndc = Vec3::new(v[0] / v[3], v[1] / v[3], v[2] / v[3]);
        let out = inverse.transform_position(ndc);
        if !out.is_finite() {
            return None;
        }
        Some([
            camera[0] + f64::from(out.x),
            camera[1] + f64::from(out.y),
            camera[2] + f64::from(out.z),
        ])
    })
}

/// Java's `HandPoints.onScreen`: the GUI-space position of the
/// arm / item point. `gui_size` is Java's `GameFacts.guiSize`.
pub fn on_screen(
    eye: Option<&Mat4>,
    x: f32,
    y: f32,
    z: f32,
    gui_size: [i32; 2],
) -> Option<[f32; 2]> {
    let eye = eye?;
    STATE.with(|state| {
        let state = state.borrow();
        if !state.hand_ready {
            return None;
        }
        let v = clip(eye, &state.hand, x, y, z)?;
        Some([
            (v[0] / v[3] * 0.5 + 0.5) * gui_size[0] as f32,
            (0.5 - v[1] / v[3] * 0.5) * gui_size[1] as f32,
        ])
    })
}

/// The full 4×4 determinant (Java checked
/// `Math.abs(WORLD.determinant()) < 1e-8`).
fn determinant(m: &Mat4) -> f32 {
    let m = &m.m;
    let a = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
        + m[9] * m[7] * m[14]
        + m[13] * m[6] * m[11]
        - m[13] * m[7] * m[10];
    let b = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
        - m[8] * m[7] * m[14]
        - m[12] * m[6] * m[11]
        + m[12] * m[7] * m[10];
    let c = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
        + m[8] * m[7] * m[13]
        + m[12] * m[5] * m[11]
        - m[12] * m[7] * m[9];
    let d = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
        - m[8] * m[6] * m[13]
        - m[12] * m[5] * m[10]
        + m[12] * m[6] * m[9];
    m[0] * a + m[1] * b + m[2] * c + m[3] * d
}
