//! Port of `punchy.client.menu.core.ui.MenuSizeNotes`: notes
//! about the menu size choice (shown beside the size row).

//! The size options' ids, in display order.
pub const SIZE_OPTIONS: [&str; 3] = ["smaller", "auto", "larger"];

/// The lang key of a size option's label.
pub fn label_key(id: &str) -> String {
    format!("punchy.menu.value.{id}")
}
