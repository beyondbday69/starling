//! The screen's own state: what is selected, what the config now says, and the
//! edits a page may make to it.

use std::collections::HashMap;
use std::path::PathBuf;

use indexmap::IndexMap;

use super::super::{
    config::{ConfigIo, JacarandaConfig},
    rules::{AutoStyler, Condition, Group, ItemFacts, Resolver, Rule, TargetKind, enchantments},
    style::{Style, looks},
};
use super::add_popup::AddPopup;
use super::effects_page::EffectsPage;
use super::gfx::Gfx;
use super::list_pane::ListPane;
use super::paint;
use super::platform::Platform;
use super::popups::ConfirmPopup;
use super::preview::{Preview, View};
use super::settings_page::SettingsPage;
use super::theme::{self, theme};
use super::trims_page::TrimsPage;
use super::ui::{Popup, Ui};

const PRESET_IDS: [&str; 10] = [
    "jacaranda",
    "minimal",
    "radiant",
    "classic_glint",
    "bedrock",
    "arcane",
    "ember",
    "frost",
    "prism",
    "soft_halo",
];

pub(crate) const ENCHANTED_EXAMPLES: [&str; 6] = [
    "minecraft:diamond_sword",
    "minecraft:diamond_pickaxe",
    "minecraft:bow",
    "minecraft:trident",
    "minecraft:netherite_chestplate",
    "minecraft:enchanted_book",
];

pub(crate) const RARE_EXAMPLES: [&str; 7] = [
    "minecraft:totem_of_undying",
    "minecraft:golden_apple",
    "minecraft:enchanted_golden_apple",
    "minecraft:nether_star",
    "minecraft:heart_of_the_sea",
    "minecraft:elytra",
    "minecraft:dragon_egg",
];

pub(crate) const ARMOR_KINDS: [(TargetKind, &str, &str); 5] = [
    (TargetKind::Tag, "minecraft:head_armor", "Helmets"),
    (TargetKind::Tag, "minecraft:chest_armor", "Chestplates"),
    (TargetKind::Tag, "minecraft:leg_armor", "Leggings"),
    (TargetKind::Tag, "minecraft:foot_armor", "Boots"),
    (TargetKind::Item, "minecraft:elytra", "Elytra"),
];

/// The two rows that are not rules, and the rows that are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Enchanted,
    Rare,
    Rule,
    Armor,
}

/// One row of the list: a built-in row, a rule of the player's, or an armor
/// kind that has no rule of its own yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Entry {
    EnchantedItems,
    RareItems,
    Rule(usize),
    Armor(usize),
}

impl Entry {
    pub fn of(rule: usize) -> Self {
        Self::Rule(rule)
    }

    pub fn kind(self) -> Kind {
        match self {
            Self::EnchantedItems => Kind::Enchanted,
            Self::RareItems => Kind::Rare,
            Self::Rule(_) => Kind::Rule,
            Self::Armor(_) => Kind::Armor,
        }
    }

    pub fn rule_index(self) -> Option<usize> {
        match self {
            Self::Rule(index) => Some(index),
            _ => None,
        }
    }

    pub fn armor_slot(self) -> Option<usize> {
        match self {
            Self::Armor(slot) => Some(slot),
            _ => None,
        }
    }
}

pub struct JacarandaApp {
    platform: Box<dyn Platform>,
    pub ui: Ui,
    pub config: JacarandaConfig,
    pub preview: Preview,
    pub options: bool,
    pub armor: bool,
    pub trims: bool,
    selected: Entry,
    example: usize,
    resolver: Resolver,
    dirty: bool,
    closing: bool,
    edits: i32,
    enchanted_before: String,
    presets: IndexMap<String, Style>,
    auto_looks: HashMap<String, Style>,
    auto_looks_at: i32,
    preset_of: Option<String>,
    preset_at: i32,
    preset_key: String,
    list: ListPane,
    effects: EffectsPage,
    settings: SettingsPage,
    pub(crate) popups: Vec<Box<dyn Popup>>,
    pub(crate) opening: Vec<Box<dyn Popup>>,
}

impl JacarandaApp {
    pub fn new(platform: Box<dyn Platform>, current: JacarandaConfig) -> Self {
        let config = current.copy();
        let resolver = Resolver::new(config.clone());
        let preview = Preview {
            config: Some(config.clone()),
            ..Default::default()
        };
        let mut presets = IndexMap::new();
        let all = looks::built_ins();
        for id in PRESET_IDS {
            if let Some(style) = all.get(id) {
                presets.insert(id.to_string(), style.clone());
            }
        }
        let mut auto = looks::auto_base();
        auto.name = "Automatic".into();
        presets.insert(looks::AUTO_BASE.into(), auto);
        let enchanted_before = if config.enchanted_look.is_empty() {
            looks::DEFAULT.to_string()
        } else {
            config.enchanted_look.clone()
        };
        let mut app = Self {
            platform,
            ui: Ui::new(),
            config,
            preview,
            options: false,
            armor: false,
            trims: false,
            selected: Entry::EnchantedItems,
            example: 0,
            resolver,
            dirty: false,
            closing: false,
            edits: 0,
            enchanted_before,
            presets,
            auto_looks: HashMap::new(),
            auto_looks_at: -1,
            preset_of: None,
            preset_at: -1,
            preset_key: String::new(),
            list: ListPane::new(),
            effects: EffectsPage::new(),
            settings: SettingsPage::new(),
            popups: Vec::new(),
            opening: Vec::new(),
        };
        app.select(Entry::EnchantedItems);
        theme::set_dark(app.dark_remembered());
        app
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    fn screen_file(&self) -> Option<PathBuf> {
        self.platform
            .config_dir()
            .map(|dir| dir.join("screen.properties"))
    }

    fn dark_remembered(&self) -> bool {
        let Some(file) = self.screen_file() else {
            return false;
        };
        let Ok(text) = std::fs::read_to_string(&file) else {
            return false;
        };
        text.lines().any(|line| line.trim() == "theme=dark")
    }

    pub fn set_dark(&self, on: bool) {
        theme::set_dark(on);
        if let Some(file) = self.screen_file() {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(
                &file,
                format!(
                    "# The Jacaranda screen's own choices.\ntheme={}\n",
                    if on { "dark" } else { "light" }
                ),
            );
        }
    }

    pub fn changed(&mut self) {
        self.dirty = true;
        self.edits += 1;
        self.sync_resolver();
    }

    fn sync_resolver(&mut self) {
        self.resolver.set_config(self.config.clone());
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn resolver(&mut self) -> &mut Resolver {
        &mut self.resolver
    }

    pub fn rule(&self, index: usize) -> Option<&Rule> {
        self.config.rules.get(index)
    }

    fn rule_mut(&mut self, index: usize) -> Option<&mut Rule> {
        self.config.rules.get_mut(index)
    }

    pub fn rule_of(&self, entry: Entry) -> Option<&Rule> {
        entry.rule_index().and_then(|index| self.rule(index))
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut out = vec![Entry::EnchantedItems, Entry::RareItems];
        for kind in TargetKind::VALUES {
            for (index, rule) in self.config.rules.iter().enumerate() {
                if rule.kind == *kind {
                    out.push(Entry::of(index));
                }
            }
        }
        out
    }

    pub fn armor_entries(&self) -> Vec<Entry> {
        (0..ARMOR_KINDS.len())
            .map(|slot| match self.armor_rule(slot) {
                Some(index) => Entry::of(index),
                None => Entry::Armor(slot),
            })
            .collect()
    }

    fn armor_rule(&self, slot: usize) -> Option<usize> {
        let (kind, target, _) = ARMOR_KINDS[slot];
        self.config
            .rules
            .iter()
            .position(|rule| rule.kind == kind && rule.target == target)
    }

    pub fn armor_kind(&self, entry: Entry) -> i32 {
        let Some(rule) = self.rule_of(entry) else {
            return -1;
        };
        ARMOR_KINDS
            .iter()
            .position(|(kind, target, _)| rule.kind == *kind && rule.target == *target)
            .map_or(-1, |slot| slot as i32)
    }

    pub fn set_armor(&mut self, on: bool) {
        if self.armor != on || self.options {
            self.armor = on;
            self.options = false;
            self.preview.view = if on { View::Worn } else { View::Hand };
            let next = if on {
                self.armor_entries()
                    .first()
                    .copied()
                    .unwrap_or(Entry::EnchantedItems)
            } else {
                Entry::EnchantedItems
            };
            self.select(next);
        }
    }

    pub fn selected(&mut self) -> Entry {
        if self.selected.kind() == Kind::Rule && !self.contains_rule(self.selected) {
            let next = if self.armor {
                self.armor_entries()
                    .first()
                    .copied()
                    .unwrap_or(Entry::EnchantedItems)
            } else {
                Entry::EnchantedItems
            };
            self.select(next);
        } else if self.selected.kind() == Kind::Armor {
            let slot = self.selected.armor_slot().unwrap_or(0);
            if let Some(own) = self.armor_rule(slot) {
                self.selected = Entry::of(own);
            }
        }
        self.selected
    }

    fn contains_rule(&self, entry: Entry) -> bool {
        entry
            .rule_index()
            .is_some_and(|i| i < self.config.rules.len())
    }

    pub fn open_trims(&mut self) {
        if !self.armor || self.options {
            self.set_armor(true);
        }
        self.trims = true;
    }

    pub fn select(&mut self, entry: Entry) {
        self.selected = entry;
        self.options = false;
        self.trims = false;
        self.example = 0;
        self.show_example();
    }

    pub fn examples(&self, entry: Entry) -> Vec<String> {
        let mut out = Vec::new();
        match entry.kind() {
            Kind::Enchanted => out.extend(ENCHANTED_EXAMPLES.iter().map(|s| (*s).to_string())),
            Kind::Rare => {
                for id in RARE_EXAMPLES {
                    if self.platform.facts(id, false).rarity() >= self.config.auto.min_rarity {
                        out.push(id.to_string());
                    }
                }
            }
            Kind::Rule | Kind::Armor => {
                let Some(rule) = self.rule_of(entry) else {
                    return vec![default_example(entry)];
                };
                match rule.kind {
                    TargetKind::Item => out.push(rule.target.clone()),
                    TargetKind::Tag => out.extend(first(self.platform.tag_items(&rule.target), 16)),
                    TargetKind::Group => {
                        if let Some(group) = self.config.groups.get(&rule.target) {
                            out.extend(group.items.iter().cloned());
                            for tag in &group.tags {
                                let items = self.platform.tag_items(tag);
                                if let Some(item) = items.first()
                                    && !out.contains(item)
                                {
                                    out.push(item.clone());
                                }
                            }
                        }
                    }
                    TargetKind::Mod => out.extend(self.mod_items(&rule.target)),
                    TargetKind::Any => {
                        out.extend(super::list_pane::EVERY.iter().map(|s| (*s).to_string()))
                    }
                    TargetKind::Enchantment => {
                        if rule.scoped() {
                            out.extend(rule.items.iter().cloned());
                            for tag in &rule.tags {
                                let items = self.platform.tag_items(tag);
                                if let Some(item) = items.first()
                                    && !out.contains(item)
                                {
                                    out.push(item.clone());
                                }
                            }
                        } else {
                            out.push(enchantments::item_for(&rule.target).to_string());
                            if !out.iter().any(|i| i == "minecraft:enchanted_book") {
                                out.push("minecraft:enchanted_book".into());
                            }
                        }
                    }
                }
            }
        }
        if out.is_empty() {
            out.push(default_example(entry));
        }
        out
    }

    pub fn example_enchanted(&self, entry: Entry) -> bool {
        match entry.kind() {
            Kind::Enchanted | Kind::Armor => true,
            Kind::Rare => false,
            Kind::Rule => {
                let Some(rule) = self.rule_of(entry) else {
                    return true;
                };
                rule.when == Condition::Enchanted
                    || rule.when == Condition::Glint
                    || rule.kind == TargetKind::Enchantment
            }
        }
    }

    pub fn example_index(&self) -> usize {
        self.example
    }

    pub fn next_example(&mut self, step: i32) {
        let entry = self.selected();
        let n = self.examples(entry).len() as i32;
        if n == 0 {
            return;
        }
        self.example = (((self.example as i32 + step) % n + n) % n) as usize;
        self.show_example();
    }

    fn show_example(&mut self) {
        let entry = self.selected;
        let items = self.examples(entry);
        if self.example >= items.len() {
            self.example = 0;
        }
        let enchanted = self.example_enchanted(entry);
        self.preview_item(&items[self.example].clone(), enchanted);
    }

    pub fn preview_item(&mut self, item: &str, enchanted: bool) {
        self.preview.item = item.to_string();
        self.preview.enchanted = enchanted;
        self.config.preview_item = item.to_string();
        self.config.preview_enchanted = enchanted;
        self.preview.generation += 1;
    }
}

fn default_example(entry: Entry) -> String {
    if entry.kind() == Kind::Rare {
        "minecraft:totem_of_undying".into()
    } else {
        "minecraft:diamond_sword".into()
    }
}

fn first(items: Vec<String>, n: usize) -> Vec<String> {
    if items.len() <= n {
        items
    } else {
        items.into_iter().take(n).collect()
    }
}

impl JacarandaApp {
    pub fn mod_items(&self, namespace: &str) -> Vec<String> {
        self.platform
            .item_ids()
            .into_iter()
            .filter(|id| id.starts_with(&format!("{namespace}:")))
            .take(8)
            .collect()
    }

    /// The name of the enchantment a rule names, with its levels and scope.
    pub fn enchantment_label(&self, rule: &Rule) -> String {
        format!(
            "{}{}{}",
            self.platform.enchantment_name(&rule.target),
            level_words(rule),
            self.scope_words(rule)
        )
    }

    fn scope_words(&self, rule: &Rule) -> String {
        let n = rule.items.len() + rule.tags.len();
        if n == 0 {
            return String::new();
        }
        let first = match rule.items.first() {
            Some(item) => self.platform.item_name(item),
            None => tag_name(rule.tags.first().map(String::as_str).unwrap_or("")),
        };
        if n > 1 {
            format!(" on {first} and {} more", n - 1)
        } else {
            format!(" on {first}")
        }
    }

    pub fn entry_name(&self, entry: Entry) -> String {
        let armor_kind = self.armor_kind(entry);
        if armor_kind >= 0 {
            return ARMOR_KINDS[armor_kind as usize].2.to_string();
        }
        match entry.kind() {
            Kind::Enchanted => "Enchanted items".into(),
            Kind::Rare => "Rare items".into(),
            Kind::Rule | Kind::Armor => {
                let Some(rule) = self.rule_of(entry) else {
                    return String::new();
                };
                match rule.kind {
                    TargetKind::Item => self.platform.item_name(&rule.target),
                    TargetKind::Tag => tag_name(&rule.target),
                    TargetKind::Group => self
                        .config
                        .groups
                        .get(&rule.target)
                        .map_or(rule.target.clone(), |group| group.name.clone()),
                    TargetKind::Mod => self.platform.mod_name(&rule.target),
                    TargetKind::Any => "Every item".into(),
                    TargetKind::Enchantment => self.enchantment_label(rule),
                }
            }
        }
    }

    pub fn entry_about(&self, entry: Entry) -> String {
        match entry.kind() {
            Kind::Enchanted => "Anything with the enchantment shine.".into(),
            Kind::Rare => {
                "Totems, golden apples, nether stars and more, each in its own colors.".into()
            }
            Kind::Armor => "Enchanted ones get the enchanted items' style.".into(),
            Kind::Rule => {
                let Some(rule) = self.rule_of(entry) else {
                    return String::new();
                };
                let when = if rule.when == Condition::Always {
                    String::new()
                } else {
                    format!(" {}", when_words(rule.when))
                };
                match rule.kind {
                    TargetKind::Item => {
                        if when.is_empty() {
                            "Its own style. It wins over enchanted and rare items.".into()
                        } else {
                            format!("Its own style,{when}. It wins over enchanted and rare items.")
                        }
                    }
                    TargetKind::Tag => format!(
                        "Every item of this kind ({}){when}.",
                        self.platform.tag_items(&rule.target).len()
                    ),
                    TargetKind::Group => format!(
                        "Your group{when}. Every item in it gets this style, over enchanted and rare items."
                    ),
                    TargetKind::Mod => format!(
                        "Every item from {}{when}.",
                        self.platform.mod_name(&rule.target)
                    ),
                    TargetKind::Any => format!("Every item{when}."),
                    TargetKind::Enchantment => {
                        let head = if rule.scoped() {
                            format!(
                                "The items below with {}{}",
                                self.platform.enchantment_name(&rule.target),
                                level_words(rule)
                            )
                        } else {
                            format!(
                                "Items with {}{}, books storing it too",
                                self.platform.enchantment_name(&rule.target),
                                level_words(rule)
                            )
                        };
                        format!("{head}{when}. Before everything else in the list.")
                    }
                }
            }
        }
    }

    pub fn entry_note(&self, entry: Entry) -> String {
        let own = "Anything in the list with a style of its own keeps that.";
        match entry.kind() {
            Kind::Enchanted => format!(
                "Every item with the enchantment shine (or only real enchantments, set below). {own}"
            ),
            Kind::Rare => format!(
                "Uncommon, rare or epic items (set below), each in its own colors. {own}"
            ),
            Kind::Armor => "Give them a style of their own to change it here: worn and held alike, on you, on others and on armor stands.".into(),
            Kind::Rule => {
                let Some(rule) = self.rule_of(entry) else {
                    return String::new();
                };
                match rule.kind {
                    TargetKind::Item => self.entry_about(entry),
                    TargetKind::Enchantment => format!(
                        "{} When several enchantment rows fit an item, the narrowest wins: one naming items before one naming kinds before one for any item, and at each an exact level before a lowest level before any level.",
                        self.entry_about(entry)
                    ),
                    _ => format!(
                        "{} Single items in the list with a style of their own keep that.",
                        self.entry_about(entry)
                    ),
                }
            }
        }
    }
}

fn level_words(rule: &Rule) -> String {
    let lo = enchantments::roman(rule.level_min);
    let hi = enchantments::roman(rule.level_max);
    if rule.level_min > 0 && rule.level_min == rule.level_max {
        format!(" {lo}")
    } else if rule.level_min > 0 && rule.level_max <= 0 {
        format!(" {lo} and up")
    } else if rule.level_min > 0 {
        format!(" {lo} to {hi}")
    } else if rule.level_max > 0 {
        format!(" up to {hi}")
    } else {
        String::new()
    }
}

fn when_words(condition: Condition) -> &'static str {
    match condition {
        Condition::Always => "",
        Condition::Enchanted => "when enchanted",
        Condition::NotEnchanted => "when not enchanted",
        Condition::Glint => "when it has the shine",
        Condition::UncommonUp => "when uncommon or rarer",
        Condition::RareUp => "when rare or rarer",
        Condition::Epic => "when epic",
    }
}

pub(crate) fn tag_name(tag: &str) -> String {
    let path = match tag.split_once(':') {
        Some((_, path)) => path,
        None => tag,
    };
    let (folder, last) = match path.rsplit_once('/') {
        Some((folder, last)) => (folder, last),
        None => ("", path),
    };
    let words = last.replace('_', " ");
    let words = words.trim();
    if words.is_empty() {
        return format!("#{tag}");
    }
    let mut chars = words.chars();
    let mut name = String::new();
    if let Some(first) = chars.next() {
        name.extend(first.to_uppercase());
        name.push_str(chars.as_str());
    }
    if folder.is_empty() {
        name
    } else {
        format!("{name} ({})", folder.replace(['/', '_'], " "))
    }
}

impl JacarandaApp {
    pub fn entry_on(&self, entry: Entry) -> bool {
        match entry.kind() {
            Kind::Enchanted | Kind::Armor => {
                self.config.looks.contains_key(&self.config.enchanted_look)
            }
            Kind::Rare => self.config.auto.rare_items,
            Kind::Rule => self.rule_of(entry).is_some_and(|rule| rule.enabled),
        }
    }

    pub fn set_entry_on(&mut self, entry: Entry, on: bool) {
        if self.entry_on(entry) == on {
            return;
        }
        match entry.kind() {
            Kind::Enchanted => {
                if on {
                    let id = if self.config.looks.contains_key(&self.enchanted_before) {
                        self.enchanted_before.clone()
                    } else {
                        let mut style = looks::jacaranda();
                        style.name = "Enchanted items".into();
                        let id = self.config.fresh_look_id(&style.name);
                        self.config.looks.insert(id.clone(), style);
                        id
                    };
                    self.config.enchanted_look = id;
                } else {
                    self.enchanted_before = self.config.enchanted_look.clone();
                    self.config.enchanted_look = String::new();
                }
            }
            Kind::Rare => self.config.auto.rare_items = on,
            Kind::Rule => {
                if let Some(index) = entry.rule_index()
                    && let Some(rule) = self.rule_mut(index)
                {
                    rule.enabled = on;
                }
            }
            Kind::Armor => return,
        }
        self.preview.generation += 1;
        self.changed();
    }

    fn look_id_of(&self, entry: Entry) -> String {
        match entry.kind() {
            Kind::Enchanted | Kind::Armor => self.config.enchanted_look.clone(),
            Kind::Rare => self.config.auto.base.clone(),
            Kind::Rule => self
                .rule_of(entry)
                .map(|rule| rule.look.clone())
                .unwrap_or_default(),
        }
    }

    fn set_look_id_of(&mut self, entry: Entry, id: &str) {
        match entry.kind() {
            Kind::Enchanted => self.config.enchanted_look = id.to_string(),
            Kind::Rare => self.config.auto.base = id.to_string(),
            Kind::Rule => {
                if let Some(index) = entry.rule_index()
                    && let Some(rule) = self.rule_mut(index)
                {
                    rule.look = id.to_string();
                }
            }
            Kind::Armor => {}
        }
    }

    fn uses(&self, id: &str) -> i32 {
        let mut n = 0;
        if id == self.config.enchanted_look {
            n += 1;
        }
        if id == self.config.auto.base {
            n += 1;
        }
        for rule in &self.config.rules {
            if rule.look == id {
                n += 1;
            }
        }
        n
    }

    pub fn item_colors(&self, entry: Entry) -> bool {
        match entry.kind() {
            Kind::Enchanted | Kind::Armor => self.config.auto.smart_enchanted,
            Kind::Rare => true,
            Kind::Rule => self
                .rule_of(entry)
                .is_some_and(|rule| rule.item_colors || rule.look == looks::AUTO),
        }
    }

    pub fn item_colors_choice(&self, entry: Entry) -> bool {
        entry.kind() != Kind::Rare && self.editable(entry)
    }

    pub fn set_item_colors(&mut self, entry: Entry, on: bool) {
        if !self.item_colors_choice(entry) || self.item_colors(entry) == on {
            return;
        }
        match entry.kind() {
            Kind::Enchanted => self.config.auto.smart_enchanted = on,
            Kind::Rule => {
                if let Some(index) = entry.rule_index()
                    && let Some(rule) = self.rule_mut(index)
                {
                    rule.item_colors = on;
                }
            }
            _ => {}
        }
        self.preview.generation += 1;
        self.changed();
    }

    pub fn editable(&self, entry: Entry) -> bool {
        if entry.kind() == Kind::Armor {
            return false;
        }
        let id = self.look_id_of(entry);
        entry.kind() != Kind::Rule || (id != looks::AUTO && id != looks::NONE)
    }

    /// The look the rows below edit, copied out of a shared style the first time.
    pub fn edit_look(&mut self, entry: Entry) -> Option<&mut Style> {
        let id = self.look_id_of(entry);
        if entry.kind() == Kind::Enchanted && !self.entry_on(entry) {
            return None;
        }
        if !self.editable(entry) {
            return None;
        }
        let shared = match self.config.looks.get(&id) {
            Some(look) => look.clone(),
            None => {
                let start = if entry.kind() == Kind::Rare {
                    looks::auto_base()
                } else {
                    looks::jacaranda()
                };
                self.adopt_look(entry, start)
            }
        };
        if self.is_own_style(&id) || self.uses(&id) <= 1 {
            return self.config.looks.get_mut(&id);
        }
        let mut own = shared.copy();
        own.name = self.entry_name(entry);
        let fresh = self.config.fresh_look_id(&own.name);
        self.config.looks.insert(fresh.clone(), own);
        self.set_look_id_of(entry, &fresh);
        self.sync_resolver();
        self.config.looks.get_mut(&fresh)
    }

    fn adopt_look(&mut self, entry: Entry, start: Style) -> Style {
        let mut own = start;
        own.name = self.entry_name(entry);
        let fresh = self.config.fresh_look_id(&own.name);
        self.config.looks.insert(fresh.clone(), own.clone());
        self.set_look_id_of(entry, &fresh);
        self.sync_resolver();
        own
    }

    /// Applies one change to the row's look, making it the row's own if shared.
    pub fn edit_style(&mut self, entry: Entry, apply: impl FnOnce(&mut Style)) -> bool {
        match self.edit_look(entry) {
            Some(look) => {
                apply(look);
                true
            }
            None => false,
        }
    }

    pub fn make_editable(&mut self, entry: Entry) {
        if self.editable(entry) {
            return;
        }
        if entry.kind() == Kind::Armor {
            self.give_armor_style(entry);
            return;
        }
        let auto = self
            .rule_of(entry)
            .is_some_and(|rule| rule.look == looks::AUTO);
        let mut own = if auto {
            self.auto_base().copy()
        } else {
            let mut style = looks::jacaranda();
            style.outline.enabled = false;
            style.glow.enabled = false;
            style.glyphs.enabled = false;
            style.light.enabled = false;
            style
        };
        own.name = self.entry_name(entry);
        let id = self.config.fresh_look_id(&own.name);
        self.config.looks.insert(id.clone(), own);
        self.set_look_id_of(entry, &id);
        if let Some(index) = entry.rule_index()
            && let Some(rule) = self.rule_mut(index)
        {
            rule.item_colors = auto;
        }
        self.preview.generation += 1;
        self.changed();
    }

    fn give_armor_style(&mut self, entry: Entry) {
        let Some((kind, target, _)) = entry
            .armor_slot()
            .and_then(|slot| ARMOR_KINDS.get(slot).copied())
        else {
            return;
        };
        let enchanted = self
            .config
            .looks
            .get(&self.config.enchanted_look)
            .cloned()
            .unwrap_or_else(looks::jacaranda);
        let mut start = enchanted.copy();
        let mut rule = Rule {
            kind,
            target: target.into(),
            when: Condition::Enchanted,
            ..Rule::default()
        };
        start.name = self.entry_name(entry);
        let id = self.config.fresh_look_id(&start.name);
        self.config.looks.insert(id.clone(), start);
        rule.look = id;
        rule.item_colors = self.config.auto.smart_enchanted;
        let at = self.first_of(rule.kind);
        self.config.rules.insert(at, rule);
        self.changed();
        self.select(Entry::of(at));
    }

    pub fn look_of(&self, entry: Entry) -> Option<&Style> {
        let id = self.look_id_of(entry);
        if id == looks::AUTO {
            return Some(self.auto_base());
        }
        if id.is_empty() {
            return None;
        }
        self.config.looks.get(&id)
    }

    fn auto_base(&self) -> &Style {
        self.config
            .looks
            .get(&self.config.auto.base)
            .unwrap_or_else(|| {
                self.config
                    .looks
                    .get(looks::AUTO_BASE)
                    .expect("the automatic base is always present")
            })
    }

    pub fn shown_look(&mut self, entry: Entry) -> Option<Style> {
        if !self.entry_on(entry) && entry.kind() != Kind::Rule {
            return None;
        }
        let item = self.preview.item.clone();
        let enchanted = self.preview.enchanted;
        let facts = self.platform.facts(&item, enchanted);
        match entry.kind() {
            Kind::Enchanted | Kind::Armor => {
                let id = self.config.enchanted_look.clone();
                let look = self.config.looks.get(&id).cloned();
                match look {
                    Some(look) if self.config.auto.smart_enchanted => {
                        Some(self.auto_look(&*facts, &id, &look))
                    }
                    other => other,
                }
            }
            Kind::Rare => {
                let id = self.config.auto.base.clone();
                let base = self.auto_base().clone();
                Some(self.auto_look(&*facts, &id, &base))
            }
            Kind::Rule => {
                let id = self
                    .rule_of(entry)
                    .map(|rule| rule.look.clone())
                    .unwrap_or_default();
                if id == looks::AUTO {
                    let base = self.auto_base().clone();
                    let key = self.config.auto.base.clone();
                    return Some(self.auto_look(&*facts, &key, &base));
                }
                let colors = self.item_colors(entry);
                let look = if id == looks::NONE {
                    None
                } else {
                    self.config.looks.get(&id).cloned()
                };
                match look {
                    Some(look) if colors => Some(self.auto_look(&*facts, &id, &look)),
                    other => other,
                }
            }
        }
    }

    pub fn shown_as(&mut self, entry: Entry, key: &str, style: &Style) -> Option<Style> {
        if !self.item_colors(entry) {
            return Some(style.clone());
        }
        let item = self.preview.item.clone();
        let enchanted = self.preview.enchanted;
        let facts = self.platform.facts(&item, enchanted);
        Some(self.auto_look(&*facts, &format!("chip:{key}"), style))
    }

    fn auto_look(&mut self, facts: &dyn ItemFacts, base_id: &str, base: &Style) -> Style {
        if self.auto_looks_at != self.edits {
            self.auto_looks.clear();
            self.auto_looks_at = self.edits;
        }
        let key = format!("{}|{}|{base_id}", facts.id(), facts.rarity());
        if let Some(found) = self.auto_looks.get(&key) {
            return found.clone();
        }
        let (look, _) = AutoStyler::look_for(facts, base, &self.config.auto);
        self.auto_looks.insert(key, look.clone());
        look
    }

    pub fn open_options(&mut self, view: &str) {
        self.options = true;
        self.settings.select(view);
    }

    pub fn in_game(&mut self, item: &str, enchanted: bool) -> Option<Entry> {
        let facts = self.platform.facts(item, enchanted);
        let choice = self.resolver.choose(&*facts);
        choice.look.as_ref()?;
        match choice.source {
            super::super::rules::Source::Rule => choice.rule_index.map(Entry::of),
            super::super::rules::Source::Rare | super::super::rules::Source::Family => {
                Some(Entry::RareItems)
            }
            super::super::rules::Source::Enchanted
            | super::super::rules::Source::EnchantedColors => Some(Entry::EnchantedItems),
            super::super::rules::Source::Preset | super::super::rules::Source::None => None,
        }
    }

    pub fn preset_ids(&self) -> Vec<String> {
        self.presets
            .keys()
            .filter(|id| id.as_str() != looks::AUTO_BASE)
            .cloned()
            .collect()
    }

    pub fn preset_ids_for(&self, entry: Entry) -> Vec<String> {
        let mut ids = self.preset_ids();
        if entry.kind() == Kind::Rare {
            ids.insert(0, looks::AUTO_BASE.into());
        }
        ids
    }

    pub fn preset_name(&self, id: &str) -> String {
        self.presets
            .get(id)
            .map_or_else(|| id.to_string(), |style| style.name.clone())
    }

    pub fn preset(&self, id: &str) -> Option<&Style> {
        self.presets.get(id)
    }

    /// Which ready-made style this row still matches, if any.
    pub fn preset_of(&mut self, entry: Entry) -> Option<String> {
        let id = self.look_id_of(entry);
        if !self.config.looks.contains_key(&id) || self.is_own_style(&id) {
            return None;
        }
        if self.preset_at == self.edits && self.preset_key == id {
            return self.preset_of.clone();
        }
        let mine = without_name(self.config.looks.get(&id)?);
        let found = self
            .presets
            .iter()
            .find(|(_, style)| without_name(style) == mine)
            .map(|(key, _)| key.clone());
        self.preset_of = found.clone();
        self.preset_at = self.edits;
        self.preset_key = id;
        found
    }

    pub fn use_preset(&mut self, entry: Entry, preset_id: &str) {
        let Some(preset) = self.presets.get(preset_id).cloned() else {
            return;
        };
        if !self.editable(entry) || (entry.kind() == Kind::Enchanted && !self.entry_on(entry)) {
            return;
        }
        let mut copy = preset.copy();
        copy.name = self.entry_name(entry);
        let id = self.look_id_of(entry);
        if self.config.looks.contains_key(&id) && !self.is_own_style(&id) && self.uses(&id) <= 1 {
            self.config.looks.insert(id, copy);
        } else {
            let fresh = self.config.fresh_look_id(&copy.name);
            self.config.looks.insert(fresh.clone(), copy);
            self.set_look_id_of(entry, &fresh);
            self.drop_if_unused(&id);
        }
        self.preview.generation += 1;
        self.changed();
    }

    pub fn own_styles(&self) -> Vec<String> {
        self.config
            .styles
            .iter()
            .filter(|id| self.config.looks.contains_key(*id))
            .cloned()
            .collect()
    }

    pub fn is_own_style(&self, id: &str) -> bool {
        !id.is_empty()
            && self.config.styles.iter().any(|s| s == id)
            && self.config.looks.contains_key(id)
    }

    pub fn own_style_of(&self, entry: Entry) -> Option<String> {
        let id = self.look_id_of(entry);
        self.is_own_style(&id).then_some(id)
    }

    pub fn style_name(&self, id: &str) -> String {
        self.config
            .looks
            .get(id)
            .map_or_else(|| id.to_string(), |style| style.name.clone())
    }

    pub fn style(&self, id: &str) -> Option<&Style> {
        self.config.looks.get(id)
    }

    pub fn style_uses(&self, id: &str) -> i32 {
        self.uses(id)
    }

    pub fn use_own_style(&mut self, entry: Entry, id: &str) {
        if !self.is_own_style(id)
            || !self.editable(entry)
            || (entry.kind() == Kind::Enchanted && !self.entry_on(entry))
        {
            return;
        }
        let before = self.look_id_of(entry);
        if id != before {
            self.set_look_id_of(entry, id);
            self.drop_if_unused(&before);
            self.preview.generation += 1;
            self.changed();
        }
    }

    pub fn save_as_style(&mut self, entry: Entry, name: &str) -> Option<String> {
        let current = self.look_of(entry)?.clone();
        if !self.editable(entry) {
            return None;
        }
        let mut style = current.copy();
        style.name = if name.trim().is_empty() {
            "My style".into()
        } else {
            name.trim().to_string()
        };
        let id = self.config.fresh_look_id(&style.name);
        self.config.looks.insert(id.clone(), style);
        self.config.styles.push(id.clone());
        let before = self.look_id_of(entry);
        self.set_look_id_of(entry, &id);
        self.drop_if_unused(&before);
        self.preview.generation += 1;
        self.changed();
        Some(id)
    }

    pub fn rename_style(&mut self, id: &str, name: &str) {
        if !self.is_own_style(id) || name.trim().is_empty() {
            return;
        }
        if let Some(style) = self.config.looks.get_mut(id) {
            style.name = name.trim().to_string();
            self.changed();
        }
    }

    pub fn delete_style(&mut self, id: &str) {
        let Some(style) = self.config.looks.get(id).cloned() else {
            return;
        };
        if !self.is_own_style(id) {
            return;
        }
        self.config.styles.retain(|other| other != id);
        for entry in self.entries() {
            if self.look_id_of(entry) == id {
                let mut own = style.copy();
                own.name = self.entry_name(entry);
                let fresh = self.config.fresh_look_id(&own.name);
                self.config.looks.insert(fresh.clone(), own);
                self.set_look_id_of(entry, &fresh);
            }
        }
        self.config.looks.shift_remove(id);
        self.preview.generation += 1;
        self.changed();
    }

    fn drop_if_unused(&mut self, id: &str) {
        if !id.is_empty()
            && self.config.looks.contains_key(id)
            && self.uses(id) == 0
            && !self.is_own_style(id)
            && !self.presets.contains_key(id)
            && id != looks::AUTO_BASE
        {
            self.config.looks.shift_remove(id);
        }
    }

    pub fn style_label(&mut self, entry: Entry) -> String {
        if let Some(own) = self.own_style_of(entry) {
            return self.style_name(&own);
        }
        if !self.editable(entry) {
            return if self.look_id_of(entry) == looks::NONE {
                "No effects".into()
            } else {
                "Item's colors".into()
            };
        }
        match self.preset_of(entry) {
            Some(preset) => self.preset_name(&preset),
            None => "Changed".into(),
        }
    }
}

/// One style's settings as the config files write them, without its name.
fn without_name(style: &Style) -> serde_json::Value {
    let mut value = serde_json::to_value(style.copy()).unwrap_or(serde_json::Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.remove("name");
    }
    value
}

impl JacarandaApp {
    pub fn add_item(&mut self, item: &str) -> Entry {
        if let Some(index) = self
            .config
            .rules
            .iter()
            .position(|rule| rule.kind == TargetKind::Item && rule.target == item)
        {
            self.config.rules[index].enabled = true;
            self.select(Entry::of(index));
            return self.selected;
        }
        let mut start = None;
        for enchanted in [false, true] {
            let facts = self.platform.facts(item, enchanted);
            if let Some(now) = self.resolver.look_for(&*facts) {
                start = Some(now.as_ref().copy());
                break;
            }
        }
        let start = start.unwrap_or_else(looks::jacaranda);
        self.add(TargetKind::Item, item, start)
    }

    pub fn add_tag(&mut self, tag: &str) -> Entry {
        self.add_group_like(TargetKind::Tag, tag)
    }

    pub fn add_mod(&mut self, namespace: &str) -> Entry {
        self.add_group_like(TargetKind::Mod, namespace)
    }

    pub fn add_every_item(&mut self) -> Entry {
        self.add_group_like(TargetKind::Any, "")
    }

    pub fn add_enchantment(&mut self, id: &str) -> Entry {
        if let Some(index) = self.config.rules.iter().position(|rule| {
            rule.kind == TargetKind::Enchantment
                && rule.target == id
                && !rule.scoped()
                && !rule.leveled()
        }) {
            self.config.rules[index].enabled = true;
            self.changed();
            self.select(Entry::of(index));
            return self.selected;
        }
        let start = self
            .config
            .looks
            .get(&self.config.enchanted_look)
            .cloned()
            .unwrap_or_else(looks::jacaranda);
        self.add(TargetKind::Enchantment, id, start.copy())
    }

    pub fn add_enchantment_for(&mut self, enchantment: &str, item: &str) -> Entry {
        if let Some(index) = self.config.rules.iter().position(|rule| {
            rule.kind == TargetKind::Enchantment
                && rule.target == enchantment
                && rule.tags.is_empty()
                && rule.items.len() == 1
                && rule.items[0] == item
                && !rule.leveled()
        }) {
            self.config.rules[index].enabled = true;
            self.changed();
            self.select(Entry::of(index));
            return self.selected;
        }
        let mut start = None;
        for rule in &self.config.rules {
            if rule.enabled && rule.kind == TargetKind::Item && rule.target == item {
                start = self.config.looks.get(&rule.look).cloned();
                break;
            }
        }
        let start = start
            .or_else(|| self.config.looks.get(&self.config.enchanted_look).cloned())
            .unwrap_or_else(looks::jacaranda);
        let mut start = start.copy();
        let mut probe = Rule {
            kind: TargetKind::Enchantment,
            target: enchantment.into(),
            when: Condition::Always,
            ..Rule::default()
        };
        probe.items.push(item.to_string());
        start.name = self.probe_name(&probe);
        let id = self.config.fresh_look_id(&start.name);
        self.config.looks.insert(id.clone(), start);
        probe.look = id;
        let at = self.first_of(TargetKind::Enchantment);
        self.config.rules.insert(at, probe);
        self.changed();
        self.select(Entry::of(at));
        self.selected
    }

    /// The name a rule would get before it is added, for the look it starts from.
    fn probe_name(&self, rule: &Rule) -> String {
        match rule.kind {
            TargetKind::Item => self.platform.item_name(&rule.target),
            TargetKind::Tag => tag_name(&rule.target),
            TargetKind::Group => self
                .config
                .groups
                .get(&rule.target)
                .map_or(rule.target.clone(), |group| group.name.clone()),
            TargetKind::Mod => self.platform.mod_name(&rule.target),
            TargetKind::Any => "Every item".into(),
            TargetKind::Enchantment => {
                if rule.scoped() && !rule.items.is_empty() {
                    format!(
                        "{}{} on {}",
                        self.platform.enchantment_name(&rule.target),
                        level_words(rule),
                        self.platform.item_name(&rule.items[0])
                    )
                } else {
                    format!(
                        "{}{}",
                        self.platform.enchantment_name(&rule.target),
                        level_words(rule)
                    )
                }
            }
        }
    }

    pub fn set_levels(&mut self, entry: Entry, min: i32, max: i32) {
        if let Some(index) = entry.rule_index()
            && self.config.rules[index].kind == TargetKind::Enchantment
        {
            self.config.rules[index].level_min = min.max(0);
            self.config.rules[index].level_max = max.max(0);
            self.changed();
        }
    }

    pub fn remove_from_scope(&mut self, entry: Entry, member: &str, tag: bool) {
        let Some(index) = entry.rule_index() else {
            return;
        };
        if self.config.rules[index].kind != TargetKind::Enchantment {
            return;
        }
        let rule = &mut self.config.rules[index];
        let removed = if tag {
            rule.tags.iter().position(|t| t == member)
        } else {
            rule.items.iter().position(|i| i == member)
        };
        if let Some(at) = removed {
            if tag {
                rule.tags.remove(at);
            } else {
                rule.items.remove(at);
            }
            self.changed();
            self.example = 0;
            self.show_example();
        }
    }

    pub fn clear_scope(&mut self, entry: Entry) {
        let Some(index) = entry.rule_index() else {
            return;
        };
        if self.config.rules[index].kind == TargetKind::Enchantment
            && self.config.rules[index].scoped()
        {
            self.config.rules[index].items.clear();
            self.config.rules[index].tags.clear();
            self.changed();
            self.example = 0;
            self.show_example();
        }
    }

    pub fn add_group(&mut self, name: &str, items: &[String], tags: &[String]) -> Entry {
        let group = Group {
            name: if name.trim().is_empty() {
                "My group".into()
            } else {
                name.trim().to_string()
            },
            items: items.to_vec(),
            tags: tags.to_vec(),
        };
        let id = self.config.fresh_group_id(&group.name);
        self.config.groups.insert(id.clone(), group);
        let start = self
            .config
            .looks
            .get(&self.config.enchanted_look)
            .cloned()
            .unwrap_or_else(looks::jacaranda);
        self.add(TargetKind::Group, &id, start.copy())
    }

    fn add_group_like(&mut self, kind: TargetKind, target: &str) -> Entry {
        if let Some(index) = self
            .config
            .rules
            .iter()
            .position(|rule| rule.kind == kind && rule.target == target)
        {
            self.config.rules[index].enabled = true;
            self.select(Entry::of(index));
            return self.selected;
        }
        let start = self
            .config
            .looks
            .get(&self.config.enchanted_look)
            .cloned()
            .unwrap_or_else(looks::jacaranda);
        self.add(kind, target, start.copy())
    }

    fn add(&mut self, kind: TargetKind, target: &str, start: Style) -> Entry {
        let mut start = start;
        let mut probe = Rule {
            kind,
            target: target.into(),
            when: Condition::Always,
            ..Rule::default()
        };
        start.name = self.probe_name(&probe);
        let id = self.config.fresh_look_id(&start.name);
        self.config.looks.insert(id.clone(), start);
        probe.look = id;
        let at = self.first_of(kind);
        self.config.rules.insert(at, probe);
        self.changed();
        self.select(Entry::of(at));
        self.selected
    }

    fn first_of(&self, kind: TargetKind) -> usize {
        self.config
            .rules
            .iter()
            .position(|rule| kind_index(rule.kind) >= kind_index(kind))
            .unwrap_or(self.config.rules.len())
    }

    pub fn remove(&mut self, entry: Entry) {
        let Some(index) = entry.rule_index() else {
            return;
        };
        let rule = self.config.rules.remove(index);
        self.drop_if_unused(&rule.look);
        if rule.kind == TargetKind::Group
            && !self
                .config
                .rules
                .iter()
                .any(|other| other.kind == TargetKind::Group && other.target == rule.target)
        {
            self.config.groups.shift_remove(&rule.target);
        }
        self.changed();
        self.select(Entry::EnchantedItems);
    }

    pub fn set_when(&mut self, entry: Entry, when: Condition) {
        if entry.kind() != Kind::Rule {
            return;
        }
        let Some(index) = entry.rule_index() else {
            return;
        };
        if self.config.rules[index].when == when {
            return;
        }
        self.config.rules[index].when = when;
        self.changed();
        if entry == self.selected {
            self.show_example();
        }
    }

    pub fn group_of(&self, entry: Entry) -> Option<&Group> {
        let rule = self.rule_of(entry)?;
        if rule.kind != TargetKind::Group {
            return None;
        }
        self.config.groups.get(&rule.target)
    }

    pub fn open_add(&mut self) {
        let popup = AddPopup::new(self.platform(), None);
        self.ui.open(Box::new(popup));
    }

    pub fn add_to_group(&mut self, entry: Entry, items: &[String], tags: &[String]) {
        let Some(index) = entry.rule_index() else {
            return;
        };
        if self.config.rules[index].kind == TargetKind::Enchantment {
            let rule = &mut self.config.rules[index];
            for id in items {
                if !rule.items.contains(id) {
                    rule.items.push(id.clone());
                }
            }
            for tag in tags {
                if !rule.tags.contains(tag) {
                    rule.tags.push(tag.clone());
                }
            }
            self.changed();
            self.example = 0;
            self.show_example();
            return;
        }
        let Some(target) = self.rule_of(entry).map(|rule| rule.target.clone()) else {
            return;
        };
        if let Some(group) = self.config.groups.get_mut(&target) {
            for id in items {
                if !group.items.contains(id) {
                    group.items.push(id.clone());
                }
            }
            for tag in tags {
                if !group.tags.contains(tag) {
                    group.tags.push(tag.clone());
                }
            }
            self.changed();
            self.show_example();
        }
    }

    pub fn remove_from_group(&mut self, entry: Entry, member: &str, tag: bool) {
        let Some(rule_target) = self.rule_of(entry).map(|rule| rule.target.clone()) else {
            return;
        };
        let Some(group) = self.config.groups.get_mut(&rule_target) else {
            return;
        };
        if group.items.len() + group.tags.len() <= 1 {
            return;
        }
        let at = if tag {
            group.tags.iter().position(|t| t == member)
        } else {
            group.items.iter().position(|i| i == member)
        };
        if let Some(at) = at {
            if tag {
                group.tags.remove(at);
            } else {
                group.items.remove(at);
            }
            self.changed();
            self.example = 0;
            self.show_example();
        }
    }

    pub fn rename_group(&mut self, entry: Entry, name: &str) {
        let Some(target) = self.rule_of(entry).map(|rule| rule.target.clone()) else {
            return;
        };
        if name.trim().is_empty() {
            return;
        }
        if let Some(group) = self.config.groups.get_mut(&target) {
            group.name = name.trim().to_string();
            self.changed();
        }
    }
}

fn kind_index(kind: TargetKind) -> u8 {
    match kind {
        TargetKind::Enchantment => 0,
        TargetKind::Item => 1,
        TargetKind::Tag => 2,
        TargetKind::Group => 3,
        TargetKind::Mod => 4,
        TargetKind::Any => 5,
    }
}

impl JacarandaApp {
    fn update_preview_look(&mut self) {
        self.preview.config = Some(self.config.clone());
        let entry = self.selected();
        let look = if self.options {
            let item = self.preview.item.clone();
            let enchanted = self.preview.enchanted;
            let facts = self.platform.facts(&item, enchanted);
            self.resolver
                .look_for(&*facts)
                .map(|style| style.as_ref().copy())
        } else {
            self.shown_look(entry)
        };
        self.preview.reason = look.as_ref().map(|s| s.name.clone()).unwrap_or_default();
        self.preview.look = look;
    }

    pub fn frame(&mut self, g: &mut dyn Gfx, dt: f32) -> bool {
        self.ui.begin(g, dt, self.popups.len());
        for _ in self.ui.take_escapes() {
            match self.popups.pop() {
                Some(mut top) => {
                    if !top.escape(self) {
                        self.popups.push(top);
                    }
                }
                None => {
                    if self.ui.typing() {
                        self.ui.close_focus();
                    } else {
                        self.ui.escape_unhandled();
                    }
                }
            }
        }
        // A popup that escape closed no longer owns the pointer.
        self.ui.input_layer = self.popups.len() as i32;
        let t = theme();
        let (sw, sh) = (g.screen_width(), g.screen_height());
        g.fill(0, 0, sw, sh, t.backdrop);
        let margin = if sw < 520 { 4 } else { 12 };
        let (x0, y0) = (margin, margin);
        let (x1, y1) = (sw - margin, sh - margin);
        paint::window(g, x0, y0, x1, y1, 28);
        self.draw_title(g, x0, y0, x1);
        let body_top = y0 + 28;
        let footer = 30;
        let body_bottom = y1 - footer;
        if !self.options {
            let sw2 = ((x1 - x0) / 5).clamp(110, 150);
            let chosen = self.ui.segmented(
                g,
                "title/workspace",
                x1 - 10 - sw2,
                y0 + 5,
                sw2,
                18,
                &["Items", "Armor"],
                i32::from(self.armor),
            );
            if (chosen == 1) != self.armor {
                self.set_armor(chosen == 1);
            }
            if self.ui.hover(x1 - 10 - sw2, y0 + 5, x1 - 10, y0 + 23) {
                self.ui.tooltip("Items: what items get. Armor: each kind of armor, worn and held, with the preview on a stand.");
            }
        }
        self.update_preview_look();
        if self.options {
            g.fill(x0 + 1, body_top, x1 - 1, body_bottom, t.pane);
            let mut settings = std::mem::take(&mut self.settings);
            settings.draw(self, g, x0 + 1, body_top + 8, x1 - 1, body_bottom);
            self.settings = settings;
        } else {
            let width = x1 - x0;
            let list_w = (width * 28 / 100).clamp(156, 200);
            let lx1 = x0 + 1 + list_w;
            let list = std::mem::take(&mut self.list);
            list.draw(self, g, x0 + 1, body_top, lx1, body_bottom);
            self.list = list;
            g.fill(lx1, body_top, lx1 + 1, body_bottom, t.sep);
            g.fill(lx1 + 1, body_top, x1 - 1, body_bottom, t.pane);
            if self.armor && self.trims {
                TrimsPage::draw(self, g, lx1 + 1, body_top, x1 - 1, body_bottom);
            } else {
                let mut effects = std::mem::take(&mut self.effects);
                effects.draw(self, g, lx1 + 1, body_top, x1 - 1, body_bottom);
                self.effects = effects;
            }
        }
        g.fill(x0 + 1, body_bottom, x1 - 1, body_bottom + 1, t.sep);
        g.fill(x0 + 1, body_bottom + 1, x1 - 1, y1 - 1, t.rail);
        self.draw_footer(g, x0, body_bottom + 1, x1, y1 - 1);
        self.opening.extend(self.ui.take_pending());
        self.draw_popups(g);
        self.opening.extend(self.ui.take_pending());
        self.popups.append(&mut self.opening);
        self.ui.end(g, self.popups.len());
        let escape = self
            .ui
            .unhandled_keys()
            .iter()
            .any(|(key, _)| *key == super::keys::ESCAPE);
        if escape {
            if self.options {
                self.options = false;
            } else {
                self.request_close();
            }
        }
        !self.closing
    }

    fn draw_popups(&mut self, g: &mut dyn Gfx) {
        // The popups borrow the app while they draw, so the widget state steps
        // aside for the length of the loop.
        let mut ui = std::mem::take(&mut self.ui);
        let mut index = 0;
        while index < self.popups.len() {
            ui.begin_popup(g, index);
            let mut popup = self.popups.remove(index);
            if popup.draw(&mut ui, g, self) {
                self.popups.insert(index, popup);
                index += 1;
            }
        }
        self.ui = ui;
    }

    fn draw_title(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32) {
        let t = theme();
        g.logo(x0 + 7, y0 + 5, 18);
        paint::heading(g, "Jacaranda", x0 + 31, y0 + 8, t.ink_1);
        let theme_label = if theme::dark() { "Light" } else { "Dark" };
        let tw = 44.max(g.text_width(theme_label) + 16);
        let tx = x0 + 31 + paint::heading_width(g, "Jacaranda") + 10;
        if self
            .ui
            .button(g, "title/theme", tx, y0 + 6, tw, 16, theme_label, false)
        {
            let now = theme::dark();
            self.set_dark(!now);
        }
        if self.ui.hover(tx, y0 + 6, tx + tw, y0 + 22) {
            if theme::dark() {
                self.ui.tooltip("Light colors for this screen. Remembered.");
            } else {
                self.ui.tooltip("Dark colors for this screen. Remembered.");
            }
        }
        if self.options {
            let where_ = "Options";
            let at = x1 - 10 - g.text_width(where_);
            g.text(where_, at, y0 + 10, t.ink_3);
        }
    }

    fn draw_footer(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, _y1: i32) {
        let t = theme();
        let by = y0 + 5;
        let bh = 19;
        let label = if self.options { "Back" } else { "Options" };
        let ow = 64.max(g.text_width(label) + 20);
        if self
            .ui
            .button(g, "footer/options", x0 + 10, by, ow, bh, label, false)
        {
            self.options = !self.options;
        }
        if self.dirty {
            paint::ink(g, "Not saved yet", x0 + 10 + ow + 10, by + 6, t.ink_accent);
        }
        let bw = 64;
        let save_x = x1 - 10 - bw;
        let cancel_x = save_x - 6 - bw;
        let dirty = self.dirty;
        if self
            .ui
            .button_enabled(g, "footer/save", save_x, by, bw, bh, "Save", true, dirty)
        {
            self.save();
        }
        let cancel_label = if self.dirty { "Cancel" } else { "Close" };
        if self.ui.button(
            g,
            "footer/cancel",
            cancel_x,
            by,
            bw,
            bh,
            cancel_label,
            false,
        ) {
            self.request_close();
        }
    }

    pub fn save(&mut self) {
        self.config.fix();
        let copy = self.config.copy();
        self.platform.apply(copy);
        self.dirty = false;
    }

    pub fn request_close(&mut self) {
        if !self.dirty {
            self.closing = true;
            self.platform.close();
            return;
        }
        self.ui.open(Box::new(ConfirmPopup::new(
            "Unsaved changes",
            "Save your changes before closing?",
            &["Keep editing", "Discard", "Save"],
            |app: &mut JacarandaApp, i: i32| {
                if i == 1 {
                    app.closing = true;
                    app.platform.close();
                } else if i == 2 {
                    app.save();
                    app.closing = true;
                    app.platform.close();
                }
            },
        )));
    }

    pub fn export_json(&mut self) -> String {
        self.config.fix();
        ConfigIo::to_json(&self.config).unwrap_or_default()
    }

    /// Replaces everything with settings copied from another player.
    pub fn load_shared(&mut self, text: &str) -> bool {
        match ConfigIo::from_shared(text) {
            Some(config) => {
                self.config = config;
                self.changed();
                true
            }
            None => false,
        }
    }

    pub fn apply_defaults(&mut self) {
        self.config = JacarandaConfig::defaults();
        self.changed();
    }

    pub fn config_dir(&self) -> Option<PathBuf> {
        self.platform.config_dir()
    }
}

impl JacarandaApp {
    /// Reads one field of a row's look.
    pub fn style_value<T>(&self, entry: Entry, read: impl FnOnce(&Style) -> T) -> Option<T> {
        self.look_of(entry).map(read)
    }

    /// Points the row's particles at one kind, turning them on.
    pub fn seed_particle(&mut self, entry: Entry, particle: &str) {
        let particle = particle.to_string();
        self.edit_style(entry, |style| {
            if style.particles.emitters.is_empty() {
                style.particles.emitters.push(super::super::style::Emitter {
                    particle: particle.clone(),
                    ..super::super::style::Emitter::default()
                });
            } else {
                style.particles.emitters[0].particle = particle;
            }
            style.particles.enabled = true;
        });
        self.preview.generation += 1;
        self.changed();
    }
}
