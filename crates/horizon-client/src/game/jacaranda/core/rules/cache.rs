//! Borrowed cache lookups; strings and level lists are only owned on insertion.

use std::sync::Arc;

use indexmap::{Equivalent, IndexMap};

use super::super::style::Style;
use super::{Choice, EnchantmentKey, EnchantmentLevels, ItemFacts, Palette};

const CAPACITY: usize = 4096;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) struct ColorsKey<I> {
    item: I,
    rarity: i32,
    glint: u32,
    texture: u32,
}

impl<'a> ColorsKey<&'a str> {
    pub fn new(facts: &'a (impl ItemFacts + ?Sized)) -> Self {
        Self {
            item: facts.id(),
            rarity: facts.rarity(),
            glint: facts.glint_color(),
            texture: facts.palette_color(),
        }
    }

    fn owned(self) -> ColorsKey<Arc<str>> {
        ColorsKey {
            item: Arc::from(self.item),
            rarity: self.rarity,
            glint: self.glint,
            texture: self.texture,
        }
    }
}

impl ColorsKey<Arc<str>> {
    fn borrowed(&self) -> ColorsKey<&str> {
        ColorsKey {
            item: &self.item,
            rarity: self.rarity,
            glint: self.glint,
            texture: self.texture,
        }
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) struct StackKey<I, E> {
    pub colors: ColorsKey<I>,
    enchanted: bool,
    glint: bool,
    enchantments: Option<EnchantmentKey<E>>,
}

type OwnedStackKey = StackKey<Arc<str>, Box<EnchantmentLevels>>;
type BorrowedStackKey<'a> = StackKey<&'a str, &'a EnchantmentLevels>;

impl<'a> BorrowedStackKey<'a> {
    pub fn new(
        facts: &'a (impl ItemFacts + ?Sized),
        colors: ColorsKey<&'a str>,
        by_enchantment: bool,
    ) -> Option<Self> {
        Some(Self {
            colors,
            enchanted: facts.enchanted(),
            glint: facts.glint(),
            enchantments: if by_enchantment {
                Some(facts.enchantment_key()?)
            } else {
                None
            },
        })
    }

    fn owned(self) -> OwnedStackKey {
        OwnedStackKey {
            colors: self.colors.owned(),
            enchanted: self.enchanted,
            glint: self.glint,
            enchantments: self.enchantments.map(|key| EnchantmentKey {
                applied: key.applied.into(),
                stored: key.stored.into(),
            }),
        }
    }
}

impl Equivalent<OwnedStackKey> for BorrowedStackKey<'_> {
    fn equivalent(&self, owned: &OwnedStackKey) -> bool {
        *self
            == StackKey {
                colors: owned.colors.borrowed(),
                enchanted: owned.enchanted,
                glint: owned.glint,
                enchantments: owned.enchantments.as_ref().map(|key| EnchantmentKey {
                    applied: &*key.applied,
                    stored: &*key.stored,
                }),
            }
    }
}

#[derive(Clone, Eq, Hash, PartialEq)]
struct AutoKey<I> {
    colors: ColorsKey<I>,
    base: I,
}

impl Equivalent<AutoKey<Arc<str>>> for AutoKey<&str> {
    fn equivalent(&self, owned: &AutoKey<Arc<str>>) -> bool {
        self.base == &*owned.base && self.colors == owned.colors.borrowed()
    }
}

#[derive(Default)]
pub(super) struct Cache {
    choices: IndexMap<OwnedStackKey, Choice>,
    painted: IndexMap<AutoKey<Arc<str>>, (Arc<Style>, Palette)>,
}

impl Cache {
    pub fn clear(&mut self) {
        self.choices.clear();
        self.painted.clear();
    }

    pub fn get(&self, key: &BorrowedStackKey<'_>) -> Option<Choice> {
        self.choices.get(key).cloned()
    }

    pub fn remember(&mut self, key: BorrowedStackKey<'_>, choice: &Choice) {
        if self.choices.len() >= CAPACITY {
            self.choices.clear();
        }
        self.choices.insert(key.owned(), choice.clone());
    }

    pub fn painted(
        &mut self,
        colors: ColorsKey<&str>,
        base: &Arc<str>,
        paint: impl FnOnce() -> (Style, Palette),
    ) -> (Arc<Style>, Palette) {
        let key = AutoKey {
            colors,
            base: &**base,
        };
        if let Some(hit) = self.painted.get(&key) {
            return hit.clone();
        }
        let (look, palette) = paint();
        if self.painted.len() >= CAPACITY {
            self.painted.clear();
        }
        let painted = (Arc::new(look), palette);
        self.painted.insert(
            AutoKey {
                colors: colors.owned(),
                base: base.clone(),
            },
            painted.clone(),
        );
        painted
    }
}
