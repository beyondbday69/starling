//! Colors in a Jacaranda JSON file read strings or signed Java integers;
//! writes always use the human-readable hex form.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::Argb;

impl Serialize for Argb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Argb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Color;
        impl de::Visitor<'_> for Color {
            type Value = Argb;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an RGB/ARGB hex string or a packed integer color")
            }

            fn visit_unit<E: de::Error>(self) -> Result<Argb, E> {
                Ok(Argb::WHITE)
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Argb, E> {
                Ok(Argb(value as u32))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Argb, E> {
                self.visit_i64(i64::try_from(value).map_err(E::custom)?)
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Argb, E> {
                if value.fract() == 0.0 && value >= i64::MIN as f64 && value < -(i64::MIN as f64) {
                    self.visit_i64(value as i64)
                } else {
                    Err(E::invalid_value(de::Unexpected::Float(value), &self))
                }
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Argb, E> {
                Ok(Argb::parse(value, Argb::WHITE))
            }
        }
        deserializer.deserialize_any(Color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_reads_old_packed_values_and_writes_hex() {
        assert_eq!(
            serde_json::from_str::<Argb>("-16711936").unwrap(),
            Argb(0xff00_ff00)
        );
        assert_eq!(
            serde_json::from_str::<Argb>("4278255360").unwrap(),
            Argb(0xff00_ff00)
        );
        assert_eq!(serde_json::from_str::<Argb>("null").unwrap(), Argb::WHITE);
        assert_eq!(
            serde_json::from_str::<Argb>(r#""not a color""#).unwrap(),
            Argb::WHITE
        );
        assert_eq!(
            serde_json::to_string(&Argb(0x80a0_40ff)).unwrap(),
            r##""#80A040FF""##
        );
    }
}
