//! Editor profile selection, creation, renaming, deletion, and default-linking
//! (`EditorProfiles.java`).

use super::history::EditorHistory;
use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::profiles::{ConfigManager, copy_profile_settings};
use std::path::Path;

pub const MAX_ENTRIES: usize = 8;

/// Tracks which profile slot is currently open in the visual editor.
#[derive(Clone, Debug, Default)]
pub struct EditorProfiles {
    pub selected: usize,
}

impl EditorProfiles {
    pub fn count(mgr: &ConfigManager) -> usize {
        mgr.profiles.names().len()
    }

    pub fn can_add(mgr: &ConfigManager) -> bool {
        Self::count(mgr) < MAX_ENTRIES
    }

    pub fn name(mgr: &ConfigManager, slot: usize) -> Option<String> {
        mgr.profiles.names().get(slot).cloned()
    }

    pub fn default_slot(mgr: &ConfigManager) -> usize {
        let Some(linked) = mgr.profiles.linked() else {
            return 0;
        };
        mgr.profiles
            .names()
            .iter()
            .position(|n| n == linked)
            .unwrap_or(0)
    }

    pub fn label(mgr: &ConfigManager, slot: usize) -> String {
        let name = Self::name(mgr, slot).unwrap_or_default();
        if slot == Self::default_slot(mgr) {
            format!("§e★ §r{name}")
        } else {
            name
        }
    }

    pub fn begin(&mut self, mgr: &mut ConfigManager) {
        self.selected = Self::default_slot(mgr);
        mgr.editor_config = None;
    }

    pub fn end(&mut self, mgr: &mut ConfigManager, base: &mut SpatialGuiConfig, game_dir: &Path) {
        self.save_current(mgr, base, game_dir);
        self.selected = Self::default_slot(mgr);
        mgr.editor_config = None;
    }

    pub fn save_current(
        &self,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
        game_dir: &Path,
    ) {
        if let Some(name) = Self::name(mgr, self.selected) {
            let source = mgr.editor_config.as_ref().unwrap_or(base);
            mgr.profiles.refresh_profile(&name, source);
            if self.selected == Self::default_slot(mgr)
                && let Some(ref editor) = mgr.editor_config
            {
                copy_profile_settings(editor, base);
            }
            mgr.save_profiles(game_dir);
            base.save(game_dir);
        }
    }

    pub fn select(
        &mut self,
        slot: usize,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
        history: &mut EditorHistory,
        game_dir: &Path,
    ) {
        let count = Self::count(mgr);
        if slot == self.selected || slot >= count {
            return;
        }
        self.save_current(mgr, base, game_dir);
        if let Some(name) = Self::name(mgr, slot)
            && let Some(target) = mgr.profiles.get_profile_config(&name, base)
        {
            self.selected = slot;
            mgr.editor_config = Some(target);
            history.reset();
        }
    }

    pub fn can_set_default(&self, mgr: &ConfigManager) -> bool {
        self.selected != Self::default_slot(mgr)
    }

    pub fn set_as_default(
        &mut self,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
        history: &mut EditorHistory,
        game_dir: &Path,
    ) {
        if !self.can_set_default(mgr) {
            return;
        }
        if let Some(prev) = mgr.profiles.linked().map(str::to_owned) {
            mgr.profiles.refresh_profile(&prev, base);
        }
        if let Some(edited) = mgr.editor_config.take() {
            copy_profile_settings(&edited, base);
        }
        if let Some(name) = Self::name(mgr, self.selected) {
            mgr.profiles.set_linked(Some(name.clone()));
            mgr.profiles.refresh_profile(&name, base);
        }
        mgr.editor_config = Some(base.clone());
        history.reset();
        mgr.save_profiles(game_dir);
        base.save(game_dir);
    }

    pub fn add(
        &self,
        mgr: &mut ConfigManager,
        base: &SpatialGuiConfig,
        game_dir: &Path,
    ) -> Option<usize> {
        if !Self::can_add(mgr) {
            return None;
        }
        mgr.profiles.add_next(base);
        mgr.save_profiles(game_dir);
        Some(Self::count(mgr).saturating_sub(1))
    }

    pub fn rename(&self, slot: usize, new_name: &str, mgr: &mut ConfigManager, game_dir: &Path) {
        if let Some(old) = Self::name(mgr, slot)
            && mgr.profiles.rename(&old, new_name)
        {
            mgr.save_profiles(game_dir);
        }
    }

    pub fn can_delete(mgr: &ConfigManager, slot: usize) -> bool {
        Self::count(mgr) > 1 && slot != Self::default_slot(mgr)
    }

    pub fn delete(
        &mut self,
        slot: usize,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
        history: &mut EditorHistory,
        game_dir: &Path,
    ) {
        if !Self::can_delete(mgr, slot) {
            return;
        }
        if let Some(name) = Self::name(mgr, slot)
            && mgr.profiles.remove(&name)
        {
            let next = Self::default_slot(mgr);
            self.selected = next;
            mgr.editor_config =
                Self::name(mgr, next).and_then(|n| mgr.profiles.get_profile_config(&n, base));
            history.reset();
            mgr.save_profiles(game_dir);
        }
    }
}
