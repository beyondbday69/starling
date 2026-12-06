//! Port of `punchy.client.menu.api.PunchyMenus`: the registration
//! entry — Java's static `register(provider)` over the global
//! registry.

use super::menu_provider::MenuProvider;
use super::menu_registry::MenuRegistry;

/// Register a provider on `registry` (Java registers Punchy's own
/// provider at startup; external mods' providers are Stage 7).
pub fn register(registry: &mut MenuRegistry, provider: Box<dyn MenuProvider>) {
    registry.register(provider);
}
