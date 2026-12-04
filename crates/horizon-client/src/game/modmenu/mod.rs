//! Mod Menu for Starling, ported from `TerraformersMC/ModMenu` (MIT).
//!
//! Modular pure-Rust implementation covering `ModMenuConfig`, `ModInfo` / `Catalog`
//! (badges, parent/child/dummy-parent grouping), `ModSearch` (`@author`, badge terms,
//! scoring), `ModsScreen` (`ModListWidget`, `DescriptionListWidget`, quick-configure,
//! links, credits, license), `ModMenuOptionsScreen`, and Title / Pause button styles.

pub mod config;
pub mod draw;
pub mod lang;
pub mod layout;
pub mod list;
pub mod model;
pub mod mods_screen;
pub mod options_screen;
pub mod search;

use std::path::Path;

use horizon_client::{hud::HudBatch, mod_list::Installed, starling_mod_api::NativeMod};
use winit::{event::MouseButton, keyboard::KeyCode};

use crate::game::{Game, Screen, packs};

use self::config::{ModMenuConfig, current};
use self::lang::{tr, tr_or};
use self::model::{Badge, Catalog, ModInfo, Source, split_title, summary_of};
use self::mods_screen::{ModsAction, ModsScreenState};
use self::options_screen::ModMenuOptionsState;

pub const ID: &str = "modmenu";

/// Master switch for Mod Menu (disabled in favor of Horizon's built-in Mods screen).
pub const ENABLED: bool = false;
pub const VERSION: &str = "0.1.0";
pub const KEY_OPEN: &str = "key.modmenu.open_menu";

/// Builds the full `Catalog` from the installed mod list + `minecraft` + `modmenu`.
pub fn build_catalog(
    game_dir: &Path,
    installed: &[Installed],
    game_version: &str,
    config: &ModMenuConfig,
) -> Catalog {
    let mut mods = Vec::new();

    let mut mc = ModInfo::new("minecraft", "Minecraft", game_version, Source::Game);
    mc.badges.insert(Badge::Minecraft);
    if config.translate_names {
        mc.translated_name = tr_or("modmenu.nameTranslation.minecraft", "Minecraft");
    }
    mc.description = tr_or(
        "modmenu.minecraft.description",
        &tr_or("modmenu.descriptionTranslation.minecraft", "The base game."),
    );
    mc.summary = summary_of(&mc.description);
    mods.push(mc);

    let mut items: Vec<(String, String, String, Option<String>, bool, bool)> = installed
        .iter()
        .map(|i| {
            let configurable = i
                .native
                .as_ref()
                .is_some_and(|n| !n.mappings.is_empty() || !n.settings.is_empty())
                || matches!(
                    i.id.as_str(),
                    "jacaranda" | "holdmyitems" | "modmenu" | "spatial_gui"
                );
            (
                i.id.clone(),
                i.title.clone(),
                i.description.clone(),
                i.problem.clone(),
                i.native.is_some(),
                configurable,
            )
        })
        .collect();

    if items.is_empty() {
        for (folder, ext, native) in [
            ("horizon-native-mods", "hnmod", true),
            ("horizon-mods", "hmod", false),
        ] {
            let Ok(read) = std::fs::read_dir(game_dir.join(folder)) else {
                continue;
            };
            for e in read.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some(ext) {
                    continue;
                }
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    items.push((
                        stem.to_lowercase(),
                        stem.to_owned(),
                        String::new(),
                        None,
                        native,
                        false,
                    ));
                }
            }
        }
    }

    for (id, title, description, problem, native, configurable) in items {
        let (name, version) = split_title(&title);
        let source = if native {
            Source::Native
        } else {
            Source::Content
        };
        let mut m = ModInfo::new(&id, &name, &version, source);
        if config.translate_names {
            m.translated_name = tr_or(&format!("modmenu.nameTranslation.{id}"), &name);
        }
        m.description = if config.translate_descriptions {
            tr_or(
                &format!("modmenu.descriptionTranslation.{id}"),
                &description,
            )
        } else {
            description
        };
        m.summary = summary_of(&m.description);
        m.has_config = configurable;
        m.problem = problem;
        if id == ID {
            m.badges.insert(Badge::Client);
            m.website = Some("https://github.com/TerraformersMC/ModMenu".to_owned());
            m.issues = Some("https://github.com/TerraformersMC/ModMenu/issues".to_owned());
            m.source_url = Some("https://github.com/TerraformersMC/ModMenu".to_owned());
            m.license.insert("MIT".to_owned());
        }
        mods.push(m);
    }

    Catalog::new(mods)
}

/// Options > Mods lists Mod Menu with its open-menu keybind.
pub fn listed(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.into(),
        title: format!(
            "{} {VERSION}",
            tr_or("modmenu.nameTranslation.modmenu", "Mod Menu")
        ),
        description: tr_or(
            "modmenu.descriptionTranslation.modmenu",
            "Adds a mod menu to view the list of mods you have installed.",
        ),
        keys: vec![[
            KEY_OPEN.into(),
            tr("key.modmenu.open_menu"),
            "key.keyboard.unknown".into(),
        ]],
    });
}

pub fn mods_button_text_for(game_dir: &Path, installed: &[Installed], is_title: bool) -> String {
    let cfg = current(game_dir);
    let cat = build_catalog(game_dir, installed, horizon_core::version::VERSION_ID, &cfg);
    draw::mods_button_label(&cat, &cfg, is_title)
}

pub fn title_mod_count_for(game_dir: &Path, installed: &[Installed]) -> String {
    let cfg = current(game_dir);
    let cat = build_catalog(game_dir, installed, horizon_core::version::VERSION_ID, &cfg);
    draw::title_mod_count_suffix(&cat, &cfg)
}

pub fn updates_badge_for(game_dir: &Path, installed: &[Installed]) -> bool {
    let cfg = current(game_dir);
    if !cfg.button_update_badge {
        return false;
    }
    let cat = build_catalog(game_dir, installed, horizon_core::version::VERSION_ID, &cfg);
    cat.are_updates_available(&cfg)
}

pub fn sync_title_modmenu(
    title: &mut crate::title::Title,
    game_dir: &Path,
    installed: &[Installed],
) {
    if !ENABLED {
        title.modmenu = None;
        return;
    }
    let cfg = current(game_dir);
    if !cfg.modify_title_screen {
        title.modmenu = None;
        return;
    }
    let cat = build_catalog(game_dir, installed, horizon_core::version::VERSION_ID, &cfg);
    let style = match cfg.mods_button_style {
        config::TitleButtonStyle::Classic => crate::title::TitleModsStyle::Classic,
        config::TitleButtonStyle::ReplaceRealms => crate::title::TitleModsStyle::ReplaceRealms,
        config::TitleButtonStyle::Shrink => crate::title::TitleModsStyle::Shrink,
        config::TitleButtonStyle::Icon => crate::title::TitleModsStyle::Icon,
    };
    title.modmenu = Some(crate::title::TitleModMenu {
        style,
        button_label: draw::mods_button_label(&cat, &cfg, true),
        count_suffix: draw::title_mod_count_suffix(&cat, &cfg),
        update_badge: cfg.button_update_badge && cat.are_updates_available(&cfg),
    });
}

pub(in crate::game) struct ModMenuScreen {
    pub(in crate::game) parent: Screen,
    pub(in crate::game) state: ModsScreenState,
}

pub(in crate::game) struct ModMenuOptionsScreen {
    pub(in crate::game) parent: Screen,
    pub(in crate::game) state: ModMenuOptionsState,
}

impl Game<'_> {
    pub(in crate::game) fn open_modmenu(&mut self, parent: Screen) {
        let dir = Self::game_dir();
        let cfg = current(&dir);
        let cat = build_catalog(
            &dir,
            &self.settings.mods.installed,
            horizon_core::version::VERSION_ID,
            &cfg,
        );
        self.modmenu_screen = Some(ModMenuScreen {
            parent,
            state: ModsScreenState::new(dir, cfg, cat),
        });
        self.set_screen(Screen::ModMenu);
    }

    pub(in crate::game) fn open_modmenu_options(&mut self, parent: Screen) {
        let dir = Self::game_dir();
        let cfg = current(&dir);
        self.modmenu_options_screen = Some(ModMenuOptionsScreen {
            parent,
            state: ModMenuOptionsState::new(dir, cfg),
        });
        self.set_screen(Screen::ModMenuOptions);
    }

    pub(in crate::game) fn modmenu_key_press(&mut self, key: KeyCode) -> bool {
        if !ENABLED || self.screen != Screen::Playing {
            return false;
        }
        let bound = self.settings.keys.get(KEY_OPEN);
        if horizon_client::keybinds::key_name(key) != Some(bound) {
            return false;
        }
        self.open_modmenu(Screen::Playing);
        self.release_use_for_keybind_screen();
        true
    }

    pub(in crate::game) fn draw_modmenu(&mut self, batch: &mut HudBatch) {
        let Some(screen) = &mut self.modmenu_screen else {
            self.set_screen(Screen::Playing);
            return;
        };
        screen.state.draw(batch, &self.gui.atlas, self.cursor);
    }

    pub(in crate::game) fn draw_modmenu_options(&mut self, batch: &mut HudBatch) {
        let Some(screen) = &mut self.modmenu_options_screen else {
            self.set_screen(Screen::Playing);
            return;
        };
        screen.state.draw(batch, &self.gui.atlas, self.cursor);
    }

    pub(in crate::game) fn modmenu_cursor_moved(&mut self) {
        let (w, h) = self.modmenu_gui_size();
        if let Some(screen) = &mut self.modmenu_screen {
            screen.state.mouse_moved(w, h, self.cursor);
        }
    }

    pub(in crate::game) fn modmenu_mouse(&mut self, pressed: bool, button: MouseButton) {
        let idx = match button {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
            MouseButton::Middle => 2,
            _ => return,
        };
        let (w, h) = self.modmenu_gui_size();
        if !pressed {
            if let Some(screen) = &mut self.modmenu_screen {
                screen.state.mouse_up();
            }
            return;
        }
        let shift = self.modifiers.shift_key();
        let action = {
            let Some(screen) = &mut self.modmenu_screen else {
                return;
            };
            screen
                .state
                .mouse_down(w, h, &self.gui.atlas, self.cursor, idx, shift)
        };
        if let Some(act) = action {
            self.handle_modmenu_action(act);
        }
    }

    pub(in crate::game) fn modmenu_options_mouse(&mut self, pressed: bool, button: MouseButton) {
        if !pressed || button != MouseButton::Left {
            return;
        }
        let (w, h) = self.modmenu_gui_size();
        let shift = self.modifiers.shift_key();
        let close = self
            .modmenu_options_screen
            .as_mut()
            .is_some_and(|s| s.state.mouse_down(w, h, self.cursor, 0, shift));
        if close {
            self.modmenu_options_close();
        }
    }

    pub(in crate::game) fn modmenu_scroll(&mut self, amount: f64) {
        let (w, h) = self.modmenu_gui_size();
        if let Some(screen) = &mut self.modmenu_screen {
            screen.state.scroll(w, h, self.cursor, amount);
        }
    }

    pub(in crate::game) fn modmenu_options_scroll(&mut self, amount: f64) {
        let (_, h) = self.modmenu_gui_size();
        if let Some(screen) = &mut self.modmenu_options_screen {
            screen.state.scroll(h, amount);
        }
    }

    pub(in crate::game) fn modmenu_key(&mut self, key: KeyCode) -> bool {
        let (w, h) = self.modmenu_gui_size();
        let Some(screen) = &mut self.modmenu_screen else {
            return false;
        };
        let action = screen.state.key_pressed(w, h, key);
        if let Some(act) = action {
            self.handle_modmenu_action(act);
        }
        true
    }

    pub(in crate::game) fn modmenu_options_key(&mut self, key: KeyCode) -> bool {
        let Some(screen) = &mut self.modmenu_options_screen else {
            return false;
        };
        if screen.state.key_pressed(key) {
            self.modmenu_options_close();
        }
        true
    }

    pub(in crate::game) fn modmenu_text(&mut self, text: &str) {
        if let Some(screen) = &mut self.modmenu_screen {
            for c in text.chars() {
                screen.state.char_typed(c);
            }
        }
    }

    pub(in crate::game) fn modmenu_typing(&self) -> bool {
        self.modmenu_screen
            .as_ref()
            .is_some_and(|s| s.state.search_focused)
    }

    pub(in crate::game) fn modmenu_close(&mut self) {
        let parent = self
            .modmenu_screen
            .take()
            .map_or(Screen::Playing, |s| s.parent);
        self.set_screen(parent);
    }

    pub(in crate::game) fn modmenu_options_close(&mut self) {
        let parent = self
            .modmenu_options_screen
            .take()
            .map_or(Screen::Playing, |s| s.parent);
        if parent == Screen::ModMenu
            && let Some(screen) = &mut self.modmenu_screen
        {
            let dir = Self::game_dir();
            let cfg = current(&dir);
            let cat = build_catalog(
                &dir,
                &self.settings.mods.installed,
                horizon_core::version::VERSION_ID,
                &cfg,
            );
            screen.state.reload(cfg, cat);
        }
        self.set_screen(parent);
    }

    fn handle_modmenu_action(&mut self, action: ModsAction) {
        match action {
            ModsAction::Close => self.modmenu_close(),
            ModsAction::OpenOptions => self.open_modmenu_options(Screen::ModMenu),
            ModsAction::Configure(id) => match id.as_str() {
                "jacaranda" => self.open_jacaranda(Screen::ModMenu),
                "holdmyitems" => self.open_holdmyitems(Screen::ModMenu),
                "modmenu" => self.open_modmenu_options(Screen::ModMenu),
                "spatial_gui" => self.open_spatial_gui_config(Screen::ModMenu),
                _ => self.open_options_at(true, horizon_client::options_ui::Page::Mods),
            },
            ModsAction::OpenLink(url) => {
                self.confirm_trusted_link(&url, Screen::ModMenu);
            }
            ModsAction::OpenFolder(dir) => {
                let _ = std::fs::create_dir_all(&dir);
                packs::open_folder(&dir);
            }
            ModsAction::OpenCredits => self.open_win_screen(false, super::win::Finish::Options),
        }
    }

    fn modmenu_gui_size(&self) -> (f32, f32) {
        self.renderer.as_ref().map_or((427.0, 240.0), |r| {
            let b = self.interface_batch([r.config.width, r.config.height]);
            (b.width, b.height)
        })
    }
}
