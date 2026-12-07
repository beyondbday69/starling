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
