//! Port of `punchy.client.menu.core.ui.NoticeShell`: the shell
//! that stacks notice cards.

use super::notice_card::NoticeCard;

/// A stack of notices.
#[derive(Clone, Debug, Default)]
pub struct NoticeShell {
    pub cards: Vec<NoticeCard>,
}

impl NoticeShell {
    pub fn dismiss(&mut self, index: usize) {
        if index < self.cards.len() {
            self.cards.remove(index);
        }
    }
}
