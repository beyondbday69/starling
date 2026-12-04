//! 3-column screen classification, search, and sort state (`ScreenManagerData.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenColumn {
    Unsorted,
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortOrder {
    Alphabetical,
    Reverse,
}

impl SortOrder {
    pub fn toggle(self) -> Self {
        match self {
            Self::Alphabetical => Self::Reverse,
            Self::Reverse => Self::Alphabetical,
        }
    }
}

/// Known Starling / Minecraft screens managed by Spatial GUI.
pub const KNOWN_SCREENS: &[(&str, &str)] = &[
    ("inventory", "Inventory"),
    ("creative", "Creative Inventory"),
    ("container", "Container / Chest"),
    ("crafting", "Crafting Table"),
    ("furnace", "Furnace"),
    ("blast_furnace", "Blast Furnace"),
    ("smoker", "Smoker"),
    ("anvil", "Anvil"),
    ("enchantment", "Enchanting Table"),
    ("brewing_stand", "Brewing Stand"),
    ("beacon", "Beacon"),
    ("hopper", "Hopper"),
    ("dispenser", "Dispenser"),
    ("dropper", "Dropper"),
    ("shulker_box", "Shulker Box"),
    ("grindstone", "Grindstone"),
    ("stonecutter", "Stonecutter"),
    ("loom", "Loom"),
    ("cartography_table", "Cartography Table"),
    ("smithing_table", "Smithing Table"),
    ("merchant", "Villager Trading"),
    ("horse_inventory", "Horse Inventory"),
    ("crafter", "Crafter"),
    ("paused", "Pause Menu"),
    ("chat", "Chat"),
    ("options", "Options"),
    ("stats", "Statistics"),
    ("advancements", "Advancements"),
    ("mod_menu", "Mod Menu"),
];

#[derive(Clone, Debug)]
pub struct ScreenManagerData {
    pub search: String,
    pub sort: SortOrder,
    pub advanced_mode: bool,
    pub selected_id: Option<String>,
    pub scroll: [f32; 3],
}

impl Default for ScreenManagerData {
    fn default() -> Self {
        Self {
            search: String::new(),
            sort: SortOrder::Alphabetical,
            advanced_mode: false,
            selected_id: None,
            scroll: [0.0; 3],
        }
    }
}

impl ScreenManagerData {
    pub fn all_screen_ids(&self, cfg: &SpatialGuiConfig) -> Vec<String> {
        let mut set = BTreeSet::new();
        for &(id, _) in KNOWN_SCREENS {
            set.insert(id.to_owned());
        }
        for id in &cfg.enabled_screens {
            set.insert(id.clone());
        }
        for id in &cfg.disabled_screens {
            set.insert(id.clone());
        }
        if self.advanced_mode {
            for tag in ["#all", "#inventory", "#containers", "#pause"] {
                set.insert(tag.to_owned());
            }
        }
        let mut out: Vec<String> = set.into_iter().collect();
        if self.sort == SortOrder::Reverse {
            out.reverse();
        }
        out
    }

    pub fn display_label(&self, id: &str) -> String {
        if self.advanced_mode {
            return id.to_owned();
        }
        KNOWN_SCREENS
            .iter()
            .find(|&&(k, _)| k == id)
            .map(|&(_, label)| label.to_owned())
            .unwrap_or_else(|| id.to_owned())
    }

    pub fn column_items(&self, cfg: &SpatialGuiConfig, col: ScreenColumn) -> Vec<String> {
        let q = self.search.trim().to_ascii_lowercase();
        self.all_screen_ids(cfg)
            .into_iter()
            .filter(|id| {
                let in_col = match col {
                    ScreenColumn::Enabled => cfg.enabled_screens.contains(id),
                    ScreenColumn::Disabled => cfg.disabled_screens.contains(id),
                    ScreenColumn::Unsorted => {
                        !cfg.enabled_screens.contains(id) && !cfg.disabled_screens.contains(id)
                    }
                };
                if !in_col {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                id.to_ascii_lowercase().contains(&q)
                    || self.display_label(id).to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn move_to(&mut self, cfg: &mut SpatialGuiConfig, id: &str, target: ScreenColumn) {
        cfg.enabled_screens.retain(|s| s != id);
        cfg.disabled_screens.retain(|s| s != id);
        match target {
            ScreenColumn::Enabled => cfg.enabled_screens.push(id.to_owned()),
            ScreenColumn::Disabled => cfg.disabled_screens.push(id.to_owned()),
            ScreenColumn::Unsorted => {}
        }
    }
}
