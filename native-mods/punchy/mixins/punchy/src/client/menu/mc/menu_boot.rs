//! Port of `punchy.client.menu.mc.MenuBoot`: booting the menu —
//! building the model from the registry and opening the screen.

use super::menu_screen::MenuScreen;
use crate::client::menu::api::menu_context::MenuContext;
use crate::client::menu::api::menu_registry::MenuRegistry;

/// Build the model and open the screen over it.
pub fn boot(ctx: &mut MenuContext) -> MenuScreen {
    let registry = MenuRegistry::with_punchy();
    let model = registry.build_model(ctx);
    let tab_ids: Vec<String> = model.tabs.iter().map(|t| t.id.clone()).collect();
    let mut screen = MenuScreen::open(tab_ids);
    screen.state.model = Some(model);
    screen
}
