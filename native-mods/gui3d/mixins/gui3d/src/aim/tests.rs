use super::*;
use crate::config::Config;
use crate::panel::Anchor;

#[test]
fn slot_centres_hit_their_slots() {
    // Centres are origin + 8 (half the 16px face).
    assert_eq!(slot_at((16.0, 16.0)), Some(SlotRef::Armor(0)));
    assert_eq!(slot_at((85.0, 70.0)), Some(SlotRef::Offhand));
    assert_eq!(slot_at((106.0, 26.0)), Some(SlotRef::CraftInput(0)));
    assert_eq!(slot_at((162.0, 36.0)), Some(SlotRef::CraftResult));
    assert_eq!(slot_at((16.0, 92.0)), Some(SlotRef::Main(0)));
    assert_eq!(slot_at((160.0, 128.0)), Some(SlotRef::Main(26)));
    assert_eq!(slot_at((16.0, 150.0)), Some(SlotRef::Hotbar(0)));
    assert_eq!(slot_at((160.0, 150.0)), Some(SlotRef::Hotbar(8)));
}

#[test]
fn gaps_and_outside_select_nothing() {
    assert_eq!(slot_at((25.0, 92.0)), None); // 2px gap between slots
    assert_eq!(slot_at((88.0, 83.0)), None); // panel centre, no slot
    assert_eq!(slot_at((200.0, 90.0)), None); // off the panel
}

#[test]
fn menu_indices_match_the_vanilla_menu_order() {
    assert_eq!(menu_slot_index(SlotRef::CraftResult), 0);
    assert_eq!(menu_slot_index(SlotRef::CraftInput(3)), 4);
    assert_eq!(menu_slot_index(SlotRef::Armor(0)), 5);
    assert_eq!(menu_slot_index(SlotRef::Armor(3)), 8);
    assert_eq!(menu_slot_index(SlotRef::Main(0)), 9);
    assert_eq!(menu_slot_index(SlotRef::Main(26)), 35);
    assert_eq!(menu_slot_index(SlotRef::Hotbar(0)), 36);
    assert_eq!(menu_slot_index(SlotRef::Hotbar(8)), 44);
    assert_eq!(menu_slot_index(SlotRef::Offhand), 45);
}

#[test]
fn crosshair_aims_at_the_slot_in_front_of_the_player() {
    let pos = Vec3::new(0.0, 1.62, 0.0);
    let cam = Basis::from_yaw_pitch(0.0, 0.0);
    let view = Viewport {
        width_px: 1920.0,
        height_px: 1080.0,
        fov_y_deg: 70.0,
    };
    let panel = Anchor::capture(pos, cam, &Config::default()).panel();
    // Crosshair is the screen centre = panel centre = GUI (88, 83),
    // which is a gap - aiming there selects nothing...
    assert_eq!(aimed_slot(&view, pos, cam, &panel), None);
    // ...and the centre mapping itself is exact.
    let gui = crosshair_gui(&view, pos, cam, &panel).expect("panel ahead");
    assert!((gui.0 - 88.0).abs() < 0.05 && (gui.1 - 83.0).abs() < 0.05);
}
