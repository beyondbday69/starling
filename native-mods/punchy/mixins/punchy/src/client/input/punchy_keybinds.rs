//! Port of `punchy.client.input.PunchyKeybinds` (595 lines): the
//! debug-tuning keybind catalogue and its resolution logic — the
//! axis / mode / target state machine that nudges the
//! `PunchyDebugState` offsets while debug position is enabled.
//!
//! Catalogue: Java registers 14 `KeyMapping`s in the category
//! `punchy:tuning` (`punchy:tuning` category id), each with an int
//! default that is a GLFW key code. The host's per-mod keybind model
//! declares keys statically in the `NativeMod` entry (list.rs
//! declares only `inspect` / `open_menu`), so these keys CANNOT
//! register as bindable keys in Horizon (Stage 5 notes: dynamic
//! per-triggerable / per-tool keys can't register). This module ports
//! the catalogue as data plus the full resolution logic
//! (`compute_step`, `apply_delta`, `reset_target`, the offset-status
//! feedback shape) over `PunchyDebugState`; a future host hook that
//! forwards raw keys could drive `handle_press` directly.
//!
//! Feedback stays translation keys with formatted numeric args, as
//! in Java (`punchy.tuning.offset_status` and the toast keys).

use crate::client::debug::punchy_debug::PunchyDebugState;

/// Java's key category id (`Category.register("punchy:tuning")`).
pub const CATEGORY: &str = "punchy:tuning";

/// One catalogue entry: translation-key id, GLFW default code, and
/// the host key name for that code where one exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDef {
    pub id: &'static str,
    pub glfw_code: i32,
    pub host_key: &'static str,
    pub category: &'static str,
}

/// The full catalogue, in Java's `register()` order. GLFW codes:
/// 324-329/320 = keypad digits, 261 = Delete (mode cycle in Java's
/// mapping), 265/264 = Up/Down, 82 = R, 335 = keypad 7 (print in
/// Java's mapping), 295 = F5? — the codes are Java's literals, kept
/// verbatim; `host_key` gives the closest host name or stays empty
/// where the host names keys differently (keypad codes).
pub const CATALOGUE: &[KeyDef] = &[
    KeyDef {
        id: "key.punchy.tuning.axis_x",
        glfw_code: 324,
        host_key: "key.keyboard.keypad.4",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.axis_y",
        glfw_code: 325,
        host_key: "key.keyboard.keypad.5",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.axis_z",
        glfw_code: 326,
        host_key: "key.keyboard.keypad.6",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.toggle_mode",
        glfw_code: 261,
        host_key: "key.keyboard.delete",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.target_arm_right",
        glfw_code: 327,
        host_key: "key.keyboard.keypad.7",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.target_arm_left",
        glfw_code: 328,
        host_key: "key.keyboard.keypad.8",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.target_item_right",
        glfw_code: 329,
        host_key: "key.keyboard.keypad.9",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.target_item_left",
        glfw_code: 320,
        host_key: "key.keyboard.keypad.0",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.increase",
        glfw_code: 265,
        host_key: "key.keyboard.up",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.decrease",
        glfw_code: 264,
        host_key: "key.keyboard.down",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.reset",
        glfw_code: 82,
        host_key: "key.keyboard.r",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.print",
        glfw_code: 335,
        host_key: "key.keyboard.keypad.7",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.save_session",
        glfw_code: 295,
        host_key: "",
        category: CATEGORY,
    },
    KeyDef {
        id: "key.punchy.tuning.toggle_pivot",
        glfw_code: 296,
        host_key: "",
        category: CATEGORY,
    },
];

/// Look up a catalogue entry by its translation-key id.
pub fn find(id: &str) -> Option<KeyDef> {
    CATALOGUE.iter().copied().find(|def| def.id == id)
}

/// Java's `Mode` (the toggle-mode cycle order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Translate,
    Rotate,
    Scale,
    Pivot,
}
impl Mode {
    pub fn next(self) -> Self {
        match self {
            Mode::Translate => Mode::Rotate,
            Mode::Rotate => Mode::Scale,
            Mode::Scale => Mode::Pivot,
            Mode::Pivot => Mode::Translate,
        }
    }
    /// Java's `modeLabel` translation key.
    pub fn label_key(self) -> &'static str {
        match self {
            Mode::Translate => "punchy.tuning.mode.translate",
            Mode::Rotate => "punchy.tuning.mode.rotate",
            Mode::Scale => "punchy.tuning.mode.scale",
            Mode::Pivot => "punchy.tuning.mode.pivot",
        }
    }
}

/// Java's `Axis`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    X,
    Y,
    Z,
}
impl Axis {
    pub fn label_key(self) -> &'static str {
        match self {
            Axis::X => "punchy.tuning.axis.x",
            Axis::Y => "punchy.tuning.axis.y",
            Axis::Z => "punchy.tuning.axis.z",
        }
    }
    fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }
}

/// Java's `Target`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    ArmRight,
    ArmLeft,
    ItemRight,
    ItemLeft,
}
impl Target {
    pub fn label_key(self) -> &'static str {
        match self {
            Target::ArmRight => "punchy.tuning.target.arm_right",
            Target::ArmLeft => "punchy.tuning.target.arm_left",
            Target::ItemRight => "punchy.tuning.target.item_right",
            Target::ItemLeft => "punchy.tuning.target.item_left",
        }
    }
}

/// The resolver state (Java's static `mode` / `axis` / `target`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TuningKeys {
    pub mode: Mode,
    pub axis: Axis,
    pub target: Target,
}

/// A feedback message the resolver produces: Java sends these as
/// chat/system messages; here they are (key, formatted args) pairs.
#[derive(Clone, Debug, PartialEq)]
pub struct TuningFeedback {
    pub key: &'static str,
    pub args: Vec<String>,
}

fn toast(key: &'static str, args: Vec<String>) -> TuningFeedback {
    TuningFeedback { key, args }
}

/// Java's `computeStep`: rotate steps 1.0, everything else 0.05;
/// sprint multiplies by 5, sneak by 0.2.
pub fn compute_step(mode: Mode, sprint_down: bool, shift_down: bool) -> f32 {
    let mut step = if mode == Mode::Rotate { 1.0 } else { 0.05 };
    if sprint_down {
        step *= 5.0;
    }
    if shift_down {
        step *= 0.2;
    }
    step
}

fn clamp_scale(value: f32) -> f32 {
    value.max(0.01)
}

fn pos_mut<'a>(state: &'a mut PunchyDebugState, target: Target) -> &'a mut [f32; 3] {
    match target {
        Target::ArmRight => &mut state.arm_r_pos,
        Target::ArmLeft => &mut state.arm_l_pos,
        Target::ItemRight => &mut state.item_r_pos,
        Target::ItemLeft => &mut state.item_l_pos,
    }
}
fn rot_mut<'a>(state: &'a mut PunchyDebugState, target: Target) -> &'a mut [f32; 3] {
    match target {
        Target::ArmRight => &mut state.arm_r_rot,
        Target::ArmLeft => &mut state.arm_l_rot,
        Target::ItemRight => &mut state.item_r_rot,
        Target::ItemLeft => &mut state.item_l_rot,
    }
}
fn scale_of(state: &PunchyDebugState, target: Target) -> f32 {
    match target {
        Target::ArmRight => state.arm_r_scale[0],
        Target::ArmLeft => state.arm_l_scale[0],
        Target::ItemRight => state.item_r_scale[0],
        Target::ItemLeft => state.item_l_scale[0],
    }
}
fn set_scale(state: &mut PunchyDebugState, target: Target, value: f32) {
    let clamped = clamp_scale(value);
    match target {
        Target::ArmRight => state.arm_r_scale = [clamped; 3],
        Target::ArmLeft => state.arm_l_scale = [clamped; 3],
        Target::ItemRight => state.item_r_scale = [clamped; 3],
        Target::ItemLeft => state.item_l_scale = [clamped; 3],
    }
}

/// Java's `applyDelta` for the current mode/axis/target.
pub fn apply_delta(state: &mut PunchyDebugState, keys: &TuningKeys, delta: f32) {
    match keys.mode {
        Mode::Scale => {
            let current = scale_of(state, keys.target);
            set_scale(state, keys.target, current + delta);
        }
        Mode::Pivot => match keys.target {
            Target::ItemRight => state.item_r_pivot[keys.axis.index()] += delta,
            Target::ItemLeft => state.item_l_pivot[keys.axis.index()] += delta,
            _ => {}
        },
        Mode::Rotate => rot_mut(state, keys.target)[keys.axis.index()] += delta,
        Mode::Translate => pos_mut(state, keys.target)[keys.axis.index()] += delta,
    }
}

/// Java's `resetTarget`: zero the target's pos/rot, scale back to 1,
/// and (items only) zero the pivot.
pub fn reset_target(state: &mut PunchyDebugState, target: Target) {
    *pos_mut(state, target) = [0.0; 3];
    *rot_mut(state, target) = [0.0; 3];
    match target {
        Target::ArmRight => state.arm_r_scale = [1.0; 3],
        Target::ArmLeft => state.arm_l_scale = [1.0; 3],
        Target::ItemRight => {
            state.item_r_scale = [1.0; 3];
            state.item_r_pivot = [0.0; 3];
        }
        Target::ItemLeft => {
            state.item_l_scale = [1.0; 3];
            state.item_l_pivot = [0.0; 3];
        }
    }
}

/// Java's `formatOffset`: the `punchy.tuning.offset_status` message
/// — target/mode/axis label keys plus the formatted values (pos and
/// scale/pivot to 3 decimals, rotation to 1, Java's `Locale.ROOT`
/// formats).
pub fn format_offset(state: &PunchyDebugState, keys: &TuningKeys) -> TuningFeedback {
    let pos = match keys.target {
        Target::ArmRight => state.arm_r_pos,
        Target::ArmLeft => state.arm_l_pos,
        Target::ItemRight => state.item_r_pos,
        Target::ItemLeft => state.item_l_pos,
    };
    let rot = match keys.target {
        Target::ArmRight => state.arm_r_rot,
        Target::ArmLeft => state.arm_l_rot,
        Target::ItemRight => state.item_r_rot,
        Target::ItemLeft => state.item_l_rot,
    };
    let pivot = match keys.target {
        Target::ItemRight => state.item_r_pivot,
        Target::ItemLeft => state.item_l_pivot,
        _ => [0.0; 3],
    };
    let f3 = |v: f32| format!("{v:.3}");
    let f1 = |v: f32| format!("{v:.1}");
    TuningFeedback {
        key: "punchy.tuning.offset_status",
        args: vec![
            keys.target.label_key().to_string(),
            keys.mode.label_key().to_string(),
            keys.axis.label_key().to_string(),
            f3(pos[0]),
            f3(pos[1]),
            f3(pos[2]),
            f1(rot[0]),
            f1(rot[1]),
            f1(rot[2]),
            f3(scale_of(state, keys.target)),
            f3(pivot[0]),
            f3(pivot[1]),
            f3(pivot[2]),
        ],
    }
}

/// One resolved key press, Java's `handleTick` body for a single
/// click of `key_id` (held increase/decrease are handled by
/// `apply_delta` from the caller, as Java reads `isDown` per tick).
/// Only acts while debug position is enabled and no screen is open
/// (Java's guards). Returns the feedback to show, if any.
/// `save_session` returns the session JSON the glue must write
/// (Java's `PunchyTuningIO.saveSession` + its toast key is in the
/// returned feedback's second element convention: see `SaveSession`).
pub enum PressOutcome {
    None,
    Feedback(TuningFeedback),
    SaveSession {
        json: String,
        feedback: TuningFeedback,
    },
}

pub fn handle_press(
    state: &mut PunchyDebugState,
    keys: &mut TuningKeys,
    key_id: &str,
    screen_open: bool,
) -> PressOutcome {
    if !state.debug_position_enabled || screen_open {
        return PressOutcome::None;
    }
    match key_id {
        "key.punchy.tuning.axis_x" => {
            keys.axis = Axis::X;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.axis",
                vec![Axis::X.label_key().into()],
            ))
        }
        "key.punchy.tuning.axis_y" => {
            keys.axis = Axis::Y;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.axis",
                vec![Axis::Y.label_key().into()],
            ))
        }
        "key.punchy.tuning.axis_z" => {
            keys.axis = Axis::Z;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.axis",
                vec![Axis::Z.label_key().into()],
            ))
        }
        "key.punchy.tuning.toggle_mode" => {
            keys.mode = keys.mode.next();
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.mode",
                vec![keys.mode.label_key().into()],
            ))
        }
        "key.punchy.tuning.target_arm_right" => {
            keys.target = Target::ArmRight;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.target",
                vec![Target::ArmRight.label_key().into()],
            ))
        }
        "key.punchy.tuning.target_arm_left" => {
            keys.target = Target::ArmLeft;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.target",
                vec![Target::ArmLeft.label_key().into()],
            ))
        }
        "key.punchy.tuning.target_item_right" => {
            keys.target = Target::ItemRight;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.target",
                vec![Target::ItemRight.label_key().into()],
            ))
        }
        "key.punchy.tuning.target_item_left" => {
            keys.target = Target::ItemLeft;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.target",
                vec![Target::ItemLeft.label_key().into()],
            ))
        }
        "key.punchy.tuning.reset" => {
            reset_target(state, keys.target);
            PressOutcome::Feedback(format_offset(state, keys))
        }
        "key.punchy.tuning.print" => PressOutcome::Feedback(format_offset(state, keys)),
        "key.punchy.tuning.save_session" => PressOutcome::SaveSession {
            json: crate::client::debug::punchy_tuning_io::build_json(state),
            feedback: toast(
                "punchy.tuning.toast.saved_session",
                vec![crate::client::debug::punchy_tuning_io::SESSION_RELATIVE_PATH.to_string()],
            ),
        },
        "key.punchy.tuning.toggle_pivot" => {
            state.show_grip_pivot = !state.show_grip_pivot;
            PressOutcome::Feedback(toast(
                "punchy.tuning.toast.grip_pivot",
                vec![
                    if state.show_grip_pivot {
                        "punchy.toggle.on"
                    } else {
                        "punchy.toggle.off"
                    }
                    .to_string(),
                ],
            ))
        }
        _ => PressOutcome::None,
    }
}

/// Java's `register()`: returns the catalogue it would register
/// (registration itself is the host boundary documented above).
pub fn register() -> &'static [KeyDef] {
    CATALOGUE
}
