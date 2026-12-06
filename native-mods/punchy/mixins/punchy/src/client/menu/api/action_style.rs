//! Port of `punchy.client.menu.api.ActionStyle`: how an action row
//! is presented.

//! Action row styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionStyle {
    #[default]
    Normal,
    /// A destructive action (reset/delete), drawn in the danger colour.
    Danger,
    /// A primary call-to-action.
    Primary,
}
