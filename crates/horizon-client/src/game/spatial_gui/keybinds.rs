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
    /// The player's bindings from Options > Mods (`Mods::binding`), already resolved to key
    /// names: what `matches_*` reads, so a rebind takes effect. `None` until the host fills it.
    pub bound_open_config: Option<String>,
    pub bound_open_editor: Option<String>,
    pub bound_reload_profiles: Option<String>,
    pub bound_open_profile_picker: Option<String>,
    pub bound_toggle_mouse_free: Option<String>,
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
            bound_open_config: None,
            bound_open_editor: None,
            bound_reload_profiles: None,
            bound_open_profile_picker: None,
            bound_toggle_mouse_free: None,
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
            bound_open_config: None,
            bound_open_editor: None,
            bound_reload_profiles: None,
            bound_open_profile_picker: None,
            bound_toggle_mouse_free: None,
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

    /// The `KeyCode` for `action`: the player's binding from Options > Mods when the host set
    /// one, else the JSON keybind (`keybinds.json`) or the default.
    fn bound(&self, action: BindAction, fallback: Option<KeyCode>) -> Option<KeyCode> {
        self.binding_for(action)
            .and_then(horizon_client_input::keybinds::key_code)
            .or(fallback)
    }

    pub fn matches_open_config(&self, key: KeyCode) -> bool {
        self.bound(BindAction::OpenConfig, self.open_config) == Some(key)
    }

    pub fn matches_open_editor(&self, key: KeyCode) -> bool {
        self.bound(BindAction::OpenEditor, self.open_editor) == Some(key)
    }

    pub fn matches_profile_picker(&self, key: KeyCode) -> bool {
        self.bound(BindAction::ProfilePicker, self.open_profile_picker) == Some(key)
    }

    pub fn matches_reload_profiles(&self, key: KeyCode) -> bool {
        self.bound(BindAction::ReloadProfiles, self.reload_profiles) == Some(key)
    }

    pub fn matches_toggle_mouse_free(&self, key: KeyCode) -> bool {
        self.bound(BindAction::ToggleMouseFree, self.toggle_mouse_free) == Some(key)
    }

    /// The player's binding for `action` from Options > Mods, as the key name `key_code` reads
    /// (`key.keyboard.z`), or `None` when the host has set none.
    pub fn binding_for(&self, action: BindAction) -> Option<&str> {
        match action {
            BindAction::OpenConfig => self.bound_open_config.as_deref(),
            BindAction::OpenEditor => self.bound_open_editor.as_deref(),
            BindAction::ReloadProfiles => self.bound_reload_profiles.as_deref(),
            BindAction::ProfilePicker => self.bound_open_profile_picker.as_deref(),
            BindAction::ToggleMouseFree => self.bound_toggle_mouse_free.as_deref(),
        }
    }

    /// Fills the player's bindings from Options > Mods. `None` for a key keeps the JSON one.
    #[allow(clippy::too_many_arguments)]
    pub fn set_bindings(
        &mut self,
        open_config: Option<String>,
        open_editor: Option<String>,
        reload_profiles: Option<String>,
        profile_picker: Option<String>,
        toggle_mouse_free: Option<String>,
    ) {
        self.bound_open_config = open_config;
        self.bound_open_editor = open_editor;
        self.bound_reload_profiles = reload_profiles;
        self.bound_open_profile_picker = profile_picker;
        self.bound_toggle_mouse_free = toggle_mouse_free;
    }
}

impl Keybinds {
    /// Fills the player's bindings from Options > Mods, one `native_mod_key` result per
    /// action. `None` keeps the JSON keybind for that action.
    pub fn read_engine_bindings(&mut self, read: impl Fn(BindAction) -> Option<String>) {
        self.set_bindings(
            read(BindAction::OpenConfig),
            read(BindAction::OpenEditor),
            read(BindAction::ReloadProfiles),
            read(BindAction::ProfilePicker),
            read(BindAction::ToggleMouseFree),
        );
    }

    pub fn profile_picker_key_name(&self) -> Option<&'static str> {
        self.open_profile_picker.map(key_label)
    }
}

/// The keys Spatial GUI offers in Options > Mods, and the name the engine stores each under.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindAction {
    OpenConfig,
    OpenEditor,
    ReloadProfiles,
    ProfilePicker,
    ToggleMouseFree,
}

impl BindAction {
    /// Every bindable name, in the order the mod's page lists them.
    pub const ALL: [Self; 5] = [
        Self::OpenConfig,
        Self::OpenEditor,
        Self::ProfilePicker,
        Self::ReloadProfiles,
        Self::ToggleMouseFree,
    ];

    /// The name the engine stores the binding under (`key.spatial-gui.<kind>`).
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenConfig => "key.spatial-gui.open_config",
            Self::OpenEditor => "key.spatial-gui.open_editor",
            Self::ReloadProfiles => "key.spatial-gui.reload_profiles",
            Self::ProfilePicker => "key.spatial-gui.open_profile_picker",
            Self::ToggleMouseFree => "key.spatial-gui.toggle_mouse_free",
        }
    }

    /// The key name used when the player has not bound one (Java's defaults).
    pub fn default_key(self) -> &'static str {
        match self {
            Self::ProfilePicker => "key.keyboard.grave.accent",
            Self::ToggleMouseFree => "key.keyboard.left.alt",
            _ => "key.keyboard.unknown",
        }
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
