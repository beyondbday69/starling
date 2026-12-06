//! Port of `punchy.platform.services.IClientPlatform`, host-
//! independently: a key mapping is described by name + default key +
//! category (the glue turns it into a `NativeMod` key row), a tick
//! handler is a plain callback the glue's tick hook runs, and a
//! reload listener is a callback the glue's reload path runs.

use std::rc::Rc;

/// One key mapping registration (Java's `KeyMapping` argument).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyMappingDef {
    pub name: String,
    /// GLFW key code of the default binding (Java's int default).
    pub default_key: i32,
    pub category: String,
}

pub trait IClientPlatform {
    fn register_key_mapping(&mut self, mapping: KeyMappingDef);
    fn register_client_tick_end(&mut self, handler: Rc<dyn Fn()>);
    fn register_reload_listener(&mut self, id: &str, handler: Rc<dyn Fn()>);
}
