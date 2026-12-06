//! Port of `punchy.platform.FabricPlatformHelper`: in Horizon the
//! loader is the native-mod bundle, so mod presence is answered from
//! a supplied set (the glue passes the loaded mod ids), display names
//! from a supplied map (falling back to the id, as Java's Fabric
//! lookup does), and paths come from the mod data dir the glue owns.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::services::i_platform_helper::IPlatformHelper;

pub struct FabricPlatformHelper {
    pub loaded_mods: HashSet<String>,
    pub display_names: HashMap<String, String>,
    pub development_environment: bool,
    /// The mod's data directory (the glue's per-mod folder); config
    /// and tuning paths resolve under it, replacing Java's
    /// `<gameDir>/config/punchy/...` paths.
    pub data_dir: PathBuf,
}

impl FabricPlatformHelper {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            loaded_mods: HashSet::new(),
            display_names: HashMap::new(),
            development_environment: false,
            data_dir,
        }
    }
    /// `<data_dir>/punchy_config.json` (Java: the config file path).
    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join(crate::config::punchy_config::FILE_NAME)
    }
    /// `<data_dir>/punchy_tuning.json`.
    pub fn tuning_path(&self) -> PathBuf {
        self.data_dir
            .join(crate::config::punchy_tuning_config::FILE_NAME)
    }
}

impl IPlatformHelper for FabricPlatformHelper {
    fn get_platform_name(&self) -> &str {
        // Java returns "Fabric"; the Horizon implementation reports
        // the loader it actually runs on.
        "Horizon"
    }
    fn is_mod_loaded(&self, mod_id: &str) -> bool {
        self.loaded_mods.contains(mod_id)
    }
    fn get_mod_display_name(&self, mod_id: &str) -> String {
        if mod_id.trim().is_empty() {
            return String::new();
        }
        self.display_names
            .get(mod_id)
            .filter(|name| !name.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| mod_id.to_string())
    }
    fn is_development_environment(&self) -> bool {
        self.development_environment
    }
}
