use std::sync::Arc;

/// Index order in the four-by-four Jacaranda particle sheets.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ParticleShape {
    Sparkle,
    Dot,
    Ring,
    Star,
    Petal,
    Ember,
    Flare,
    Heart,
    Blossom,
    Snowflake,
    Spark,
    Twinkle,
    Pixel,
}

impl ParticleShape {
    const CATALOG: [(Self, &'static str); 13] = [
        (Self::Sparkle, "sparkle"),
        (Self::Dot, "dot"),
        (Self::Ring, "ring"),
        (Self::Star, "star"),
        (Self::Petal, "petal"),
        (Self::Ember, "ember"),
        (Self::Flare, "flare"),
        (Self::Heart, "heart"),
        (Self::Blossom, "blossom"),
        (Self::Snowflake, "snowflake"),
        (Self::Spark, "spark"),
        (Self::Twinkle, "twinkle"),
        (Self::Pixel, "pixel"),
    ];

    pub const fn id(self) -> &'static str {
        Self::CATALOG[self as usize].1
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::CATALOG
            .iter()
            .find_map(|&(shape, name)| (name == id).then_some(shape))
    }

    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        Self::CATALOG.iter().map(|&(shape, _)| shape)
    }

    /// UV bounds on either sheet, inset by half a texel of the original 256px sheet.
    pub fn uv(self) -> [[f32; 2]; 2] {
        const CELL: f32 = 1.0 / 4.0;
        const INSET: f32 = 0.5 / 256.0;
        let index = self as u8;
        let u = f32::from(index % 4) * CELL;
        let v = f32::from(index / 4) * CELL;
        [[u + INSET, v + INSET], [u + CELL - INSET, v + CELL - INSET]]
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ParticleSheet {
    Painted,
    Light,
}

impl ParticleSheet {
    pub const fn premultiplied(self) -> bool {
        matches!(self, Self::Light)
    }

    pub const fn resource_path(self) -> &'static str {
        match self {
            Self::Painted => "assets/jacaranda/textures/particle/sheet.png",
            Self::Light => "assets/jacaranda/textures/particle/sheet_light.png",
        }
    }
}

/// A texture retained by a live particle. Atlas sprites are resolved by the
/// preview; glyph keys are resolved by the current font/particle atlas.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ParticleTexture {
    Shape(ParticleShape),
    Glyph(i32),
    Custom(Arc<str>),
    AtlasSprite(Arc<str>),
}

impl ParticleTexture {
    pub const fn sheet(&self, additive: bool) -> Option<ParticleSheet> {
        match self {
            Self::Shape(_) if additive => Some(ParticleSheet::Light),
            Self::Shape(_) => Some(ParticleSheet::Painted),
            _ => None,
        }
    }

    pub(super) fn corners(&self) -> [[f32; 2]; 4] {
        let [[u0, v0], [u1, v1]] = match self {
            Self::Shape(shape) => shape.uv(),
            _ => [[0.0, 0.0], [1.0, 1.0]],
        };
        [[u0, v1], [u1, v1], [u1, v0], [u0, v0]]
    }
}

/// Classify the shared emitter/trail identifiers without copying their names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParticleKind<'a> {
    Shape(ParticleShape),
    Glyph,
    Rune,
    Custom(&'a str),
    Vanilla(&'a str),
}

impl<'a> ParticleKind<'a> {
    pub fn from_id(id: &'a str) -> Self {
        match id {
            "jacaranda:glyph" => Self::Glyph,
            "jacaranda:rune" => Self::Rune,
            _ => {
                if let Some(shape) = id.strip_prefix("jacaranda:") {
                    Self::Shape(ParticleShape::by_id(shape).unwrap_or(ParticleShape::Sparkle))
                } else if let Some(name) = id.strip_prefix("custom:") {
                    Self::Custom(name)
                } else {
                    Self::Vanilla(id)
                }
            }
        }
    }
}
