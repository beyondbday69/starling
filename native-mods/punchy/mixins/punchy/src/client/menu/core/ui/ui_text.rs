//! Port of `punchy.client.menu.core.ui.UiText`: text helpers —
//! measuring and trimming to a width with an ellipsis.

/// Trim `text` so its measured width fits `max_width` (appending
/// `…` when cut), using `width_of` as the measurer.
pub fn trim_to_width(text: &str, max_width: i32, width_of: impl Fn(&str) -> i32) -> String {
    if width_of(text) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        let candidate = format!("{out}{c}…");
        if width_of(&candidate) > max_width {
            break;
        }
        out.push(c);
    }
    format!("{out}…")
}

/// Wrap `text` into lines of at most `max_chars` characters
/// (word-aware, like Java's wrapper).
pub fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
