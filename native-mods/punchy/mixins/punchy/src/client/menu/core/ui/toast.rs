//! Port of `punchy.client.menu.core.ui.Toast`: a transient toast
//! message's model.

use crate::client::menu::api::text::Text;

/// A toast.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: Text,
    pub shown_at: f64,
    pub duration: f64,
}

impl Toast {
    pub fn new(text: Text, now: f64) -> Self {
        Self {
            text,
            shown_at: now,
            duration: 3.0,
        }
    }

    pub fn expired(&self, now: f64) -> bool {
        now - self.shown_at >= self.duration
    }
}
