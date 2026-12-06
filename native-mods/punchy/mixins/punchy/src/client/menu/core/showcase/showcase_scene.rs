//! Port of `punchy.client.menu.core.showcase.ShowcaseScene`: the
//! preview scene — camera, arms, held items and the playing clip.

use super::showcase_camera::ShowcaseCamera;
use crate::client::menu::core::held_model::HeldModel;

/// The showcase scene.
#[derive(Clone, Debug, Default)]
pub struct ShowcaseScene {
    pub camera: ShowcaseCamera,
    pub left_item: HeldModel,
    pub right_item: HeldModel,
    pub clip: Option<String>,
    pub clip_time: f32,
}
