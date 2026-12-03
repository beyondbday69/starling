//! `Mod.java`: what the menu knows about one mod.

use std::collections::BTreeSet;

/// `Mod.Badge`. Colours are `0xAARRGGBB`: fill, then outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Badge {
    Library,
    Client,
    Deprecated,
    Patchwork,
    Modpack,
    Minecraft,
}

impl Badge {
    /// The lang key of the badge's label.
    pub fn key(self) -> &'static str {
        match self {
            Badge::Library => "modmenu.badge.library",
            Badge::Client => "modmenu.badge.clientsideOnly",
            Badge::Deprecated => "modmenu.badge.deprecated",
            Badge::Patchwork => "modmenu.badge.forge",
            Badge::Modpack => "modmenu.badge.modpack",
            Badge::Minecraft => "modmenu.badge.minecraft",
        }
    }

    /// The English label, for a game with no translation of the key.
    pub fn fallback(self) -> &'static str {
        match self {
            Badge::Library => "Library",
            Badge::Client => "Client",
            Badge::Deprecated => "Deprecated",
            Badge::Patchwork => "Forge",
            Badge::Modpack => "Modpack",
            Badge::Minecraft => "Minecraft",
        }
    }

    pub fn fill(self) -> u32 {
        match self {
            Badge::Library => 0xFF10_7454,
            Badge::Client => 0xFF2B_4B7C,
            Badge::Deprecated => 0xFF84_1426,
            Badge::Patchwork => 0xFF1F_2D42,
            Badge::Modpack => 0xFF7A_2B7C,
            Badge::Minecraft => 0xFF6F_6C6A,
        }
    }

    pub fn outline(self) -> u32 {
        match self {
            Badge::Library => 0xFF09_3929,
            Badge::Client => 0xFF0E_2A55,
            Badge::Deprecated => 0xFF53_0C17,
            Badge::Patchwork => 0xFF10_1721,
            Badge::Modpack => 0xFF51_0D54,
            Badge::Minecraft => 0xFF4F_4C4B,
        }
    }

    /// The word a `badges` metadata entry uses (`library`, `deprecated`).
    pub fn from_metadata(word: &str) -> Option<Badge> {
        match word {
            "library" => Some(Badge::Library),
            "deprecated" => Some(Badge::Deprecated),
            _ => None,
        }
    }
}

/// Where a mod comes from in Starling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// A native mod, compiled into the game.
    Native,
    /// A content mod (`.hmod`).
    Content,
    /// The game itself.
    Game,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    /// The name as the player's language has it (`modmenu.nameTranslation.<id>`), else `name`.
    pub translated_name: String,
    pub version: String,
    pub summary: String,
    pub description: String,
    pub authors: Vec<String>,
    pub badges: BTreeSet<Badge>,
    /// The id of the mod this one is a part of.
    pub parent: Option<String>,
    pub website: Option<String>,
    pub issues: Option<String>,
    pub source: Source,
    pub hidden: bool,
    pub has_update: bool,
    pub has_config: bool,
    /// Why it is not running, when it failed.
    pub problem: Option<String>,
}

impl ModInfo {
    pub fn new(id: &str, name: &str, version: &str, source: Source) -> Self {
        ModInfo {
            id: id.to_owned(),
            name: name.to_owned(),
            translated_name: name.to_owned(),
            version: version.to_owned(),
            summary: String::new(),
            description: String::new(),
            authors: Vec::new(),
            badges: BTreeSet::new(),
            parent: None,
            website: None,
            issues: None,
            source,
            hidden: false,
            has_update: false,
            has_config: false,
            problem: None,
        }
    }

    pub fn is_library(&self) -> bool {
        self.badges.contains(&Badge::Library)
    }
}

/// Splits Starling's `Name 1.0` row title into a name and a version: the version is the
/// last word when it starts with a digit (or `v` and a digit).
pub fn split_title(title: &str) -> (String, String) {
    if let Some((name, last)) = title.rsplit_once(' ') {
        let digits = last.strip_prefix('v').unwrap_or(last);
        if digits.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return (name.trim().to_owned(), last.to_owned());
        }
    }
    (title.trim().to_owned(), String::new())
}

/// The first sentence of a description, as the summary under a mod's name.
pub fn summary_of(description: &str) -> String {
    let first = description.lines().next().unwrap_or("").trim();
    match first.find(". ") {
        Some(i) => first[..=i].to_owned(),
        None => first.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_split_into_name_and_version() {
        assert_eq!(
            split_title("Wrench 0.1.0"),
            ("Wrench".into(), "0.1.0".into())
        );
        assert_eq!(
            split_title("Mod Menu v2.5"),
            ("Mod Menu".into(), "v2.5".into())
        );
        assert_eq!(
            split_title("Just A Name"),
            ("Just A Name".into(), String::new())
        );
        assert_eq!(split_title("solo"), ("solo".into(), String::new()));
    }

    #[test]
    fn summary_is_the_first_sentence() {
        assert_eq!(
            summary_of("Adds a thing. It also does more."),
            "Adds a thing."
        );
        assert_eq!(summary_of("No full stop"), "No full stop");
        assert_eq!(summary_of("First line\nSecond"), "First line");
        assert_eq!(summary_of(""), "");
    }

    #[test]
    fn metadata_words_map_to_badges() {
        assert_eq!(Badge::from_metadata("library"), Some(Badge::Library));
        assert_eq!(Badge::from_metadata("client"), None);
    }
}
