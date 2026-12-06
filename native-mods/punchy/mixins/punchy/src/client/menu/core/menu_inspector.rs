//! Port of `punchy.client.menu.core.MenuInspector`: a debug dump
//! of a built menu model (Java's QA inspector).

use crate::client::menu::api::menu_model::MenuModel;

/// Render the model's structure as text lines.
pub fn dump(model: &MenuModel) -> Vec<String> {
    let mut out = Vec::new();
    for tab in &model.tabs {
        out.push(format!("tab {}", tab.id));
        for row in tab.rows() {
            out.push(format!("  row {}", row.id));
        }
    }
    out
}
