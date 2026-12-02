//! Resolves a look once per item signature and per configuration generation.

use std::{cmp::Reverse, sync::Arc};

use indexmap::IndexMap;

use super::super::{
    config::JacarandaConfig,
    style::{Style, looks},
};
use super::{
    AutoStyler, ItemFacts, Palette, Presets, TargetKind,
    cache::{Cache, ColorsKey, StackKey},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Rule,
    Preset,
    EnchantedColors,
    Rare,
    Family,
    Enchanted,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReasonKind {
    Rule(TargetKind),
    EnchantedGlint,
    EnchantedItemColors,
    Enchanted,
    Rare,
    Family,
    None,
}

impl ReasonKind {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Rule(_) => "jacaranda.reason.rule",
            Self::EnchantedGlint => "jacaranda.reason.enchanted_glint",
            Self::EnchantedItemColors => "jacaranda.reason.enchanted_item_colors",
            Self::Enchanted => "jacaranda.reason.enchanted",
            Self::Rare => "jacaranda.reason.rare",
            Self::Family => "jacaranda.reason.family",
            Self::None => "jacaranda.reason.none",
        }
    }
}

/// Retains the arguments as data so a translated UI can compose the message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reason {
    pub kind: ReasonKind,
    pub missing_look: Option<Arc<str>>,
    pub preset: Option<Arc<str>>,
}

impl From<ReasonKind> for Reason {
    fn from(kind: ReasonKind) -> Self {
        Self {
            kind,
            missing_look: None,
            preset: None,
        }
    }
}

#[derive(Clone, Debug)]
enum LookId {
    None,
    Auto,
    Saved(Arc<str>),
}

#[derive(Clone, Debug)]
pub struct Choice {
    id: LookId,
    pub look: Option<Arc<Style>>,
    pub reason: Reason,
    pub source: Source,
    /// Index in the current configuration's original rule order.
    pub rule_index: Option<usize>,
    pub palette: Option<Palette>,
}

impl Choice {
    pub fn look_id(&self) -> &str {
        match &self.id {
            LookId::None => looks::NONE,
            LookId::Auto => looks::AUTO,
            LookId::Saved(id) => id,
        }
    }

    fn nothing(reason: ReasonKind) -> Self {
        Self {
            id: LookId::None,
            look: None,
            reason: reason.into(),
            source: Source::None,
            rule_index: None,
            palette: None,
        }
    }

    fn saved(id: &Arc<str>, look: &Arc<Style>, reason: ReasonKind, source: Source) -> Self {
        Self {
            id: LookId::Saved(id.clone()),
            look: Some(look.clone()),
            source,
            ..Self::nothing(reason)
        }
    }
}

pub struct Resolver {
    rules: Decisions,
    presets: Option<Presets>,
    cache: Cache,
}

impl Resolver {
    pub fn new(config: JacarandaConfig) -> Self {
        Self {
            rules: Decisions::new(config),
            presets: None,
            cache: Cache::default(),
        }
    }

    pub fn with_presets(mut self, presets: Presets) -> Self {
        self.presets = Some(presets);
        self.invalidate();
        self
    }

    pub fn config(&self) -> &JacarandaConfig {
        &self.rules.config
    }

    pub fn set_config(&mut self, config: JacarandaConfig) {
        self.rules = Decisions::new(config);
        self.invalidate();
    }

    pub fn presets(&mut self) -> Option<&mut Presets> {
        self.presets.as_mut()
    }

    /// Call after tag reloads (tag membership is stable per item within a
    /// generation), or to re-read preset files and clear cached misses.
    pub fn invalidate(&mut self) {
        self.cache.clear();
        if let Some(presets) = &mut self.presets {
            presets.forget();
        }
    }

    pub fn look_for(&mut self, facts: &(impl ItemFacts + ?Sized)) -> Option<Arc<Style>> {
        self.choose(facts).look
    }

    pub fn choose(&mut self, facts: &(impl ItemFacts + ?Sized)) -> Choice {
        if !self.rules.config.enabled {
            return Choice::nothing(ReasonKind::None);
        }
        let colors = ColorsKey::new(facts);
        // A layer can match on enchantment levels even if there are no local
        // enchantment rules. Its files are still opened only when in scope.
        let by_enchantment =
            self.rules.by_enchantment || (self.presets.is_some() && self.rules.has_layers);
        let key = StackKey::new(facts, colors, by_enchantment);
        if let Some(hit) = key.as_ref().and_then(|key| self.cache.get(key)) {
            return hit;
        }
        let mut choice = self.rules.decide(facts, colors, &mut self.cache);
        if let Some(presets) = &mut self.presets {
            choice = presets.over(&self.rules.config.presets, facts, choice);
        }
        if let Some(key) = key {
            self.cache.remember(key, &choice);
        }
        choice
    }
}

struct PreparedRule {
    index: usize,
    enchantment: Option<String>,
}

struct Decisions {
    config: JacarandaConfig,
    looks: IndexMap<Arc<str>, Arc<Style>>,
    auto: (Arc<str>, Arc<Style>),
    order: Vec<PreparedRule>,
    by_enchantment: bool,
    has_layers: bool,
}

impl Decisions {
    fn new(config: JacarandaConfig) -> Self {
        let looks: IndexMap<Arc<str>, Arc<Style>> = config
            .looks
            .iter()
            .map(|(id, look)| (Arc::from(id.as_str()), Arc::new(look.clone())))
            .collect();
        let auto = looks.get_key_value(config.auto.base.as_str()).map_or_else(
            || {
                (
                    Arc::from(config.auto.base.as_str()),
                    Arc::new(looks::auto_base()),
                )
            },
            |(id, look)| (id.clone(), look.clone()),
        );
        let mut order: Vec<_> = config
            .rules
            .iter()
            .enumerate()
            .filter(|(_, rule)| rule.enabled)
            .map(|(index, rule)| PreparedRule {
                index,
                enchantment: (rule.kind == TargetKind::Enchantment)
                    .then(|| rule.enchantment_target().map(|id| id.into_owned()))
                    .flatten(),
            })
            .collect();
        order.sort_by_key(|entry| {
            let rule = &config.rules[entry.index];
            let specificity = if rule.kind == TargetKind::Enchantment {
                rule.specificity()
            } else {
                0
            };
            (rule.kind as u8, Reverse(specificity))
        });
        let by_enchantment = order.iter().any(|entry| entry.enchantment.is_some());
        let has_layers = config.presets.iter().any(|layer| layer.enabled);
        Self {
            config,
            looks,
            auto,
            order,
            by_enchantment,
            has_layers,
        }
    }

    fn decide(
        &self,
        facts: &(impl ItemFacts + ?Sized),
        colors: ColorsKey<&str>,
        cache: &mut Cache,
    ) -> Choice {
        for entry in &self.order {
            let rule = &self.config.rules[entry.index];
            let matches = if rule.kind == TargetKind::Enchantment {
                entry
                    .enchantment
                    .as_ref()
                    .is_some_and(|id| rule.covers_enchantment(facts, id))
            } else {
                rule.covers(facts, &self.config.groups)
            };
            if !matches || !rule.when.test(facts) {
                continue;
            }
            let reason = ReasonKind::Rule(rule.kind);
            let mut choice = if rule.look == looks::AUTO {
                self.auto_choice(facts, colors, cache, reason, Source::Rule)
            } else {
                let mut choice = self.named(&rule.look, reason);
                if rule.item_colors
                    && let (LookId::Saved(id), Some(look)) = (&choice.id, &choice.look)
                {
                    let (look, palette) = self.paint(facts, colors, cache, id, look);
                    choice.look = Some(look);
                    choice.palette = Some(palette);
                }
                choice
            };
            choice.source = Source::Rule;
            choice.rule_index = Some(entry.index);
            return choice;
        }

        let enchanted = facts.enchanted();
        let enchanted_like = enchanted || (!self.config.only_real_enchantments && facts.glint());
        let runed = facts.glint_color() != 0;
        let auto = &self.config.auto;
        let enchanted_look = self
            .looks
            .get_key_value(self.config.enchanted_look.as_str());
        if let Some((id, look)) = enchanted_look {
            if enchanted_like && (auto.smart_enchanted || runed) {
                let (look, palette) = self.paint(facts, colors, cache, id, look);
                let reason = if runed {
                    ReasonKind::EnchantedGlint
                } else {
                    ReasonKind::EnchantedItemColors
                };
                return painted_choice(look, palette, reason, Source::EnchantedColors);
            }
            if enchanted {
                return Choice::saved(id, look, ReasonKind::Enchanted, Source::Enchanted);
            }
        }
        if auto.rare_items && facts.rarity() >= auto.min_rarity {
            return self.auto_choice(facts, colors, cache, ReasonKind::Rare, Source::Rare);
        }
        if auto.families && AutoStyler::family_of(facts, auto).is_some() {
            return self.auto_choice(facts, colors, cache, ReasonKind::Family, Source::Family);
        }
        if enchanted_like && let Some((id, look)) = enchanted_look {
            return Choice::saved(id, look, ReasonKind::Enchanted, Source::Enchanted);
        }
        Choice::nothing(ReasonKind::None)
    }

    fn named(&self, id: &str, reason: ReasonKind) -> Choice {
        if id.is_empty() || id == looks::NONE {
            return Choice::nothing(reason);
        }
        if let Some((id, look)) = self.looks.get_key_value(id) {
            return Choice::saved(id, look, reason, Source::None);
        }
        let mut fallback = self
            .looks
            .get_key_value(self.config.enchanted_look.as_str())
            .map_or_else(
                || Choice::nothing(reason),
                |(id, look)| Choice::saved(id, look, reason, Source::Enchanted),
            );
        fallback.reason.missing_look = Some(Arc::from(id));
        fallback
    }

    fn auto_choice(
        &self,
        facts: &(impl ItemFacts + ?Sized),
        colors: ColorsKey<&str>,
        cache: &mut Cache,
        reason: ReasonKind,
        source: Source,
    ) -> Choice {
        let (id, base) = &self.auto;
        let (look, palette) = self.paint(facts, colors, cache, id, base);
        painted_choice(look, palette, reason, source)
    }

    fn paint(
        &self,
        facts: &(impl ItemFacts + ?Sized),
        colors: ColorsKey<&str>,
        cache: &mut Cache,
        id: &Arc<str>,
        base: &Style,
    ) -> (Arc<Style>, Palette) {
        cache.painted(colors, id, || {
            AutoStyler::look_for(facts, base, &self.config.auto)
        })
    }
}

fn painted_choice(
    look: Arc<Style>,
    palette: Palette,
    reason: ReasonKind,
    source: Source,
) -> Choice {
    Choice {
        id: LookId::Auto,
        look: Some(look),
        palette: Some(palette),
        source,
        ..Choice::nothing(reason)
    }
}
