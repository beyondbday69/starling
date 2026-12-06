//! Port of `punchy.client.menu.punchy.PunchyExtension`: the
//! extension point other providers use to add Punchy-page content
//! (Stage 7 API surface; the trait is the extension contract).

use crate::client::menu::api::menu_builder::MenuBuilder;
use crate::client::menu::api::menu_context::MenuContext;

/// A Punchy menu extension.
pub trait PunchyExtension {
    fn id(&self) -> &str;
    fn extend(&self, ctx: &mut MenuContext, builder: &mut MenuBuilder);
}
