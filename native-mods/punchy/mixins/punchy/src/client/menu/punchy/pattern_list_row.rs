//! Port of `punchy.client.menu.punchy.PatternListRow`: a row for
//! a glob pattern entry of the blacklist.

//! One pattern row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternListRow {
    pub pattern: String,
    /// Whether the pattern is a glob (`*`/`?`) rather than a literal.
    pub is_glob: bool,
}

impl PatternListRow {
    pub fn of(pattern: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            is_glob: pattern.contains('*') || pattern.contains('?'),
        }
    }
}
