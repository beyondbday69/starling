//! Port of the Java package `punchy.client.command`: the `/punchy`
//! command tree. The logic is written once in `punchy_commands`;
//! `punchy_debug_commands` is the second registration surface over it.

pub mod punchy_commands;
pub mod punchy_debug_commands;
