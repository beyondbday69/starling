//! Keybind definitions, JSON persistence, and actions for Spatial GUI (`SpatialGUIKeybinds.java`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;

/// Serializable keybind names stored in `config/spatial-gui/keybinds.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct KeybindsFile {
    open_config: Option<String>,
    open_editor: Option<String>,
    open_profile_picker: Option<String>,
    reload_profiles: Option<String>,
    toggle_mouse_free: Option<String>,
}

/// Keybinds owned by Spatial GUI.
#[derive(Clone, Debug)]
pub struct Keybinds {
    pub open_config: Option<KeyCode>,
    pub open_editor: Option<KeyCode>,
    pub open_profile_picker: Option<KeyCode>,
    pub reload_profiles: Option<KeyCode>,
    pub toggle_mouse_free: Option<KeyCode>,
    pub toggle_mouse_free_held: bool,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            open_config: None,
            open_editor: None,
            open_profile_picker: Some(KeyCode::Backquote),
            reload_profiles: None,
            toggle_mouse_free: Some(KeyCode::AltLeft),
            toggle_mouse_free_held: false,
        }
    }
}

impl Keybinds {
    pub fn keybinds_path(game_dir: &Path) -> PathBuf {
        game_dir
            .join("config")
            .join("spatial-gui")
            .join("keybinds.json")
    }

    pub fn load(game_dir: &Path) -> Self {
        let path = Self::keybinds_path(game_dir);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(file) = serde_json::from_str::<KeybindsFile>(&raw) else {
            return Self::default();
        };
        Self {
            open_config: file.open_config.as_deref().and_then(parse_key_name),
            open_editor: file.open_editor.as_deref().and_then(parse_key_name),
            open_profile_picker: file
                .open_profile_picker
                .as_deref()
                .and_then(parse_key_name)
                .or(Some(KeyCode::Backquote)),
            reload_profiles: file.reload_profiles.as_deref().and_then(parse_key_name),
            toggle_mouse_free: file
                .toggle_mouse_free
                .as_deref()
                .and_then(parse_key_name)
                .or(Some(KeyCode::AltLeft)),
            toggle_mouse_free_held: false,
        }
    }

    pub fn save(&self, game_dir: &Path) {
        let path = Self::keybinds_path(game_dir);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let file = KeybindsFile {
            open_config: self.open_config.map(|k| key_name(k).to_owned()),
            open_editor: self.open_editor.map(|k| key_name(k).to_owned()),
            open_profile_picker: self.open_profile_picker.map(|k| key_name(k).to_owned()),
            reload_profiles: self.reload_profiles.map(|k| key_name(k).to_owned()),
            toggle_mouse_free: self.toggle_mouse_free.map(|k| key_name(k).to_owned()),
        };
        if let Ok(json) = serde_json::to_string_pretty(&file) {
            let _ = fs::write(path, json);
        }
    }

    pub fn matches_open_config(&self, key: KeyCode) -> bool {
        self.open_config == Some(key)
    }

    pub fn matches_open_editor(&self, key: KeyCode) -> bool {
        self.open_editor == Some(key)
    }

    pub fn matches_profile_picker(&self, key: KeyCode) -> bool {
        self.open_profile_picker == Some(key)
    }

    pub fn matches_reload_profiles(&self, key: KeyCode) -> bool {
        self.reload_profiles == Some(key)
    }

    pub fn matches_toggle_mouse_free(&self, key: KeyCode) -> bool {
        self.toggle_mouse_free == Some(key)
    }

    pub fn profile_picker_key_name(&self) -> Option<&'static str> {
        self.open_profile_picker.map(key_label)
    }
}

pub(crate) fn key_name(key: KeyCode) -> &'static str {
    match key {
        KeyCode::Backquote => "grave",
        KeyCode::AltLeft => "left_alt",
        KeyCode::AltRight => "right_alt",
        KeyCode::KeyG => "g",
        KeyCode::KeyH => "h",
        KeyCode::KeyR => "r",
        KeyCode::KeyZ => "z",
        KeyCode::KeyY => "y",
        KeyCode::F6 => "f6",
        KeyCode::F7 => "f7",
        KeyCode::F8 => "f8",
        KeyCode::F9 => "f9",
        _ => "unknown",
    }
}

pub(crate) fn parse_key_name(name: &str) -> Option<KeyCode> {
    match name.trim().to_ascii_lowercase().as_str() {
        "grave" | "`" => Some(KeyCode::Backquote),
        "left_alt" | "lalt" => Some(KeyCode::AltLeft),
        "right_alt" | "ralt" => Some(KeyCode::AltRight),
        "g" => Some(KeyCode::KeyG),
        "h" => Some(KeyCode::KeyH),
        "r" => Some(KeyCode::KeyR),
        "z" => Some(KeyCode::KeyZ),
        "y" => Some(KeyCode::KeyY),
        "f6" => Some(KeyCode::F6),
        "f7" => Some(KeyCode::F7),
        "f8" => Some(KeyCode::F8),
        "f9" => Some(KeyCode::F9),
        _ => None,
    }
}

pub(crate) fn key_label(key: KeyCode) -> &'static str {
    match key {
        KeyCode::Backquote => "`",
        KeyCode::AltLeft => "Left Alt",
        KeyCode::AltRight => "Right Alt",
        KeyCode::KeyG => "G",
        KeyCode::KeyH => "H",
        KeyCode::KeyR => "R",
        KeyCode::KeyZ => "Z",
        KeyCode::KeyY => "Y",
        KeyCode::F6 => "F6",
        KeyCode::F7 => "F7",
        KeyCode::F8 => "F8",
        KeyCode::F9 => "F9",
        _ => "Key",
    }
}
