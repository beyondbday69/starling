//! Stage 4a verification: the third-person manager (sync with first
//! person + manual play, over the shipped third-person set and the
//! first-person set where Java reuses clip names), the boat driver
//! driven by synthetic riding snapshots, and the replay units
//! (clock, swing watch, gait, viewed hands).

use std::collections::HashMap;
use std::rc::Rc;

use horizon_mod_punchy::client::animation::data::animation_clip::AnimationClip;
use horizon_mod_punchy::client::animation::pose_handler::PoseHandler;
use horizon_mod_punchy::client::animation::punchy_animation_manager::{
    ClipRegistry, PunchyAnimationManager,
};
use horizon_mod_punchy::client::animation::punchy_third_person_animation_manager::PunchyThirdPersonAnimationManager;
use horizon_mod_punchy::client::boat::rowing_rig::RowingRig;
use horizon_mod_punchy::client::engine::PunchyEngine;
use horizon_mod_punchy::client::replay::gait::Gait;
use horizon_mod_punchy::client::replay::replay_hands::{ReplayHands, TakesArm};
use horizon_mod_punchy::client::replay::swing_watch::SwingWatch;
use horizon_mod_punchy::client::replay::viewed_clock::{SAME_FRAME, START_OVER, ViewedClock};
use horizon_mod_punchy::client::replay::viewed_hands::{ViewedHands, ViewedSnapshot};
use horizon_mod_punchy::client::state::{Hand, ItemSnapshot, PlayerSnapshot, RideKind};
use horizon_mod_punchy::parse_builtin;

fn asset_text(path: &str) -> String {
    let full = format!("{}/assets/punchy/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {full}: {e}"))
}

fn builtin() -> horizon_mod_punchy::BuiltinAnimations {
    parse_builtin(
        &asset_text("animations/player.animation.json"),
        &asset_text("animations/player_3_p.animation.json"),
    )
}

fn engine() -> PunchyEngine {
    let builtin = builtin();
    PunchyEngine::with_animations(builtin.first_person, builtin.third_person)
}

// ---------------------------------------------------------------------
// Third-person manager
// ---------------------------------------------------------------------

#[test]
fn tp_manual_play_uses_shipped_say_hi() {
    let builtin = builtin();
    assert_eq!(
        builtin.third_person.len(),
        1,
        "shipped TP set is say_hi only"
    );
    let mut tp =
        PunchyThirdPersonAnimationManager::new(ClipRegistry::from_clips(builtin.third_person));
    let fp = PoseHandler::new();
    tp.play_manual("say_hi");
    assert!(tp.is_manual_playing());
    assert_eq!(tp.pose_handler.current_clip_name(), Some("say_hi"));
    // While the manual clip plays, ticks keep it (no FP sync override).
    for _ in 0..10 {
        tp.tick(&fp, 1.0);
    }
    assert_eq!(tp.pose_handler.current_clip_name(), Some("say_hi"));
    // say_hi is ~4.21 s; at the fixed 0.05 step it ends well within
    // 200 ticks, and the manual name then clears.
    for _ in 0..200 {
        tp.tick(&fp, 1.0);
    }
    assert_eq!(tp.manual_clip_name(), None);
    assert!(!tp.is_manual_playing());
}

#[test]
fn tp_sync_follows_first_person_clip_names() {
    // Java syncs by name: build a TP registry that shares names with
    // the FP set (a resource pack's player_3_p would), plus say_hi.
    let builtin = builtin();
    let mut tp_clips: HashMap<String, AnimationClip> = HashMap::new();
    for name in ["oar_row", "rowing"] {
        tp_clips.insert(
            name.to_string(),
            builtin.first_person.get(name).expect("FP clip").clone(),
        );
    }
    tp_clips.extend(builtin.third_person);
    let mut tp = PunchyThirdPersonAnimationManager::new(ClipRegistry::from_clips(tp_clips));

    let mut fp = PoseHandler::new();
    let fp_registry = ClipRegistry::from_clips(builtin.first_person);
    let oar_row = fp_registry.resolve_custom_clip("oar_row").expect("oar_row");
    fp.play(oar_row);
    tp.tick(&fp, 1.0);
    assert_eq!(tp.pose_handler.current_clip_name(), Some("oar_row"));
    assert_eq!(tp.last_source_clip(), Some("oar_row"));

    // Switching the FP clip switches the TP clip.
    let rowing = fp_registry.resolve_custom_clip("rowing").expect("rowing");
    fp.play(rowing);
    tp.tick(&fp, 1.0);
    assert_eq!(tp.pose_handler.current_clip_name(), Some("rowing"));

    // Stopping FP blends the TP handler out.
    fp.stop();
    tp.tick(&fp, 1.0);
    assert!(!tp.pose_handler.is_playing());
    assert_eq!(tp.last_source_clip(), None);
}

#[test]
fn tp_sync_stops_when_fp_clip_has_no_tp_namesake() {
    // The shipped TP set has only say_hi; the FP oar_row clip has no
    // namesake, so a synced TP handler must stop (here: never start).
    let builtin = builtin();
    let mut tp =
        PunchyThirdPersonAnimationManager::new(ClipRegistry::from_clips(builtin.third_person));
    let fp_registry = ClipRegistry::from_clips(builtin.first_person);
    let mut fp = PoseHandler::new();
    fp.play(fp_registry.resolve_custom_clip("oar_row").expect("oar_row"));
    for _ in 0..5 {
        tp.tick(&fp, 1.0);
    }
    assert!(!tp.pose_handler.is_playing());
    assert_eq!(tp.pose_handler.current_clip_name(), None);
}

#[test]
fn engine_reports_tp_state_and_frame_is_finite() {
    let mut engine = engine();
    let snap = PlayerSnapshot {
        in_world: true,
        on_ground: true,
        ..PlayerSnapshot::default()
    };
    for _ in 0..10 {
        engine.tick(&snap);
    }
    let debug = engine.debug_state();
    assert!(debug.contains("tp="), "debug state reports TP: {debug}");
    assert!(
        debug.contains("boat_clip="),
        "debug state reports boat: {debug}"
    );
    let matrices = engine.third_person_frame(0.5);
    for (bone, matrix) in &matrices {
        assert!(matrix.is_finite(), "non-finite TP matrix for {bone}");
    }
}

// ---------------------------------------------------------------------
// Boat driver (snapshot-fed, through the engine)
// ---------------------------------------------------------------------

fn boat_snapshot() -> PlayerSnapshot {
    PlayerSnapshot {
        in_world: true,
        on_ground: true,
        first_person: true,
        riding: RideKind::Boat,
        boat_paddle_left: true,
        boat_paddle_right: true,
        boat_rowing_time: [0.4, 0.4],
        ..PlayerSnapshot::default()
    }
}

#[test]
fn boat_driver_rows_and_plays_oar_clip() {
    let mut engine = engine();
    let mut snap = boat_snapshot();
    for tick in 0..40 {
        // The boat's own rowing phase advances while paddling.
        snap.boat_rowing_time = [0.4 + tick as f32 * 0.13, 0.4 + tick as f32 * 0.13];
        engine.tick(&snap);
    }
    let hands = engine.boat.hands();
    assert!(
        hands.active(),
        "boat hands active in a boat in first person"
    );
    // While the first-person handler plays the dual-handed `rowing`
    // clip (the Stage 2 boat machine), the driver sees the dual pose
    // and keeps the off arm off its oar — exactly Java's interplay:
    // the main arm rows alone.
    assert!(hands.holds(1), "main arm holds its oar");
    assert!(
        !hands.holds(0),
        "off arm is claimed by the dual-handed first-person rowing clip"
    );
    assert_eq!(engine.boat.playing_clip_name(), Some("oar_row"));
    assert_eq!(
        engine.manager.swim_handler.current_clip_name(),
        Some("oar_row"),
        "the rowing clip plays on the swim handler"
    );
    assert!(
        hands.rows(1) != 0,
        "drive builds until the main side reports rowing: {:?}",
        hands.rows(1)
    );
    assert!(engine.debug_state().contains("boat_clip=oar_row"));

    // Stop paddling: the first-person rowing clip ends, the dual
    // claim lifts, and both arms take their oars.
    snap.boat_paddle_left = false;
    snap.boat_paddle_right = false;
    for _ in 0..80 {
        engine.tick(&snap);
    }
    let hands = engine.boat.hands();
    assert!(hands.active());
    assert!(
        hands.holds(0) && hands.holds(1),
        "both arms hold once the first-person rowing clip ends: {:?}/{:?}",
        hands.holds(0),
        hands.holds(1)
    );
    assert_eq!(engine.boat.playing_clip_name(), Some("oar_row"));
}

#[test]
fn boat_driver_reverse_keys_row_backwards() {
    let mut engine = engine();
    let mut snap = boat_snapshot();
    snap.boat_paddle_left = false;
    snap.boat_paddle_right = false;
    snap.boat_input = [false, false, false, true]; // down only
    for _ in 0..40 {
        engine.tick(&snap);
    }
    let hands = engine.boat.hands();
    assert!(hands.active());
    assert!(
        hands.rows(0) < 0 && hands.rows(1) < 0,
        "down-only steering rows backwards: {:?}/{:?}",
        hands.rows(0),
        hands.rows(1)
    );
}

#[test]
fn boat_driver_leaves_cleanly() {
    let mut engine = engine();
    let snap = boat_snapshot();
    for _ in 0..20 {
        engine.tick(&snap);
    }
    assert!(engine.boat.hands().active());
    let mut out = boat_snapshot();
    out.riding = RideKind::None;
    out.boat_paddle_left = false;
    out.boat_paddle_right = false;
    engine.tick(&out);
    assert!(
        !engine.boat.hands().active(),
        "hands inactive after leaving"
    );
    assert_eq!(engine.boat.playing_clip_name(), None);
    // Third person also leaves (the driver is first-person only).
    let mut third = boat_snapshot();
    third.first_person = false;
    for _ in 0..20 {
        engine.tick(&third);
    }
    assert!(!engine.boat.hands().active());
}

#[test]
fn rowing_rig_drive_and_phase() {
    let mut rig = RowingRig::new();
    for _ in 0..30 {
        rig.steer(1, 1, 0.25, 0.25);
    }
    assert!(rig.drive(0) > 0.9, "drive saturates: {}", rig.drive(0));
    assert!(rig.effort() > 0.9);
    rig.arms(true, true);
    let builtin = builtin();
    let clip = builtin.first_person.get("oar_row").expect("oar_row");
    let clip_rc = Rc::new(clip.clone());
    rig.clips(Some(clip_rc), None, None, None, None, None);
    assert!(rig.active());
    let t = rig.stroke_time(Some(clip), false, 0.5);
    assert!(t >= 0.0 && t <= clip.length(), "stroke time in range: {t}");
    assert_eq!(RowingRig::side_of_bone("left_arm"), 0);
    assert_eq!(RowingRig::side_of_bone("item_right"), 1);
    assert_eq!(RowingRig::side_of_bone("camera"), -1);
}

// ---------------------------------------------------------------------
// Replay units
// ---------------------------------------------------------------------

#[test]
fn viewed_clock_catch_up_rules() {
    let mut clock = ViewedClock::new();
    // First frame for a player: start over.
    assert_eq!(clock.frame(Some(7), 100, Some(1), 1_000_000), START_OVER);
    // Same frame key again: nothing to do.
    assert_eq!(clock.frame(Some(7), 100, Some(1), 1_000_100), SAME_FRAME);
    // Three ticks later, in time: catch up 3.
    assert_eq!(clock.frame(Some(7), 103, Some(2), 2_000_000), 3);
    // Too many ticks: start over.
    assert_eq!(clock.frame(Some(7), 120, Some(3), 3_000_000), START_OVER);
    // A different player: start over.
    assert_eq!(clock.frame(Some(9), 120, Some(4), 4_000_000), START_OVER);
    // A gap over a second: start over.
    assert_eq!(
        clock.frame(Some(9), 121, Some(5), 6_000_000_000),
        START_OVER
    );
    // Missing keys: start over.
    assert_eq!(clock.frame(None, 121, Some(6), 6_100_000_000), START_OVER);
}

#[test]
fn swing_watch_edges() {
    let mut watch = SwingWatch::new();
    assert!(!watch.started(false, 0), "first observation never counts");
    assert!(!watch.started(false, 0));
    assert!(watch.started(true, 0), "rise starts a swing");
    assert!(!watch.started(true, 1), "continuing swing does not");
    assert!(watch.started(true, 0), "swing-time wrap restarts");
    assert!(!watch.started(false, 0));
    assert_eq!(SwingWatch::hand(None), Hand::Main);
    assert_eq!(SwingWatch::hand(Some(Hand::Off)), Hand::Off);
}

#[test]
fn gait_walks_and_lands() {
    let mut gait = Gait::new();
    for _ in 0..60 {
        gait.tick(0.2, 0.0, 0.0, true, false, false, true);
    }
    assert!(
        gait.walk_amount() > 0.5,
        "walk blend builds: {}",
        gait.walk_amount()
    );
    // Jump and land: the bounce spring engages but stays finite.
    gait.tick(0.0, 0.0, 0.2, false, false, false, true);
    for _ in 0..6 {
        gait.tick(0.0, 0.0, -0.3, false, false, false, true);
    }
    gait.tick(0.0, 0.0, 0.0, true, false, false, true);
    for _ in 0..30 {
        gait.tick(0.0, 0.0, 0.0, true, false, false, true);
    }
    assert!(gait.bounce_amount().is_finite());
    let mut matrix = horizon_mod_punchy::client::animation::data::mat4::Mat4::IDENTITY;
    gait.apply_root(&mut matrix, 0.5);
    gait.apply_arm(&mut matrix, true, 0.5);
    assert!(matrix.is_finite());
}

#[test]
fn viewed_hands_react_to_swing_swim_and_use() {
    let builtin = builtin();
    let manager = PunchyAnimationManager::new(ClipRegistry::from_clips(builtin.first_person));
    let sword = ItemSnapshot::of("minecraft:iron_sword");
    let mut snap = ViewedSnapshot {
        main_hand: sword.clone(),
        ..ViewedSnapshot::default()
    };
    let mut hands = ViewedHands::new(&snap, &manager);
    // A swing starts an attack clip on the main layer.
    snap.swinging = true;
    snap.swing_time = 0;
    hands.tick(&snap, &manager);
    snap.swing_time = 1;
    hands.tick(&snap, &manager);
    let clip = hands.layer_clip_name(Hand::Main);
    assert!(
        clip.is_some_and(|name| name.starts_with("attack")),
        "attack clip on the main layer: {clip:?}"
    );
    // The drawn stack is the sword while not using.
    assert_eq!(
        hands.drawn(hands.main_arm(), &snap).id,
        "minecraft:iron_sword"
    );
    // Swimming engages the swim layer.
    snap.swinging = false;
    snap.swimming = true;
    for _ in 0..5 {
        hands.tick(&snap, &manager);
    }
    assert_eq!(hands.swim_clip_name(), Some("swiming"));
    let matrices = hands.pose_matrices(0.5, &snap, &manager);
    for (bone, matrix) in &matrices {
        assert!(matrix.is_finite(), "non-finite viewed matrix for {bone}");
    }
}

#[test]
fn replay_hands_takes_the_main_hand() {
    let builtin = builtin();
    let manager = PunchyAnimationManager::new(ClipRegistry::from_clips(builtin.first_person));
    let snap = ViewedSnapshot {
        main_hand: ItemSnapshot::of("minecraft:iron_sword"),
        ..ViewedSnapshot::default()
    };
    let mut replay = ReplayHands::new();
    let answer = replay.takes_arm(
        true,
        true,
        true,
        Some(1),
        10,
        Some(1),
        1_000_000,
        &snap,
        &manager,
        Hand::Main,
        0.5,
        false,
        false,
        [false, false],
    );
    assert_eq!(answer, TakesArm::Punchy);
    // Not viewing: vanilla keeps the hand.
    let answer = replay.takes_arm(
        false,
        true,
        true,
        Some(1),
        11,
        Some(2),
        2_000_000,
        &snap,
        &manager,
        Hand::Main,
        0.5,
        false,
        false,
        [false, false],
    );
    assert_eq!(answer, TakesArm::Vanilla);
}
