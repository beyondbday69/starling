// Custom Punchy! First-Person Bedrock Animation Loader & Dual-Hand Analyzer
// Self-contained module mounted at `crate::game::holdmyitems_punchy_loader`.
//
// How Punchy divides animations across both hands:
// 1. Bone ownership by name:
//    - Right hand: `right_arm`, `item_right`, `itemgrip_right`, `base_right`, `top_right`
//    - Left hand:  `left_arm`,  `item_left`,  `itemgrip_left`,  `base_left`,  `top_left`
//    - Shared rig: `camera_animation`, `camera`, `body`
// 2. Clip hand layout & timeline effects:
//    - `dual_handed` effect: both arms belong to the clip together (bow, crossbow, 2H inspect).
//    - `stop_if_offhand_item`: freezes/stops opposite-hand tracks whenever offhand holds an item
//      so swinging main hand doesn't overwrite a held offhand shield/torch.
//    - `start_here_if_off_hand_item` / `start_if_offhand_item`: activates opposite-hand tracks
//      only after that timestamp when an offhand item is equipped.
//    - Single-sided clips (`RightOnly` / `LeftOnly`): synthesized onto the opposite hand via
//      bone renaming (`right_* <-> left_*`, `*_right <-> *_left`) + X/YZ mirroring (`mirror_x`).
// 3. Custom overrides:
//    - Loads extra `*.animation.json` files (merging/overriding clips by priority) and optional
//      `custom_bindings.json` mapping logical actions (`attack`, `mine`, `eat`, `inspect`, ...)
//      or item IDs (`minecraft:diamond_sword`) to custom clip names.

use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArmSide {
    Left,
    Right,
}

impl ArmSide {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoneOwner {
    Right,
    Left,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipHandLayout {
    RightOnly,
    LeftOnly,
    SplitHands,
    DualHanded,
    CameraOnly,
    Empty,
}

/// Clips whose Bedrock JSON omits the `dual_handed` timeline marker even though left & right
/// arms carry distinct two-handed motion (`docs/Punchy Animations Tool & Hand Guide.md`).
pub fn is_asymmetric_two_handed_name(name: &str) -> bool {
    matches!(
        name,
        "attack_2"
            | "sword_inspect_old"
            | "throw_item"
            | "use_bow_shoot_right"
            | "use_bow_shoot_left"
            | "use_trident_throw_riptide"
            | "use_crossbow_shot"
            | "pet_inspect"
            | "hamster_pet"
    )
}

#[derive(Clone, Debug)]
pub struct ClipMetadata {
    pub name: String,
    pub source_pack: String,
    pub length: f32,
    pub loop_mode: String,
    pub layout: ClipHandLayout,
    pub right_bones: Vec<String>,
    pub left_bones: Vec<String>,
    pub shared_bones: Vec<String>,
    pub has_dual_handed: bool,
    pub has_stop_if_offhand: bool,
    pub has_start_if_offhand: bool,
    pub use_keyframes_v2: bool,
    pub anim_speed_hint: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LoaderSummary {
    pub total_clips: usize,
    pub right_only: usize,
    pub left_only: usize,
    pub split_hands: usize,
    pub dual_handed: usize,
    pub camera_only: usize,
    pub empty: usize,
    pub sources: Vec<String>,
    pub custom_override_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CustomBindings {
    /// Global action -> clip name (e.g. "attack" -> "attack_mace")
    pub actions: HashMap<String, String>,
    /// Per-item action overrides: item_id -> (action -> clip name)
    pub items: HashMap<String, HashMap<String, String>>,
    /// Per-clip speed multiplier overrides
    pub speeds: HashMap<String, f32>,
    /// Disabled clip names
    pub disabled: BTreeSet<String>,
}

/// Resolves which arm owns a Bedrock bone name.
pub fn bone_owner(bone_name: &str) -> BoneOwner {
    let is_left = bone_name.starts_with("left_") || bone_name.ends_with("_left");
    let is_right = bone_name.starts_with("right_") || bone_name.ends_with("_right");
    match (is_left, is_right) {
        (true, false) => BoneOwner::Left,
        (false, true) => BoneOwner::Right,
        _ => BoneOwner::Shared,
    }
}

/// Converts a bone name to its opposite-arm equivalent (`right_arm` <-> `left_arm`, `itemgrip_right` <-> `itemgrip_left`).
pub fn opposite_bone_name(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("left_") {
        format!("right_{rest}")
    } else if let Some(rest) = name.strip_prefix("right_") {
        format!("left_{rest}")
    } else if let Some(stem) = name.strip_suffix("_left") {
        format!("{stem}_right")
    } else if let Some(stem) = name.strip_suffix("_right") {
        format!("{stem}_left")
    } else {
        name.to_owned()
    }
}

/// Mirrors a bone translation vector across X when retargeting single-hand clips to the opposite arm.
#[inline]
pub fn mirror_pos_x(v: [f32; 3]) -> [f32; 3] {
    [-v[0], v[1], v[2]]
}

/// Mirrors Euler degrees `(rx, ry, rz)` across X (`ry` and `rz` negate).
#[inline]
pub fn mirror_rot_deg_x(deg: [f32; 3]) -> [f32; 3] {
    [deg[0], -deg[1], -deg[2]]
}

/// Mirrors a quaternion `(x, y, z, w)` across X (`y` and `z` components negate).
#[inline]
pub fn mirror_quat_x(q: [f32; 4]) -> [f32; 4] {
    [q[0], -q[1], -q[2], q[3]]
}

/// Parses a `custom_bindings.json` object (tiny schema-safe JSON parser without external serde dependency).
pub fn parse_custom_bindings_json(src: &str) -> Result<CustomBindings, String> {
    let v = mini_json::parse(src)?;
    let obj = v.as_obj().ok_or_else(|| "custom_bindings.json root must be object".to_owned())?;
    let mut out = CustomBindings::default();
    if let Some(actions) = obj.get("actions").and_then(|x| x.as_obj()) {
        for (k, val) in actions {
            if let Some(clip) = val.as_str() {
                out.actions.insert(k.trim().to_ascii_lowercase(), clip.trim().to_owned());
            }
        }
    }
    if let Some(items) = obj.get("items").and_then(|x| x.as_obj()) {
        for (item_id, val) in items {
            if let Some(item_map) = val.as_obj() {
                let mut per_action = HashMap::new();
                for (act, clip_v) in item_map {
                    if let Some(clip) = clip_v.as_str() {
                        per_action.insert(act.trim().to_ascii_lowercase(), clip.trim().to_owned());
                    }
                }
                out.items.insert(item_id.trim().to_ascii_lowercase(), per_action);
            }
        }
    }
    if let Some(speeds) = obj.get("speeds").and_then(|x| x.as_obj()) {
        for (clip, val) in speeds {
            if let Some(f) = val.as_f32() {
                out.speeds.insert(clip.trim().to_owned(), f.clamp(0.1, 10.0));
            }
        }
    }
    if let Some(disabled) = obj.get("disabled").and_then(|x| x.as_arr()) {
        for item in disabled {
            if let Some(name) = item.as_str() {
                out.disabled.insert(name.trim().to_owned());
            }
        }
    }
    Ok(out)
}

impl CustomBindings {
    pub fn resolve(&self, action: &str, item_id: &str) -> Option<&str> {
        let act = action.trim().to_ascii_lowercase();
        let item_lc = item_id.trim().to_ascii_lowercase();
        if let Some(per_item) = self.items.get(&item_lc) {
            if let Some(c) = per_item.get(&act) {
                if !self.disabled.contains(c) {
                    return Some(c.as_str());
                }
            }
        }
        if let Some(c) = self.actions.get(&act) {
            if !self.disabled.contains(c) {
                return Some(c.as_str());
            }
        }
        None
    }
}

/// Inspects a Bedrock `.animation.json` string and extracts per-clip dual-hand layout metadata.
pub fn inspect_animation_json(source_pack: &str, src: &str) -> Result<Vec<ClipMetadata>, String> {
    let root = mini_json::parse(src)?;
    let anims = root
        .as_obj()
        .and_then(|o| o.get("animations"))
        .and_then(|a| a.as_obj())
        .ok_or_else(|| "missing top-level `animations` object".to_owned())?;

    let mut result = Vec::with_capacity(anims.len());
    for (name, clip_val) in anims {
        let Some(clip_obj) = clip_val.as_obj() else {
            continue;
        };
        let length = clip_obj
            .get("animation_length")
            .and_then(|v| v.as_f32())
            .unwrap_or(0.0);
        let loop_mode = match clip_obj.get("loop") {
            Some(v) if v.as_bool() == Some(true) => "loop".to_owned(),
            Some(v) if v.as_str() == Some("hold_on_last_frame") => "hold_on_last_frame".to_owned(),
            _ => "once".to_owned(),
        };

        let mut right_bones = Vec::new();
        let mut left_bones = Vec::new();
        let mut shared_bones = Vec::new();
        if let Some(bones) = clip_obj.get("bones").and_then(|b| b.as_obj()) {
            for bname in bones.keys() {
                match bone_owner(bname) {
                    BoneOwner::Right => right_bones.push(bname.clone()),
                    BoneOwner::Left => left_bones.push(bname.clone()),
                    BoneOwner::Shared => shared_bones.push(bname.clone()),
                }
            }
        }
        right_bones.sort();
        left_bones.sort();
        shared_bones.sort();

        let mut effects = BTreeSet::new();
        if let Some(tl) = clip_obj.get("timeline").and_then(|t| t.as_obj()) {
            for (_, ev) in tl {
                collect_effects(ev, &mut effects);
            }
        }
        let has_dual_handed = effects.iter().any(|e| e == "dual_handed");
        let has_stop_if_offhand = effects.iter().any(|e| e == "stop_if_offhand_item");
        let has_start_if_offhand = effects
            .iter()
            .any(|e| e == "start_here_if_off_hand_item" || e == "start_if_offhand_item");
        let use_keyframes_v2 = effects.iter().any(|e| e == "use_keyframes_v2");
        let anim_speed_hint = effects.iter().rev().find_map(|e| {
            e.strip_prefix("anim_speed_")
                .and_then(|rest| rest.replace(',', ".").parse::<f32>().ok())
        });

        let layout = if has_dual_handed || is_asymmetric_two_handed_name(name) {
            ClipHandLayout::DualHanded
        } else {
            match (!right_bones.is_empty(), !left_bones.is_empty(), !shared_bones.is_empty()) {
                (true, true, _) => ClipHandLayout::SplitHands,
                (true, false, _) => ClipHandLayout::RightOnly,
                (false, true, _) => ClipHandLayout::LeftOnly,
                (false, false, true) => ClipHandLayout::CameraOnly,
                (false, false, false) => ClipHandLayout::Empty,
            }
        };

        result.push(ClipMetadata {
            name: name.clone(),
            source_pack: source_pack.to_owned(),
            length,
            loop_mode,
            layout,
            right_bones,
            left_bones,
            shared_bones,
            has_dual_handed,
            has_stop_if_offhand,
            has_start_if_offhand,
            use_keyframes_v2,
            anim_speed_hint,
        });
    }
    Ok(result)
}

fn collect_effects(val: &mini_json::Value, out: &mut BTreeSet<String>) {
    if let Some(s) = val.as_str() {
        for seg in s.split([';', '\n']) {
            let trimmed = seg.trim();
            if !trimmed.is_empty() {
                out.insert(trimmed.to_owned());
            }
        }
    } else if let Some(arr) = val.as_arr() {
        for item in arr {
            collect_effects(item, out);
        }
    }
}

/// Catalog storing metadata + merged Bedrock `.animation.json` payloads across bundled + custom packs.
#[derive(Clone, Debug, Default)]
pub struct AnimationCatalog {
    pub clips: BTreeMap<String, ClipMetadata>,
    pub bindings: CustomBindings,
    pub sources: Vec<String>,
    pub custom_overrides: usize,
}

impl AnimationCatalog {
    pub fn clear(&mut self) {
        self.clips.clear();
        self.bindings = CustomBindings::default();
        self.sources.clear();
        self.custom_overrides = 0;
    }

    pub fn ingest_animation_json(&mut self, source_pack: &str, src: &str, is_custom: bool) -> Result<usize, String> {
        let parsed = inspect_animation_json(source_pack, src)?;
        let count = parsed.len();
        if !self.sources.iter().any(|s| s == source_pack) {
            self.sources.push(source_pack.to_owned());
        }
        for meta in parsed {
            if is_custom && self.clips.contains_key(&meta.name) {
                self.custom_overrides += 1;
            }
            self.clips.insert(meta.name.clone(), meta);
        }
        Ok(count)
    }

    pub fn summary(&self) -> LoaderSummary {
        let mut s = LoaderSummary {
            total_clips: self.clips.len(),
            sources: self.sources.clone(),
            custom_override_count: self.custom_overrides,
            ..Default::default()
        };
        for c in self.clips.values() {
            match c.layout {
                ClipHandLayout::RightOnly => s.right_only += 1,
                ClipHandLayout::LeftOnly => s.left_only += 1,
                ClipHandLayout::SplitHands => s.split_hands += 1,
                ClipHandLayout::DualHanded => s.dual_handed += 1,
                ClipHandLayout::CameraOnly => s.camera_only += 1,
                ClipHandLayout::Empty => s.empty += 1,
            }
        }
        s
    }

    pub fn describe_clip(&self, name: &str) -> Option<String> {
        let c = self.clips.get(name)?;
        let layout = match c.layout {
            ClipHandLayout::RightOnly => "RightOnly (mirrored on Left)",
            ClipHandLayout::LeftOnly => "LeftOnly (mirrored on Right)",
            ClipHandLayout::SplitHands => "SplitHands (R+L conditional)",
            ClipHandLayout::DualHanded => "DualHanded (Both arms locked)",
            ClipHandLayout::CameraOnly => "CameraOnly",
            ClipHandLayout::Empty => "Empty",
        };
        Some(format!(
            "{} [{}] {:.2}s ({}) | R:{:?} L:{:?} Shared:{:?} | dual={} stopOff={} startOff={} src={}",
            c.name,
            layout,
            c.length,
            c.loop_mode,
            c.right_bones,
            c.left_bones,
            c.shared_bones,
            c.has_dual_handed,
            c.has_stop_if_offhand,
            c.has_start_if_offhand,
            c.source_pack,
        ))
    }
}

/// Minimal self-contained JSON parser so `punchy_loader` compiles without external crates.
mod mini_json {
    use std::collections::BTreeMap;

    #[derive(Clone, Debug)]
    pub enum Value {
        Null,
        Bool(bool),
        Num(f32),
        Str(String),
        Arr(Vec<Value>),
        Obj(BTreeMap<String, Value>),
    }

    impl Value {
        pub fn as_bool(&self) -> Option<bool> {
            match self {
                Self::Bool(b) => Some(*b),
                _ => None,
            }
        }
        pub fn as_f32(&self) -> Option<f32> {
            match self {
                Self::Num(f) => Some(*f),
                _ => None,
            }
        }
        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::Str(s) => Some(s.as_str()),
                _ => None,
            }
        }
        pub fn as_arr(&self) -> Option<&[Value]> {
            match self {
                Self::Arr(a) => Some(a.as_slice()),
                _ => None,
            }
        }
        pub fn as_obj(&self) -> Option<&BTreeMap<String, Value>> {
            match self {
                Self::Obj(o) => Some(o),
                _ => None,
            }
        }
    }

    struct Parser<'a> {
        b: &'a [u8],
        i: usize,
    }

    impl<'a> Parser<'a> {
        fn skip_ws(&mut self) {
            while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
        }
        fn parse_val(&mut self) -> Result<Value, String> {
            self.skip_ws();
            if self.i >= self.b.len() {
                return Err("unexpected eof".to_owned());
            }
            match self.b[self.i] {
                b'{' => self.parse_obj(),
                b'[' => self.parse_arr(),
                b'"' => self.parse_str().map(Value::Str),
                b't' if self.b[self.i..].starts_with(b"true") => {
                    self.i += 4;
                    Ok(Value::Bool(true))
                }
                b'f' if self.b[self.i..].starts_with(b"false") => {
                    self.i += 5;
                    Ok(Value::Bool(false))
                }
                b'n' if self.b[self.i..].starts_with(b"null") => {
                    self.i += 4;
                    Ok(Value::Null)
                }
                _ => self.parse_num(),
            }
        }
        fn parse_str(&mut self) -> Result<String, String> {
            self.i += 1;
            let mut out = String::new();
            while self.i < self.b.len() {
                let c = self.b[self.i];
                self.i += 1;
                if c == b'"' {
                    return Ok(out);
                }
                if c == b'\\' && self.i < self.b.len() {
                    let esc = self.b[self.i];
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => out.push(esc as char),
                    }
                } else {
                    out.push(c as char);
                }
            }
            Err("unterminated string".to_owned())
        }
        fn parse_num(&mut self) -> Result<Value, String> {
            let start = self.i;
            while self.i < self.b.len()
                && (self.b[self.i].is_ascii_digit()
                    || matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E'))
            {
                self.i += 1;
            }
            let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "utf8")?;
            s.parse::<f32>()
                .map(Value::Num)
                .map_err(|_| format!("invalid num: {s}"))
        }
        fn parse_arr(&mut self) -> Result<Value, String> {
            self.i += 1;
            let mut arr = Vec::new();
            loop {
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b']' {
                    self.i += 1;
                    return Ok(Value::Arr(arr));
                }
                arr.push(self.parse_val()?);
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b',' {
                    self.i += 1;
                } else {
                    break;
                }
            }
            self.skip_ws();
            if self.i < self.b.len() && self.b[self.i] == b']' {
                self.i += 1;
                Ok(Value::Arr(arr))
            } else {
                Err("expected ']'".to_owned())
            }
        }
        fn parse_obj(&mut self) -> Result<Value, String> {
            self.i += 1;
            let mut map = BTreeMap::new();
            loop {
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b'}' {
                    self.i += 1;
                    return Ok(Value::Obj(map));
                }
                if self.i >= self.b.len() || self.b[self.i] != b'"' {
                    return Err("expected key".to_owned());
                }
                let k = self.parse_str()?;
                self.skip_ws();
                if self.i >= self.b.len() || self.b[self.i] != b':' {
                    return Err("expected ':'".to_owned());
                }
                self.i += 1;
                let v = self.parse_val()?;
                map.insert(k, v);
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b',' {
                    self.i += 1;
                } else {
                    break;
                }
            }
            self.skip_ws();
            if self.i < self.b.len() && self.b[self.i] == b'}' {
                self.i += 1;
                Ok(Value::Obj(map))
            } else {
                Err("expected '}'".to_owned())
            }
        }
    }

    pub fn parse(src: &str) -> Result<Value, String> {
        let mut p = Parser { b: src.as_bytes(), i: 0 };
        p.parse_val()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_mirrors_right_only_and_dual_hand_clips() {
        let sample = r#"{
          "format_version": "1.8.0",
          "animations": {
            "use_eat": {
              "animation_length": 0.4,
              "bones": {
                "right_arm": { "rotation": [10, 20, -30] },
                "itemgrip_right": { "position": [1, 2, 3] }
              }
            },
            "use_bow_right": {
              "animation_length": 1.0,
              "loop": "hold_on_last_frame",
              "timeline": { "0.0": ["dual_handed;"] },
              "bones": {
                "right_arm": { "rotation": [0, 0, 0] },
                "left_arm": { "rotation": [0, 0, 0] }
              }
            }
          }
        }"#;
        let mut cat = AnimationCatalog::default();
        cat.ingest_animation_json("test_pack", sample, false).unwrap();
        let sum = cat.summary();
        assert_eq!(sum.total_clips, 2);
        assert_eq!(sum.right_only, 1);
        assert_eq!(sum.dual_handed, 1);
        assert_eq!(opposite_bone_name("right_arm"), "left_arm");
        assert_eq!(opposite_bone_name("itemgrip_left"), "itemgrip_right");
        assert_eq!(mirror_pos_x([2.0, 3.0, -4.0]), [-2.0, 3.0, -4.0]);
        assert_eq!(mirror_rot_deg_x([10.0, 20.0, -30.0]), [10.0, -20.0, 30.0]);
    }
}
