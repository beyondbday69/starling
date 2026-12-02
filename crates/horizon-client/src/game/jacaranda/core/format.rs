//! Shared JSON conventions for Jacaranda looks, settings and presets.

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer};

pub(super) fn null_default<'de, D, T>(de: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(de)?.unwrap_or_default())
}

pub(super) fn list_without_nulls<'de, D, T>(de: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(null_default::<_, Vec<Option<T>>>(de)?
        .into_iter()
        .flatten()
        .collect())
}

pub(super) fn map_without_nulls<'de, D, T>(de: D) -> Result<IndexMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(null_default::<_, IndexMap<String, Option<T>>>(de)?
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect())
}

/// Config enums use Java's names on disk and translation keys in the UI. A null or
/// unrecognized Gson enum value is repaired to the original field's default.
macro_rules! choices {
    (
        $(#[$attr:meta])* $name:ident, $default:ident, $key:literal;
        $($variant:ident => ($wire:literal, $label:literal)),+ $(,)?
    ) => {
        $(#[$attr])*
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize)]
        pub enum $name {
            $(#[serde(rename = $wire)] $variant),+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            pub const VALUES: &'static [Self] = &[$(Self::$variant),+];

            pub const fn label_key(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("jacaranda.", $key, ".", $label)),+
                }
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
                let value = <Option<String> as serde::Deserialize<'de>>::deserialize(de)?;
                Ok(match value.as_deref() {
                    $(Some($wire) => Self::$variant,)+
                    _ => Self::default(),
                })
            }
        }
    };
}

pub(super) use choices;

pub(super) fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}
