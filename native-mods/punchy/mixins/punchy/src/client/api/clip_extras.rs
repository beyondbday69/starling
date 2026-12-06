//! Port of `punchy.client.api.ClipExtras`: the per-clip extras a
//! clip's raw JSON can declare next to its bones — a `speed`
//! expression, a `blend_in` time with a `blend_in_easing`, and an
//! `oar` object for the boat rowing rig.
//!
//! ## Where the extras live in this port
//!
//! Java stores the parsed extras on the clip object itself (the
//! mixin field `p32$extras`) and `ClipExtras.of(clip)` reads them
//! back reflectively. The port's `AnimationClip` carries the same
//! field (Stage 7): the loaders parse the extras in `build_clip`
//! and store them on the clip, and [`of`] reads them back. The
//! raw-object parameter remains for clips built outside the
//! loaders (tests, synthetic clips): with no stored extras it
//! falls back to parsing the raw object, and with neither it
//! returns `None`, matching Java for a clip whose extras were
//! never read.
//!
//! - [`read`] is Java's `ClipExtras.read(JsonObject)`, over a
//!   `serde_json::Value` (the clip's raw object).
//! - [`of`] is the clip-level entry: stored extras first, then the
//!   raw clip object the caller still has.
//!
//! ## The `Oar` → `OarSetup` mapping (boat consumer)
//!
//! [`Oar`] mirrors Java's `ClipExtras.Oar` field for field. The boat
//! module's consumer shape is `client::boat::oar_grip::OarSetup`;
//! [`Oar::to_setup`] is the exact mapping `OarGrip::setup` expects:
//!
//! | `Oar` (this module) | `OarSetup` (oar_grip) |
//! |---|---|
//! | `pivot: Option<[f32;3]>` | `pivot` (same) |
//! | `grip: Option<[f32;3]>` | `grip` (same) |
//! | `thickness: f32` (NaN = undeclared) | `thickness` (same) |
//! | `rest: Option<[f32;6]>` | `rest`, or `[0.0; 6]` when absent |
//! | `stroke_at: Option<Vec<f32>>` | `stroke_at`, or empty |
//! | `stroke: Option<Vec<[f32;6]>>` | `stroke`, or empty |
//! | `in_hand()` (rest present + non-empty stroke) | `in_hand` |
//!
//! Placements are `[rx, ry, rz (degrees), x, y, z]` with the last
//! three already divided by 16 (Java's `placement`); pivots/grips
//! are pixel offsets divided by 16 (Java's `pixels`).

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::expr;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::boat::oar_grip::OarSetup;

/// Java's `SMOOTH` blend-in easing.
pub const SMOOTH: i32 = 0;
/// Java's `BACK` blend-in easing.
pub const BACK: i32 = 1;
/// Java's `STRONG_BACK` blend-in easing.
pub const STRONG_BACK: i32 = 2;

static ANY_SPEED: AtomicBool = AtomicBool::new(false);

/// Java's `ClipExtras.loading()`: a load pass starts — no clip with
/// a speed program has been read yet.
pub fn loading() {
    ANY_SPEED.store(false, Ordering::Relaxed);
}

/// Java's `ClipExtras.anySpeed()`: some clip read since [`loading`]
/// declared a usable speed program.
pub fn any_speed() -> bool {
    ANY_SPEED.load(Ordering::Relaxed)
}

/// One clip's parsed extras (Java's `ClipExtras`).
#[derive(Clone, Debug)]
pub struct ClipExtras {
    speed: Option<expr::Program>,
    blend_in: f32,
    easing: i32,
    oar: Option<Oar>,
}

impl ClipExtras {
    /// Java's `speed()`: the speed program at time 0, clamped to
    /// [0.05, 10]; 1 when the clip declares none.
    pub fn speed(&self) -> f32 {
        match &self.speed {
            None => 1.0,
            Some(program) => program.eval(0.0).clamp(0.05, 10.0) as f32,
        }
    }

    /// Java's `hasSpeed()`.
    pub fn has_speed(&self) -> bool {
        self.speed.is_some()
    }

    /// The speed program itself, for callers that sample it against
    /// an explicit `expr::EvalContext`.
    pub fn speed_program(&self) -> Option<&expr::Program> {
        self.speed.as_ref()
    }

    /// Java's `blendIn()`: seconds, NaN when undeclared.
    pub fn blend_in(&self) -> f32 {
        self.blend_in
    }

    /// Java's `easing()`: one of [`SMOOTH`] / [`BACK`] /
    /// [`STRONG_BACK`], or -1 when undeclared/unknown.
    pub fn easing(&self) -> i32 {
        self.easing
    }

    /// Java's `oar()`.
    pub fn oar(&self) -> Option<&Oar> {
        self.oar.as_ref()
    }
}

/// Java's `ClipExtras.read`: parse the extras of one clip's raw JSON
/// object. `None` when the object declares none of the four keys, or
/// when every declared value is unusable (Java returns null both
/// ways).
pub fn read(clip: &Value) -> Option<ClipExtras> {
    let obj = clip.as_object()?;
    if !obj.contains_key("speed")
        && !obj.contains_key("blend_in")
        && !obj.contains_key("blend_in_easing")
        && !obj.contains_key("oar")
    {
        return None;
    }
    let speed = obj
        .get("speed")
        .filter(|value| value.is_string() || value.is_number())
        .and_then(|value| match value {
            Value::String(text) => expr::compile(text),
            // Java calls getAsString() on any primitive; a number's
            // string form parses as a constant expression.
            Value::Number(number) => expr::compile(&number.to_string()),
            _ => None,
        });
    let mut blend_in = f32::NAN;
    if let Some(value) = obj.get("blend_in").filter(|value| is_primitive(value)) {
        if let Some(parsed) = as_f32(value) {
            if (0.0..60.0).contains(&parsed) {
                blend_in = parsed;
            }
        }
    }
    let mut easing = -1;
    if let Some(value) = obj
        .get("blend_in_easing")
        .filter(|value| is_primitive(value))
    {
        if let Some(text) = value.as_str() {
            easing = easing_of(text);
        }
    }
    let oar = obj.get("oar").and_then(Oar::read);
    if speed.is_none() && blend_in.is_nan() && easing < 0 && oar.is_none() {
        return None;
    }
    if speed.is_some() {
        ANY_SPEED.store(true, Ordering::Relaxed);
    }
    Some(ClipExtras {
        speed,
        blend_in,
        easing,
        oar,
    })
}

/// Java's `ClipExtras.of(clip)`: the clip's stored extras (the
/// loaders store them at build time). For a clip built outside the
/// loaders, the raw clip object the caller still has is parsed as
/// a fallback. A clip with neither yields `None`, exactly Java's
/// result for a clip with no `p32$extras`.
pub fn of(clip: &AnimationClip, raw_clip: Option<&Value>) -> Option<ClipExtras> {
    if let Some(extras) = clip.extras() {
        return Some(extras.clone());
    }
    raw_clip.and_then(read)
}

/// Java's `easingOf`.
fn easing_of(text: &str) -> i32 {
    match text.trim().to_lowercase().replace('-', "_").as_str() {
        "smooth" => SMOOTH,
        "back" => BACK,
        "strong_back" | "strong_out_back" => STRONG_BACK,
        _ => -1,
    }
}

fn is_primitive(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_))
}

/// Gson's `getAsFloat` over a primitive: numbers directly, strings
/// parsed, booleans an error (Java catches it and keeps NaN).
fn as_f32(value: &Value) -> Option<f32> {
    match value {
        Value::Number(number) => number.as_f64().map(|v| v as f32),
        Value::String(text) => text.trim().parse::<f32>().ok(),
        _ => None,
    }
}

/// Java's `ClipExtras.Oar`: the rowing geometry a clip declares.
#[derive(Clone, Debug, PartialEq)]
pub struct Oar {
    /// Pivot offset (blocks), or `None` when undeclared.
    pub pivot: Option<[f32; 3]>,
    /// Grip offset (blocks), or `None` when undeclared.
    pub grip: Option<[f32; 3]>,
    /// Oar thickness; NaN when undeclared.
    pub thickness: f32,
    /// Rest placement `[rx, ry, rz, x, y, z]`, or `None`.
    pub rest: Option<[f32; 6]>,
    /// Stroke keyframe times in [0, 1], ascending, or `None`.
    pub stroke_at: Option<Vec<f32>>,
    /// Stroke placements, parallel to `stroke_at`, or `None`.
    pub stroke: Option<Vec<[f32; 6]>>,
}

impl Oar {
    /// Java's `Oar.inHand()`: a rest pose and at least one stroke
    /// keyframe are declared.
    pub fn in_hand(&self) -> bool {
        self.rest.is_some()
            && self
                .stroke
                .as_ref()
                .is_some_and(|stroke| !stroke.is_empty())
    }

    /// The `OarSetup` the boat driver consumes (see the module docs
    /// for the field mapping).
    pub fn to_setup(&self) -> OarSetup {
        OarSetup {
            pivot: self.pivot,
            grip: self.grip,
            thickness: self.thickness,
            in_hand: self.in_hand(),
            stroke_at: self.stroke_at.clone().unwrap_or_default(),
            stroke: self.stroke.clone().unwrap_or_default(),
            rest: self.rest.unwrap_or([0.0; 6]),
        }
    }

    /// Java's `Oar.read`: parse the `oar` object. `None` when the
    /// value is not an object or declares nothing usable.
    pub fn read(value: &Value) -> Option<Oar> {
        let obj = value.as_object()?;
        let pivot = pixels(obj.get("pivot"));
        let grip = pixels(obj.get("grip"));
        let mut thickness = f32::NAN;
        if let Some(raw) = obj.get("thickness").filter(|value| is_primitive(value)) {
            if let Some(parsed) = as_f32(raw) {
                if parsed > 0.0 && parsed <= 16.0 {
                    thickness = parsed;
                }
            }
        }
        let rest = placement(obj.get("rest"));
        let mut stroke_at = None;
        let mut stroke = None;
        if let (Some(_), Some(stroke_obj)) = (rest, obj.get("stroke").and_then(Value::as_object)) {
            // Java's TreeMap: keyframes sorted by their time key.
            let mut by_time: Vec<(f32, [f32; 6])> = Vec::new();
            for (key, entry) in stroke_obj {
                let Some(pose) = placement(Some(entry)) else {
                    continue;
                };
                let Ok(time) = key.trim().parse::<f32>() else {
                    continue;
                };
                if (0.0..=1.0).contains(&time) {
                    by_time.push((time, pose));
                }
            }
            by_time.sort_by(|a, b| a.0.total_cmp(&b.0));
            // A repeated time key overwrites, as in a TreeMap.
            by_time.dedup_by(|next, kept| {
                if next.0 == kept.0 {
                    kept.1 = next.1;
                    true
                } else {
                    false
                }
            });
            if !by_time.is_empty() {
                stroke_at = Some(by_time.iter().map(|(time, _)| *time).collect());
                stroke = Some(by_time.iter().map(|(_, pose)| *pose).collect());
            }
        }
        if pivot.is_none() && grip.is_none() && thickness.is_nan() && rest.is_none() {
            return None;
        }
        Some(Oar {
            pivot,
            grip,
            thickness,
            rest,
            stroke_at,
            stroke,
        })
    }
}

/// Java's `placement`: a 6-element array of finite values within
/// ±3600; the last three are divided by 16.
fn placement(value: Option<&Value>) -> Option<[f32; 6]> {
    let array = value?.as_array()?;
    if array.len() != 6 {
        return None;
    }
    let mut out = [0.0_f32; 6];
    for (i, element) in array.iter().enumerate() {
        let raw = as_f32(element)?;
        if !raw.is_finite() || raw.abs() > 3600.0 {
            return None;
        }
        out[i] = if i < 3 { raw } else { raw / 16.0 };
    }
    Some(out)
}

/// Java's `pixels`: a 3-element array, each divided by 16 and
/// within ±16 blocks after the division.
fn pixels(value: Option<&Value>) -> Option<[f32; 3]> {
    let array = value?.as_array()?;
    if array.len() != 3 {
        return None;
    }
    let mut out = [0.0_f32; 3];
    for (i, element) in array.iter().enumerate() {
        let raw = as_f32(element)? / 16.0;
        if !raw.is_finite() || raw.abs() > 16.0 {
            return None;
        }
        out[i] = raw;
    }
    Some(out)
}
