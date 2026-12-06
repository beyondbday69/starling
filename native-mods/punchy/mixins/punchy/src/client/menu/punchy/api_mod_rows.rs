//! Port of `punchy.client.menu.punchy.ApiModRows`: the Compat
//! page's per-API-mod rows (built from the API registry's mod list;
//! the registry itself is Stage 7).

/// One API mod row's data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiModRow {
    pub row_id: String,
    pub mod_id: String,
    pub title_key: String,
}

/// The row id for a mod id.
pub fn row_id_for(mod_id: &str) -> String {
    format!("compat.api.{mod_id}")
}
