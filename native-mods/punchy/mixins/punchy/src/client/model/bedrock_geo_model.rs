//! Port of `punchy.client.model.BedrockGeoModel`: a parsed Bedrock
//! geometry file — its identifier, texture size, visible bounds and
//! bone tree, with the bones' local and world (bind-pose) matrices.
//! This is the model the animation clips address by bone name.

use super::bedrock_bone::{BedrockBone, parse_bones, vec3_of};
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use serde_json::Value;
use std::collections::HashMap;

/// One `minecraft:geometry` entry.
#[derive(Clone, Debug, PartialEq)]
pub struct BedrockGeoModel {
    pub identifier: String,
    pub texture_width: f32,
    pub texture_height: f32,
    pub visible_bounds_width: f32,
    pub visible_bounds_height: f32,
    pub visible_bounds_offset: Vec3,
    pub bones: Vec<BedrockBone>,
    index: HashMap<String, usize>,
}

impl BedrockGeoModel {
    /// Parse one geometry object (one entry of the file's
    /// `minecraft:geometry` array).
    pub fn parse(value: &Value) -> Option<Self> {
        let description = value.get("description")?;
        let identifier = description.get("identifier")?.as_str()?.to_string();
        let bones = parse_bones(value.get("bones")?.as_array()?);
        let index = bones
            .iter()
            .enumerate()
            .map(|(i, bone)| (bone.name.clone(), i))
            .collect();
        Some(Self {
            identifier,
            texture_width: num(description.get("texture_width"), 64.0),
            texture_height: num(description.get("texture_height"), 64.0),
            visible_bounds_width: num(description.get("visible_bounds_width"), 0.0),
            visible_bounds_height: num(description.get("visible_bounds_height"), 0.0),
            visible_bounds_offset: description
                .get("visible_bounds_offset")
                .and_then(vec3_of)
                .unwrap_or(Vec3::ZERO),
            bones,
            index,
        })
    }

    /// Parse a whole geometry file: every `minecraft:geometry` entry,
    /// in file order. Empty on malformed input, as the Java loaders
    /// skip bad files rather than abort.
    pub fn parse_file(text: &str) -> Vec<Self> {
        let Ok(root) = serde_json::from_str::<Value>(text) else {
            return Vec::new();
        };
        root.get("minecraft:geometry")
            .and_then(Value::as_array)
            .map(|entries| entries.iter().filter_map(Self::parse).collect())
            .unwrap_or_default()
    }

    pub fn bone(&self, name: &str) -> Option<&BedrockBone> {
        self.index.get(name).map(|&i| &self.bones[i])
    }

    /// The bone's bind-pose local matrix: translate to the pivot,
    /// apply the base rotation, in Bedrock units — the transform the
    /// animation pose replaces per bone (Bedrock composes a bone as
    /// `T(pivot) · R · T(-pivot)` around its own origin for cubes;
    /// the pose matrices the engine produces are already relative to
    /// the pivot, so the local matrix is just pivot + rotation).
    pub fn local_matrix(bone: &BedrockBone) -> Mat4 {
        let rotation = Quat::rotation_zyx(
            bone.rotation.z.to_radians(),
            bone.rotation.y.to_radians(),
            bone.rotation.x.to_radians(),
        );
        Mat4::from_trs(bone.pivot, rotation, Vec3::ONE)
    }

    /// Bind-pose world matrices by bone name: each bone's local
    /// matrix composed down the parent chain (a missing parent is a
    /// root, as Bedrock treats it).
    pub fn world_matrices(&self) -> HashMap<String, Mat4> {
        let mut out: HashMap<String, Mat4> = HashMap::new();
        for bone in &self.bones {
            self.world_matrix(bone, &mut out);
        }
        out
    }

    fn world_matrix(&self, bone: &BedrockBone, out: &mut HashMap<String, Mat4>) -> Mat4 {
        if let Some(matrix) = out.get(&bone.name) {
            return *matrix;
        }
        let local = Self::local_matrix(bone);
        let world = match bone.parent.as_deref().and_then(|name| self.bone(name)) {
            Some(parent) => {
                let parent_world = self.world_matrix(parent, out);
                parent_world.mul(local)
            }
            None => local,
        };
        out.insert(bone.name.clone(), world);
        world
    }
}

fn num(value: Option<&Value>, default: f32) -> f32 {
    value.and_then(Value::as_f64).map_or(default, |v| v as f32)
}
