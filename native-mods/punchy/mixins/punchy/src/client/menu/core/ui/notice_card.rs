//! Port of `punchy.client.menu.core.ui.NoticeCard`: a notice
//! card's model (title + body + optional action).

use crate::client::menu::api::text::Text;

/// A notice card.
#[derive(Clone, Debug)]
pub struct NoticeCard {
    pub title: Text,
    pub body: Text,
    pub action: Option<Text>,
}
