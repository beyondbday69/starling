//! Port of `punchy.client.menu.punchy.Notifier`: the menu's
//! toast notifier.

use crate::client::menu::api::text::Text;
use crate::client::menu::core::ui::toast::Toast;

/// A queue of toasts.
#[derive(Clone, Debug, Default)]
pub struct Notifier {
    pub toasts: Vec<Toast>,
}

impl Notifier {
    pub fn notify(&mut self, text: Text, now: f64) {
        self.toasts.push(Toast::new(text, now));
    }

    pub fn prune(&mut self, now: f64) {
        self.toasts.retain(|t| !t.expired(now));
    }
}
