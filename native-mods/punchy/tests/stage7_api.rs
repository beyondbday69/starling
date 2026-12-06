//! Stage 7 verification: the API surface behaves the way external
//! consumers (other mods, packs, the glue) rely on — registry
//! registration / removal / `punchy/` refusal through the sound
//! routes, the mix-pack merge over synthetic packs, the ClipExtras
//! paths (boat oar in-hand setup, PoseHandler blend-in), the
//! `/punchy` command surface, and the Expr new-name compile seam.

use std::rc::Rc;

use horizon_mod_punchy::api::punchy_api::{self, ClipSound};
use horizon_mod_punchy::client::animation::data::animation_expression::AnimationExpression;
use horizon_mod_punchy::client::animation::io::punchy_animation_loader;
use horizon_mod_punchy::client::animation::pose_handler::PoseHandler;
use horizon_mod_punchy::client::api::mc_clip_files::ClipFile;
use horizon_mod_punchy::client::api::{api_registry, clip_sounds};
use horizon_mod_punchy::client::boat::oar_grip::OarGrip;
use horizon_mod_punchy::client::command::punchy_commands::{self, Outcome};
use horizon_mod_punchy::client::debug::punchy_debug::PunchyDebugState;
use horizon_mod_punchy::{merge_clip_files, merged_flat_clips};

/// A hello-style external consumer: a sound route registered
/// through the public API renames one clip's sound, a second route
/// vetoes another clip, removal restores the stock decisions, and a
/// `punchy/`-prefixed registration is refused.
#[test]
fn sound_routes_register_veto_remove_and_refuse_punchy_ids() {
    punchy_api::sound_route(
        "teststage7/rename",
        Rc::new(|_name, clip, _left| {
            if clip == "inspect" {
                Some(ClipSound::of("minecraft:entity.player.levelup"))
            } else {
                None
            }
        }),
    );
    punchy_api::sound_route(
        "teststage7/veto",
        Rc::new(|_name, clip, _left| {
            if clip == "gift" {
                Some(ClipSound::none())
            } else {
                None
            }
        }),
    );

    let renamed =
        clip_sounds::decide_for_clip("move1", Some("inspect"), false, 0.0).expect("renamed play");
    assert!(renamed.event);
    assert_eq!(renamed.sound, "minecraft:entity.player.levelup");
    assert!(
        clip_sounds::decide_for_clip("cake1", Some("gift"), false, 0.0).is_none(),
        "the veto route suppresses the play"
    );

    api_registry::remove("teststage7");
    let stock = clip_sounds::decide_for_clip("move1", Some("inspect"), false, 0.0)
        .expect("stock play after removal");
    assert!(!stock.event);
    assert_eq!(stock.sound, "move1");

    // The `punchy/` namespace is reserved for the mod itself: an
    // outside registration under it is refused, so the stock
    // decision still stands.
    punchy_api::sound_route(
        "punchy/teststage7",
        Rc::new(|_name, _clip, _left| Some(ClipSound::of("minecraft:entity.player.levelup"))),
    );
    let still_stock = clip_sounds::decide_for_clip("move1", Some("inspect"), false, 0.0)
        .expect("stock play after refused registration");
    assert!(!still_stock.event);
    assert_eq!(still_stock.sound, "move1");
}

fn clip_file(
    pack_id: &str,
    namespace: &str,
    path: &str,
    text: &str,
    pack_priority: i32,
) -> ClipFile {
    ClipFile {
        pack_id: pack_id.to_string(),
        namespace: namespace.to_string(),
        path: path.to_string(),
        text: text.to_string(),
        pack_priority,
        stack_order: 0,
    }
}

/// The mix-pack merge: a pack without `player.animation.json` still
/// contributes its clips (discovery is by folder listing), and the
/// higher-priority pack wins a shared clip name.
#[test]
fn mix_pack_merge_includes_packs_without_player_animation() {
    let files = vec![
        clip_file(
            "base",
            "punchy",
            "animations/player.animation.json",
            r#"{"animations":{"wave":{"animation_length":1.0,"loop":true,"bones":{}}}}"#,
            1,
        ),
        clip_file(
            "other",
            "othermod",
            "punchy/animations/extra.animation.json",
            r#"{"animations":{"spin":{"animation_length":0.5,"bones":{}}}}"#,
            2,
        ),
        clip_file(
            "override",
            "punchy",
            "animations/player.animation.json",
            r#"{"animations":{"wave":{"animation_length":2.0,"bones":{}}}}"#,
            5,
        ),
    ];
    let merged = merge_clip_files(&files);
    assert!(merged.has_first_person);
    let flat = merged_flat_clips(&files);
    assert_eq!(flat["wave"].length(), 2.0, "higher priority wins");
    assert!(flat.contains_key("spin"), "other-namespace clip merged");
}

/// ClipExtras through the loader: the oar extras become the boat
/// grip's in-hand setup, and the blend-in extras drive the pose
/// handler's next blend-in.
#[test]
fn clip_extras_drive_oar_setup_and_blend_in() {
    let clips = punchy_animation_loader::load_all_from_str(
        r#"{"animations":{"oar_rest":{
            "animation_length":1.0,"loop":true,"bones":{},
            "blend_in":0.9,
            "oar":{"pivot":[0,0,0],"grip":[0,0,0],
                    "rest":[0,0,0,0,0,0],
                    "stroke":{"0.5":[0,0,0,0,0,0]}}
        }}}"#,
    );
    let clip = clips.get("oar_rest").expect("clip loaded");
    let extras = clip.extras().expect("extras carried on the clip");
    assert_eq!(extras.blend_in(), 0.9);

    let setup = extras.oar().expect("oar extras").to_setup();
    let mut grip = OarGrip::new();
    grip.setup(Some(setup));
    assert!(grip.oar().is_some(), "grip setup installed");
    assert!(grip.in_hand(), "rest + stroke extras mean in-hand");

    let mut handler = PoseHandler::new();
    handler.play(Rc::new(clip.clone()));
    assert!(
        (handler.blend_in_duration() - 0.9).abs() < 1e-6,
        "extras blend-in filled the unset next blend-in"
    );
}

/// The `/punchy` command surface: subcommands dispatch against an
/// explicit debug state; the bare command stays unhandled (the glue
/// keeps its debug dump for it).
#[test]
fn command_dispatch_surface() {
    let mut state = PunchyDebugState::default();
    match punchy_commands::dispatch_in("debugposition", &mut state) {
        Outcome::Handled { config_changed, .. } => {
            assert!(config_changed, "debugposition saves the config")
        }
        Outcome::Unhandled => panic!("debugposition must be handled"),
    }
    match punchy_commands::dispatch_in("pos 1 2 3", &mut state) {
        Outcome::Handled { .. } => {}
        Outcome::Unhandled => panic!("pos must be handled"),
    }
    assert_eq!(state.pos(), [1.0, 2.0, 3.0]);
    assert!(matches!(
        punchy_commands::dispatch_in("", &mut state),
        Outcome::Unhandled
    ));
}

/// The Expr seam: an expression using the new reader names compiles
/// through the Stage 7 program (the original parser rejects the
/// unknown `query.` name) and evaluates with the readers' defaults.
#[test]
fn expr_new_names_compile_through_the_program() {
    let expr = AnimationExpression::compile("query.anim_time * 2 + query.ground_speed")
        .expect("new-name expression compiles");
    assert!((expr.evaluate(0.25) - 0.5).abs() < 1e-9);
}
