//! Reads item facts from the same stack and item registry that Starling renders.

use std::sync::Arc;

use horizon_items::{
    enchant::ItemProps,
    item_data::Trim,
    items::{ItemStack, Items},
    properties::rarity_component,
};

use super::core::rules::{
    COMMON, EPIC, EnchantmentKey, EnchantmentLevels, ItemFacts, RARE, UNCOMMON,
};

pub struct StackFacts<'a> {
    stack: &'a ItemStack,
    items: &'a Items,
    defaults: Option<&'a ItemProps>,
    force_enchanted: bool,
    palette: u32,
    glint_color: u32,
}

impl<'a> StackFacts<'a> {
    pub fn new(stack: &'a ItemStack, items: &'a Items) -> Self {
        Self {
            stack,
            items,
            defaults: items.enchantments.props(&stack.item),
            force_enchanted: false,
            palette: 0,
            glint_color: 0,
        }
    }

    /// Preview foil is not an applied or stored enchantment.
    pub fn for_preview(mut self, enchanted: bool) -> Self {
        self.force_enchanted = enchanted;
        self
    }

    /// Texture-derived palette and optional rune color supplied by a visual caller.
    pub fn with_colors(mut self, palette: u32, glint_color: u32) -> Self {
        self.palette = palette;
        self.glint_color = glint_color;
        self
    }

    /// Borrow both trim holders, including inline materials and patterns.
    pub fn trim(&self) -> Option<&'a Trim> {
        self.stack.data()?.trim.as_ref()
    }
}

impl ItemFacts for StackFacts<'_> {
    fn id(&self) -> &str {
        &self.stack.item
    }

    fn has_tag(&self, id: &str) -> bool {
        self.items.item_in_tag(id, self.id())
    }

    fn enchanted(&self) -> bool {
        self.force_enchanted || self.stack.has_any_enchantments()
    }

    fn glint(&self) -> bool {
        self.force_enchanted
            || self
                .stack
                .has_foil(self.defaults.and_then(|props| props.glint))
    }

    fn rarity(&self) -> i32 {
        // Jacaranda uses the raw rarity component, not the tooltip upgrade.
        match rarity_component(self.stack, self.defaults.map_or("common", |p| &p.rarity)) {
            "epic" => EPIC,
            "rare" => RARE,
            "uncommon" => UNCOMMON,
            _ => COMMON,
        }
    }

    fn has_enchantment(&self, id: &str) -> bool {
        self.enchantment_level(id) > 0
    }

    fn enchantment_level(&self, id: &str) -> i32 {
        self.stack
            .enchantments()
            .iter()
            .chain(self.stack.stored_enchantments())
            .filter(|(name, _)| &**name == id)
            .map(|(_, level)| (*level).clamp(1, i32::MAX as u32) as i32)
            .max()
            .unwrap_or(0)
    }

    fn enchantment_key(&self) -> Option<EnchantmentKey<&EnchantmentLevels>> {
        Some(EnchantmentKey {
            applied: self.stack.enchantments(),
            stored: self.stack.stored_enchantments(),
        })
    }

    fn glint_color(&self) -> u32 {
        self.glint_color
    }

    fn palette_color(&self) -> u32 {
        self.palette
    }
}

/// The facts of a stack the caller owns. `Platform::facts` hands a boxed
/// value over, so nothing in it may borrow the caller: this keeps the stack
/// and the registry it reads alive for as long as the screen asks.
pub struct OwnedFacts {
    stack: ItemStack,
    items: Arc<crate::game::Resources>,
    enchanted: bool,
}

impl OwnedFacts {
    pub fn new(stack: ItemStack, items: Arc<crate::game::Resources>, enchanted: bool) -> Self {
        Self {
            stack,
            items,
            enchanted,
        }
    }

    /// The borrow the reads share: the same facts a caller who owns the stack
    /// itself reads with [`StackFacts`].
    fn read(&self) -> StackFacts<'_> {
        StackFacts::new(&self.stack, self.items.items()).for_preview(self.enchanted)
    }
}

impl ItemFacts for OwnedFacts {
    fn id(&self) -> &str {
        &self.stack.item
    }

    fn has_tag(&self, id: &str) -> bool {
        self.read().has_tag(id)
    }

    fn enchanted(&self) -> bool {
        self.read().enchanted()
    }

    fn glint(&self) -> bool {
        self.read().glint()
    }

    fn rarity(&self) -> i32 {
        self.read().rarity()
    }

    fn palette_color(&self) -> u32 {
        self.read().palette_color()
    }

    fn has_enchantment(&self, id: &str) -> bool {
        self.read().has_enchantment(id)
    }

    fn enchantment_level(&self, id: &str) -> i32 {
        self.read().enchantment_level(id)
    }

    fn enchantment_key(&self) -> Option<EnchantmentKey<&EnchantmentLevels>> {
        Some(EnchantmentKey {
            applied: self.stack.enchantments(),
            stored: self.stack.stored_enchantments(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Arc};

    use horizon_items::{
        item_data::trim::{Holder, Pattern},
        items::TagRegistry,
    };

    use super::super::core::{
        config::JacarandaConfig,
        rules::{Resolver, Rule, TargetKind},
    };
    use super::*;

    #[test]
    fn resolver_reads_stack_components_and_loaded_item_tags() {
        let mut items = Items::empty();
        items.set_tags(
            TagRegistry::Item,
            HashMap::from([(
                "minecraft:chest_armor".into(),
                vec!["minecraft:diamond_chestplate".into()],
            )]),
        );
        Arc::make_mut(&mut items.enchantments).props.insert(
            "minecraft:diamond_chestplate".into(),
            ItemProps {
                glint: Some(true),
                rarity: "uncommon".into(),
                ..ItemProps::default()
            },
        );
        let mut stack = ItemStack {
            item: "minecraft:diamond_chestplate".into(),
            count: 1,
            damage: 0,
            extra: None,
        };
        let facts = StackFacts::new(&stack, &items);
        assert!(facts.glint());
        assert!(!facts.enchanted());
        assert_eq!(facts.rarity(), UNCOMMON);
        assert_eq!(
            facts
                .for_preview(true)
                .enchantment_level("minecraft:protection"),
            0
        );

        let data = stack.data_mut();
        data.enchantments = vec![("minecraft:protection".into(), 1)];
        data.stored_enchantments = vec![("minecraft:protection".into(), 4)];
        data.trim = Some((
            "minecraft:gold".into(),
            Holder::Direct(Pattern {
                asset_id: "custom:bands".into(),
                description: horizon_core::nbt::Tag::String("Bands".into()),
                decal: true,
            }),
        ));
        data.set_other(
            "minecraft:enchantment_glint_override",
            Some(horizon_core::nbt::Tag::Byte(0)),
        );
        data.set_other(
            "minecraft:rarity",
            Some(horizon_core::nbt::Tag::String("rare".into())),
        );
        let facts = StackFacts::new(&stack, &items);
        assert!(facts.enchanted());
        assert!(!facts.glint());
        assert_eq!(facts.rarity(), RARE);
        assert!(
            matches!(facts.trim(), Some((Holder::Named(material), Holder::Direct(pattern)))
            if &**material == "minecraft:gold" && &*pattern.asset_id == "custom:bands" && pattern.decal)
        );
        let mut config = JacarandaConfig::defaults();
        config.rules.push(Rule {
            kind: TargetKind::Enchantment,
            target: "protection".into(),
            level_min: 4,
            level_max: 4,
            tags: vec!["#chest_armor".into()],
            look: "radiant".into(),
            ..Rule::default()
        });
        assert_eq!(Resolver::new(config).choose(&facts).look_id(), "radiant");
    }
}
