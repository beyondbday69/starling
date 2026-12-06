//! Stage 2 verification: drive the engine with synthetic snapshots
//! through a scripted sequence (idle -> swing -> bow use -> shield ->
//! mining -> swimming) and assert the manager selects the expected
//! clips and produces finite pose matrices without panicking.

use horizon_mod_punchy::client::engine::PunchyEngine;
use horizon_mod_punchy::client::state::{Hand, ItemSnapshot, PlayerSnapshot};
use horizon_mod_punchy::parse_builtin;

fn asset_text(path: &str) -> String {
    let full = format!("{}/assets/punchy/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {full}: {e}"))
}

fn engine() -> PunchyEngine {
    let builtin = parse_builtin(
        &asset_text("animations/player.animation.json"),
        &asset_text("animations/player_3_p.animation.json"),
    );
    PunchyEngine::new(builtin.first_person)
}

fn base() -> PlayerSnapshot {
    PlayerSnapshot {
        in_world: true,
        on_ground: true,
        ..PlayerSnapshot::default()
    }
}

fn item(id: &str, use_animation: &str) -> ItemSnapshot {
    ItemSnapshot {
        id: id.to_string(),
        count: 1,
        use_animation: use_animation.to_string(),
        ..ItemSnapshot::default()
    }
}

/// Run `frames` render frames at 60 fps, asserting every pose matrix
/// is finite.
fn run_frames(engine: &mut PunchyEngine, frames: usize) {
    for _ in 0..frames {
        let matrices = engine.frame(1.0 / 60.0, 0.5);
        for (bone, matrix) in &matrices {
            assert!(matrix.is_finite(), "non-finite matrix for bone {bone}");
        }
    }
}

#[test]
fn scripted_sequence_selects_expected_clips() {
    let mut engine = engine();

    // Idle: nothing plays immediately; after the idle delay the idle
    // layer may take over, but no action clip ever appears.
    let idle = base();
    for _ in 0..30 {
        engine.tick(&idle);
        run_frames(&mut engine, 3);
        if let Some(name) = engine.current_clip_name() {
            assert!(name.contains("idle"), "unexpected clip while idle: {name}");
        }
    }

    // Swing a sword: an attack clip is selected.
    let mut swing = base();
    swing.main_hand = item("minecraft:iron_sword", "none");
    swing.attack_event = true;
    swing.swing_event = Some(Hand::Main);
    engine.tick(&swing);
    let clip = engine.current_clip_name().expect("attack clip playing");
    assert!(
        clip.starts_with("attack"),
        "expected an attack clip, got {clip}"
    );
    run_frames(&mut engine, 30);

    // Draw a bow: the handed use_bow clip is selected.
    let mut bow = base();
    bow.main_hand = item("minecraft:bow", "bow");
    bow.using_item = true;
    bow.used_hand = Hand::Main;
    bow.use_held = true;
    bow.use_ticks = 5;
    engine.tick(&bow);
    let clip = engine.current_clip_name().expect("bow clip playing");
    assert!(
        clip.starts_with("use_bow"),
        "expected a use_bow clip, got {clip}"
    );
    run_frames(&mut engine, 30);

    // Release the bow: the shot (or a stop) follows; no panic, finite.
    let mut released = base();
    released.main_hand = item("minecraft:bow", "bow");
    engine.tick(&released);
    run_frames(&mut engine, 30);

    // Block with a shield: use_shield is selected.
    let mut shield = base();
    shield.main_hand = item("minecraft:shield", "block");
    shield.using_item = true;
    shield.used_hand = Hand::Main;
    shield.use_held = true;
    shield.use_ticks = 3;
    engine.tick(&shield);
    let clip = engine.current_clip_name().expect("shield clip playing");
    assert!(
        clip.starts_with("use_shield"),
        "expected a use_shield clip, got {clip}"
    );
    run_frames(&mut engine, 20);

    // Mine: a mining clip is selected.
    let mut mining = base();
    mining.main_hand = item("minecraft:iron_pickaxe", "none");
    mining.mining = true;
    mining.mine_started = true;
    engine.tick(&mining);
    // The shield's stop (SUSTAINED_USE) wins arbitration for one tick
    // over the mining play (MINING) — the coordinator applies one
    // intent per tick, as in Java — so the mining clip lands on the
    // next tick.
    engine.tick(&mining);
    let clip = engine.current_clip_name().expect("mining clip playing");
    assert!(
        clip.starts_with("mining"),
        "expected a mining clip, got {clip}"
    );
    run_frames(&mut engine, 30);

    // Swim: the swim handler takes the swiming clip.
    let mut swim = base();
    swim.on_ground = false;
    swim.in_water = true;
    swim.swimming = true;
    swim.submerged = true;
    engine.tick(&swim);
    assert_eq!(
        engine.manager.swim_handler.current_clip_name(),
        Some("swiming")
    );
    run_frames(&mut engine, 30);

    // A long mixed tail: alternate everything, never panic, always
    // finite.
    for i in 0..40 {
        let mut snap = base();
        snap.age_ticks = i as f32;
        match i % 4 {
            0 => {
                snap.attack_event = true;
                snap.swing_event = Some(Hand::Main);
            }
            1 => {
                snap.mining = i % 8 == 1;
            }
            2 => {
                snap.using_item = true;
                snap.main_hand = item("minecraft:apple", "eat");
                snap.use_ticks = 4;
            }
            _ => {
                snap.moving = true;
                snap.forward_speed = 0.2;
            }
        }
        engine.tick(&snap);
        run_frames(&mut engine, 3);
    }

    // The debug dump renders.
    let dump = engine.debug_state();
    assert!(dump.contains("clip="), "debug dump shape: {dump}");
}

#[test]
fn engine_without_world_is_quiet() {
    let mut engine = engine();
    let snap = PlayerSnapshot::default();
    for _ in 0..10 {
        engine.tick(&snap);
        run_frames(&mut engine, 2);
    }
    assert_eq!(engine.current_clip_name(), None);
}
