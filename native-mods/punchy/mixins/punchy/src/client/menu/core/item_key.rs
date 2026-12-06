//! Port of `punchy.client.menu.core.ItemKey`: a stable key for an
//! item in menu data (id + optional custom name).

//! An item's menu key.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemKey {
    pub id: String,
    pub custom_name: Option<String>,
}

impl ItemKey {
    pub fn of(id: &str) -> Self {
        Self {
            id: id.to_string(),
            custom_name: None,
        }
    }

    /// The tuning-data key (Java keys custom-name items by name).
    pub fn data_key(&self) -> String {
        match &self.custom_name {
            Some(name) if !name.is_empty() => format!("name:{name}"),
            _ => self.id.clone(),
        }
    }
}
