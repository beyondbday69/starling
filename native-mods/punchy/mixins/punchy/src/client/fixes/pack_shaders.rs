//! Port of `punchy.client.fixes.PackShaders`: whether a
//! resource pack ships shader files Punchy must respect — a
//! pack with its own `assets/minecraft/shaders/` overrides the
//! hand pipeline's look, and Punchy's glow pass defers to it
//! (the same deference `glow_iris` gives shader packs).

/// Whether a pack-relative path is a core shader file.
pub fn is_core_shader(path: &str) -> bool {
    path.starts_with("assets/minecraft/shaders/core/") && path.ends_with(".json")
}

/// Whether any of a pack's files are core shaders.
pub fn pack_has_shaders(paths: &[String]) -> bool {
    paths.iter().any(|path| is_core_shader(path))
}
