//! Port of `punchy.client.api.CompatData`: the compat-data texts
//! mods contribute (JSON objects, validated on arrival) that the
//! tuning loader reads as one sorted set, plus the change watch
//! that asks the engine for a tuning reload when the set changes
//! after it was first read.
//!
//! The texts live in `kinds::COMPAT_DATA` (registered through
//! `ApiRegistry::add`, as in Java); [`texts`] arms the
//! loaded-version watch, and [`tick`] — called from the engine's
//! tick start — fires the reload through the engine bridge when
//! the registry version has moved since.

use std::cell::Cell;

use super::{api_registry, engine, kinds};

thread_local! {
    static LOADED: Cell<bool> = const { Cell::new(false) };
    static LOADED_VERSION: Cell<i32> = const { Cell::new(-1) };
}

/// Java's `CompatData.put`: validate a contributed compat text —
/// it must parse as a JSON object — and register it under its
/// contributor id. Invalid texts are logged and ignored, as in
/// Java.
pub fn put(id: &str, json: &str) {
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(value) if value.is_object() => {
            api_registry::add(&kinds::COMPAT_DATA, id, json.to_string());
        }
        Ok(_) => {
            log::warn!(
                "Punchy API: the compat data of {id} is not a JSON object, so it was ignored"
            );
        }
        Err(error) => {
            log::warn!(
                "Punchy API: the compat data of {id} cannot be read, so it was ignored: {error}"
            );
        }
    }
}

/// Java's `CompatData.texts`: the counting registrations' texts,
/// sorted by contributor id then registration order; the
/// loaded-version watch is (re)armed at the registry's current
/// version.
pub fn texts() -> Vec<String> {
    LOADED.with(|loaded| loaded.set(true));
    LOADED_VERSION.with(|version| version.set(kinds::COMPAT_DATA.version()));
    let built_in = api_registry::built_in_mod_support();
    let mut counting: Vec<_> = kinds::COMPAT_DATA
        .list()
        .into_iter()
        .filter(|reg| reg.counts(built_in))
        .collect();
    counting.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.seq.cmp(&b.seq)));
    counting.into_iter().map(|reg| reg.value).collect()
}

/// Java's `CompatData.forget`: the loaded watch disarms (a fresh
/// load cycle begins).
pub fn forget() {
    LOADED.with(|loaded| loaded.set(false));
    LOADED_VERSION.with(|version| version.set(-1));
}

/// Java's `CompatData.unreadable`: log a compat contribution that
/// code supplied in an unreadable form.
pub fn unreadable(error: &str) {
    log::warn!(
        "Punchy API: compat data from code could not be read as compat data, so it was left out: {error}"
    );
}

/// Java's `CompatData.tick`: when the texts were read and the
/// registry has changed since, ask the engine for a tuning
/// reload (and re-arm at the new version).
pub fn tick() {
    let loaded = LOADED.with(|loaded| loaded.get());
    let loaded_version = LOADED_VERSION.with(|version| version.get());
    if loaded && kinds::COMPAT_DATA.version() != loaded_version {
        LOADED_VERSION.with(|version| version.set(kinds::COMPAT_DATA.version()));
        if let Some(bridge) = engine::bridge() {
            bridge.request_tuning_reload();
        }
    }
}
