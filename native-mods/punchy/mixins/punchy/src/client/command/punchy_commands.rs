//! Port of `punchy.client.command.PunchyCommands` (116 lines), with
//! the identical tree from `PunchyDebugCommands` folded in (the two
//! Java classes differ only in dispatcher / feedback plumbing).
//!
//! Host-independent shape: `dispatch` takes the argument string after
//! `/punchy` and returns the feedback as (translation key, args)
//! pairs — no hardcoded user-facing strings, as in Java, where every
//! message is a `Component.translatable`. Side effects: the debug
//! state (`client::debug::punchy_debug`) and, for `debugposition`,
//! the config coupling Java performs (enabling debug position turns
//! `enableTuning` and `enableMod` on; disabling it turns
//! `enableTuning` back off), applied through the crate config store
//! (`crate::current_config` / `crate::set_config_only`); the glue
//! persists the config after a `config_changed` outcome, as Java's
//! `applyAndSave` does.
//!
//! The bare `/punchy` (no subcommand) has no Java node: the bundle
//! glue handles it as its debug dump (runtime.rs). `dispatch`
//! returns `Outcome::Unhandled` for it so the glue keeps that role.
//!
//! Command tree (both Java classes, identical):
//!   punchy
//!   ├── debugposition            toggle debug position
//!   ├── pos <x> <y> <z>          set debug position
//!   ├── rot <x> <y> <z>          set debug rotation
//!   └── scale <s>                set debug scale

use crate::client::debug::punchy_debug::{PunchyDebugState, with_state};

/// One feedback argument: a float (Java's boxed floats) or a nested
/// translation key (Java's `punchy.toggle.on` / `punchy.toggle.off`
/// components nested inside `punchy.commands.debug_position`).
#[derive(Clone, Debug, PartialEq)]
pub enum FeedbackArg {
    Float(f32),
    Key(&'static str),
}

/// One feedback message: a translation key plus its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    pub key: &'static str,
    pub args: Vec<FeedbackArg>,
}

/// The result of dispatching one `/punchy ...` line.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Not a command this tree handles (bare `/punchy`, unknown
    /// subcommand, or malformed arguments — Brigadier would error;
    /// the glue decides how to surface it).
    Unhandled,
    /// Handled (Java's command return value 1), with feedback.
    Handled {
        feedback: Feedback,
        /// The config changed and the glue must persist it
        /// (Java's `PunchyConfig.applyAndSave` in `debugposition`).
        config_changed: bool,
    },
}

fn floats(parts: &[&str]) -> Option<Vec<f32>> {
    parts.iter().map(|part| part.parse::<f32>().ok()).collect()
}

/// Dispatch the argument string after `/punchy` (empty for the bare
/// command) against the shared debug state.
pub fn dispatch(args: &str) -> Outcome {
    with_state(|state| dispatch_in(args, state))
}

/// Dispatch against an explicit debug state (tests, and the second
/// registration surface).
pub fn dispatch_in(args: &str, state: &mut PunchyDebugState) -> Outcome {
    let parts: Vec<&str> = args.split_whitespace().collect();
    match parts.as_slice() {
        ["debugposition"] => {
            // Same body as `debug_position`, on the given state.
            let enabled = state.toggle_debug_position();
            let mut config = crate::current_config();
            let config_changed = if enabled {
                config.enable_tuning = true;
                config.enable_mod = true;
                true
            } else if config.enable_tuning {
                config.enable_tuning = false;
                true
            } else {
                false
            };
            if config_changed {
                crate::set_config_only(config);
            }
            Outcome::Handled {
                feedback: Feedback {
                    key: "punchy.commands.debug_position",
                    args: vec![FeedbackArg::Key(if enabled {
                        "punchy.toggle.on"
                    } else {
                        "punchy.toggle.off"
                    })],
                },
                config_changed,
            }
        }
        ["pos", ..] if parts.len() == 4 => match floats(&parts[1..]) {
            Some(v) => {
                state.set_pos([v[0], v[1], v[2]]);
                Outcome::Handled {
                    feedback: Feedback {
                        key: "punchy.commands.pos_set",
                        args: v.iter().map(|f| FeedbackArg::Float(*f)).collect(),
                    },
                    config_changed: false,
                }
            }
            None => Outcome::Unhandled,
        },
        ["rot", ..] if parts.len() == 4 => match floats(&parts[1..]) {
            Some(v) => {
                state.set_rot([v[0], v[1], v[2]]);
                Outcome::Handled {
                    feedback: Feedback {
                        key: "punchy.commands.rot_set",
                        args: v.iter().map(|f| FeedbackArg::Float(*f)).collect(),
                    },
                    config_changed: false,
                }
            }
            None => Outcome::Unhandled,
        },
        ["scale", _] => match parts[1].parse::<f32>() {
            Ok(scale) => {
                state.scale = scale;
                Outcome::Handled {
                    feedback: Feedback {
                        key: "punchy.commands.scale_set",
                        args: vec![FeedbackArg::Float(scale)],
                    },
                    config_changed: false,
                }
            }
            Err(_) => Outcome::Unhandled,
        },
        _ => Outcome::Unhandled,
    }
}

/// The subcommand names, for the glue's completion / help surface.
pub const SUBCOMMANDS: &[&str] = &["debugposition", "pos", "rot", "scale"];

/// Java's `PunchyCommands.register`: in Fabric this hooks the client
/// command registration callback; in Horizon the glue's
/// `native_command` hook is the registration, and it dispatches
/// through `dispatch`. This function is the named registration
/// marker returning the tree's root literal.
pub fn register() -> &'static str {
    "punchy"
}
