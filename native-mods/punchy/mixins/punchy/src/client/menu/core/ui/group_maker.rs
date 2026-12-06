//! Port of `punchy.client.menu.core.ui.GroupMaker`: makes row
//! groups from settings of one section.

use crate::client::menu::api::group_spec::GroupSpec;
use crate::client::menu::api::row_spec::RowSpec;

/// Group consecutive rows by their section key.
pub fn group(rows: Vec<(String, RowSpec)>) -> Vec<(String, GroupSpec)> {
    let mut out: Vec<(String, GroupSpec)> = Vec::new();
    for (section, row) in rows {
        match out.last_mut() {
            Some((name, group)) if *name == section => group.rows.push(row),
            _ => out.push((
                section,
                GroupSpec {
                    title: None,
                    rows: vec![row],
                },
            )),
        }
    }
    out
}
