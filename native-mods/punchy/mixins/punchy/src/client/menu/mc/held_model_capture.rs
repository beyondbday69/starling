//! Port of `punchy.client.menu.mc.HeldModelCapture`: capturing a
//! held model from a frame pose — bone matrices by name into the
//! menu's `HeldModel` shape.

use crate::client::animation::data::mat4::Mat4;
use crate::client::menu::core::held_model::HeldModel;
use std::collections::HashMap;

/// Capture a held model from pose matrices.
pub fn capture(item_id: &str, poses: &HashMap<String, Mat4>) -> HeldModel {
    let mut model = HeldModel {
        item_id: item_id.to_string(),
        ..Default::default()
    };
    for (bone, matrix) in poses {
        model.bones.insert(bone.clone(), matrix.m);
    }
    model
}
