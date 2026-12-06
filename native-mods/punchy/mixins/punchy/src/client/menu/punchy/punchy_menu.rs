//! Port of `punchy.client.menu.punchy.PunchyMenu`: Punchy's own
//! menu provider — it registers the Punchy pages with the menu
//! registry.

use super::punchy_pages::PunchyPages;
use crate::client::menu::api::menu_builder::MenuBuilder;
use crate::client::menu::api::menu_context::MenuContext;
use crate::client::menu::api::menu_provider::MenuProvider;

/// Punchy's menu provider.
pub struct PunchyMenu;

impl MenuProvider for PunchyMenu {
    fn id(&self) -> &str {
        "punchy"
    }

    fn build(&self, ctx: &mut MenuContext, builder: &mut MenuBuilder) {
        PunchyPages::build(ctx, builder);
    }
}
