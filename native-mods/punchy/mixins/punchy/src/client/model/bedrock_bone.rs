//! Port of `punchy.client.model.BedrockBone`: one bone of a Bedrock
//! geometry file — name, parent, pivot, base rotation, and its cubes.
//! Bedrock units throughout (16 units = 1 block), Y-up, as the files
//! store them; the render bridge converts to the client's view space.

use crate::client::animation::data::math::Vec3;
use serde_json::Value;

/// One cube of a bone (`origin`/`size` in Bedrock units, optional
/// per-face UV kept as the raw JSON — the render pass only needs the
/// box and the bone's texture offset).
#[derive(Clone, Debug, PartialEq)]
pub struct BoneCube {
    pub origin: Vec3,
    pub size: Vec3,
    pub inflate: f32,
    pub uv: Option<Value>,
}

impl BoneCube {
    fn parse(value: &Value) -> Option<Self> {
        let origin = vec3_of(value.get("origin")?)?;
        let size = vec3_of(value.get("size")?)?;
        Some(Self {
            origin,
            size,
            inflate: f32_of(value.get("inflate"), 0.0),
            uv: value.get("uv").cloned(),
        })
    }

    /// The cube's far corner (`origin + size`).
    pub fn far_corner(&self) -> Vec3 {
        self.origin.add(self.size)
    }
}

/// One geometry bone.
#[derive(Clone, Debug, PartialEq)]
pub struct BedrockBone {
    pub name: String,
    pub parent: Option<String>,
    pub pivot: Vec3,
    /// Base rotation in degrees (the file's `rotation`, ZYX order when
    /// composed, as Bedrock defines it).
    pub rotation: Vec3,
    pub mirror: bool,
    pub cubes: Vec<BoneCube>,
}

impl BedrockBone {
    fn parse(value: &Value) -> Option<Self> {
        let name = value.get("name")?.as_str()?.to_string();
        Some(Self {
            name,
            parent: value
                .get("parent")
                .and_then(Value::as_str)
                .map(str::to_string),
            pivot: vec3_of(value.get("pivot")?).unwrap_or(Vec3::ZERO),
            rotation: value
                .get("rotation")
                .and_then(vec3_of)
                .unwrap_or(Vec3::ZERO),
            mirror: value
                .get("mirror")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            cubes: value
                .get("cubes")
                .and_then(Value::as_array)
                .map(|cubes| cubes.iter().filter_map(BoneCube::parse).collect())
                .unwrap_or_default(),
        })
    }
}

pub(crate) fn vec3_of(value: &Value) -> Option<Vec3> {
    let array = value.as_array()?;
    if array.len() < 3 {
        return None;
    }
    Some(Vec3::new(
        array[0].as_f64()? as f32,
        array[1].as_f64()? as f32,
        array[2].as_f64()? as f32,
    ))
}

pub(crate) fn f32_of(value: Option<&Value>, default: f32) -> f32 {
    value.and_then(Value::as_f64).map_or(default, |v| v as f32)
}

pub(crate) fn parse_bones(array: &[Value]) -> Vec<BedrockBone> {
    array.iter().filter_map(BedrockBone::parse).collect()
}
