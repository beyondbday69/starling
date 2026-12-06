//! Port of `punchy.client.animation.io.PunchyAnimationLoader`: parses
//! Bedrock-format `.animation.json` into clips — channels merged per
//! timestamp, vectors remapped into Punchy's frame, Molang-style string
//! components compiled to expressions, effects / timeline / sound effects
//! collected.
//!
//! The Java loader reads through Minecraft's `ResourceManager` and merges
//! resource-pack variants of the same clip; Horizon has no pack stack for a
//! mod's own files, so the entry points here take the file's text (or a
//! path) directly: `read_clips` is the Java `readClips`, and
//! `load_all_from_str` is `loadAll` over one file. The pack-variant and
//! built-in-pack-id machinery that has no Horizon counterpart is kept only
//! where it is pure string logic (`option_id_from_pack_id`).

use super::super::data::animation_clip::AnimationClip;
use super::super::data::animation_expression::AnimationExpression;
use super::super::data::bone_track::BoneTrack;
use super::super::data::keyframe::Keyframe;
use super::super::data::math::{Quat, TimeKey, Vec3};
use super::super::data::vector_expression::VectorExpression;
use super::super::key_easing;
use crate::client::api::{clip_extras, clip_sounds};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The option id of the mod's own clips in a merged clip map.
pub const DEFAULT_PACK_OPTION_ID: &str = "punchy_default";
const BUILTIN_PACK_OPTION_ID: &str = "pack:punchy:punchy";

static FIRST_PERSON_ANIMATIONS: AtomicBool = AtomicBool::new(false);

/// Whether a first-person animation file has been loaded (Java's
/// `hasFirstPersonAnimations`, set by its `loadAll`).
pub fn has_first_person_animations() -> bool {
    FIRST_PERSON_ANIMATIONS.load(Ordering::Relaxed)
}

/// Loads every clip of one first-person animation file's text.
pub fn load_all_from_str(source: &str) -> HashMap<String, AnimationClip> {
    // Java's `ClipExtras.loading()`: a load pass starts.
    clip_extras::loading();
    let clips = match serde_json::from_str::<Value>(source) {
        Ok(json) => read_clips(&json, "bundled"),
        Err(_) => HashMap::new(),
    };
    if !clips.is_empty() {
        FIRST_PERSON_ANIMATIONS.store(true, Ordering::Relaxed);
    }
    clips
}

/// Loads every clip of the animation file at `path`; empty on any failure.
pub fn load_all_from_path(path: &std::path::Path) -> HashMap<String, AnimationClip> {
    match std::fs::read_to_string(path) {
        Ok(text) => load_all_from_str(&text),
        Err(_) => HashMap::new(),
    }
}

/// One named clip of one file's text, as Java's `load` (without the
/// resource-manager lookup).
pub fn load_from_str(source: &str, animation_name: &str) -> Option<AnimationClip> {
    if animation_name.trim().is_empty() {
        return None;
    }
    let json = serde_json::from_str::<Value>(source).ok()?;
    read_clips(&json, "bundled").remove(animation_name.trim())
}

/// Java's `readClips`: every entry of the top-level `animations` object,
/// plus `aliases` entries naming another entry's clip data. A clip that
/// fails to parse is skipped (the Java loader logs and continues).
pub fn read_clips(json: &Value, source: &str) -> HashMap<String, AnimationClip> {
    let mut map = original_read_clips(json, source);
    let (Some(aliases), Some(animations)) = (
        json.get("aliases").filter(|v| v.is_object()),
        json.get("animations").filter(|v| v.is_object()),
    ) else {
        return map;
    };
    for (alias, target) in aliases.as_object().expect("filtered object") {
        if alias.trim().is_empty() || map.contains_key(alias) {
            continue;
        }
        let Some(target) = target.as_str() else {
            continue;
        };
        let Some(data) = animations.get(target).filter(|v| v.is_object()) else {
            continue;
        };
        if let Ok(clip) = build_clip(alias, data) {
            map.insert(alias.clone(), clip);
        }
    }
    map
}

fn original_read_clips(json: &Value, source: &str) -> HashMap<String, AnimationClip> {
    let mut map = HashMap::new();
    let Some(animations) = json.get("animations").and_then(Value::as_object) else {
        return map;
    };
    for (name, data) in animations {
        if !data.is_object() {
            continue;
        }
        match build_clip(name, data) {
            Ok(clip) => {
                map.insert(name.clone(), clip);
            }
            Err(error) => {
                log::warn!("[Punchy] Could not load animation '{name}' from '{source}': {error}");
            }
        }
    }
    map
}

/// Java's `buildClip`. Errors where the Java code throws (bad vector
/// shapes, unparseable expressions, non-numeric lengths).
pub fn build_clip(name: &str, anim_data: &Value) -> Result<AnimationClip, String> {
    let length = match anim_data.get("animation_length") {
        None => 0.0,
        Some(value) => as_f32(value).ok_or("animation_length is not a number")?,
    };
    let (loop_, hold_on_last_frame) = parse_loop(anim_data);
    let mut clip = AnimationClip::new(name, length, loop_);
    clip.set_hold_on_last_frame(hold_on_last_frame);
    clip.set_length_defined(anim_data.get("animation_length").is_some());
    clip.set_loop_defined(anim_data.get("loop").is_some());
    if let Some(bones) = anim_data.get("bones") {
        let bones = bones.as_object().ok_or("bones is not an object")?;
        for (bone_name, bone_data) in bones {
            let bone_data = bone_data.as_object().ok_or("bone entry is not an object")?;
            clip.add_track(parse_bone_track(bone_name, bone_data)?);
        }
    }
    parse_effects(&mut clip, anim_data);
    parse_timeline_effects(&mut clip, anim_data);
    // Stage 7: the clip's extras (Java's `p32$extras`, read by
    // `ClipExtras.read` at build time in `PunchyAnimationLoader:749`).
    clip.set_extras(clip_extras::read(anim_data).map(Rc::new));
    Ok(clip)
}

/// Java's `parseLoopInfo`, shared with the third-person loader:
/// `(loop, hold_on_last_frame)`.
pub(crate) fn parse_loop(anim_data: &Value) -> (bool, bool) {
    let mut loop_ = false;
    let mut hold_on_last_frame = false;
    if let Some(value) = anim_data.get("loop") {
        if let Some(flag) = value.as_bool() {
            loop_ = flag;
        } else if let Some(text) = value.as_str() {
            match text.to_lowercase().trim() {
                "hold_on_last_frame" => hold_on_last_frame = true,
                "loop" | "true" => loop_ = true,
                _ => {}
            }
        }
    }
    (loop_, hold_on_last_frame)
}

fn parse_bone_track(
    bone_name: &str,
    data: &serde_json::Map<String, Value>,
) -> Result<BoneTrack, String> {
    let mut track = BoneTrack::new(bone_name);
    let mut builders: BTreeMap<TimeKey, KeyframeBuilder> = BTreeMap::new();
    read_channel(data.get("rotation"), &mut builders, &mut read_rotation)?;
    read_channel(data.get("position"), &mut builders, &mut |builder, el| {
        let parsed = parse_vector(el, 0.0)?;
        let position = if should_flip_grip_z(bone_name) {
            parsed.mapped(-1, -3, 2)
        } else {
            parsed.mapped(1, -3, -2)
        };
        let position_v2 = parsed.mapped(1, -2, 3);
        builder.position = position.value;
        builder.position_expression = position.expression;
        builder.position_v2 = position_v2.value;
        builder.position_expression_v2 = position_v2.expression;
        Ok(())
    })?;
    read_channel(data.get("scale"), &mut builders, &mut |builder, el| {
        let parsed = parse_vector(el, 1.0)?;
        let scale = if should_swap_scale_axes(bone_name) {
            parsed.mapped(1, 3, 2)
        } else {
            parsed
        };
        builder.scale = scale.value;
        builder.scale_expression = scale.expression;
        Ok(())
    })?;
    for (time, builder) in builders {
        track.add_keyframe(Keyframe {
            time_stamp: time.0,
            position: builder.position,
            rotation_euler: builder.rotation_euler,
            rotation: builder.rotation,
            scale: builder.scale,
            interpolation: Some(
                builder
                    .interpolation
                    .unwrap_or_else(|| "linear".to_string()),
            ),
            position_v2: builder.position_v2,
            rotation_pre_euler_v2: builder.rotation_pre_euler_v2,
            rotation_post_euler_v2: builder.rotation_post_euler_v2,
            position_expression: builder.position_expression,
            rotation_expression: builder.rotation_expression,
            scale_expression: builder.scale_expression,
            position_expression_v2: builder.position_expression_v2,
            rotation_pre_expression_v2: builder.rotation_pre_expression_v2,
            rotation_post_expression_v2: builder.rotation_post_expression_v2,
        });
    }
    Ok(track)
}

fn read_channel(
    channel: Option<&Value>,
    builders: &mut BTreeMap<TimeKey, KeyframeBuilder>,
    read: &mut (dyn FnMut(&mut KeyframeBuilder, &Value) -> Result<(), String> + '_),
) -> Result<(), String> {
    let Some(channel) = channel.filter(|value| !value.is_null()) else {
        return Ok(());
    };
    if channel.is_array() {
        read(builders.entry(TimeKey(0.0)).or_default(), channel)?;
    } else if let Some(entries) = channel.as_object() {
        for (key, element) in entries {
            let time: f32 = key
                .parse()
                .map_err(|_| format!("bad keyframe time '{key}'"))?;
            let builder = builders.entry(TimeKey(time)).or_default();
            read(builder, element)?;
            if let Some(interpolation) = read_interpolation(element) {
                builder.interpolation = Some(interpolation);
            }
        }
    }
    Ok(())
}

fn read_rotation(builder: &mut KeyframeBuilder, el: &Value) -> Result<(), String> {
    let parsed = parse_vector(el, 0.0)?;
    let mapped = parsed.mapped(1, -3, 2);
    builder.rotation_euler = mapped.value;
    builder.rotation_expression = mapped.expression;
    let euler = builder
        .rotation_euler
        .expect("parse_vector always yields a value");
    builder.rotation = Some(Quat::rotation_zyx(
        euler.z.to_radians(),
        euler.y.to_radians(),
        euler.x.to_radians(),
    ));
    // The v2 pre/post pair: each defaults to the other, and to the raw
    // (unmapped) vector when neither is present — as in the Java loader.
    let object = el.as_object();
    let pre = object.and_then(|o| o.get("pre")).filter(|v| !v.is_null());
    let post = object.and_then(|o| o.get("post")).filter(|v| !v.is_null());
    let pre = pre.or(post);
    let post = post.or(pre);
    let pre_parsed = match pre {
        Some(element) => parse_vector(element, 0.0)?,
        None => parsed.clone(),
    };
    let post_parsed = match post {
        Some(element) => parse_vector(element, 0.0)?,
        None => parsed,
    };
    builder.rotation_pre_euler_v2 = pre_parsed.value;
    builder.rotation_pre_expression_v2 = pre_parsed.expression;
    builder.rotation_post_euler_v2 = post_parsed.value;
    builder.rotation_post_expression_v2 = post_parsed.expression;
    Ok(())
}

/// A parsed vector channel value: its constant part and, when any component
/// was an expression string, the expression vector.
#[derive(Clone)]
pub(crate) struct ParsedVector {
    pub value: Option<Vec3>,
    pub expression: Option<VectorExpression>,
}

impl ParsedVector {
    /// Remaps components: each entry names a source component (1-based) and
    /// its sign, as JOML-free arithmetic in the Java loader (`mapped(1, -3, 2)`
    /// takes x from component 1, y from negated component 3, z from 2).
    pub fn mapped(&self, x: i32, y: i32, z: i32) -> ParsedVector {
        let axes = [x, y, z];
        let base = self.value.unwrap_or_default();
        let mut value = Vec3::ZERO;
        let mut expressions: [Option<AnimationExpression>; 3] = [None, None, None];
        for (i, axis) in axes.iter().enumerate() {
            let source = (axis.unsigned_abs() as usize) - 1;
            value.set(i, base.get(source) * axis.signum() as f32);
            if let Some(expr) = &self.expression {
                let component = [expr.x.as_ref(), expr.y.as_ref(), expr.z.as_ref()][source];
                expressions[i] = if *axis < 0 {
                    AnimationExpression::negated(component)
                } else {
                    component.cloned()
                };
            }
        }
        ParsedVector {
            value: Some(value),
            expression: if self.expression.is_some() {
                Some(VectorExpression::new(
                    expressions[0].take(),
                    expressions[1].take(),
                    expressions[2].take(),
                ))
            } else {
                None
            },
        }
    }
}

/// Java's `parseVector`: an `[x, y, z]` array whose components are numbers
/// or expression strings; anything else yields the fallback vector.
pub(crate) fn parse_vector(el: &Value, fallback: f32) -> Result<ParsedVector, String> {
    let Some(unwrapped) = unwrap_keyframe_element(el) else {
        return Ok(ParsedVector {
            value: Some(Vec3::splat(fallback)),
            expression: None,
        });
    };
    let Some(components) = unwrapped.as_array() else {
        return Ok(ParsedVector {
            value: Some(Vec3::splat(fallback)),
            expression: None,
        });
    };
    if components.len() != 3 {
        return Err("Expected three vector components".to_string());
    }
    let mut value = Vec3::ZERO;
    let mut expressions: [Option<AnimationExpression>; 3] = [None, None, None];
    for (i, component) in components.iter().enumerate() {
        match component {
            Value::Number(number) => {
                value.set(i, number.as_f64().unwrap_or(0.0) as f32);
            }
            Value::String(text) => {
                if let Ok(number) = text.trim().parse::<f32>() {
                    value.set(i, number);
                } else {
                    let expression = AnimationExpression::compile(text)
                        .ok_or_else(|| format!("Invalid animation expression: {text}"))?;
                    value.set(i, expression.evaluate(0.0) as f32);
                    expressions[i] = Some(expression);
                }
            }
            _ => return Err("vector component is not a number or string".to_string()),
        }
    }
    let vector_expression = VectorExpression::new(
        expressions[0].take(),
        expressions[1].take(),
        expressions[2].take(),
    );
    Ok(ParsedVector {
        value: Some(value),
        expression: if vector_expression.is_present() {
            Some(vector_expression)
        } else {
            None
        },
    })
}

/// Java's `unwrapKeyframeElement`: a keyframe object unwraps to its `post`,
/// else `vector`, else `pre` element.
pub(crate) fn unwrap_keyframe_element(el: &Value) -> Option<&Value> {
    if el.is_null() {
        return None;
    }
    let Some(object) = el.as_object() else {
        return Some(el);
    };
    if let Some(post) = object.get("post") {
        return Some(post);
    }
    if let Some(vector) = object.get("vector") {
        return Some(vector);
    }
    if let Some(pre) = object.get("pre") {
        return Some(pre);
    }
    Some(el)
}

/// Java's `readInterpolation`, with the KeyEasing curve suffix: when the
/// `easing` element names a known curve, the stored form is
/// `<lerp_mode or "linear">|<CurveName>`.
fn read_interpolation(el: &Value) -> Option<String> {
    let object = el.as_object()?;
    let base = object
        .get("lerp_mode")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_lowercase())
        .or_else(|| {
            object
                .get("easing")
                .and_then(Value::as_str)
                .map(|text| text.trim().to_lowercase())
        })?;
    let curve = object
        .get("easing")
        .and_then(Value::as_str)
        .map_or(-1, key_easing::named);
    if curve < 0 {
        Some(base)
    } else {
        let mode = if object.get("lerp_mode").is_some() {
            base
        } else {
            "linear".to_string()
        };
        Some(key_easing::with_curve(&mode, curve as usize))
    }
}

pub(crate) fn should_swap_scale_axes(bone_name: &str) -> bool {
    bone_name.to_lowercase().contains("item")
}

pub(crate) fn should_flip_grip_z(bone_name: &str) -> bool {
    bone_name.to_lowercase().contains("itemgrip")
}

/// Collects the clip-level `effects` / `effect` / `events` / `event` and
/// `sound_effects` entries (Java's `parseEffects`, shared with the
/// third-person loader). The Java code passes `sound_effects` through the
/// Stage 7 API's `ClipSounds.withOptions` first
/// (`PunchyAnimationLoader:786`); the port applies that same pre-pass
/// before collecting.
pub fn parse_effects(clip: &mut AnimationClip, anim_data: &Value) {
    for key in ["effects", "effect", "events", "event"] {
        if let Some(element) = anim_data.get(key) {
            collect_effect_strings(clip, element);
        }
    }
    if let Some(element) = anim_data.get("sound_effects") {
        let rewritten = element
            .as_object()
            .and_then(|object| clip_sounds::with_options(object))
            .map(Value::Object);
        match &rewritten {
            Some(value) => collect_sound_effects(clip, value),
            None => collect_sound_effects(clip, element),
        }
    }
}

/// Collects the `timeline` object's effects (Java's `parseTimelineEffects`).
pub fn parse_timeline_effects(clip: &mut AnimationClip, anim_data: &Value) {
    let Some(timeline) = anim_data.get("timeline").and_then(Value::as_object) else {
        return;
    };
    for (key, element) in timeline {
        let time = parse_time(key);
        collect_timeline_effects(clip, time, element);
    }
}

fn collect_effect_strings(clip: &mut AnimationClip, element: &Value) {
    match element {
        Value::String(text) => {
            for part in text.split(';') {
                let part = part.trim();
                if !part.is_empty() {
                    clip.add_effect(&part.to_lowercase());
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_effect_strings(clip, item);
            }
        }
        Value::Object(entries) => {
            for value in entries.values() {
                collect_effect_strings(clip, value);
            }
        }
        _ => {}
    }
}

fn collect_timeline_effects(clip: &mut AnimationClip, time: f32, element: &Value) {
    match element {
        Value::String(text) => {
            for part in text.split(';') {
                let part = part.trim();
                if !part.is_empty() {
                    clip.add_timeline_effect(time, &part.to_lowercase());
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_timeline_effects(clip, time, item);
            }
        }
        Value::Object(entries) => {
            for value in entries.values() {
                collect_timeline_effects(clip, time, value);
            }
        }
        _ => {}
    }
}

fn collect_sound_effects(clip: &mut AnimationClip, element: &Value) {
    let Some(entries) = element.as_object() else {
        return;
    };
    for (key, value) in entries {
        let time = parse_time(key);
        if let Some(object) = value.as_object() {
            if let Some(effect) = object.get("effect").and_then(Value::as_str) {
                if !effect.trim().is_empty() {
                    clip.add_sound_effect(time, effect.trim());
                }
            }
        } else if let Some(effect) = value.as_str() {
            if !effect.trim().is_empty() {
                clip.add_sound_effect(time, effect.trim());
            }
        }
    }
}

fn parse_time(key: &str) -> f32 {
    if key.is_empty() {
        return 0.0;
    }
    key.parse().unwrap_or(0.0)
}

/// Java's `optionIdFromPackId`: the variant key a pack's clips merge under.
pub fn option_id_from_pack_id(pack_id: Option<&str>) -> String {
    let Some(pack_id) = pack_id.filter(|id| !id.trim().is_empty()) else {
        return DEFAULT_PACK_OPTION_ID.to_string();
    };
    let id = pack_id.trim().to_lowercase();
    if is_punchy_builtin_pack_id(&id) {
        BUILTIN_PACK_OPTION_ID.to_string()
    } else if id == "vanilla" || id == "mod_resources" {
        DEFAULT_PACK_OPTION_ID.to_string()
    } else if id.starts_with("pack:") {
        id
    } else {
        format!("pack:{id}")
    }
}

fn is_punchy_builtin_pack_id(pack_id: &str) -> bool {
    if pack_id.trim().is_empty() {
        return false;
    }
    let id = pack_id.trim().to_lowercase();
    id == "punchy"
        || id.starts_with("punchy:")
        || id.ends_with(":punchy")
        || id.ends_with("/punchy")
        || id.ends_with("\\punchy")
        || id == "builtin/punchy"
        || id == "builtin\\punchy"
}

fn as_f32(value: &Value) -> Option<f32> {
    match value {
        Value::Number(number) => number.as_f64().map(|v| v as f32),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

#[derive(Default)]
struct KeyframeBuilder {
    position: Option<Vec3>,
    position_v2: Option<Vec3>,
    rotation_euler: Option<Vec3>,
    rotation: Option<Quat>,
    scale: Option<Vec3>,
    interpolation: Option<String>,
    rotation_pre_euler_v2: Option<Vec3>,
    rotation_post_euler_v2: Option<Vec3>,
    position_expression: Option<VectorExpression>,
    rotation_expression: Option<VectorExpression>,
    scale_expression: Option<VectorExpression>,
    position_expression_v2: Option<VectorExpression>,
    rotation_pre_expression_v2: Option<VectorExpression>,
    rotation_post_expression_v2: Option<VectorExpression>,
}
