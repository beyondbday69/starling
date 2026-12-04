//! `Mod` data model, badges, update metadata, and parent/child catalog.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::config::{ModMenuConfig, cycle};

/// `Mod.Badge`: colours are `0xAARRGGBB` (outline, then fill).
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

    pub fn outline(self) -> u32 {
        match self {
            Badge::Library => 0xFF10_7454,
            Badge::Client => 0xFF2B_4B7C,
            Badge::Deprecated => 0xFF84_1426,
            Badge::Patchwork => 0xFF1F_2D42,
            Badge::Modpack => 0xFF7A_2B7C,
            Badge::Minecraft => 0xFF6F_6C6A,
        }
    }

    pub fn fill(self) -> u32 {
        match self {
            Badge::Library => 0xFF09_3929,
            Badge::Client => 0xFF0E_2A55,
            Badge::Deprecated => 0xFF53_0C17,
            Badge::Patchwork => 0xFF10_1721,
            Badge::Modpack => 0xFF51_0D54,
            Badge::Minecraft => 0xFF31_302F,
        }
    }

    pub fn from_metadata(word: &str) -> Option<Badge> {
        match word {
            "library" => Some(Badge::Library),
            "deprecated" => Some(Badge::Deprecated),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    Alpha,
    Beta,
    #[default]
    Release,
}

impl UpdateChannel {
    pub const ALL: [UpdateChannel; 3] = [
        UpdateChannel::Alpha,
        UpdateChannel::Beta,
        UpdateChannel::Release,
    ];

    pub fn value_key(self) -> &'static str {
        match self {
            Self::Alpha => "option.modmenu.update_channel.alpha",
            Self::Beta => "option.modmenu.update_channel.beta",
            Self::Release => "option.modmenu.update_channel.release",
        }
    }

    pub fn cycle(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub available: bool,
    pub channel: UpdateChannel,
    pub message: Option<String>,
    pub download_link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Native,
    Content,
    Game,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub translated_name: String,
    pub version: String,
    pub summary: String,
    pub description: String,
    pub authors: Vec<String>,
    /// Role -> list of contributors (`modmenu.credits.role.<role>`).
    pub credits: BTreeMap<String, Vec<String>>,
    pub badges: BTreeSet<Badge>,
    pub parent: Option<String>,
    pub website: Option<String>,
    pub issues: Option<String>,
    pub source_url: Option<String>,
    /// Additional contact links (`modmenu.<key>` -> url).
    pub links: BTreeMap<String, String>,
    pub license: BTreeSet<String>,
    pub source: Source,
    pub is_real: bool,
    pub hidden: bool,
    pub update_info: Option<UpdateInfo>,
    pub child_has_update: bool,
    pub has_config: bool,
    pub problem: Option<String>,
    pub icon_path: Option<PathBuf>,
}

impl ModInfo {
    pub fn new(id: &str, name: &str, version: &str, source: Source) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            translated_name: name.to_owned(),
            version: version.to_owned(),
            summary: String::new(),
            description: String::new(),
            authors: Vec::new(),
            credits: BTreeMap::new(),
            badges: BTreeSet::new(),
            parent: None,
            website: None,
            issues: None,
            source_url: None,
            links: BTreeMap::new(),
            license: BTreeSet::new(),
            source,
            is_real: true,
            hidden: false,
            update_info: None,
            child_has_update: false,
            has_config: false,
            problem: None,
            icon_path: None,
        }
    }

    pub fn is_library(&self) -> bool {
        self.badges.contains(&Badge::Library)
    }

    pub fn prefixed_version(&self) -> String {
        if self.version.is_empty() {
            return String::new();
        }
        let v = self.version.trim();
        if v.starts_with('v') || v.starts_with('V') {
            v.to_owned()
        } else {
            format!("v{v}")
        }
    }

    pub fn has_update(&self, config: &ModMenuConfig) -> bool {
        if !config.update_checker || config.disable_update_checker.contains(&self.id) {
            return false;
        }
        self.update_info
            .as_ref()
            .is_some_and(|info| info.available && info.channel >= config.update_channel)
    }
}

/// Splits Starling's `Name 1.0` row title into a name and a version.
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

/// The installed mods with parent/child/dummy-parent grouping and cycle protection.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub mods: Vec<ModInfo>,
    pub children_map: BTreeMap<String, Vec<String>>,
    pub root_ids: Vec<String>,
}

impl Catalog {
    pub fn new(mut mods: Vec<ModInfo>) -> Self {
        let mut by_id: BTreeMap<String, ModInfo> =
            mods.drain(..).map(|m| (m.id.clone(), m)).collect();
        let mut dummy_parents: BTreeMap<String, ModInfo> = BTreeMap::new();
        let mut children_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut root_ids = Vec::new();

        let ids: Vec<String> = by_id.keys().cloned().collect();
        for mod_id in ids {
            let mut parent_id = by_id.get(&mod_id).and_then(|m| m.parent.clone());
            if parent_id.is_none() {
                root_ids.push(mod_id);
                continue;
            }

            let mut visited = HashSet::new();
            visited.insert(mod_id.clone());
            let mut resolved_parent = None;

            while let Some(pid) = parent_id {
                if !visited.insert(pid.clone()) {
                    // Cycle detected: treat as root.
                    resolved_parent = None;
                    break;
                }
                let next = if let Some(existing) = by_id.get(&pid) {
                    resolved_parent = Some(pid.clone());
                    existing.parent.clone()
                } else {
                    let child = by_id.get(&mod_id).expect("mod exists");
                    dummy_parents.entry(pid.clone()).or_insert_with(|| {
                        let mut dummy = ModInfo::new(&pid, &pid, "", child.source);
                        dummy.is_real = false;
                        dummy.badges = child.badges.clone();
                        dummy.description = child.description.clone();
                        dummy.summary = child.summary.clone();
                        dummy
                    });
                    resolved_parent = Some(pid.clone());
                    None
                };
                parent_id = next;
            }

            if let Some(pid) = resolved_parent {
                children_map.entry(pid).or_default().push(mod_id);
            } else {
                root_ids.push(mod_id);
            }
        }

        for (pid, dummy) in dummy_parents {
            by_id.insert(pid.clone(), dummy);
            root_ids.push(pid);
        }

        let final_mods: Vec<ModInfo> = by_id.into_values().collect();
        let mut cat = Self {
            mods: final_mods,
            children_map,
            root_ids,
        };

        // Propagate child_has_update to parents.
        let update_parents: Vec<String> = cat
            .children_map
            .iter()
            .filter_map(|(pid, kids)| {
                let any_update = kids.iter().any(|kid| {
                    cat.get(kid)
                        .and_then(|m| m.update_info.as_ref())
                        .is_some_and(|u| u.available)
                });
                any_update.then_some(pid.clone())
            })
            .collect();
        for pid in update_parents {
            if let Some(m) = cat.mods.iter_mut().find(|m| m.id == pid) {
                m.child_has_update = true;
            }
        }

        cat
    }

    pub fn get(&self, id: &str) -> Option<&ModInfo> {
        self.mods.iter().find(|m| m.id == id)
    }

    pub fn children_of(&self, id: &str) -> Vec<&ModInfo> {
        self.children_map
            .get(id)
            .map(|ids| ids.iter().filter_map(|cid| self.get(cid)).collect())
            .unwrap_or_default()
    }

    pub fn roots(&self) -> Vec<&ModInfo> {
        self.root_ids.iter().filter_map(|id| self.get(id)).collect()
    }

    /// `ModMenu.getDisplayedModCount`.
    pub fn displayed_count(&self, config: &ModMenuConfig) -> usize {
        self.mods
            .iter()
            .filter(|m| {
                if !config.count_children && m.parent.is_some() {
                    return false;
                }
                if !config.count_libraries && m.is_library() {
                    return false;
                }
                config.count_hidden_mods || !(m.hidden || config.hidden_mods.contains(&m.id))
            })
            .count()
    }

    pub fn are_updates_available(&self, config: &ModMenuConfig) -> bool {
        if !config.update_checker {
            return false;
        }
        self.mods.iter().any(|m| {
            !config.hides(m)
                && (m.has_update(config)
                    || (m.child_has_update && !config.disable_update_checker.contains(&m.id)))
        })
    }
}
