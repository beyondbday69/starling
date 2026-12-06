//! Port of `punchy.client.menu.api.MenuProvider`: a source of menu
//! tabs. Punchy's own provider is `client::menu::punchy::PunchyMenu`;
//! other mods' providers are Stage 7 API surface.

use super::menu_builder::MenuBuilder;
use super::menu_context::MenuContext;

/// A menu content provider.
pub trait MenuProvider {
    /// The provider's id (the owning mod's id for external providers).
    fn id(&self) -> &str;

    /// Build this provider's tabs into `builder`.
    fn build(&self, ctx: &mut MenuContext, builder: &mut MenuBuilder);
}
