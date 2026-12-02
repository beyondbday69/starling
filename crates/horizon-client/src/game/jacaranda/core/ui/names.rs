//! Strips a decorated name down to the letters a player reads.

/// Drops the `§`-style colour codes and the private-use glyphs a styled name
/// carries, and collapses runs of whitespace into single spaces.
pub fn plain(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut space = false;
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\u{00a7}' {
            // A formatting code is the marker plus the character it applies to.
            i += 2;
        } else if private_use(c) {
            i += 1;
        } else {
            i += 1;
            if c.is_whitespace() || c == '\u{00a0}' {
                space = !out.is_empty();
            } else {
                if space {
                    out.push(' ');
                    space = false;
                }
                out.push(c);
            }
        }
    }
    out
}

fn private_use(c: char) -> bool {
    let code = u32::from(c);
    (0xE000..=0xF8FF).contains(&code) || code >= 0xF_0000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_codes_and_private_glyphs_disappear() {
        assert_eq!(plain("\u{00a7}bSharpness\u{00a7}r V"), "Sharpness V");
        assert_eq!(plain("  Glowing   trims "), "Glowing trims");
        assert_eq!(plain("Jacaranda\u{e000}"), "Jacaranda");
        assert_eq!(plain(""), "");
    }
}
