//! Port of `punchy.client.menu.core.ui.TextField`: a text input's
//! model (search box, name prompt).

//! A text field.
#[derive(Clone, Debug, Default)]
pub struct TextField {
    pub text: String,
    pub cursor: usize,
    pub max_len: usize,
}

impl TextField {
    pub fn insert(&mut self, c: char) {
        if self.max_len > 0 && self.text.chars().count() >= self.max_len {
            return;
        }
        let byte = self
            .text
            .char_indices()
            .nth(self.cursor)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len());
        self.text.insert(byte, c);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let byte = self
            .text
            .char_indices()
            .nth(self.cursor - 1)
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.text.remove(byte);
        self.cursor -= 1;
    }
}
