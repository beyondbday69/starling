//! Port of `punchy.client.menu.core.FieldPatch`: a pending edit to
//! one config field, applied as a batch (the menu's undo support
//! works in these).

//! One field edit: config field name + its new JSON value.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldPatch {
    pub field: String,
    pub value: serde_json::Value,
}

impl FieldPatch {
    pub fn new(field: &str, value: serde_json::Value) -> Self {
        Self {
            field: field.to_string(),
            value,
        }
    }
}
