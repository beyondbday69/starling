//! The state of the item preview: what it shows and how it is turned.

use super::super::{config::JacarandaConfig, format::choices, style::Style};

pub const DEFAULT_ITEM: &str = "minecraft:diamond_sword";

choices! {
    /// Where the item is shown, with the long and short labels the row uses.
    View, Hand, "preview_view";
    Hand => ("HAND", "in_hand"),
    Ground => ("GROUND", "dropped"),
    Slot => ("SLOT", "inventory"),
    Worn => ("WORN", "worn"),
}

choices! {
    /// The picture behind the item.
    PreviewBackdrop, Dark, "preview_backdrop";
    Light => ("LIGHT", "light"),
    Dark => ("DARK", "dark"),
    Night => ("NIGHT", "night_sky"),
}

pub struct Preview {
    pub item: String,
    pub enchanted: bool,
    pub look: Option<Style>,
    pub reason: String,
    pub config: Option<JacarandaConfig>,
    pub view: View,
    pub backdrop: PreviewBackdrop,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub spin: bool,
    pub generation: i32,
    pub rect: [i32; 4],
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            item: DEFAULT_ITEM.into(),
            enchanted: true,
            look: None,
            reason: String::new(),
            config: None,
            view: View::Hand,
            backdrop: PreviewBackdrop::Dark,
            yaw: -25.0,
            pitch: 12.0,
            zoom: 1.0,
            spin: true,
            generation: 0,
            rect: [0; 4],
        }
    }
}

impl Preview {
    /// The views offered for the item on screen, and their short labels.
    pub fn short_label(view: View) -> &'static str {
        match view {
            View::Hand => "Hand",
            View::Ground => "Ground",
            View::Slot => "Slot",
            View::Worn => "Worn",
        }
    }

    pub fn long_label(view: View) -> &'static str {
        match view {
            View::Hand => "In hand",
            View::Ground => "Dropped",
            View::Slot => "Inventory",
            View::Worn => "Worn",
        }
    }

    pub fn backdrop_label(backdrop: PreviewBackdrop) -> &'static str {
        match backdrop {
            PreviewBackdrop::Light => "Light",
            PreviewBackdrop::Dark => "Dark",
            PreviewBackdrop::Night => "Night sky",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_keep_their_wire_names_and_their_two_labels() {
        assert_eq!(Preview::long_label(View::Hand), "In hand");
        assert_eq!(Preview::short_label(View::Hand), "Hand");
        assert_eq!(Preview::long_label(View::Ground), "Dropped");
        assert_eq!(Preview::short_label(View::Slot), "Slot");
        assert_eq!(View::default(), View::Hand);
        assert_eq!(PreviewBackdrop::default(), PreviewBackdrop::Dark);
        assert_eq!(Preview::backdrop_label(PreviewBackdrop::Night), "Night sky");
    }

    #[test]
    fn a_fresh_preview_turns_slowly_on_a_diamond_sword() {
        let preview = Preview::default();
        assert_eq!(preview.item, DEFAULT_ITEM);
        assert!(preview.enchanted && preview.spin);
        assert_eq!(preview.rect, [0; 4]);
        assert_eq!(preview.generation, 0);
    }
}
