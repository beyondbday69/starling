//! Port of `punchy.client.fixes.KeyNames`: normalising key
//! names between the host's key events and Punchy's binding
//! names — the host reports names like `key.keyboard.r` and
//! GLFW-style tokens; Punchy's inspect/triggerable matching
//! compares the bare key token, lower-cased.

/// The bare token of a host key name (`key.keyboard.r` → `r`,
/// `R` → `r`).
pub fn bare_key(name: &str) -> String {
    let tail = name.rsplit('.').next().unwrap_or(name);
    tail.trim().to_ascii_lowercase()
}

/// Whether two key names refer to the same key.
pub fn same_key(a: &str, b: &str) -> bool {
    bare_key(a) == bare_key(b)
}
