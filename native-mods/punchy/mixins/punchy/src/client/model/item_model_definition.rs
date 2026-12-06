//! Port of `punchy.client.model.ItemModelDefinition`: the display
//! transforms of an item model definition — per-context
//! rotation/translation/scale (`firstperson_righthand`, …) as the
//! vanilla item-model JSON and the Bedrock item definitions both
//! carry them. The full Bedrock item definition lives in
//! `client::bedrockitems`; this is the shared display-transform
//! shape both read.

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use serde_json::Value;
use std::collections::HashMap;

/// One display context's transform (degrees, Bedrock/vanilla units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayTransform {
    pub rotation: Vec3,
    pub translation: Vec3,
    pub scale: Vec3,
}

impl Default for DisplayTransform {
    fn default() -> Self {
        Self {
            rotation: Vec3::ZERO,
            translation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl DisplayTransform {
    pub fn parse(value: &Value) -> Self {
        Self {
            rotation: triple(value.get("rotation")).unwrap_or(Vec3::ZERO),
            translation: triple(value.get("translation")).unwrap_or(Vec3::ZERO),
            scale: triple(value.get("scale")).unwrap_or(Vec3::ONE),
        }
    }

    /// The transform as a matrix: `T · Rz·Ry·Rx · S`, the order the
    /// vanilla display transform composes in.
    pub fn matrix(&self) -> Mat4 {
        let rotation = Quat::rotation_zyx(
            self.rotation.z.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.x.to_radians(),
        );
        Mat4::from_trs(self.translation, rotation, self.scale)
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
}

/// The `display` object of an item model: context name → transform.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemModelDefinition {
    pub display: HashMap<String, DisplayTransform>,
}

impl ItemModelDefinition {
    pub fn parse(value: &Value) -> Self {
        let mut display = HashMap::new();
        if let Some(map) = value.get("display").and_then(Value::as_object) {
            for (context, transform) in map {
                display.insert(context.clone(), DisplayTransform::parse(transform));
            }
        }
        Self { display }
    }

    /// The transform for a context, or identity when the definition
    /// does not set one (vanilla falls back to the item's built-in
    /// display, which the host renderer owns).
    pub fn transform(&self, context: &str) -> DisplayTransform {
        self.display.get(context).copied().unwrap_or_default()
    }
}

fn triple(value: Option<&Value>) -> Option<Vec3> {
    let array = value?.as_array()?;
    if array.len() < 3 {
        return None;
    }
    Some(Vec3::new(
        array[0].as_f64()? as f32,
        array[1].as_f64()? as f32,
        array[2].as_f64()? as f32,
    ))
}
