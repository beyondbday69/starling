//! Port of `punchy.client.menu.punchy.MovesCompatProvider`: the
//! menu provider contributed by the moves compat layer — it adds
//! no tabs of its own; it annotates the Movement tab.

use crate::client::menu::api::menu_builder::MenuBuilder;
use crate::client::menu::api::menu_context::MenuContext;
use crate::client::menu::api::menu_provider::MenuProvider;

/// The moves compat provider (tab-less).
pub struct MovesCompatProvider;

impl MenuProvider for MovesCompatProvider {
    fn id(&self) -> &str {
        "punchy_moves_compat"
    }

    fn build(&self, _ctx: &mut MenuContext, _builder: &mut MenuBuilder) {}
}
