//! Port of `punchy.client.command.PunchyDebugCommands` (117 lines):
//! the same `/punchy` tree registered on the server-style
//! `CommandDispatcher<CommandSourceStack>` instead of Fabric's client
//! dispatcher. The tree and bodies are byte-for-byte the same logic
//! as `PunchyCommands` in Java, so this surface delegates to
//! `punchy_commands::dispatch_in` unchanged; only the registration
//! surface differs (Java: `Commands.literal` + `sendSuccess(..., false)`;
//! here: the glue's server-command path, if it ever routes `/punchy`).

use super::punchy_commands::{Outcome, dispatch_in};
use crate::client::debug::punchy_debug::PunchyDebugState;

/// Dispatch on this surface (feedback is not broadcast — Java's
/// `sendSuccess` second argument is `false`).
pub fn dispatch(args: &str, state: &mut PunchyDebugState) -> Outcome {
    dispatch_in(args, state)
}

/// Java's `PunchyDebugCommands.register` marker: returns the root
/// literal the dispatcher registers.
pub fn register() -> &'static str {
    "punchy"
}
