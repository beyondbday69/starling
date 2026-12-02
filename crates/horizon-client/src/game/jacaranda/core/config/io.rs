use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use super::JacarandaConfig;

pub struct ConfigIo {
    dir: PathBuf,
}

impl ConfigIo {
    pub const FILE: &str = "jacaranda.json";
    const BROKEN: &str = "jacaranda.json.broken";
    const MAX_SHARED_BYTES: u64 = 8_000_000;

    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn presets_dir(&self) -> PathBuf {
        self.dir.join("presets")
    }

    pub fn load(&self) -> JacarandaConfig {
        let path = self.dir.join(Self::FILE);
        let read = match fs::read_to_string(&path) {
            Ok(json) => JacarandaConfig::read_json(strip_bom(&json)).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let config = JacarandaConfig::defaults();
                self.save(&config);
                return config;
            }
            Err(e) => Err(e),
        };
        match read {
            Ok(config) => config,
            Err(error) => {
                log::error!(
                    "Jacaranda: could not read {}; using defaults: {error}",
                    path.display()
                );
                if let Err(error) = fs::copy(&path, self.dir.join(Self::BROKEN)) {
                    log::warn!("Jacaranda: could not back up {}: {error}", path.display());
                }
                JacarandaConfig::defaults()
            }
        }
    }

    pub fn save(&self, config: &JacarandaConfig) -> bool {
        match self.write(config) {
            Ok(()) => true,
            Err(error) => {
                log::error!(
                    "Jacaranda: could not save to {}: {error}",
                    self.dir.display()
                );
                false
            }
        }
    }

    fn write(&self, config: &JacarandaConfig) -> io::Result<()> {
        fs::create_dir_all(self.dir.join("shapes"))?;
        fs::create_dir_all(self.dir.join("particles"))?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.dir)?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, config)?;
            writer.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(self.dir.join(Self::FILE))?;
        Ok(())
    }

    pub fn to_json(config: &JacarandaConfig) -> serde_json::Result<String> {
        serde_json::to_string_pretty(config)
    }

    pub fn from_json(json: &str) -> Option<JacarandaConfig> {
        JacarandaConfig::read_json(strip_bom(json)).ok()
    }

    /// A clipboard payload may wrap a JSON object in prose or name a local preset file.
    pub fn from_shared(text: &str) -> Option<JacarandaConfig> {
        let trimmed = strip_bom(text.trim()).trim();
        if !trimmed.contains('{') && trimmed.encode_utf16().count() < 1024 {
            let path = trimmed
                .strip_prefix('"')
                .and_then(|p| p.strip_suffix('"'))
                .unwrap_or(trimmed);
            Self::from_shared_file(Path::new(path))
        } else {
            Self::shared_object(trimmed)
        }
    }

    /// Read the contents of an already selected preset path, not a clipboard payload.
    pub fn from_shared_file(path: &Path) -> Option<JacarandaConfig> {
        Self::shared_object(&Self::read_shared_file(path)?)
    }

    fn read_shared_file(path: &Path) -> Option<String> {
        let metadata = fs::metadata(path).ok()?;
        if !metadata.is_file() || metadata.len() >= Self::MAX_SHARED_BYTES {
            return None;
        }
        let mut text = String::new();
        File::open(path)
            .ok()?
            .take(Self::MAX_SHARED_BYTES)
            .read_to_string(&mut text)
            .ok()?;
        ((text.len() as u64) < Self::MAX_SHARED_BYTES).then_some(text)
    }

    fn shared_object(text: &str) -> Option<JacarandaConfig> {
        let (start, end) = (text.find('{')?, text.rfind('}')?);
        (start < end)
            .then(|| Self::from_json(&text[start..=end]))
            .flatten()
    }
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::super::style::TrailShape;
    use super::*;

    #[test]
    fn config_file_is_created_replaced_and_preserved_if_broken() {
        let tmp = tempfile::tempdir().unwrap();
        let io = ConfigIo::new(tmp.path());
        let mut config = io.load();
        assert_eq!(config.looks["jacaranda"].outline.width, 0.3);
        assert!(tmp.path().join("shapes").is_dir());
        assert!(tmp.path().join("particles").is_dir());
        config.enabled = false;
        assert!(io.save(&config));
        assert_eq!(io.load(), config);
        let path = tmp.path().join(ConfigIo::FILE);
        fs::write(&path, "{broken}").unwrap();
        assert!(io.load().enabled);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{broken}");
        assert_eq!(
            fs::read_to_string(tmp.path().join("jacaranda.json.broken")).unwrap(),
            "{broken}"
        );
    }

    #[test]
    fn shared_presets_parse_wrapped_text_and_local_paths() {
        let text = " \u{feff} Share: {\"previewItem\":\"minecraft:elytra\"} (end)";
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("shared preset.txt");
        fs::write(&path, text).unwrap();
        let expected = ConfigIo::from_shared(text).unwrap();
        assert_eq!(expected.preview_item, "minecraft:elytra");
        assert_eq!(
            ConfigIo::from_shared(&format!("\"{}\"", path.display())).unwrap(),
            expected
        );
        assert!(ConfigIo::from_shared("{not JSON}").is_none());
        let oversized = tmp.path().join("too large.json");
        File::create(&oversized)
            .unwrap()
            .set_len(ConfigIo::MAX_SHARED_BYTES)
            .unwrap();
        assert!(ConfigIo::from_shared(oversized.to_str().unwrap()).is_none());
    }

    #[test]
    fn jacaranda_v1_width_and_v4_trail_changes_leave_custom_values_alone() {
        let config = ConfigIo::from_json(
            r#"{
            "version":1,
            "looks":{
                "radiant":{"outline":{"width":1.5}},
                "ember":{"outline":{"width":0.8},"trail":null},
                "arcane":{"outline":{"width":1.0},"trail":{"shape":"STREAK"}}
            }
        }"#,
        )
        .unwrap();
        assert_eq!(config.version, 4);
        assert_eq!(config.looks["radiant"].outline.width, 0.5);
        assert_eq!(config.looks["ember"].outline.width, 0.8);
        assert_eq!(config.looks["ember"].trail.shape, TrailShape::Flame);
        assert_eq!(config.looks["arcane"].trail.shape, TrailShape::Streak);
        assert!(!config.looks["radiant"].trail.enabled);
    }

    #[test]
    fn v3_refreshes_an_unchanged_look_but_keeps_player_edits() {
        let original = r#"{"name":"Renamed","outline":{"mode":"GRADIENT","animation":"SHIMMER","speed":0.6},"glow":{"intensity":0.55},"light":{"level":9}}"#;
        let read = |style| {
            ConfigIo::from_json(&format!(
                r#"{{"version":2,"looks":{{"auto_base":{style}}}}}"#
            ))
            .unwrap()
        };
        let imported = read(original);
        assert_eq!(imported.looks["auto_base"].name, "Renamed");
        assert!(imported.looks["auto_base"].fullbright_item);
        assert!(imported.looks["auto_base"].halo.enabled);
        let edited = read(&original.replace("0.55", "0.7"));
        assert!(!edited.looks["auto_base"].fullbright_item);
        assert_eq!(edited.looks["auto_base"].glow.intensity, 0.7);
    }

    #[test]
    fn imports_repair_config_and_preserve_editor_order() {
        let config = ConfigIo::from_json(r#"{
            "looks":{"z":{},"gone":null,"a":{}},
            "groups":{"mine":{"name":null}},
            "styles":["a","z", "auto_base",null,"z","gone"],
            "rules":[null,{"target":null,"items":[null," ","minecraft:diamond_sword"],"look":null,"levelMin":7,"levelMax":3}],
            "presets":[null,{"file":" "},{"file":"look.json","scope":null}],
            "performance":{"effectDistance":90,"outlineDistance":12},
            "lights":{"maxSources":0}, "auto":{"minRarity":7},"previewItem":" "
        }"#).unwrap();
        assert_eq!(
            config.looks.keys().map(String::as_str).collect::<Vec<_>>(),
            ["z", "a", "auto_base"]
        );
        assert_eq!(config.styles, ["a", "z"]);
        assert_eq!(config.groups["mine"].name, "Group");
        assert_eq!(config.rules[0].level_max, 7);
        assert_eq!(config.rules[0].look, "none");
        assert_eq!(config.rules[0].items, ["minecraft:diamond_sword"]);
        assert_eq!(config.presets[0].name(), "look");
        assert_eq!(config.presets.len(), 1);
        assert!(config.presets[0].enabled);
        assert_eq!(config.performance.outline_distance, 90.0);
        assert_eq!(config.lights.max_sources, 1);
        assert_eq!(config.auto.min_rarity, 3);
        assert_eq!(config.preview_item, "minecraft:diamond_sword");
        let serialized = ConfigIo::to_json(&config).unwrap();
        let decoded = ConfigIo::from_json(&serialized).unwrap();
        assert_eq!(
            decoded.looks.keys().collect::<Vec<_>>(),
            config.looks.keys().collect::<Vec<_>>()
        );
        assert_eq!(decoded, config);
        assert_eq!(
            decoded
                .looks
                .values()
                .map(|s| s.name.as_str())
                .collect::<HashSet<_>>()
                .len(),
            2
        );
    }
}
