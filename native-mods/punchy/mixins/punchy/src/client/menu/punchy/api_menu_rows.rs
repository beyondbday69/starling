//! Port of `punchy.client.menu.punchy.ApiMenuRows`: rows other
//! mods contribute to Punchy's menu (Stage 7 API); the registry of
//! contributed rows lives here.

use crate::client::menu::api::row_spec::RowSpec;

/// Contributed rows by contributor id.
#[derive(Clone, Debug, Default)]
pub struct ApiMenuRows {
    pub rows: Vec<(String, RowSpec)>,
}

impl ApiMenuRows {
    pub fn contribute(&mut self, contributor: &str, row: RowSpec) {
        self.rows.push((contributor.to_string(), row));
    }
}
