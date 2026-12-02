//! Imports cached by preset filename. A preset cannot recursively import other presets.

use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use super::super::config::{ConfigIo, PresetLayer, PresetParts};
use super::{Choice, ItemFacts, Resolver, Source};

pub struct Presets {
    dir: PathBuf,
    loaded: HashMap<String, Option<Resolver>>,
}

impl Presets {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            loaded: HashMap::new(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn files(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<_> = files
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                let (_, ext) = name.rsplit_once('.')?;
                if !ext.eq_ignore_ascii_case("txt") && !ext.eq_ignore_ascii_case("json") {
                    return None;
                }
                self.file_path(&name).map(|_| name)
            })
            .collect();
        out.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        out
    }

    pub fn readable(&mut self, file: &str) -> bool {
        self.resolver(file).is_some()
    }

    pub(super) fn forget(&mut self) {
        self.loaded.clear();
    }

    fn file_path(&self, file: &str) -> Option<PathBuf> {
        if file.trim().is_empty() {
            return None;
        }
        let mut relative = PathBuf::new();
        for component in Path::new(file).components() {
            match component {
                Component::Normal(name) => relative.push(name),
                Component::CurDir => {}
                Component::ParentDir if relative.pop() => {}
                _ => return None,
            }
        }
        let dir = self.dir.canonicalize().ok()?;
        let path = dir.join(relative).canonicalize().ok()?;
        (path.starts_with(dir) && path.is_file()).then_some(path)
    }

    fn resolver(&mut self, file: &str) -> Option<&mut Resolver> {
        if !self.loaded.contains_key(file) {
            let resolver = self
                .file_path(file)
                .and_then(|path| ConfigIo::from_shared_file(&path))
                .map(|mut config| {
                    config.presets.clear();
                    Resolver::new(config)
                });
            self.loaded.insert(file.into(), resolver);
        }
        self.loaded.get_mut(file)?.as_mut()
    }

    pub(super) fn over(
        &mut self,
        layers: &[PresetLayer],
        facts: &(impl ItemFacts + ?Sized),
        mut own: Choice,
    ) -> Choice {
        for layer in layers.iter().rev() {
            if !layer.enabled || !layer.scope.covers(facts) {
                continue;
            }
            let Some(resolver) = self.resolver(&layer.file) else {
                continue;
            };
            let mut top = resolver.choose(facts);
            let Some(top_look) = top.look.take() else {
                continue;
            };
            if !matches!(layer.parts, PresetParts::All | PresetParts::AllButTrails) {
                // Filtered effects keep the lower look's name and palette label.
                top.palette = own.palette;
            }
            top.look = Some(match layer.parts.over(own.look.as_deref(), &top_look) {
                Cow::Borrowed(_) => top_look,
                Cow::Owned(look) => Arc::new(look),
            });
            top.reason.preset = Some(Arc::from(layer.name()));
            top.source = Source::Preset;
            top.rule_index = None;
            own = top;
        }
        own
    }
}
