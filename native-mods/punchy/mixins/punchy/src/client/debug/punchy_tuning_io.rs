//! Port of `punchy.client.debug.PunchyTuningIO` (252 lines): tuning
//! import/export for the debug-position state. Java reads/writes
//! files under `<gameDir>/config/punchy/` and a bundled resource;
//! here the JSON build/apply is pure (over `PunchyDebugState`, in the
//! same section/key shape Java's Gson code uses) and the file paths
//! are returned as relative paths the glue resolves against the mod
//! data dir (SEAM: the glue performs the actual reads/writes).
//!
//! Note: the shapes here are the *debug tuning* JSON (global /
//! arm_right / arm_left / item_right / item_left sections of
//! pos/rot/scale/pivot), not the engine tuning file — that is
//! `crate::config::punchy_tuning_config::TuningData`, whose JSON the
//! glue loads separately. Java's `applyJson` reads each section's
//! `scale` once and writes it to all three scale axes; kept.

use serde_json::{Map, Value, json};

use super::punchy_debug::PunchyDebugState;

/// Java's bundled-resource id for the default tuning.
pub const DEFAULT_RESOURCE: &str = "punchy:tuning/default.json";
/// Java's session file, relative to the game dir.
pub const SESSION_RELATIVE_PATH: &str = "config/punchy/punchy_tuning_session.json";
/// Java's default file, relative to the game dir.
pub const DEFAULT_RELATIVE_PATH: &str = "config/punchy/punchy_tuning_default.json";

fn get_float(obj: &Map<String, Value>, key: &str, fallback: f32) -> f32 {
    obj.get(key)
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .unwrap_or(fallback)
}

fn section(pos: [f32; 3], rot: [f32; 3], scale: f32, pivot: Option<[f32; 3]>) -> Value {
    let mut map = Map::new();
    map.insert("pos_x".into(), json!(pos[0]));
    map.insert("pos_y".into(), json!(pos[1]));
    map.insert("pos_z".into(), json!(pos[2]));
    map.insert("rot_x".into(), json!(rot[0]));
    map.insert("rot_y".into(), json!(rot[1]));
    map.insert("rot_z".into(), json!(rot[2]));
    map.insert("scale".into(), json!(scale));
    if let Some(pivot) = pivot {
        map.insert("pivot_x".into(), json!(pivot[0]));
        map.insert("pivot_y".into(), json!(pivot[1]));
        map.insert("pivot_z".into(), json!(pivot[2]));
    }
    Value::Object(map)
}

/// Java's `buildJson` (the `saveSession` payload), pretty-printed as
/// Java's Gson pretty printer emits it.
pub fn build_json(state: &PunchyDebugState) -> String {
    let root = json!({
        "global": section(state.pos(), state.rot(), state.scale, None),
        "arm_right": section(state.arm_r_pos, state.arm_r_rot, state.arm_r_scale[0], None),
        "arm_left": section(state.arm_l_pos, state.arm_l_rot, state.arm_l_scale[0], None),
        "item_right": section(state.item_r_pos, state.item_r_rot, state.item_r_scale[0], Some(state.item_r_pivot)),
        "item_left": section(state.item_l_pos, state.item_l_rot, state.item_l_scale[0], Some(state.item_l_pivot)),
    });
    serde_json::to_string_pretty(&root).unwrap_or_default()
}

/// Java's `saveSession` payload: the same JSON `build_json` returns;
/// the glue writes it to `SESSION_RELATIVE_PATH`.
pub fn session_json(state: &PunchyDebugState) -> String {
    build_json(state)
}

fn apply_section(state: &mut PunchyDebugState, root: &Map<String, Value>, name: &str) {
    let Some(obj) = root.get(name).and_then(Value::as_object) else {
        return;
    };
    let pos = [
        get_float(obj, "pos_x", 0.0),
        get_float(obj, "pos_y", 0.0),
        get_float(obj, "pos_z", 0.0),
    ];
    let rot = [
        get_float(obj, "rot_x", 0.0),
        get_float(obj, "rot_y", 0.0),
        get_float(obj, "rot_z", 0.0),
    ];
    let scale = get_float(obj, "scale", 1.0);
    let pivot = [
        get_float(obj, "pivot_x", 0.0),
        get_float(obj, "pivot_y", 0.0),
        get_float(obj, "pivot_z", 0.0),
    ];
    match name {
        "global" => {
            state.set_pos(pos);
            state.set_rot(rot);
            state.scale = scale;
        }
        "arm_right" => {
            state.arm_r_pos = pos;
            state.arm_r_rot = rot;
            state.arm_r_scale = [scale; 3];
        }
        "arm_left" => {
            state.arm_l_pos = pos;
            state.arm_l_rot = rot;
            state.arm_l_scale = [scale; 3];
        }
        "item_right" => {
            state.item_r_pos = pos;
            state.item_r_rot = rot;
            state.item_r_scale = [scale; 3];
            state.item_r_pivot = pivot;
        }
        "item_left" => {
            state.item_l_pos = pos;
            state.item_l_rot = rot;
            state.item_l_scale = [scale; 3];
            state.item_l_pivot = pivot;
        }
        _ => {}
    }
}

/// Java's `applyJson` (the `loadDefaultToDebug` core): apply the five
/// sections present in `text` to `state`. Returns false when the text
/// is not a JSON object (Java swallows the parse failure silently).
pub fn apply_json(state: &mut PunchyDebugState, text: &str) -> bool {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    for name in ["global", "arm_right", "arm_left", "item_right", "item_left"] {
        apply_section(state, &root, name);
    }
    true
}
