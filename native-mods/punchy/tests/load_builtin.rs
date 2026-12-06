//! Stage 1 verification: the ported loaders read the bundled animation
//! files and produce the counts the Java loaders produce on the same files.
//!
//! The expected numbers were counted independently of the Rust code, by
//! parsing the JSON directly (one keyframe per bone per distinct channel
//! timestamp, channels merged): `player.animation.json` has 229 clips over
//! 706 bone tracks with 49,056 merged keyframes; `player_3_p.animation.json`
//! has 1 clip, 1 track, 15 keyframes.

use horizon_mod_punchy::client::animation::data::animation_expression::AnimationExpression;
use horizon_mod_punchy::client::animation::key_easing;
use horizon_mod_punchy::{LoadCounts, parse_builtin};

fn asset_text(path: &str) -> String {
    let full = format!("{}/assets/punchy/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {full}: {e}"))
}

#[test]
fn builtin_animations_load_with_java_counts() {
    let builtin = parse_builtin(
        &asset_text("animations/player.animation.json"),
        &asset_text("animations/player_3_p.animation.json"),
    );
    assert_eq!(
        builtin.first_person_counts,
        LoadCounts {
            clips: 229,
            bone_tracks: 706,
            keyframes: 49056,
        }
    );
    assert_eq!(
        builtin.third_person_counts,
        LoadCounts {
            clips: 1,
            bone_tracks: 1,
            keyframes: 15,
        }
    );
    // A known clip from each file, with its merged keyframes present.
    let attack = builtin
        .first_person
        .get("attack_1")
        .expect("attack_1 clip loads");
    assert!(!attack.tracks().is_empty());
    let say_hi = builtin
        .third_person
        .get("say_hi")
        .expect("say_hi clip loads");
    assert_eq!(
        say_hi
            .track("left_arm")
            .expect("left_arm track")
            .keyframes()
            .len(),
        15
    );
}

#[test]
fn expressions_and_easing_curves_behave() {
    // The Molang-style expressions the animation files carry.
    let expr = AnimationExpression::compile("query.anim_time * 2 + 1").expect("compiles");
    assert_eq!(expr.evaluate(3.0), 7.0);
    let sin = AnimationExpression::compile("math.sin(query.anim_time)").expect("compiles");
    assert!((sin.evaluate(90.0) - 1.0).abs() < 1e-9);
    assert!(AnimationExpression::compile("").is_none());
    assert!(AnimationExpression::compile("1 +").is_none());

    // The named-curve table the loaders suffix onto interpolations.
    assert_eq!(key_easing::named("easeOutBack"), 22);
    assert_eq!(key_easing::named("ease_out_back"), 22);
    assert_eq!(key_easing::named("nope"), -1);
    assert_eq!(key_easing::with_curve("linear", 22), "linear|easeOutBack");
    assert!((key_easing::ease(4, 0.5) - 0.75).abs() < 1e-12);
}
