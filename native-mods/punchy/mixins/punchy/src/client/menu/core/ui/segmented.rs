//! Port of `punchy.client.menu.core.ui.Segmented`: a segmented
//! (cycle) control's model.

//! A segmented control over option ids.
#[derive(Clone, Debug, Default)]
pub struct Segmented {
    pub options: Vec<String>,
    pub selected: usize,
}

impl Segmented {
    pub fn current(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }

    pub fn select(&mut self, id: &str) -> bool {
        match self.options.iter().position(|o| o == id) {
            Some(i) => {
                self.selected = i;
                true
            }
            None => false,
        }
    }

    pub fn cycle(&mut self, delta: i32) {
        if self.options.is_empty() {
            return;
        }
        let n = self.options.len() as i32;
        self.selected = ((self.selected as i32 + delta) % n + n) as usize % self.options.len();
    }
}
