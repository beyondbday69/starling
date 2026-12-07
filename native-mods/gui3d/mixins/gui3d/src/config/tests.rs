use super::*;

#[test]
fn defaults_are_the_shipped_look() {
    let c = Config::default();
    assert!(c.enabled);
    assert_eq!(c.distance, 2.2);
    assert_eq!(c.open_anim_ms, 140);
}

#[test]
fn clamping_keeps_the_panel_reachable() {
    let c = Config {
        distance: 99.0,
        tilt_x_deg: -90.0,
        parallax: 4.0,
        open_anim_ms: 5000,
        ..Config::default()
    }
    .clamped();
    assert_eq!(c.distance, 4.0);
    assert_eq!(c.tilt_x_deg, -30.0);
    assert_eq!(c.parallax, 1.0);
    assert_eq!(c.open_anim_ms, 600);
}
