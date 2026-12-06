//! Port of `punchy.client.menu.core.QaHooks`: QA hooks — counters
//! the menu's automated checks read.

use std::sync::atomic::{AtomicU64, Ordering};

static OPENS: AtomicU64 = AtomicU64::new(0);
static BUILDS: AtomicU64 = AtomicU64::new(0);

pub fn note_open() {
    OPENS.fetch_add(1, Ordering::Relaxed);
}

pub fn note_build() {
    BUILDS.fetch_add(1, Ordering::Relaxed);
}

pub fn opens() -> u64 {
    OPENS.load(Ordering::Relaxed)
}

pub fn builds() -> u64 {
    BUILDS.load(Ordering::Relaxed)
}
