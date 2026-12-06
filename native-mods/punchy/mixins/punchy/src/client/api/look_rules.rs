//! Port of `punchy.client.api.LookRules`: the rule-file compiler
//! for the arm-look rule kinds — `arm_texture`, `arm_overlays`
//! and `arm_flames` — building the looks `arm_looks` consults.
//! Overlay entries carry a per-arm fade (`fade_in` / `fade_out`
//! seconds, Java's `LookRules.Fade`) and an optional alpha
//! expression whose value scales the layer's alpha each call.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use serde_json::{Map, Value};

use super::expr;
use super::rule_kinds::{self, Plan};
use super::selector::Selector;
use crate::api::punchy_api::{ArmOverlays, ArmTexture, Flames};
use crate::client::api::arm_rules::Side;
use crate::client::api::kinds;
use crate::client::state::snapshot::PlayerSnapshot;

/// Java's `LookRules.compile`.
pub fn compile(plan: &mut Plan, rule: &Map<String, Value>, source: &str, _namespace: &str) {
    for entry in rule_kinds::entries(rule.get("arm_texture"), source, "arm_texture") {
        arm_texture(plan, &entry, source);
    }
    for entry in rule_kinds::entries(rule.get("arm_overlays"), source, "arm_overlays") {
        arm_overlay(plan, &entry, source);
    }
    for entry in rule_kinds::entries(rule.get("arm_flames"), source, "arm_flames") {
        arm_flames(plan, &entry, source);
    }
}

fn arm_texture(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(side) = Side::of(entry.get("arm"), source, "arm_texture") else {
        return;
    };
    let texture = text(entry.get("texture"));
    let full_bright = flag(entry.get("full_bright"));
    let tint = tint(entry.get("tint"), source, "arm_texture");
    if texture.is_none() && !full_bright && tint.is_none() {
        log::warn!(
            "Punchy: an arm_texture entry in {source} names no texture, tint or full_bright, so it was skipped"
        );
        return;
    }
    let base = match &texture {
        None => ArmTexture::skin(),
        Some(name) => ArmTexture::of(name),
    };
    let built = base.full_bright(full_bright).tint(tint.unwrap_or(-1));
    let gates = Rc::new(gates);
    plan.add(
        "arm_texture",
        &kinds::ARM_TEXTURE,
        None,
        Rc::new(move |player: &PlayerSnapshot, left_arm: bool| {
            if side.allows(left_arm, player) && gates.holds() {
                Some(built.clone())
            } else {
                None
            }
        }),
    );
}

fn arm_overlay(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(side) = Side::of(entry.get("arm"), source, "arm_overlays") else {
        return;
    };
    let Some(texture) = text(entry.get("texture")) else {
        log::warn!("Punchy: an arm_overlays entry in {source} names no texture, so it was skipped");
        return;
    };
    let tint = tint(entry.get("tint"), source, "arm_overlays").unwrap_or(-1);
    let full_bright = flag(entry.get("full_bright"));
    let fade = Rc::new(RefCell::new(Fade::new(
        seconds(entry.get("fade_in")),
        seconds(entry.get("fade_out")),
    )));
    let alpha = alpha(entry.get("alpha"), source).map(Rc::new);
    let gates = Rc::new(gates);
    plan.add(
        "arm_overlays",
        &kinds::ARM_OVERLAYS,
        None,
        Rc::new(
            move |player: &PlayerSnapshot, left_arm: bool, out: &mut ArmOverlays| {
                let on = side.allows(left_arm, player) && gates.holds();
                let mut amount = fade.borrow_mut().step(on, if left_arm { 0 } else { 1 });
                if let Some(program) = &alpha {
                    if amount > 0.0 {
                        let value = program.eval(0.0);
                        amount *= if value >= 1.0 {
                            1.0
                        } else if value > 0.0 {
                            value as f32
                        } else {
                            0.0
                        };
                    }
                }
                if amount > 0.0 {
                    out.add(&texture, scaled_alpha(tint, amount), full_bright);
                }
            },
        ),
    );
}

fn arm_flames(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(side) = Side::of(entry.get("arm"), source, "arm_flames") else {
        return;
    };
    let sprites = Selector::strings(entry.get("sprites"));
    if sprites.len() != 2 {
        log::warn!("Punchy: arm_flames in {source} needs two sprites, so the entry was skipped");
        return;
    }
    let tint = tint(entry.get("tint"), source, "arm_flames");
    let scale = entry
        .get("scale")
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .unwrap_or(1.0);
    let flames = Flames::of(&sprites[0], &sprites[1])
        .tint(tint.unwrap_or(-1))
        .scale(scale);
    let gates = Rc::new(gates);
    plan.add(
        "arm_flames",
        &kinds::ARM_FLAMES,
        None,
        Rc::new(move |player: &PlayerSnapshot, left_arm: bool| {
            if side.allows(left_arm, player) && gates.holds() {
                Some(flames.clone())
            } else {
                None
            }
        }),
    );
}

/// Java's `text`: a primitive's trimmed string, if present.
fn text(element: Option<&Value>) -> Option<String> {
    element
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
}

/// Java's `flag`: a primitive boolean, default false.
fn flag(element: Option<&Value>) -> bool {
    element.and_then(Value::as_bool).unwrap_or(false)
}

/// Java's `seconds`: a positive finite number, else 0.
fn seconds(element: Option<&Value>) -> f32 {
    match element.and_then(Value::as_f64) {
        Some(value) if value.is_finite() && value > 0.0 => value as f32,
        _ => 0.0,
    }
}

/// Java's `tint`: parse a `#RRGGBB` / `#AARRGGBB` colour,
/// warning (and returning none) when it does not parse.
fn tint(element: Option<&Value>, source: &str, kind: &str) -> Option<i32> {
    let raw = element.and_then(Value::as_str)?;
    let parsed = rule_kinds::color(raw);
    if parsed.is_none() {
        log::warn!(
            "Punchy: the tint of {kind} in {source} is not #RRGGBB or #AARRGGBB, so it was left out"
        );
    }
    parsed
}

/// Java's `alpha`: compile an alpha expression, warning when
/// it does not compile.
fn alpha(element: Option<&Value>, source: &str) -> Option<expr::Program> {
    let raw = element.and_then(Value::as_str)?;
    let program = expr::Program::compile(raw);
    if program.is_none() {
        log::warn!(
            "Punchy: the alpha of arm_overlays in {source} is not an expression Punchy can read, so it was left out"
        );
    }
    program
}

/// Java's `LookRules.scaledAlpha`: scale an ARGB colour's alpha
/// channel by `amount` (unchanged at ≥ 1).
pub fn scaled_alpha(argb: i32, amount: f32) -> i32 {
    if amount >= 1.0 {
        return argb;
    }
    let bits = argb as u32;
    let alpha = ((bits >> 24) as f32 * amount).round() as u32;
    ((alpha << 24) | (bits & 0x00FF_FFFF)) as i32
}

/// Java's `LookRules.Fade`: a per-arm fade level moving toward
/// 1 while its condition holds and toward 0 while it does not,
/// at the configured in/out rates (an unset rate snaps).
pub struct Fade {
    fade_in: f32,
    fade_out: f32,
    amount: [f32; 2],
    at: [Option<Instant>; 2],
}

impl Fade {
    pub fn new(fade_in: f32, fade_out: f32) -> Self {
        Self {
            fade_in,
            fade_out,
            amount: [0.0; 2],
            at: [None, None],
        }
    }

    /// Java's `Fade.step`.
    pub fn step(&mut self, on: bool, arm: usize) -> f32 {
        let now = Instant::now();
        let dt = match self.at[arm] {
            None => 0.0,
            Some(at) => now.duration_since(at).as_secs_f32(),
        };
        self.at[arm] = Some(now);
        let mut level = self.amount[arm];
        if on {
            level = if self.fade_in <= 0.0 {
                1.0
            } else {
                (level + dt / self.fade_in).min(1.0)
            };
        } else {
            level = if self.fade_out <= 0.0 {
                0.0
            } else {
                (level - dt / self.fade_out).max(0.0)
            };
        }
        self.amount[arm] = level;
        level
    }
}
