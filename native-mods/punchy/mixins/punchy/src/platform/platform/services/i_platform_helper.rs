//! Port of `punchy.platform.services.IPlatformHelper`, with Java's
//! default `getModDisplayName` (the id itself) as the trait default.

pub trait IPlatformHelper {
    fn get_platform_name(&self) -> &str;
    fn is_mod_loaded(&self, mod_id: &str) -> bool;
    fn get_mod_display_name(&self, mod_id: &str) -> String {
        mod_id.to_string()
    }
    fn is_development_environment(&self) -> bool;
}
