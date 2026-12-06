//! Port of `punchy.client.menu.core.ui.Row`: a row widget — a
//! spec plus its control's live state.

use crate::client::menu::api::row_spec::RowSpec;

/// A row widget's state.
#[derive(Clone, Debug)]
pub struct Row {
    pub spec: RowSpec,
    pub hovered: bool,
    pub focused: bool,
}

impl Row {
    pub fn new(spec: RowSpec) -> Self {
        Self {
            spec,
            hovered: false,
            focused: false,
        }
    }
}
