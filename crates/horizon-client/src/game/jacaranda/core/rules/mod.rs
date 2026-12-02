//! Item queries, matching, automatic palettes and preset resolution.

mod auto_styler;
mod cache;
pub mod enchantments;
mod family;
mod presets;
mod resolver;
pub mod rune_colors;

pub use auto_styler::{AutoStyler, Palette};
pub use family::Family;
pub use presets::Presets;
pub use resolver::{Choice, Reason, ReasonKind, Resolver, Source};

use std::{borrow::Cow, sync::Arc};

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};

use super::{
    format::{choices, list_without_nulls, null_default},
    style::looks,
};

pub const COMMON: i32 = 0;
pub const UNCOMMON: i32 = 1;
pub const RARE: i32 = 2;
pub const EPIC: i32 = 3;
pub const GLINT_RAINBOW: u32 = 1;

pub type EnchantmentLevels = [(Arc<str>, u32)];

/// Structural fingerprint of the two enchantment components. A borrowed key
/// avoids assembling a sorted string just to look up a previously seen stack.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EnchantmentKey<L> {
    pub applied: L,
    pub stored: L,
}

pub trait ItemFacts {
    fn id(&self) -> &str;
    fn has_tag(&self, id: &str) -> bool;
    fn enchanted(&self) -> bool;
    fn glint(&self) -> bool;
    fn rarity(&self) -> i32;
    fn palette_color(&self) -> u32;

    fn has_enchantment(&self, _id: &str) -> bool {
        false
    }

    fn enchantment_level(&self, id: &str) -> i32 {
        i32::from(self.has_enchantment(id))
    }

    /// `None` means the facts do not supply a complete cache fingerprint.
    fn enchantment_key(&self) -> Option<EnchantmentKey<&EnchantmentLevels>> {
        None
    }

    fn glint_color(&self) -> u32 {
        0
    }

    fn namespace(&self) -> &str {
        self.id()
            .split_once(':')
            .map_or("minecraft", |(namespace, _)| namespace)
    }

    fn path(&self) -> &str {
        self.id()
            .split_once(':')
            .map_or(self.id(), |(_, path)| path)
    }
}

choices! {
    // The rule resolver tries kinds in this order before consulting fallbacks.
    #[repr(u8)]
    TargetKind, Item, "target_kind";
    Enchantment => ("ENCHANTMENT", "enchantment"),
    Item => ("ITEM", "item"),
    Tag => ("TAG", "tag"),
    Group => ("GROUP", "group"),
    Mod => ("MOD", "mod"),
    Any => ("ANY", "any"),
}

choices! {
    Condition, Always, "condition";
    Always => ("ALWAYS", "always"),
    Enchanted => ("ENCHANTED", "enchanted"),
    NotEnchanted => ("NOT_ENCHANTED", "not_enchanted"),
    Glint => ("GLINT", "glint"),
    UncommonUp => ("UNCOMMON_UP", "uncommon_up"),
    RareUp => ("RARE_UP", "rare_up"),
    Epic => ("EPIC", "epic"),
}

impl Condition {
    pub fn test(self, facts: &(impl ItemFacts + ?Sized)) -> bool {
        match self {
            Self::Always => true,
            Self::Enchanted => facts.enchanted(),
            Self::NotEnchanted => !facts.enchanted(),
            Self::Glint => facts.glint(),
            Self::UncommonUp => facts.rarity() >= UNCOMMON,
            Self::RareUp => facts.rarity() >= RARE,
            Self::Epic => facts.rarity() >= EPIC,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    pub enabled: bool,
    pub kind: TargetKind,
    #[serde(deserialize_with = "null_default")]
    pub target: String,
    pub when: Condition,
    #[serde(deserialize_with = "none_if_null")]
    pub look: String,
    pub item_colors: bool,
    pub level_min: i32,
    pub level_max: i32,
    #[serde(deserialize_with = "list_without_nulls")]
    pub items: Vec<String>,
    #[serde(deserialize_with = "list_without_nulls")]
    pub tags: Vec<String>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            enabled: true,
            kind: TargetKind::Item,
            target: String::new(),
            when: Condition::Always,
            look: looks::DEFAULT.into(),
            item_colors: false,
            level_min: 0,
            level_max: 0,
            items: Vec::new(),
            tags: Vec::new(),
        }
    }
}

impl Rule {
    pub fn covers(
        &self,
        facts: &(impl ItemFacts + ?Sized),
        groups: &IndexMap<String, Group>,
    ) -> bool {
        let target = self.target.trim();
        match self.kind {
            TargetKind::Item => item_matches(target, facts.id()),
            TargetKind::Tag => !target.is_empty() && facts.has_tag(unmark_tag(target)),
            TargetKind::Group => groups
                .get(target)
                .is_some_and(|group| group.contains(facts)),
            TargetKind::Mod => target == facts.namespace(),
            TargetKind::Any => true,
            TargetKind::Enchantment => self
                .enchantment_target()
                .is_some_and(|id| self.covers_enchantment(facts, &id)),
        }
    }

    fn enchantment_target(&self) -> Option<Cow<'_, str>> {
        let target = self.target.trim();
        if target.is_empty() {
            None
        } else if target.contains(':') {
            Some(Cow::Borrowed(target))
        } else {
            Some(Cow::Owned(format!("minecraft:{target}")))
        }
    }

    fn covers_enchantment(&self, facts: &(impl ItemFacts + ?Sized), id: &str) -> bool {
        let level = facts.enchantment_level(id);
        level >= self.level_min.max(1)
            && (self.level_max <= 0 || level <= self.level_max)
            && (!self.scoped()
                || self.items.iter().any(|item| item_matches(item, facts.id()))
                || self
                    .tags
                    .iter()
                    .any(|tag| !tag.is_empty() && facts.has_tag(unmark_tag(tag))))
    }

    pub fn scoped(&self) -> bool {
        !(self.items.is_empty() && self.tags.is_empty())
    }

    pub fn leveled(&self) -> bool {
        self.level_min > 0 || self.level_max > 0
    }

    pub fn specificity(&self) -> u8 {
        let scope = if !self.items.is_empty() {
            8
        } else if !self.tags.is_empty() {
            4
        } else {
            0
        };
        let level = if self.level_min > 0 && self.level_min == self.level_max {
            2
        } else {
            u8::from(self.leveled())
        };
        scope + level
    }

    pub(super) fn fix(&mut self) {
        self.items.retain(|id| !id.trim().is_empty());
        self.tags.retain(|tag| !tag.trim().is_empty());
        self.level_min = self.level_min.clamp(0, 255);
        self.level_max = self.level_max.clamp(0, 255);
        if self.level_max != 0 {
            self.level_max = self.level_max.max(self.level_min);
        }
    }
}

fn none_if_null<'de, D: Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(de)?.unwrap_or_else(|| looks::NONE.into()))
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "list_without_nulls")]
    pub items: Vec<String>,
    #[serde(deserialize_with = "list_without_nulls")]
    pub tags: Vec<String>,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            name: "New group".into(),
            items: Vec::new(),
            tags: Vec::new(),
        }
    }
}

impl Group {
    pub fn contains(&self, facts: &(impl ItemFacts + ?Sized)) -> bool {
        self.items.iter().any(|item| item == facts.id())
            || self.tags.iter().any(|tag| facts.has_tag(unmark_tag(tag)))
    }

    pub(super) fn fix(&mut self) {
        if self.name.trim().is_empty() {
            self.name = "Group".into();
        }
    }
}

fn item_matches(target: &str, id: &str) -> bool {
    target == id || (!target.contains(':') && id.strip_prefix("minecraft:") == Some(target))
}

fn unmark_tag(tag: &str) -> &str {
    tag.strip_prefix('#').unwrap_or(tag)
}

#[cfg(test)]
mod tests;
