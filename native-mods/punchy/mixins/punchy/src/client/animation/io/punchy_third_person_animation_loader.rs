//! Port of `punchy.client.animation.io.PunchyThirdPersonAnimationLoader`:
//! the simpler third-person variant of the animation parser — no
//! expressions, no per-keyframe interpolation (always `linear`), its own
//! position/rotation/scale remapping, and the shared effects parsing of the
//! first-person loader.

use super::super::data::animation_clip::AnimationClip;
use super::super::data::bone_track::BoneTrack;
use super::super::data::keyframe::Keyframe;
use super::super::data::math::{Quat, TimeKey, Vec3};
use super::punchy_animation_loader::{parse_effects, parse_loop, parse_timeline_effects};
use crate::client::api::clip_extras;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Loads every clip of one third-person animation file's text.
pub fn load_all_from_str(source: &str) -> HashMap<String, AnimationClip> {
    clip_extras::loading();
    let mut map = HashMap::new();
    let Ok(json) = serde_json::from_str::<Value>(source) else {
        return map;
    };
    load_from_json(&json, &mut map);
    map
}

/// Loads every clip of the third-person animation file at `path`.
pub fn load_all_from_path(path: &std::path::Path) -> HashMap<String, AnimationClip> {
    match std::fs::read_to_string(path) {
        Ok(text) => load_all_from_str(&text),
        Err(_) => HashMap::new(),
    }
}

fn load_from_json(json: &Value, result: &mut HashMap<String, AnimationClip>) {
    let Some(animations) = json.get("animations").and_then(Value::as_object) else {
        return;
    };
    for (name, data) in animations {
        if !data.is_object() {
            continue;
        }
        if let Ok(clip) = build_clip(name, data) {
            result.insert(name.clone(), clip);
        }
    }
}

fn build_clip(name: &str, anim_data: &Value) -> Result<AnimationClip, String> {
    let length = match anim_data.get("animation_length") {
        None => 0.0,
        Some(value) => value
            .as_f64()
            .map(|v| v as f32)
            .ok_or("animation_length is not a number")?,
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
    clip.set_extras(clip_extras::read(anim_data).map(Rc::new));
    Ok(clip)
}

fn parse_bone_track(
    bone_name: &str,
    data: &serde_json::Map<String, Value>,
) -> Result<BoneTrack, String> {
    let mut track = BoneTrack::new(bone_name);
    let mut builders: BTreeMap<TimeKey, KeyframeBuilder> = BTreeMap::new();
    if let Some(channel) = data.get("rotation") {
        read_channel(channel, &mut builders, &|builder, el| {
            builder.rotation_euler = Some(parse_rotation(el));
            builder.rotation = Some(parse_euler(el));
            Ok(())
        })?;
    }
    if let Some(channel) = data.get("position") {
        read_channel(channel, &mut builders, &|builder, el| {
            builder.position = Some(parse_position(el, bone_name));
            Ok(())
        })?;
    }
    if let Some(channel) = data.get("scale") {
        read_channel(channel, &mut builders, &|builder, el| {
            builder.scale = Some(parse_scale(el, bone_name));
            Ok(())
        })?;
    }
    for (time, builder) in builders {
        track.add_keyframe(Keyframe::new(
            time.0,
            builder.position,
            builder.rotation_euler,
            builder.rotation,
            builder.scale,
            Some("linear".to_string()),
        ));
    }
    Ok(track)
}

fn read_channel(
    channel: &Value,
    builders: &mut BTreeMap<TimeKey, KeyframeBuilder>,
    read: &dyn Fn(&mut KeyframeBuilder, &Value) -> Result<(), String>,
) -> Result<(), String> {
    if channel.is_array() {
        read(builders.entry(TimeKey(0.0)).or_default(), channel)?;
    } else if let Some(entries) = channel.as_object() {
        for (key, element) in entries {
            let time: f32 = key
                .parse()
                .map_err(|_| format!("bad keyframe time '{key}'"))?;
            read(builders.entry(TimeKey(time)).or_default(), element)?;
        }
    }
    Ok(())
}

fn parse_position(el: &Value, bone_name: &str) -> Vec3 {
    let Some(array) = unwrap(el).and_then(Value::as_array) else {
        return Vec3::ZERO;
    };
    let (x, y, z) = components(array);
    if should_flip_grip_z(bone_name) {
        Vec3::new(-x, -z, y)
    } else {
        Vec3::new(x, -z, -y)
    }
}

fn parse_rotation(el: &Value) -> Vec3 {
    let Some(array) = unwrap(el).and_then(Value::as_array) else {
        return Vec3::ZERO;
    };
    let (x, y, z) = components(array);
    Vec3::new(x, y, z)
}

fn parse_euler(el: &Value) -> Quat {
    let euler = parse_rotation(el);
    Quat::rotation_zyx(
        euler.z.to_radians(),
        euler.y.to_radians(),
        euler.x.to_radians(),
    )
}

fn parse_scale(el: &Value, bone_name: &str) -> Vec3 {
    let Some(array) = unwrap(el).and_then(Value::as_array) else {
        return Vec3::ONE;
    };
    let (x, y, z) = components(array);
    if should_swap_scale_axes(bone_name) {
        Vec3::new(x, z, y)
    } else {
        Vec3::new(x, y, z)
    }
}

fn components(array: &[Value]) -> (f32, f32, f32) {
    let get = |i: usize| array.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    (get(0), get(1), get(2))
}

fn should_swap_scale_axes(bone_name: &str) -> bool {
    bone_name.to_lowercase().contains("item")
}

fn should_flip_grip_z(bone_name: &str) -> bool {
    bone_name.to_lowercase().contains("itemgrip")
}

/// The same keyframe-object unwrap as the first-person loader's.
fn unwrap(el: &Value) -> Option<&Value> {
    super::punchy_animation_loader::unwrap_keyframe_element(el)
}

#[derive(Default)]
struct KeyframeBuilder {
    position: Option<Vec3>,
    rotation_euler: Option<Vec3>,
    rotation: Option<Quat>,
    scale: Option<Vec3>,
}
