//! Stage 3 host-independent tests: the Bedrock item definitions
//! parse from the shipped punchycake assets, the player geometry
//! parses with its real bone set, and the pose-application math
//! is finite with identity pose = identity transform (the safety
//! property the hand pass relies on).

use horizon_mod_punchy::client::access::part_adapter::PartAdapter;
use horizon_mod_punchy::client::access::transformable_part::DirectPoseBase;
use horizon_mod_punchy::client::animation::data::mat4::Mat4;
use horizon_mod_punchy::client::bedrockitems::bedrock_item_definition::BedrockItemDefinition;
use horizon_mod_punchy::client::bedrockitems::bedrock_item_system::BedrockItemSystem;
use horizon_mod_punchy::client::bedrockitems::pack_item_models::PackItemModels;
use horizon_mod_punchy::client::glow::glow_rules::GlowRules;
use horizon_mod_punchy::client::model::simple_bedrock_geo::SimpleBedrockGeo;
use horizon_mod_punchy::client::render::punchy_player_renderer::FramePose;
use horizon_mod_punchy::client::render::render_pipelines_bridge::{
    is_identity_delta, to_view_delta,
};
use horizon_mod_punchy::client::state::Arm;
use std::collections::HashMap;
use std::path::PathBuf;

fn asset(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn cake_definition_parses_from_shipped_assets() {
    let definition =
        BedrockItemDefinition::parse(&asset("punchycake/definitions/punchy_cake.json"))
            .expect("cake definition parses");
    assert_eq!(definition.items, ["minecraft:cake"]);
    assert_eq!(definition.bone_emission.get("flame_1"), Some(&100.0));
    assert_eq!(definition.bone_emission.get("wick_lit_1"), Some(&15.0));
    // The particle's on_animation splits into (clip, seconds).
    let first = &definition.particles[0];
    assert_eq!(first.kind, "minecraft:small_flame");
    assert_eq!(
        first.on_animation,
        Some(("punchy_cake_item_hand_in".to_string(), 3.77))
    );
    // The model-parts clips cover the phases the item plays.
    let types: Vec<&str> = definition
        .model_parts_animations
        .iter()
        .map(|entry| entry.kind.as_str())
        .collect();
    assert!(types.contains(&"idle"));
    assert!(types.contains(&"hand_in"));
    assert!(types.contains(&"inspect"));
}

#[test]
fn gift_definition_claims_named_barrels_only() {
    let mut source = PackItemModels::new();
    assert!(source.add_file(&asset("punchycake/definitions/punchy_gift.json")));
    // A plain barrel is not the gift; a "Birthday" barrel is.
    assert!(source.claim("minecraft:barrel", None).is_none());
    let gift = source
        .claim("minecraft:barrel", Some("Birthday"))
        .expect("named barrel claimed");
    assert_eq!(gift.custom_name.as_deref(), Some("Birthday"));
    let lid = gift.bone_physics.get("lid").expect("lid physics");
    assert!(lid.creature);
    assert_eq!(lid.fall_translation_percent, 2500.0);
}

#[test]
fn bedrock_system_loads_the_punchycake_pack() {
    let mut system = BedrockItemSystem::new();
    let mut source = PackItemModels::new();
    for file in [
        "punchy_cake.json",
        "punchy_gift.json",
        "punchy_birthday_candle.json",
        "punchy_birthday_one.json",
    ] {
        assert!(source.add_file(&asset(&format!("punchycake/definitions/{file}"))));
    }
    system.add_source(source);
    for (resource, file) in [
        (
            "punchy_birthday_cake.geo.json",
            "punchy_birthday_cake.geo.json",
        ),
        ("punchy_gift.geo.json", "punchy_gift.geo.json"),
    ] {
        system.load_file(resource, &asset(&format!("punchycake/geo/{file}")));
    }
    assert!(system.definition_for("minecraft:cake", None).is_some());
    assert!(
        system
            .definition_for("minecraft:barrel", Some("Birthday"))
            .is_some()
    );
    assert!(system.definition_for("minecraft:barrel", None).is_none());
}

#[test]
fn player_geo_parses_with_its_bone_set() {
    let geo = SimpleBedrockGeo::parse_file(&asset("punchy/geo/player.geo.json"))
        .expect("player geo parses");
    assert_eq!(geo.model.bones.len(), 17);
    for bone in [
        "camera",
        "right_arm",
        "itemgrip_right",
        "left_arm",
        "itemgrip_left",
    ] {
        assert!(geo.model.bone(bone).is_some(), "bone {bone} present");
        assert!(geo.world_matrix(bone).is_finite(), "bone {bone} finite");
    }
}

#[test]
fn identity_pose_is_identity_transform() {
    // The bridge: an identity pose matrix converts to an identity
    // view delta (the hand pass then leaves vertices untouched).
    assert!(is_identity_delta(to_view_delta(Mat4::IDENTITY)));
    assert!(is_identity_delta(Mat4::IDENTITY));

    // The part adapter: no pose applied -> identity delta, and the
    // composed matrix equals the base.
    let base = Mat4::translation(
        horizon_mod_punchy::client::animation::data::math::Vec3::new(1.0, 2.0, 3.0),
    );
    let mut part = PartAdapter::new(
        base,
        DirectPoseBase {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            x_scale: 1.0,
            y_scale: 1.0,
            z_scale: 1.0,
        },
    );
    part.apply_pose(None);
    assert!(is_identity_delta(part.delta()));
    assert_eq!(part.composed().m, base.m);
    part.apply_pose(Some(Mat4::IDENTITY));
    assert!(is_identity_delta(part.delta()));
}

#[test]
fn frame_pose_from_empty_engine_frame_is_unposed_and_finite() {
    let geo = SimpleBedrockGeo::parse_file(&asset("punchy/geo/player.geo.json"))
        .expect("player geo parses");
    let frame = FramePose::build(&geo, &HashMap::new(), Arm::Right);
    assert!(!frame.any_posed());
    assert!(!frame.camera.active);
    for delta in [
        frame.main.arm_delta_view,
        frame.main.grip_delta_view,
        frame.off.arm_delta_view,
        frame.off.grip_delta_view,
    ] {
        assert!(delta.is_finite());
        assert!(is_identity_delta(delta));
    }
}

#[test]
fn glow_rules_defaults_and_parse() {
    let defaults = GlowRules::defaults();
    let book = defaults.shading("minecraft:enchanted_book", "item/enchanted_book");
    assert!(book.fullbright);
    assert!(!book.shading);
    let stone = defaults.shading("minecraft:stone", "block/stone");
    assert!(stone.shading);
    assert!(!stone.fullbright);

    let parsed = GlowRules::parse(
        r#"{"rules":[{"item":"minecraft:torch","additive":true,"depth_test":true}]}"#,
    );
    let torch = parsed.shading("minecraft:torch", "block/torch");
    assert!(torch.additive);
    assert!(torch.depth_test);
    // A broken file yields no rules, not a panic.
    assert!(GlowRules::parse("not json").is_empty());
}
