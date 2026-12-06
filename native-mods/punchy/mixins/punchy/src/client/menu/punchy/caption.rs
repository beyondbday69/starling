//! Port of `punchy.client.menu.punchy.Caption`: a caption line
//! (small dim text) in a page.

use crate::client::menu::api::text::Text;

/// A caption.
#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub text: Text,
}
