//! Port of `punchy.client.bedrockitems.ItemVariants`: definition
//! variant selection — a definition may carry variant blocks
//! (`axol_variants`, `enchantment_variants`, biome variants in the
//! Java file) that swap geometry/texture/clips for a stack. The
//! port resolves the variant by the same precedence Java uses:
//! an explicit variant named by the stack's data wins, then the
//! enchantment variant, then the default (the definition itself).

/// What a variant overrides; `None` fields keep the definition's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemVariant {
    pub name: String,
    pub geo: Option<String>,
    pub texture: Option<String>,
    pub animation_file: Option<String>,
}

/// The variant tables of one definition.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemVariants {
    pub variants: Vec<ItemVariant>,
    pub enchantment_variant: Option<String>,
}

impl ItemVariants {
    pub fn by_name(&self, name: &str) -> Option<&ItemVariant> {
        self.variants.iter().find(|variant| variant.name == name)
    }

    /// Resolve the active variant name for a stack: an explicit
    /// variant name first, then the enchantment variant when the
    /// stack is enchanted, else `None` (the base definition).
    pub fn resolve(&self, explicit: Option<&str>, enchanted: bool) -> Option<&ItemVariant> {
        if let Some(name) = explicit
            && let Some(variant) = self.by_name(name)
        {
            return Some(variant);
        }
        if enchanted && let Some(name) = &self.enchantment_variant {
            return self.by_name(name);
        }
        None
    }
}
