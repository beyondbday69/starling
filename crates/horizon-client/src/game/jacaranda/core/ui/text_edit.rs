//! One editable line of text: its buffer, caret, selection and scroll.

use super::keys;
use super::platform::Platform;

pub struct TextEdit {
    text: Vec<char>,
    pub caret: usize,
    pub anchor: usize,
    pub scroll: i32,
    pub max_length: usize,
}

impl Default for TextEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEdit {
    pub fn new() -> Self {
        Self {
            text: Vec::new(),
            caret: 0,
            anchor: 0,
            scroll: 0,
            max_length: 128,
        }
    }

    pub fn set(&mut self, s: &str) {
        self.text = s.chars().collect();
        self.caret = self.text.len();
        self.anchor = self.caret;
        self.scroll = 0;
    }

    pub fn value(&self) -> String {
        self.text.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }

    /// The caret's place in the buffer, clamped to it.
    pub fn caret(&self) -> usize {
        self.caret.min(self.text.len())
    }

    pub fn prefix(&self, upto: usize) -> String {
        self.text.iter().take(upto).collect()
    }

    fn delete_selection(&mut self) -> bool {
        let a = self.caret.min(self.anchor);
        let b = self.caret.max(self.anchor);
        if a == b {
            return false;
        }
        self.text.drain(a..b);
        self.caret = a;
        self.anchor = a;
        true
    }

    pub fn selected(&self) -> String {
        let a = self.caret.min(self.anchor);
        let b = self.caret.max(self.anchor);
        self.text[a..b].iter().collect()
    }

    pub fn type_text(&mut self, s: &str) -> bool {
        let mut changed = self.delete_selection();
        let clean: Vec<char> = s.chars().filter(|c| *c >= ' ' && *c != '\u{7f}').collect();
        let room = self.max_length.saturating_sub(self.text.len());
        if room > 0 && !clean.is_empty() {
            let add = &clean[..clean.len().min(room)];
            let at = self.caret();
            self.text.splice(at..at, add.iter().copied());
            self.caret = at + add.len();
            self.anchor = self.caret;
            changed = true;
        }
        changed
    }

    /// Answers whether the buffer changed.
    pub fn key(&mut self, key: i32, mods: i32, platform: Option<&dyn Platform>) -> bool {
        let shift = mods & keys::MOD_SHIFT != 0;
        let ctrl = mods & (keys::MOD_CONTROL | keys::MOD_SUPER) != 0;
        let before = self.text.clone();
        match key {
            keys::A if ctrl => self.select_all(),
            keys::C if ctrl && self.has_selection() => {
                if let Some(platform) = platform {
                    platform.set_clipboard(&self.selected());
                }
            }
            keys::V if ctrl => {
                if let Some(platform) = platform
                    && let Some(clip) = platform.clipboard()
                {
                    let flat: String = clip
                        .chars()
                        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                        .collect();
                    self.type_text(&flat);
                }
            }
            keys::X if ctrl && self.has_selection() => {
                if let Some(platform) = platform {
                    platform.set_clipboard(&self.selected());
                    self.delete_selection();
                }
            }
            keys::BACKSPACE => {
                if !self.delete_selection() && self.caret() > 0 {
                    let caret = self.caret();
                    let from = if ctrl {
                        self.word_start(caret)
                    } else {
                        caret - 1
                    };
                    self.text.drain(from..caret);
                    self.caret = from;
                    self.anchor = from;
                }
            }
            keys::DELETE => {
                if !self.delete_selection() && self.caret() < self.text.len() {
                    let caret = self.caret();
                    let to = if ctrl {
                        self.word_end(caret)
                    } else {
                        (caret + 1).min(self.text.len())
                    };
                    self.text.drain(caret..to);
                }
            }
            keys::RIGHT => {
                let caret = self.caret();
                let to = if ctrl {
                    self.word_end(caret)
                } else {
                    (caret + 1).min(self.text.len())
                };
                self.move_to(to, shift);
            }
            keys::LEFT => {
                let caret = self.caret();
                let to = if ctrl {
                    self.word_start(caret)
                } else {
                    caret.saturating_sub(1)
                };
                self.move_to(to, shift);
            }
            keys::HOME => self.move_to(0, shift),
            keys::END => self.move_to(self.text.len(), shift),
            _ => {}
        }
        before != self.text
    }

    fn move_to(&mut self, to: usize, extend: bool) {
        self.caret = to.min(self.text.len());
        if !extend {
            self.anchor = self.caret;
        }
    }

    fn word_start(&self, from: usize) -> usize {
        let mut i = from.min(self.text.len());
        while i > 0 && self.text[i - 1] == ' ' {
            i -= 1;
        }
        while i > 0 && self.text[i - 1] != ' ' {
            i -= 1;
        }
        i
    }

    fn word_end(&self, from: usize) -> usize {
        let mut i = from.min(self.text.len());
        while i < self.text.len() && self.text[i] == ' ' {
            i += 1;
        }
        while i < self.text.len() && self.text[i] != ' ' {
            i += 1;
        }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_inserts_at_the_caret_and_stops_at_the_limit() {
        let mut edit = TextEdit::new();
        edit.max_length = 4;
        edit.type_text("abcde");
        assert_eq!(edit.value(), "abcd");
        edit.set("abc");
        edit.caret = 1;
        edit.anchor = 1;
        edit.type_text("Z");
        assert_eq!(edit.value(), "aZbc");
        assert_eq!(edit.caret, 2);
        edit.type_text("Y");
        assert_eq!(edit.value(), "aZbc", "no room for a fifth letter");
    }

    #[test]
    fn a_selection_is_replaced_by_what_is_typed_next() {
        let mut edit = TextEdit::new();
        edit.set("iron sword");
        edit.select_all();
        assert_eq!(edit.selected(), "iron sword");
        edit.type_text("gold");
        assert_eq!(edit.value(), "gold");
        assert!(!edit.has_selection());
    }

    #[test]
    fn word_motion_and_deletion_follow_spaces() {
        let mut edit = TextEdit::new();
        edit.set("my weapons");
        edit.caret = edit.len();
        edit.anchor = edit.caret;
        assert!(edit.key(keys::BACKSPACE, keys::MOD_CONTROL, None));
        assert_eq!(edit.value(), "my ");
        assert_eq!(edit.caret, 3);
        edit.key(keys::LEFT, 0, None);
        assert_eq!(edit.caret, 2);
        edit.key(keys::RIGHT, keys::MOD_CONTROL, None);
        assert_eq!(edit.caret, 3);
        edit.set("abc");
        edit.key(keys::DELETE, keys::MOD_CONTROL, None);
        assert_eq!(edit.value(), "abc".to_string());
    }
}
