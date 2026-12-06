//! Port of `punchy.fabric.PunchyFabricClient`: Java's client entry
//! point. Its real work maps onto the bundle glue as follows:
//! - builtin pack registration (`punchy:punchy`, DEFAULT_ENABLED,
//!   title key text in `BUILTIN_PACK_TITLE`): the glue registers the
//!   bundled pack the Stage 6 way (the punchy-pack.zip written into
//!   the packs folder and enabled in settings, runtime.rs).
//! - `PunchyClient.init()`: `crate::client::punchy_client::init`.
//! - `PunchyCommands.register()`: the glue's `native_command` hook
//!   dispatches through `crate::client::command::punchy_commands`.

/// Java's `BUILTIN_PACK_ID` (`punchy:punchy`).
pub const BUILTIN_PACK_ID: &str = "punchy:punchy";
/// Java's builtin pack display text (a literal in Java, colour-coded).
pub const BUILTIN_PACK_TITLE: &str = "\u{00a7}bPunchy!";

/// Java's `onInitializeClient`, as the lifecycle description the glue
/// executes: register the builtin pack, init the client, register the
/// commands. Returns the step names in Java's order.
pub fn on_initialize_client() -> [&'static str; 3] {
    ["builtin_pack", "punchy_client_init", "punchy_commands"]
}
