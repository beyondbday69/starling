//! Port of `punchy.client.menu.core.ui.HandEditorPanel`: the hand
//! editor's panel — the axis/mode readouts over the editor model.

use crate::client::tuning::hand_editor_data::HandEditorData;

/// The panel's readout lines (lang-key-free: axis letters and values
/// are data, labels come from the editor's lang keys at draw time).
pub fn readouts(data: &HandEditorData) -> Vec<String> {
    vec![
        format!("axis: {}", ["x", "y", "z"][data.axis.min(2)]),
        format!(
            "mode: {}",
            if data.rotation_mode {
                "rotation"
            } else {
                "position"
            }
        ),
    ]
}
