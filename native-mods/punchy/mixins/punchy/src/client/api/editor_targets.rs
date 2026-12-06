//! Port of `punchy.client.api.EditorTargets`: the Hand
//! Editor's mod targets — poses other mods expose to the
//! editor, persisted per profile under `extras/<name>.json`.
//!
//! The file shape is Java's: one JSON object keyed by target
//! id, each value an object with optional `left` / `right`
//! arrays of exactly 10 numbers (a pose: the editor's 10-float
//! pose vector). Reads tolerate a missing or malformed file
//! (Java logs and continues with an empty object); writes merge
//! into the existing file's object, as in Java. Pose reads and
//! writes run under `catch_unwind`, mirroring Java's
//! `RuntimeException | LinkageError` catch, and a pose is only
//! accepted at exactly 10 floats.
//!
//! This module defines `Entry`, the `kinds::EDITOR_TARGET`
//! registry's value type (Java's `EditorTargets.Entry`).

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::{Map, Value};

use crate::api::punchy_api::PoseTarget;
use crate::config::punchy_config::PunchyConfig;

use super::kinds;

/// Java's `FOLDER`: the profiles subfolder the files live in.
pub const FOLDER: &str = "extras";

/// Java's `EditorTargets.Entry`: one editor target — an id, a
/// label for the editor's list, and the pose target itself.
/// The registry value type for `kinds::EDITOR_TARGET`. The
/// target sits behind a `RefCell` because the public
/// `PoseTarget::write` takes `&mut self` while registrations
/// are shared.
#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub target: Rc<RefCell<dyn PoseTarget>>,
}

impl Entry {
    pub fn new(id: String, label: String, target: Rc<RefCell<dyn PoseTarget>>) -> Self {
        Self { id, label, target }
    }
}

/// Java's `EditorTargets.all()`: every registered target that
/// counts under the config's built-in-mod-support flag.
pub fn all(config: &PunchyConfig) -> Vec<Entry> {
    let flag = config.built_in_mod_support_effective();
    kinds::EDITOR_TARGET
        .list()
        .into_iter()
        .filter(|reg| reg.counts(flag))
        .map(|reg| reg.value.clone())
        .collect()
}

fn file(profiles: &Path, name: &str) -> PathBuf {
    profiles.join(FOLDER).join(format!("{name}.json"))
}

/// Java's `EditorTargets.save(profiles, name)`: write every
/// target's current poses into the profile's file, merged over
/// whatever the file already holds.
pub fn save(profiles: &Path, name: &str, config: &PunchyConfig) {
    let list = all(config);
    if list.is_empty() {
        return;
    }
    let path = file(profiles, name);
    let mut root = read(&path);
    for entry in &list {
        let mut obj = Map::new();
        for (index, key) in ["left", "right"].iter().enumerate() {
            if let Some(pose) = read_pose(entry, index == 0) {
                obj.insert(
                    (*key).to_string(),
                    Value::Array(pose.iter().map(|f| serde_json::json!(*f)).collect()),
                );
            }
        }
        root.insert(entry.id.clone(), Value::Object(obj));
    }
    if let Some(parent) = path.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            log::warn!(
                "Punchy: could not save the Hand Editor's mod targets of the profile {name}: {error}"
            );
            return;
        }
    }
    if let Err(error) = std::fs::write(&path, Value::Object(root).to_string()) {
        log::warn!(
            "Punchy: could not save the Hand Editor's mod targets of the profile {name}: {error}"
        );
    }
}

/// Java's `EditorTargets.load(profiles, name)`: push the
/// profile file's stored poses into the targets.
pub fn load(profiles: &Path, name: &str, config: &PunchyConfig) {
    let list = all(config);
    if list.is_empty() {
        return;
    }
    let root = read(&file(profiles, name));
    for entry in &list {
        let Some(obj) = root.get(&entry.id).and_then(Value::as_object) else {
            continue;
        };
        for (index, key) in ["left", "right"].iter().enumerate() {
            let Some(array) = obj.get(*key).and_then(Value::as_array) else {
                continue;
            };
            if array.len() != 10 {
                continue;
            }
            let mut pose = [0.0_f32; 10];
            let mut ok = true;
            for (slot, value) in pose.iter_mut().zip(array) {
                match value.as_f64() {
                    Some(number) => *slot = number as f32,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                write_pose(entry, index == 0, &pose);
            }
        }
    }
}

/// Java's `EditorTargets.delete(profiles, name)`.
pub fn delete(profiles: &Path, name: &str) {
    if let Err(error) = std::fs::remove_file(file(profiles, name)) {
        if error.kind() != std::io::ErrorKind::NotFound {
            log::warn!(
                "Punchy: could not delete the Hand Editor's mod targets of the profile {name}: {error}"
            );
        }
    }
}

/// Java's `read(file)`: the file's JSON object, or an empty
/// object when the file is missing, unreadable, or not an
/// object (Java logs the read failures).
fn read(path: &Path) -> Map<String, Value> {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(obj)) => obj,
            Ok(_) => Map::new(),
            Err(error) => {
                log::warn!("Punchy: could not read {}: {error}", path.display());
                Map::new()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(error) => {
            log::warn!("Punchy: could not read {}: {error}", path.display());
            Map::new()
        }
    }
}

/// Java's `readPose(e, leftArm)`: the target's pose for the
/// arm, cloned, when it is exactly 10 floats; `None` on any
/// failure (logged once per call, as in Java).
pub fn read_pose(entry: &Entry, left_arm: bool) -> Option<[f32; 10]> {
    let target = entry.target.clone();
    match catch_unwind(AssertUnwindSafe(|| target.borrow().read(left_arm))) {
        Ok(pose) if pose.len() == 10 => {
            let mut out = [0.0_f32; 10];
            out.copy_from_slice(&pose);
            Some(out)
        }
        Ok(_) => None,
        Err(_) => {
            log::warn!("Punchy: the Hand Editor target {} failed", entry.id);
            None
        }
    }
}

/// Java's `writePose(e, leftArm, pose)`: push a pose into the
/// target (cloned in); false on failure.
pub fn write_pose(entry: &Entry, left_arm: bool, pose: &[f32; 10]) -> bool {
    let target = entry.target.clone();
    let pose = *pose;
    match catch_unwind(AssertUnwindSafe(|| {
        target.borrow_mut().write(left_arm, &pose)
    })) {
        Ok(()) => true,
        Err(_) => {
            log::warn!("Punchy: the Hand Editor target {} failed", entry.id);
            false
        }
    }
}
