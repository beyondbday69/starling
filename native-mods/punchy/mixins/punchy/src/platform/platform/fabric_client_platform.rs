//! Port of `punchy.platform.FabricClientPlatform`: in Horizon this is
//! the client-platform implementation the bundle glue drives — it
//! collects the key mappings, tick-end handlers and reload listeners
//! the mod registers, and the glue executes them from its hooks
//! (list.rs key rows, native_tick, pack reload). Java's Fabric calls
//! (`KeyMappingHelper`, `ClientTickEvents`, `ResourceManagerHelper`)
//! have no counterpart calls here; registration is the whole surface.

use std::rc::Rc;

use super::services::i_client_platform::{IClientPlatform, KeyMappingDef};

#[derive(Default)]
pub struct FabricClientPlatform {
    pub key_mappings: Vec<KeyMappingDef>,
    pub tick_end_handlers: Vec<Rc<dyn Fn()>>,
    pub reload_listeners: Vec<(String, Rc<dyn Fn()>)>,
}

impl FabricClientPlatform {
    pub fn new() -> Self {
        Self::default()
    }
    /// Run the registered tick-end handlers (the glue's tick hook).
    pub fn run_tick_end(&self) {
        for handler in &self.tick_end_handlers {
            handler();
        }
    }
    /// Run the reload listeners registered under `id`.
    pub fn run_reload(&self, id: &str) {
        for (registered, handler) in &self.reload_listeners {
            if registered == id {
                handler();
            }
        }
    }
}

impl IClientPlatform for FabricClientPlatform {
    fn register_key_mapping(&mut self, mapping: KeyMappingDef) {
        self.key_mappings.push(mapping);
    }
    fn register_client_tick_end(&mut self, handler: Rc<dyn Fn()>) {
        self.tick_end_handlers.push(handler);
    }
    fn register_reload_listener(&mut self, id: &str, handler: Rc<dyn Fn()>) {
        self.reload_listeners.push((id.to_string(), handler));
    }
}
