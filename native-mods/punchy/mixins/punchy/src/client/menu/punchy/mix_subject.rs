//! Port of `punchy.client.menu.punchy.MixSubject`: what a mix
//! selection applies to — a slot, or one entry type of a slot.

//! A mix selection's subject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixSubject {
    Slot(String),
    EntryType(String, String),
}

impl MixSubject {
    pub fn slot_id(&self) -> &str {
        match self {
            Self::Slot(id) => id,
            Self::EntryType(id, _) => id,
        }
    }
}
