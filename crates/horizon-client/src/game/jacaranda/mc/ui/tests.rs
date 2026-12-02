//! The engine half's own contracts: the codes the app reads, the batch's colour
//! packing, the pane's sizes and the button numbering. None of these needs a
//! running game.

use super::gfx::hud_color;
use super::preview_state::PreviewState;
use super::screen::{self, JacarandaScreen};
use crate::game::jacaranda::core::ui::{Preview, View};

#[test]
fn the_app_reads_the_keys_it_names_and_nothing_else() {
    use winit::keyboard::KeyCode;
    // The codes are the core's own (`core/ui/keys.rs`): Escape is 256,
    // Backspace 259, the page keys 266 and 267, the keypad's enter 335.
    assert_eq!(screen::ui_key_of(KeyCode::Escape), Some(256));
    assert_eq!(screen::ui_key_of(KeyCode::Enter), Some(257));
    assert_eq!(screen::ui_key_of(KeyCode::Tab), Some(258));
    assert_eq!(screen::ui_key_of(KeyCode::Backspace), Some(259));
    assert_eq!(screen::ui_key_of(KeyCode::PageUp), Some(266));
    assert_eq!(screen::ui_key_of(KeyCode::PageDown), Some(267));
    assert_eq!(screen::ui_key_of(KeyCode::NumpadEnter), Some(335));
    // The letters are their ASCII codes, so a text box reads them as typed.
    assert_eq!(screen::ui_key_of(KeyCode::KeyA), Some(65));
    assert_eq!(screen::ui_key_of(KeyCode::KeyZ), Some(90));
    // A key the screen has no use for is the game's.
    assert_eq!(screen::ui_key_of(KeyCode::KeyQ), None);
    assert_eq!(screen::ui_key_of(KeyCode::F5), None);
}

#[test]
fn the_modifiers_pack_into_the_bits_the_app_tests() {
    use winit::keyboard::ModifiersState;
    assert_eq!(screen::ui_mods_of(ModifiersState::empty()), 0);
    assert_eq!(screen::ui_mods_of(ModifiersState::SHIFT), 1);
    assert_eq!(screen::ui_mods_of(ModifiersState::CONTROL), 2);
    assert_eq!(screen::ui_mods_of(ModifiersState::ALT), 4);
    assert_eq!(screen::ui_mods_of(ModifiersState::SUPER), 8);
    let both = ModifiersState::SHIFT | ModifiersState::CONTROL;
    assert_eq!(screen::ui_mods_of(both), 3);
}

#[test]
fn a_colour_reaches_the_batch_alpha_first() {
    // `hud::rgba` packs a, b, g, r; the screen's colours come packed a, r, g, b.
    assert_eq!(hud_color(0xff_80_40_20), 0xff20_4080);
    assert_eq!(hud_color(0x00_ff_ff_ff), 0x00ff_ffff);
}

#[test]
fn mouse_buttons_are_left_right_middle() {
    use winit::event::MouseButton;
    assert_eq!(JacarandaScreen::button(MouseButton::Left), 0);
    assert_eq!(JacarandaScreen::button(MouseButton::Right), 1);
    assert_eq!(JacarandaScreen::button(MouseButton::Middle), 2);
    assert_eq!(JacarandaScreen::button(MouseButton::Back), -1);
}

#[test]
fn a_pane_smaller_than_eight_pixels_holds_no_preview() {
    let preview = Preview::default();
    assert!(PreviewState::of(&preview, [0, 0, 100, 100]).is_some());
    assert!(PreviewState::of(&preview, [0, 0, 7, 100]).is_none());
    assert!(PreviewState::of(&preview, [0, 0, 100, 7]).is_none());
}

#[test]
fn the_model_fills_the_pane_and_follows_the_view_and_the_zoom() {
    let mut preview = Preview::default();
    // 0.58 of the pane's shorter side, at zoom 1.
    let hand = PreviewState::of(&preview, [0, 0, 100, 80]).expect("a pane");
    assert!((hand.scale - 80.0 * 0.58).abs() < 1e-4);
    assert_eq!(hand.view, View::Hand);
    // The ground view is drawn half again as large.
    preview.view = View::Ground;
    let ground = PreviewState::of(&preview, [0, 0, 100, 80]).expect("a pane");
    assert!((ground.scale - 80.0 * 0.58 * 1.6).abs() < 1e-4);
    // The zoom multiplies it, and the pane's turn is handed on untouched.
    preview.zoom = 2.0;
    preview.yaw = -25.0;
    preview.pitch = 12.0;
    let zoomed = PreviewState::of(&preview, [0, 0, 100, 80]).expect("a pane");
    assert!((zoomed.scale - 80.0 * 0.58 * 1.6 * 2.0).abs() < 1e-4);
    assert_eq!(zoomed.yaw, -25.0);
    assert_eq!(zoomed.pitch, 12.0);
}
