//! Port of `punchy.client.menu.api.Text`: a translatable text — a
//! lang key plus the Java source's fallback string. Rendering
//! resolves the key through the lang table; the fallback is what
//! Java's `t(key, fallback)` shows when the key is missing, and is
//! never itself rendered by the port when a lang table is present
//! (the shipped lang files carry every key the menu uses).

//! A menu text: lang key + fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub key: String,
    pub fallback: String,
}

impl Text {
    pub fn t(key: &str, fallback: &str) -> Self {
        Self {
            key: key.to_string(),
            fallback: fallback.to_string(),
        }
    }

    /// A plain (non-keyed) label — Java uses these for data values
    /// (profile names, pack ids), never for UI copy.
    pub fn plain(value: &str) -> Self {
        Self {
            key: String::new(),
            fallback: value.to_string(),
        }
    }

    pub fn is_keyed(&self) -> bool {
        !self.key.is_empty()
    }
}

/// Resolves keys against a lang table.
pub trait Lang {
    fn get(&self, key: &str) -> Option<&str>;
}

/// A lang table backed by the parsed `lang/*.json` files.
#[derive(Clone, Debug, Default)]
pub struct MapLang {
    entries: std::collections::BTreeMap<String, String>,
}

impl MapLang {
    pub fn from_json(text: &str) -> Self {
        let mut entries = std::collections::BTreeMap::new();
        if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text)
        {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    entries.insert(k, s.to_string());
                }
            }
        }
        Self { entries }
    }

    /// Resolve a `Text`: the lang value when keyed and present, else
    /// the fallback (Java's behaviour for a missing key).
    pub fn resolve(&self, text: &Text) -> String {
        if text.is_keyed() {
            if let Some(v) = self.get(&text.key) {
                return v.to_string();
            }
        }
        text.fallback.clone()
    }
}

impl Lang for MapLang {
    fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }
}
