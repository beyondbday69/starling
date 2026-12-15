//! Jacaranda's screen: layout, widgets, popups, pages and the app that runs them.

pub mod add_popup;
pub mod app;
pub mod effects_page;
pub mod form;
pub mod gfx;
pub mod keys;
pub mod list_pane;
pub mod names;
pub mod paint;
pub mod platform;
pub mod popups;
pub mod preview;
pub mod preview_pane;
pub mod settings_page;
pub mod text_edit;
pub mod theme;
pub mod trims_page;
#[allow(clippy::module_inception)]
pub mod ui;

#[cfg(test)]
mod test_gfx;
#[cfg(test)]
mod tests;

pub use app::{Entry, JacarandaApp, Kind};
pub use effects_page::EffectsPage;
pub use form::Form;
pub use gfx::Gfx;
pub use list_pane::ListPane;
pub use names::plain;
pub use platform::Platform;
pub use preview::{Preview, PreviewBackdrop, View};
pub use ui::{Popup, Ui};
