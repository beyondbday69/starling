use super::*;

fn setup() -> (Vec3, Basis, Viewport, Panel) {
    let cam_pos = Vec3::new(0.0, 1.62, 0.0);
    let cam = Basis::from_yaw_pitch(0.0, 0.0);
    let view = Viewport {
        width_px: 1920.0,
        height_px: 1080.0,
        fov_y_deg: 70.0,
    };
    let panel = Panel::place(cam_pos, cam, &Config::default(), (0.0, 0.0));
    (cam_pos, cam, view, panel)
}

#[test]
fn centre_of_panel_projects_to_centre_of_screen() {
    let (pos, cam, view, panel) = setup();
    let c = view
        .project(pos, cam, panel.gui_to_world((GUI_W / 2.0, GUI_H / 2.0)))
        .expect("centre visible");
    assert!((c.0 - 960.0).abs() < 0.5);
    assert!((c.1 - 540.0).abs() < 0.5);
}

#[test]
fn screen_to_gui_roundtrips_everywhere_on_the_panel() {
    let (pos, cam, view, panel) = setup();
    for gx in [0.0, 8.0, 44.0, 88.0, 131.0, 176.0] {
        for gy in [0.0, 17.0, 83.0, 120.0, 166.0] {
            let px = view
                .project(pos, cam, panel.gui_to_world((gx, gy)))
                .expect("panel point visible");
            let back = view
                .screen_to_gui(pos, cam, &panel, px)
                .expect("tap lands on panel");
            assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
            assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
        }
    }
}

#[test]
fn roundtrip_holds_with_tilt_parallax_and_turned_camera() {
    let pos = Vec3::new(3.0, 1.62, -7.0);
    let cam = Basis::from_yaw_pitch(137.0, -12.0);
    let view = Viewport {
        width_px: 2400.0,
        height_px: 1080.0,
        fov_y_deg: 75.0,
    };
    let panel = Panel::place(pos, cam, &Config::default(), (0.6, -0.4));
    for (gx, gy) in [(0.0, 0.0), (176.0, 166.0), (90.0, 40.0), (20.0, 150.0)] {
        let px = view
            .project(pos, cam, panel.gui_to_world((gx, gy)))
            .expect("panel point visible");
        let back = view
            .screen_to_gui(pos, cam, &panel, px)
            .expect("tap lands on panel");
        assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
        assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
    }
}

#[test]
fn anchored_panel_stays_in_the_world_when_the_camera_moves() {
    // Open the inventory facing south at spawn...
    let open_pos = Vec3::new(0.0, 1.62, 0.0);
    let open_cam = Basis::from_yaw_pitch(0.0, 0.0);
    let anchor = Anchor::capture(open_pos, open_cam, &Config::default());
    // ...then the player turns 40 degrees and steps sideways.
    let view_pos = Vec3::new(0.8, 1.62, -0.5);
    let view_cam = Basis::from_yaw_pitch(40.0, 5.0);
    let view = Viewport {
        width_px: 1920.0,
        height_px: 1080.0,
        fov_y_deg: 70.0,
    };
    let panel = anchor.panel();
    // The panel did not move with the camera.
    assert_eq!(panel.center, anchor.center);
    // And from the new viewpoint, taps still land on the right slots.
    for (gx, gy) in [(8.0, 8.0), (88.0, 83.0), (168.0, 150.0)] {
        let px = view
            .project(view_pos, view_cam, panel.gui_to_world((gx, gy)))
            .expect("anchored panel still visible");
        let back = view
            .screen_to_gui(view_pos, view_cam, &panel, px)
            .expect("tap lands on panel");
        assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
        assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
    }
}

#[test]
fn taps_off_the_panel_miss() {
    let (pos, cam, view, panel) = setup();
    // Top-left corner of the screen is well off the panel.
    assert!(view.screen_to_gui(pos, cam, &panel, (4.0, 4.0)).is_none());
}

#[test]
fn corners_come_out_in_gui_order() {
    let (pos, cam, view, panel) = setup();
    let c = view.panel_corners(pos, cam, &panel).expect("corners visible");
    assert!(c[0].0 < c[1].0 && c[0].1 < c[3].1, "tl < tr, tl above bl");
    assert!(c[2].0 > c[3].0 && c[2].1 > c[1].1, "br right of bl, below tr");
}
