//! Port of `punchy.client.model.SimpleBedrockGeoThirdPerson`: the
//! third-person twin of `SimpleBedrockGeo` (the `player_3_per.geo.json`
//! model the third-person set animates). Same parse and bind-pose
//! behaviour; kept as its own type because Java keeps the two models
//! in separate holders with separate lifetimes (the FP one reloads
//! with hand resources, the TP one with entity resources). The
//! third-person pose pass itself is Stage 4.

use super::bedrock_geo_model::BedrockGeoModel;
use super::simple_bedrock_geo::SimpleBedrockGeo;

/// The third-person geometry holder.
#[derive(Clone, Debug)]
pub struct SimpleBedrockGeoThirdPerson {
    inner: SimpleBedrockGeo,
}

impl SimpleBedrockGeoThirdPerson {
    pub fn parse_file(text: &str) -> Option<Self> {
        SimpleBedrockGeo::parse_file(text).map(|inner| Self { inner })
    }

    pub fn new(model: BedrockGeoModel) -> Self {
        Self {
            inner: SimpleBedrockGeo::new(model),
        }
    }

    pub fn geo(&self) -> &SimpleBedrockGeo {
        &self.inner
    }
}
