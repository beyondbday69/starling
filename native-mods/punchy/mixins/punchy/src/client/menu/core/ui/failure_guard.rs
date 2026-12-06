//! Port of `punchy.client.menu.core.ui.FailureGuard`: guards a
//! widget build/draw against panics, substituting a fallback (Java
//! catches and draws an error row).

//! Run `f`, returning its value or `fallback` on panic.
pub fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(fallback)
}
