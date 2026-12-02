// Custom Punchy! First-Person Bedrock Animation Loader, Tuning Parser, Zip Unpacker & Dual-Hand Analyzer
// Self-contained module mounted at `crate::game::holdmyitems_punchy_loader`.
//
// How Punchy divides animations across both hands:
// 1. Bone ownership by name:
//    - Right hand: `right_arm`, `item_right`, `itemgrip_right`, `base_right`, `top_right`
//    - Left hand:  `left_arm`,  `item_left`,  `itemgrip_left`,  `base_left`,  `top_left`
//    - Shared rig: `camera_animation`, `camera`, `body`
// 2. Clip hand layout & timeline effects:
//    - `dual_handed` / `dual_handed_if_has_off_item`: both arms belong to the clip together.
//    - `stop_if_offhand_item`: freezes/stops opposite-hand tracks whenever offhand holds an item
//      so swinging main hand doesn't overwrite a held offhand shield/torch.
//    - `start_here_if_off_hand_item` / `start_if_offhand_item`: activates opposite-hand tracks
//      only after that timestamp when an offhand item is equipped.
//    - Single-sided clips (`RightOnly` / `LeftOnly`): synthesized onto the opposite hand via
//      bone renaming (`right_* <-> left_*`, `*_right <-> *_left`) + X/YZ mirroring.
// 3. Compat/tuning & custom overrides:
//    - Parses `tuning_template.json`, `compat/*.json`, `definitions/*.json` (including from `.zip` packs)
//      to map items & item groups to `attack`, `mining_v2`, `useItem`, `inspect`, `hand_in`, `hand_out`,
//      and `fishingrod` / `spear_charge` clips.
//    - Loads extra `*.animation.json` files (merging/overriding clips by priority) and optional
//      `custom_bindings.json` mapping logical actions or item IDs to custom clip names.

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

/// Parses a `custom_bindings.json` object (schema-safe JSON parser without external serde dependency).
pub fn parse_custom_bindings_json(src: &str) -> Result<CustomBindings, String> {
    let v = mini_json::parse(src)?;
    let obj = v
        .as_obj()
        .ok_or_else(|| "custom_bindings.json root must be object".to_owned())?;
    let mut out = CustomBindings::default();
    if let Some(actions) = obj.get("actions").and_then(|x| x.as_obj()) {
        for (k, val) in actions {
            if let Some(clip) = val.as_str() {
                out.actions
                    .insert(k.trim().to_ascii_lowercase(), clip.trim().to_owned());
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
                out.items
                    .insert(item_id.trim().to_ascii_lowercase(), per_action);
            }
        }
    }
    if let Some(speeds) = obj.get("speeds").and_then(|x| x.as_obj()) {
        for (clip, val) in speeds {
            if let Some(f) = val.as_f32() {
                out.speeds
                    .insert(clip.trim().to_owned(), f.clamp(0.1, 10.0));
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
    pub fn merge(&mut self, other: CustomBindings) {
        self.actions.extend(other.actions);
        for (item_id, map) in other.items {
            self.items.entry(item_id).or_default().extend(map);
        }
        self.speeds.extend(other.speeds);
        self.disabled.extend(other.disabled);
    }

    pub fn resolve(&self, action: &str, item_id: &str) -> Option<&str> {
        let act = action.trim().to_ascii_lowercase();
        let item_lc = item_id.trim().to_ascii_lowercase();
        let short_lc = item_lc.strip_prefix("minecraft:").unwrap_or(&item_lc);
        for candidate in [&item_lc, short_lc] {
            if let Some(per_item) = self.items.get(candidate) {
                if let Some(c) = per_item.get(&act) {
                    if !self.disabled.contains(c) {
                        return Some(c.as_str());
                    }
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
    let root_obj = root
        .as_obj()
        .ok_or_else(|| "animation JSON root must be object".to_owned())?;
    let anims = root_obj
        .get("animations")
        .and_then(|a| a.as_obj())
        .ok_or_else(|| "missing top-level `animations` object".to_owned())?;

    let mut result = Vec::with_capacity(anims.len());
    let mut by_name: HashMap<String, ClipMetadata> = HashMap::with_capacity(anims.len());
    for (name, clip_val) in anims {
        let Some(clip_obj) = clip_val.as_obj() else {
            continue;
        };
        let meta = build_clip_metadata(name, source_pack, clip_obj);
        by_name.insert(name.clone(), meta.clone());
        result.push(meta);
    }
    if let Some(aliases) = root_obj.get("aliases").and_then(|a| a.as_obj()) {
        for (alias, target_val) in aliases {
            if by_name.contains_key(alias) {
                continue;
            }
            if let Some(target_name) = target_val.as_str()
                && let Some(mut meta) = by_name.get(target_name).cloned()
            {
                meta.name = alias.clone();
                by_name.insert(alias.clone(), meta.clone());
                result.push(meta);
            }
        }
    }
    Ok(result)
}

fn build_clip_metadata(
    name: &str,
    source_pack: &str,
    clip_obj: &BTreeMap<String, mini_json::Value>,
) -> ClipMetadata {
    let length = clip_obj
        .get("animation_length")
        .and_then(|v| v.as_f32())
        .unwrap_or(0.0);
    let loop_mode = match clip_obj.get("loop") {
        Some(v) if v.as_bool() == Some(true) => "loop".to_owned(),
        Some(v)
            if v.as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("hold_on_last_frame")) =>
        {
            "hold_on_last_frame".to_owned()
        }
        Some(v)
            if v.as_str().is_some_and(|s| {
                s.eq_ignore_ascii_case("loop") || s.eq_ignore_ascii_case("true")
            }) =>
        {
            "loop".to_owned()
        }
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
    for k in ["effects", "effect", "events", "event"] {
        if let Some(ev) = clip_obj.get(k) {
            collect_effects(ev, &mut effects);
        }
    }
    if let Some(tl) = clip_obj.get("timeline").and_then(|t| t.as_obj()) {
        for ev in tl.values() {
            collect_effects(ev, &mut effects);
        }
    }
    let has_dual_handed = effects
        .iter()
        .any(|e| e == "dual_handed" || e == "dual_handed_if_has_off_item");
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
        match (
            !right_bones.is_empty(),
            !left_bones.is_empty(),
            !shared_bones.is_empty(),
        ) {
            (true, true, _) => ClipHandLayout::SplitHands,
            (true, false, _) => ClipHandLayout::RightOnly,
            (false, true, _) => ClipHandLayout::LeftOnly,
            (false, false, true) => ClipHandLayout::CameraOnly,
            (false, false, false) => ClipHandLayout::Empty,
        }
    };

    ClipMetadata {
        name: name.to_owned(),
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
    }
}

fn collect_effects(val: &mini_json::Value, out: &mut BTreeSet<String>) {
    if let Some(s) = val.as_str() {
        for seg in s.split([';', '\n']) {
            let trimmed = seg.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                out.insert(trimmed);
            }
        }
    } else if let Some(arr) = val.as_arr() {
        for item in arr {
            collect_effects(item, out);
        }
    } else if let Some(obj) = val.as_obj() {
        for v in obj.values() {
            collect_effects(v, out);
        }
    }
}

// ============================================================================
// Tuning / Compat Profile Parser (`tuning_template.json`, `compat/*.json`, `definitions/*.json`)
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct TuningRuleSet {
    pub pattern_matching: Option<String>,
    pub disable_mining_animation: bool,
    pub attack_variants: Vec<String>,
    pub attack_crit: Option<String>,
    pub mining_start: Option<String>,
    pub mining_loop: Option<String>,
    pub mining_end: Option<String>,
    pub mining_single: Option<String>,
    pub use_item: Option<String>,
    pub use_start: Option<String>,
    pub use_loop: Option<String>,
    pub use_end: Option<String>,
    pub inspect: Option<String>,
    pub hand_in: Option<String>,
    pub hand_out: Option<String>,
    pub fishing_throw: Option<String>,
    pub fishing_pull: Option<String>,
    pub spear_stages: [Option<String>; 3],
    pub interaction: Option<String>,
}

impl TuningRuleSet {
    fn ingest_custom_animations(&mut self, arr: &[mini_json::Value]) {
        for entry in arr {
            let Some(obj) = entry.as_obj() else { continue };
            let kind = obj
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let s = |k: &str| {
                obj.get(k)
                    .and_then(|v| v.as_str())
                    .map(|x| x.trim().to_owned())
                    .filter(|x| !x.is_empty())
            };
            match kind.as_str() {
                "attack" => {
                    let mut vars = Vec::new();
                    for k in ["var_1", "var_2", "var_3", "var_4", "var_5", "var_6", "name"] {
                        if let Some(c) = s(k)
                            && !vars.contains(&c)
                        {
                            vars.push(c);
                        }
                    }
                    if !vars.is_empty() {
                        self.attack_variants = vars;
                    }
                    if let Some(crit) = s("critical_hit") {
                        self.attack_crit = Some(crit);
                    }
                }
                "mining_v2" => {
                    if let Some(v) = s("start") {
                        self.mining_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.mining_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.mining_end = Some(v);
                    }
                }
                "mining" => {
                    if let Some(v) = s("name") {
                        self.mining_single = Some(v);
                    }
                }
                "useitem" | "use_item" | "use_shield" | "use_bow" | "use_crossbow" => {
                    if let Some(v) = s("name") {
                        self.use_item = Some(v);
                    }
                    if let Some(v) = s("start") {
                        self.use_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.use_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.use_end = Some(v);
                    }
                }
                "use_crossbow_shot" => {
                    if let Some(v) = s("name") {
                        self.use_end = Some(v);
                    }
                }
                "eating" | "drinking" => {
                    if let Some(v) = s("start") {
                        self.use_start = Some(v);
                    }
                    if let Some(v) = s("looping").or_else(|| s("loop")) {
                        self.use_loop = Some(v);
                    }
                    if let Some(v) = s("end") {
                        self.use_end = Some(v);
                    }
                }
                "inspect" => {
                    if let Some(v) = s("name") {
                        self.inspect = Some(v);
                    }
                }
                "hand_in" => {
                    if let Some(v) = s("var_1").or_else(|| s("name")) {
                        self.hand_in = Some(v);
                    }
                }
                "hand_out" => {
                    if let Some(v) = s("var_1").or_else(|| s("name")) {
                        self.hand_out = Some(v);
                    }
                }
                "fishingrod" => {
                    if let Some(v) = s("throw") {
                        self.fishing_throw = Some(v);
                    }
                    if let Some(v) = s("pull") {
                        self.fishing_pull = Some(v);
                    }
                }
                "spear_charge" => {
                    if let Some(v) = s("stage_1") {
                        self.spear_stages[0] = Some(v);
                    }
                    if let Some(v) = s("stage_2") {
                        self.spear_stages[1] = Some(v);
                    }
                    if let Some(v) = s("stage_3") {
                        self.spear_stages[2] = Some(v);
                    }
                }
                "interaction" => {
                    if let Some(v) = s("animation").or_else(|| s("name")) {
                        self.interaction = Some(v);
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_from_obj(obj: &BTreeMap<String, mini_json::Value>) -> Self {
        let mut r = Self::default();
        if let Some(p) = obj.get("pattern_matching").and_then(|v| v.as_str()) {
            let t = p.trim().to_ascii_lowercase();
            if !t.is_empty() {
                r.pattern_matching = Some(t);
            }
        }
        if let Some(b) = obj
            .get("disable_mining_animation")
            .and_then(|v| v.as_bool())
        {
            r.disable_mining_animation = b;
        }
        if let Some(arr) = obj.get("customAnimation").and_then(|v| v.as_arr()) {
            r.ingest_custom_animations(arr);
        }
        r
    }

    fn merge_from(&mut self, other: &Self) {
        if other.pattern_matching.is_some() {
            self.pattern_matching = other.pattern_matching.clone();
        }
        if other.disable_mining_animation {
            self.disable_mining_animation = true;
        }
        if !other.attack_variants.is_empty() {
            self.attack_variants = other.attack_variants.clone();
        }
        if other.attack_crit.is_some() {
            self.attack_crit = other.attack_crit.clone();
        }
        if other.mining_start.is_some() {
            self.mining_start = other.mining_start.clone();
        }
        if other.mining_loop.is_some() {
            self.mining_loop = other.mining_loop.clone();
        }
        if other.mining_end.is_some() {
            self.mining_end = other.mining_end.clone();
        }
        if other.mining_single.is_some() {
            self.mining_single = other.mining_single.clone();
        }
        if other.use_item.is_some() {
            self.use_item = other.use_item.clone();
        }
        if other.use_start.is_some() {
            self.use_start = other.use_start.clone();
        }
        if other.use_loop.is_some() {
            self.use_loop = other.use_loop.clone();
        }
        if other.use_end.is_some() {
            self.use_end = other.use_end.clone();
        }
        if other.inspect.is_some() {
            self.inspect = other.inspect.clone();
        }
        if other.hand_in.is_some() {
            self.hand_in = other.hand_in.clone();
        }
        if other.hand_out.is_some() {
            self.hand_out = other.hand_out.clone();
        }
        if other.fishing_throw.is_some() {
            self.fishing_throw = other.fishing_throw.clone();
        }
        if other.fishing_pull.is_some() {
            self.fishing_pull = other.fishing_pull.clone();
        }
        for i in 0..3 {
            if other.spear_stages[i].is_some() {
                self.spear_stages[i] = other.spear_stages[i].clone();
            }
        }
        if other.interaction.is_some() {
            self.interaction = other.interaction.clone();
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TuningDatabase {
    /// Lowercase item ID (without variant suffix) -> group names
    pub item_groups: HashMap<String, Vec<String>>,
    /// Category / group key (e.g. "SWORD", "AXE", "THROW_GROUP") -> rules
    pub categories: HashMap<String, TuningRuleSet>,
    /// Specific item ID (e.g. "minecraft:trident", "minecraft:cake") -> rules
    pub item_specific: HashMap<String, TuningRuleSet>,
    /// Empty hand rules
    pub empty_hand: TuningRuleSet,
    /// Fallback default animations
    pub defaults: TuningRuleSet,
    pub eating_default: TuningRuleSet,
    pub drinking_default: TuningRuleSet,
}

impl TuningDatabase {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn ingest_json(&mut self, src: &str) -> Result<usize, String> {
        let root = mini_json::parse(src)?;
        let obj = root
            .as_obj()
            .ok_or_else(|| "tuning JSON root must be object".to_owned())?;
        let mut loaded = 0usize;

        if let Some(groups) = obj.get("customGroups").and_then(|v| v.as_arr()) {
            for g in groups {
                let Some(go) = g.as_obj() else { continue };
                let Some(gname) = go.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let gkey = gname.trim().to_ascii_uppercase();
                if let Some(items) = go.get("items").and_then(|v| v.as_arr()) {
                    for it in items {
                        if let Some(id) = it.as_str() {
                            let id_lc = id.trim().to_ascii_lowercase();
                            let list = self.item_groups.entry(id_lc).or_default();
                            if !list.contains(&gkey) {
                                list.push(gkey.clone());
                            }
                            loaded += 1;
                        }
                    }
                }
            }
        }

        if let Some(empty) = obj.get("emptyHand").and_then(|v| v.as_obj()) {
            let parsed = TuningRuleSet::parse_from_obj(empty);
            self.empty_hand.merge_from(&parsed);
            loaded += 1;
        }

        if let Some(defs) = obj.get("default_animations").and_then(|v| v.as_arr()) {
            for entry in defs {
                let Some(eo) = entry.as_obj() else { continue };
                let kind = eo
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if kind == "eating" {
                    let mut r = TuningRuleSet::default();
                    r.ingest_custom_animations(std::slice::from_ref(entry));
                    self.eating_default.merge_from(&r);
                } else if kind == "drinking" {
                    let mut r = TuningRuleSet::default();
                    r.ingest_custom_animations(std::slice::from_ref(entry));
                    self.drinking_default.merge_from(&r);
                } else {
                    self.defaults
                        .ingest_custom_animations(std::slice::from_ref(entry));
                }
                loaded += 1;
            }
        }

        if let Some(items) = obj.get("item").and_then(|v| v.as_obj()) {
            for (cat, val) in items {
                if let Some(co) = val.as_obj() {
                    let parsed = TuningRuleSet::parse_from_obj(co);
                    self.categories
                        .entry(cat.trim().to_ascii_uppercase())
                        .or_default()
                        .merge_from(&parsed);
                    loaded += 1;
                }
            }
        }

        if let Some(spec) = obj.get("itemSpecific").and_then(|v| v.as_obj()) {
            for (raw_id, val) in spec {
                // Skip variant keys like "minecraft:barrel|birthday" unless base key doesn't exist
                let base_id = raw_id
                    .split('|')
                    .next()
                    .unwrap_or(raw_id)
                    .trim()
                    .to_ascii_lowercase();
                if raw_id.contains('|') && self.item_specific.contains_key(&base_id) {
                    continue;
                }
                if let Some(so) = val.as_obj() {
                    let parsed = TuningRuleSet::parse_from_obj(so);
                    self.item_specific
                        .entry(base_id)
                        .or_default()
                        .merge_from(&parsed);
                    loaded += 1;
                }
            }
        }

        Ok(loaded)
    }

    /// Resolves merged tuning rules for an item ID (specific -> customGroup -> category/pattern -> empty/default).
    pub fn resolve_rules(&self, item_id: &str, is_block: bool) -> TuningRuleSet {
        let mut out = self.defaults.clone();
        let low = item_id.trim().to_ascii_lowercase();
        let short = low.strip_prefix("minecraft:").unwrap_or(&low);

        if low.is_empty() || short == "air" {
            out.merge_from(&self.empty_hand);
            return out;
        }

        // Category heuristics matching tuning_template.json keys
        let inferred_cat = if short.ends_with("_sword") {
            Some("SWORD")
        } else if short.ends_with("_axe") {
            Some("AXE")
        } else if short.ends_with("_pickaxe") {
            Some("PICKAXE")
        } else if short.ends_with("_shovel") {
            Some("SHOVEL")
        } else if short.ends_with("_hoe") {
            Some("HOE")
        } else if short.contains("mace") {
            Some("MACE")
        } else if short.contains("spear") {
            Some("SPEAR")
        } else if short == "bow" {
            Some("BOW")
        } else if short == "crossbow" {
            Some("CROSSBOW")
        } else if short == "shield" {
            Some("SHIELD")
        } else if short.contains("fishing_rod") {
            Some("FISHING_ROD")
        } else if short == "flint_and_steel" {
            Some("FLINT")
        } else if is_block {
            Some("FULL_BLOCK")
        } else {
            None
        };

        if let Some(cat) = inferred_cat
            && let Some(r) = self.categories.get(cat)
        {
            out.merge_from(r);
        }

        // Pattern matching categories (e.g. modded swords with "sword" in ID)
        for r in self.categories.values() {
            if let Some(pat) = &r.pattern_matching
                && short.contains(pat)
            {
                out.merge_from(r);
            }
        }

        // Explicit customGroups membership (e.g. THROW_GROUP, HORNS)
        for key in [&low, short] {
            if let Some(groups) = self.item_groups.get(key) {
                for g in groups {
                    if let Some(r) = self.categories.get(g) {
                        out.merge_from(r);
                    }
                }
            }
        }

        // Exact itemSpecific rules
        if let Some(r) = self
            .item_specific
            .get(&low)
            .or_else(|| self.item_specific.get(short))
        {
            out.merge_from(r);
        }

        out
    }
}

/// Catalog storing metadata + merged Bedrock `.animation.json` payloads across bundled + custom packs.
#[derive(Clone, Debug, Default)]
pub struct AnimationCatalog {
    pub clips: BTreeMap<String, ClipMetadata>,
    pub bindings: CustomBindings,
    pub tuning: TuningDatabase,
    pub sources: Vec<String>,
    pub custom_overrides: usize,
}

impl AnimationCatalog {
    pub fn clear(&mut self) {
        self.clips.clear();
        self.bindings = CustomBindings::default();
        self.tuning.clear();
        self.sources.clear();
        self.custom_overrides = 0;
    }

    pub fn ingest_animation_json(
        &mut self,
        source_pack: &str,
        src: &str,
        is_custom: bool,
    ) -> Result<usize, String> {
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

// ============================================================================
// Minimal Zero-Dependency `.zip` + RFC 1951 DEFLATE Reader (Stored + Deflate)
// ============================================================================

pub fn extract_json_files_from_zip(zip_bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    // Locate End of Central Directory (0x06054b50) scanning backwards from EOF.
    if zip_bytes.len() < 22 {
        return Err("zip too small".to_owned());
    }
    let min_off = zip_bytes.len().saturating_sub(65_557);
    let mut eocd = None;
    let mut i = zip_bytes.len() - 22;
    loop {
        if zip_bytes[i..].starts_with(&[0x50, 0x4b, 0x05, 0x06]) {
            let comment_len = u16::from_le_bytes([zip_bytes[i + 20], zip_bytes[i + 21]]) as usize;
            if i + 22 + comment_len == zip_bytes.len() {
                eocd = Some(i);
                break;
            }
        }
        if i <= min_off {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or_else(|| "missing zip EOCD signature".to_owned())?;
    let total_entries = u16::from_le_bytes([zip_bytes[eocd + 10], zip_bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        zip_bytes[eocd + 16],
        zip_bytes[eocd + 17],
        zip_bytes[eocd + 18],
        zip_bytes[eocd + 19],
    ]) as usize;

    let mut out = Vec::new();
    let mut pos = cd_offset;
    for _ in 0..total_entries {
        if pos + 46 > zip_bytes.len() || !zip_bytes[pos..].starts_with(&[0x50, 0x4b, 0x01, 0x02]) {
            break;
        }
        let method = u16::from_le_bytes([zip_bytes[pos + 10], zip_bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes([
            zip_bytes[pos + 20],
            zip_bytes[pos + 21],
            zip_bytes[pos + 22],
            zip_bytes[pos + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([zip_bytes[pos + 28], zip_bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([zip_bytes[pos + 30], zip_bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([zip_bytes[pos + 32], zip_bytes[pos + 33]]) as usize;
        let lfh_off = u32::from_le_bytes([
            zip_bytes[pos + 42],
            zip_bytes[pos + 43],
            zip_bytes[pos + 44],
            zip_bytes[pos + 45],
        ]) as usize;

        if pos + 46 + name_len > zip_bytes.len() {
            break;
        }
        let raw_name = &zip_bytes[pos + 46..pos + 46 + name_len];
        let name = String::from_utf8_lossy(raw_name).replace('\\', "/");
        pos += 46 + name_len + extra_len + comment_len;

        if name.ends_with('/') || !name.to_ascii_lowercase().ends_with(".json") {
            continue;
        }
        if lfh_off + 30 > zip_bytes.len()
            || !zip_bytes[lfh_off..].starts_with(&[0x50, 0x4b, 0x03, 0x04])
        {
            continue;
        }
        let lfh_name_len =
            u16::from_le_bytes([zip_bytes[lfh_off + 26], zip_bytes[lfh_off + 27]]) as usize;
        let lfh_extra_len =
            u16::from_le_bytes([zip_bytes[lfh_off + 28], zip_bytes[lfh_off + 29]]) as usize;
        let data_start = lfh_off + 30 + lfh_name_len + lfh_extra_len;
        if data_start + comp_size > zip_bytes.len() {
            continue;
        }
        let payload = &zip_bytes[data_start..data_start + comp_size];
        let raw_bytes = match method {
            0 => payload.to_vec(),
            8 => inflate_raw(payload)?,
            _ => continue,
        };
        if let Ok(text) = String::from_utf8(raw_bytes) {
            let clean = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_owned();
            out.push((name, clean));
        }
    }
    Ok(out)
}

fn inflate_raw(src: &[u8]) -> Result<Vec<u8>, String> {
    struct BitReader<'a> {
        b: &'a [u8],
        byte: usize,
        bit: u8,
    }
    impl<'a> BitReader<'a> {
        fn read_bits(&mut self, n: u8) -> Result<u32, String> {
            let mut val = 0u32;
            for i in 0..n {
                if self.byte >= self.b.len() {
                    return Err("deflate eof".to_owned());
                }
                let bit = (self.b[self.byte] >> self.bit) & 1;
                val |= u32::from(bit) << i;
                self.bit += 1;
                if self.bit == 8 {
                    self.bit = 0;
                    self.byte += 1;
                }
            }
            Ok(val)
        }
        fn align(&mut self) {
            if self.bit != 0 {
                self.bit = 0;
                self.byte += 1;
            }
        }
        fn read_u16_aligned(&mut self) -> Result<u16, String> {
            self.align();
            if self.byte + 2 > self.b.len() {
                return Err("deflate aligned eof".to_owned());
            }
            let v = u16::from_le_bytes([self.b[self.byte], self.b[self.byte + 1]]);
            self.byte += 2;
            Ok(v)
        }
    }

    struct HuffTree {
        counts: [u16; 16],
        symbols: Vec<u16>,
    }
    impl HuffTree {
        fn build(lengths: &[u8]) -> Result<Self, String> {
            let mut counts = [0u16; 16];
            for &l in lengths {
                if l > 15 {
                    return Err("bad huffman len".to_owned());
                }
                if l > 0 {
                    counts[l as usize] += 1;
                }
            }
            let mut offs = [0u16; 16];
            let mut sum = 0u16;
            for bits in 1..16 {
                offs[bits] = sum;
                sum += counts[bits];
            }
            let mut symbols = vec![0u16; sum as usize];
            for (sym, &l) in lengths.iter().enumerate() {
                if l > 0 {
                    let idx = offs[l as usize] as usize;
                    offs[l as usize] += 1;
                    symbols[idx] = sym as u16;
                }
            }
            Ok(Self { counts, symbols })
        }
        fn decode(&self, r: &mut BitReader<'_>) -> Result<u16, String> {
            let mut code = 0i32;
            let mut first = 0i32;
            let mut index = 0i32;
            for len in 1..16 {
                code |= r.read_bits(1)? as i32;
                let count = self.counts[len] as i32;
                if code - count < first {
                    return self
                        .symbols
                        .get((index + (code - first)) as usize)
                        .copied()
                        .ok_or_else(|| "huffman index oob".to_owned());
                }
                index += count;
                first += count;
                first <<= 1;
                code <<= 1;
            }
            Err("invalid huffman code".to_owned())
        }
    }

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EX: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EX: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut r = BitReader {
        b: src,
        byte: 0,
        bit: 0,
    };
    let mut out = Vec::with_capacity(src.len().saturating_mul(2));
    loop {
        let bfinal = r.read_bits(1)?;
        let btype = r.read_bits(2)?;
        if btype == 0 {
            let len = r.read_u16_aligned()? as usize;
            let nlen = r.read_u16_aligned()?;
            if (len as u16) != !nlen {
                return Err("bad stored block".to_owned());
            }
            if r.byte + len > r.b.len() {
                return Err("stored block eof".to_owned());
            }
            out.extend_from_slice(&r.b[r.byte..r.byte + len]);
            r.byte += len;
        } else if btype == 1 || btype == 2 {
            let (lit_tree, dist_tree) = if btype == 1 {
                let mut lit_lens = [0u8; 288];
                lit_lens[..144].fill(8);
                lit_lens[144..256].fill(9);
                lit_lens[256..280].fill(7);
                lit_lens[280..288].fill(8);
                let dist_lens = [5u8; 32];
                (HuffTree::build(&lit_lens)?, HuffTree::build(&dist_lens)?)
            } else {
                let hlit = r.read_bits(5)? as usize + 257;
                let hdist = r.read_bits(5)? as usize + 1;
                let hclen = r.read_bits(4)? as usize + 4;
                let mut cl_lens = [0u8; 19];
                for j in 0..hclen {
                    cl_lens[CL_ORDER[j]] = r.read_bits(3)? as u8;
                }
                let cl_tree = HuffTree::build(&cl_lens)?;
                let total = hlit + hdist;
                let mut lens = Vec::with_capacity(total);
                while lens.len() < total {
                    let sym = cl_tree.decode(&mut r)?;
                    match sym {
                        0..=15 => lens.push(sym as u8),
                        16 => {
                            let rep = r.read_bits(2)? as usize + 3;
                            let prev = *lens.last().ok_or("bad repeat")?;
                            lens.resize(lens.len() + rep, prev);
                        }
                        17 => {
                            let rep = r.read_bits(3)? as usize + 3;
                            lens.resize(lens.len() + rep, 0);
                        }
                        18 => {
                            let rep = r.read_bits(7)? as usize + 11;
                            lens.resize(lens.len() + rep, 0);
                        }
                        _ => return Err("bad cl sym".to_owned()),
                    }
                }
                if lens.len() != total {
                    return Err("deflate length mismatch".to_owned());
                }
                (
                    HuffTree::build(&lens[..hlit])?,
                    HuffTree::build(&lens[hlit..])?,
                )
            };

            loop {
                let sym = lit_tree.decode(&mut r)?;
                if sym < 256 {
                    out.push(sym as u8);
                } else if sym == 256 {
                    break;
                } else {
                    let l_idx = (sym as usize).saturating_sub(257);
                    if l_idx >= LEN_BASE.len() {
                        return Err("bad len sym".to_owned());
                    }
                    let length = LEN_BASE[l_idx] as usize + r.read_bits(LEN_EX[l_idx])? as usize;
                    let d_sym = dist_tree.decode(&mut r)? as usize;
                    if d_sym >= DIST_BASE.len() {
                        return Err("bad dist sym".to_owned());
                    }
                    let dist = DIST_BASE[d_sym] as usize + r.read_bits(DIST_EX[d_sym])? as usize;
                    if dist == 0 || dist > out.len() {
                        return Err("bad back-ref".to_owned());
                    }
                    for _ in 0..length {
                        let b = out[out.len() - dist];
                        out.push(b);
                    }
                }
            }
        } else {
            return Err("invalid deflate btype".to_owned());
        }
        if bfinal != 0 {
            break;
        }
    }
    Ok(out)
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
        fn parse_val(&mut self, depth: usize) -> Result<Value, String> {
            if depth > 256 {
                return Err("json nesting too deep".to_owned());
            }
            self.skip_ws();
            if self.i >= self.b.len() {
                return Err("unexpected eof".to_owned());
            }
            match self.b[self.i] {
                b'{' => self.parse_obj(depth + 1),
                b'[' => self.parse_arr(depth + 1),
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
            let start = self.i;
            let mut esc = false;
            while self.i < self.b.len() {
                match self.b[self.i] {
                    b'"' => {
                        let slice = &self.b[start..self.i];
                        self.i += 1;
                        if !esc {
                            return std::str::from_utf8(slice)
                                .map(str::to_owned)
                                .map_err(|_| "invalid utf8".to_owned());
                        }
                        return Self::unescape(slice);
                    }
                    b'\\' => {
                        esc = true;
                        self.i += 2;
                    }
                    _ => self.i += 1,
                }
            }
            Err("unterminated string".to_owned())
        }
        fn unescape(slice: &[u8]) -> Result<String, String> {
            let s = std::str::from_utf8(slice).map_err(|_| "invalid utf8".to_owned())?;
            let mut out = String::with_capacity(s.len());
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c != '\\' {
                    out.push(c);
                    continue;
                }
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\x08'),
                    Some('f') => out.push('\x0c'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
                }
            }
            Ok(out)
        }
        fn parse_num(&mut self) -> Result<Value, String> {
            let start = self.i;
            if self.i < self.b.len() && self.b[self.i] == b'-' {
                self.i += 1;
            }
            while self.i < self.b.len() {
                let c = self.b[self.i];
                if c.is_ascii_digit() || c == b'.' || c == b'e' || c == b'E' {
                    self.i += 1;
                } else if (c == b'+' || c == b'-')
                    && self.i > start
                    && (self.b[self.i - 1] == b'e' || self.b[self.i - 1] == b'E')
                {
                    self.i += 1;
                } else {
                    break;
                }
            }
            let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "utf8")?;
            s.parse::<f32>()
                .map(Value::Num)
                .map_err(|_| format!("invalid num: {s}"))
        }
        fn parse_arr(&mut self, depth: usize) -> Result<Value, String> {
            self.i += 1;
            let mut arr = Vec::new();
            self.skip_ws();
            if self.i < self.b.len() && self.b[self.i] == b']' {
                self.i += 1;
                return Ok(Value::Arr(arr));
            }
            loop {
                arr.push(self.parse_val(depth)?);
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b',' {
                    self.i += 1;
                } else if self.i < self.b.len() && self.b[self.i] == b']' {
                    self.i += 1;
                    return Ok(Value::Arr(arr));
                } else {
                    return Err("expected ']'".to_owned());
                }
            }
        }
        fn parse_obj(&mut self, depth: usize) -> Result<Value, String> {
            self.i += 1;
            let mut map = BTreeMap::new();
            self.skip_ws();
            if self.i < self.b.len() && self.b[self.i] == b'}' {
                self.i += 1;
                return Ok(Value::Obj(map));
            }
            loop {
                self.skip_ws();
                if self.i >= self.b.len() || self.b[self.i] != b'"' {
                    return Err("expected key".to_owned());
                }
                let k = self.parse_str()?;
                self.skip_ws();
                if self.i >= self.b.len() || self.b[self.i] != b':' {
                    return Err("expected ':'".to_owned());
                }
                self.i += 1;
                let v = self.parse_val(depth)?;
                map.insert(k, v);
                self.skip_ws();
                if self.i < self.b.len() && self.b[self.i] == b',' {
                    self.i += 1;
                } else if self.i < self.b.len() && self.b[self.i] == b'}' {
                    self.i += 1;
                    return Ok(Value::Obj(map));
                } else {
                    return Err("expected '}'".to_owned());
                }
            }
        }
    }

    pub fn parse(src: &str) -> Result<Value, String> {
        let clean = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        let mut p = Parser {
            b: clean.as_bytes(),
            i: 0,
        };
        p.parse_val(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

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
        cat.ingest_animation_json("test_pack", sample, false)
            .unwrap();
        let sum = cat.summary();
        assert_eq!(sum.total_clips, 2);
        assert_eq!(sum.right_only, 1);
        assert_eq!(sum.dual_handed, 1);
        assert_eq!(opposite_bone_name("right_arm"), "left_arm");
        assert_eq!(opposite_bone_name("itemgrip_left"), "itemgrip_right");
        assert_eq!(mirror_pos_x([2.0, 3.0, -4.0]), [-2.0, 3.0, -4.0]);
        assert_eq!(mirror_rot_deg_x([10.0, 20.0, -30.0]), [10.0, -20.0, 30.0]);
    }

    #[test]
    fn parses_tuning_template_and_utf8_json() {
        let mut db = TuningDatabase::default();
        let data_path = Path::new("mixins/holdmyitems/data/tuning_template.json");
        if data_path.is_file() {
            let txt = std::fs::read_to_string(data_path).unwrap();
            let count = db.ingest_json(&txt).unwrap();
            assert!(count > 10);
            let sword = db.resolve_rules("minecraft:diamond_sword", false);
            assert_eq!(
                sword.attack_variants,
                vec!["attack_1", "attack_2", "attack_3"]
            );
            assert_eq!(sword.mining_loop.as_deref(), Some("new_mining_st_loop"));
            let snowball = db.resolve_rules("minecraft:snowball", false);
            assert_eq!(snowball.use_item.as_deref(), Some("throw_item"));
        }
    }
}
