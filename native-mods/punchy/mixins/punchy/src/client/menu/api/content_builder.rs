//! Port of `punchy.client.menu.api.ContentBuilder`: builds free
//! content blocks (text paragraphs and notices) inside a tab.

use super::text::Text;

/// A content block.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Paragraph(Text),
    Notice(Text),
}

/// Collects content blocks.
#[derive(Default)]
pub struct ContentBuilder {
    blocks: Vec<Content>,
}

impl ContentBuilder {
    pub fn paragraph(&mut self, text: Text) {
        self.blocks.push(Content::Paragraph(text));
    }

    pub fn notice(&mut self, text: Text) {
        self.blocks.push(Content::Notice(text));
    }

    pub fn build(self) -> Vec<Content> {
        self.blocks
    }
}
