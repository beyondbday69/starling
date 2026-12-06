//! Port of `punchy.client.menu.punchy.FlowRow`: a row whose
//! controls flow (wrap) across the page width.

//! A flowing row: its control ids in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowRow {
    pub control_ids: Vec<String>,
}
