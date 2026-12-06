//! Port of `punchy.client.modelparts.ModelPartsSystem`: the
//! model-parts subsystem — the parts a Bedrock item (or the
//! player geo) exposes for animation, each with its
//! `PartAdapter`, posed per frame from the playing clips and
//! read back as world matrices by the render and particle
//! passes. The system owns the parts; the state machines in
//! this package drive its lifecycle.

use crate::client::access::part_adapter::PartAdapter;
use crate::client::animation::data::mat4::Mat4;
use crate::client::model::bedrock_geo_model::BedrockGeoModel;
use std::collections::HashMap;

/// The parts of one model, by bone name.
#[derive(Clone, Debug, Default)]
pub struct ModelPartsSystem {
    parts: HashMap<String, PartAdapter>,
    /// Bind world matrices of the model's bones.
    bind_world: HashMap<String, Mat4>,
}

impl ModelPartsSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build the parts from a geometry: one adapter per bone,
    /// with the bone's bind world as its base.
    pub fn from_geo(model: &BedrockGeoModel) -> Self {
        let bind_world = model.world_matrices();
        let mut parts = HashMap::new();
        for bone in &model.bones {
            let base = crate::client::access::transformable_part::DirectPoseBase {
                x: bone.pivot.x,
                y: bone.pivot.y,
                z: bone.pivot.z,
                x_rot: bone.rotation.x.to_radians(),
                y_rot: bone.rotation.y.to_radians(),
                z_rot: bone.rotation.z.to_radians(),
                x_scale: 1.0,
                y_scale: 1.0,
                z_scale: 1.0,
            };
            let world = bind_world
                .get(&bone.name)
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            parts.insert(bone.name.clone(), PartAdapter::new(world, base));
        }
        Self { parts, bind_world }
    }

    /// Apply a frame's pose matrices (bones absent from the map
    /// are cleared back to bind).
    pub fn apply_poses(&mut self, poses: &HashMap<String, Mat4>) {
        for (name, part) in &mut self.parts {
            part.apply_pose(poses.get(name).copied());
        }
    }

    /// The world matrix of one part for this frame: its bind
    /// world composed with its pose delta chain — approximated
    /// here as bind · delta, the composition the render pass
    /// uses (parents' deltas are already inside a child's pose
    /// when the clip addresses the chain, as the FP clips do).
    pub fn world_matrix(&self, bone: &str) -> Mat4 {
        let bind = self.bind_world.get(bone).copied().unwrap_or(Mat4::IDENTITY);
        match self.parts.get(bone) {
            Some(part) => bind.mul(part.delta()),
            None => bind,
        }
    }

    pub fn part(&self, bone: &str) -> Option<&PartAdapter> {
        self.parts.get(bone)
    }

    pub fn bone_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }
}
