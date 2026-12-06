//! Port of `punchy.client.menu.core.ui.Dialog`: a modal dialog's
//! model — title, body and its buttons.

use crate::client::menu::api::text::Text;

/// A dialog.
#[derive(Clone, Debug)]
pub struct Dialog {
    pub title: Text,
    pub body: Vec<Text>,
    pub buttons: Vec<Text>,
    pub chosen: Option<usize>,
}

impl Dialog {
    pub fn new(title: Text) -> Self {
        Self {
            title,
            body: Vec::new(),
            buttons: Vec::new(),
            chosen: None,
        }
    }

    pub fn choose(&mut self, index: usize) -> bool {
        if index < self.buttons.len() {
            self.chosen = Some(index);
            return true;
        }
        false
    }
}
