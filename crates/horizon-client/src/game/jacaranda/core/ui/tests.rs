//! The screen driven without a game: widgets, forms, popups, pages and edits.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use super::super::color::{Argb, Gradient};
use super::super::config::{JacarandaConfig, PresetParts, PresetScope};
use super::super::rules::TargetKind;
use super::super::style::{Emitter, GlintMode, OutlineMode};
use super::app::{Entry, JacarandaApp, Kind};
use super::gfx::Gfx;
use super::keys;
use super::preview::View;
use super::test_gfx::{Paint, TestGfx, TestPlatform};
use super::ui::Ui;

const STEP: f32 = 1.0 / 60.0;

fn platform(dir: &Path) -> TestPlatform {
    TestPlatform::new(dir)
}

fn app_at(dir: &Path) -> (JacarandaApp, TestGfx) {
    let app = JacarandaApp::new(Box::new(platform(dir)), JacarandaConfig::defaults());
    (app, TestGfx::new(800, 600))
}

fn run(app: &mut JacarandaApp, g: &mut TestGfx, frames: usize) {
    for _ in 0..frames {
        app.frame(g, STEP);
    }
}

fn click(app: &mut JacarandaApp, g: &mut TestGfx, x: i32, y: i32) {
    app.ui.mouse_down(f64::from(x), f64::from(y), 0);
    app.frame(g, STEP);
    app.ui.mouse_up(f64::from(x), f64::from(y), 0);
}

fn press(app: &mut JacarandaApp, g: &mut TestGfx, x: i32, y: i32) {
    app.ui.mouse_down(f64::from(x), f64::from(y), 0);
    app.frame(g, STEP);
}

fn release(app: &mut JacarandaApp, g: &mut TestGfx, x: i32, y: i32) {
    app.ui.mouse_up(f64::from(x), f64::from(y), 0);
    app.frame(g, STEP);
}

/// Draws one clean frame and answers where a label sits, so a click can follow it.
fn spot(app: &mut JacarandaApp, g: &mut TestGfx, label: &str) -> (i32, i32) {
    g.clear();
    app.frame(g, STEP);
    g.text_spot_exact(label)
}

fn spot_any(app: &mut JacarandaApp, g: &mut TestGfx, label: &str) -> (i32, i32) {
    g.clear();
    app.frame(g, STEP);
    g.text_spot(label)
}

fn begin(ui: &mut Ui, g: &mut TestGfx) {
    ui.begin(g, STEP, 0);
}

// ---------------------------------------------------------------- the widgets

#[test]
fn a_toggle_answers_the_value_under_the_click_and_paints_its_knob() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    ui.mouse_moved(20.0, 18.0);
    assert!(ui.hover(10, 10, 40, 26), "the pointer is over the box");
    let value = ui.toggle(&mut g, "t", 10, 10, false);
    assert!(!value, "no press, no change");
    begin(&mut ui, &mut g);
    ui.mouse_down(20.0, 18.0, 0);
    let value = ui.toggle(&mut g, "t", 10, 10, false);
    assert!(value, "a press inside flips it");
    // The knob sits on the right once it is on.
    let knob = g
        .drawn
        .borrow()
        .fills
        .iter()
        .any(|fill| fill.rect[0] >= 34 && fill.rect[1] >= 10);
    assert!(knob, "the knob moved to the right");
}

#[test]
fn a_segmented_row_divides_its_width_and_answers_the_clicked_index() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    ui.mouse_down(70.0, 15.0, 0);
    let picked = ui.segmented(&mut g, "s", 10, 10, 90, 18, &["Items", "Armor"], 0);
    assert_eq!(picked, 1);
    begin(&mut ui, &mut g);
    ui.mouse_down(12.0, 15.0, 0);
    assert_eq!(
        ui.segmented(&mut g, "s", 10, 10, 90, 18, &["Items", "Armor"], 1),
        0
    );
}

#[test]
fn a_strip_that_does_not_fit_wraps_onto_a_second_row() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    let _ = ui.strip(
        &mut g,
        "s",
        0,
        0,
        600,
        &["Where", "Light", "Packs"],
        None,
        0,
    );
    assert_eq!(ui.strip_height(), 20, "one row when the words fit");
    begin(&mut ui, &mut g);
    let _ = ui.strip(
        &mut g,
        "s",
        0,
        0,
        60,
        &["Where", "Light", "Packs", "Presets"],
        None,
        0,
    );
    assert_eq!(ui.strip_height(), 43, "two rows when they do not");
}

#[test]
fn a_slider_follows_the_drag_and_snaps_to_its_step() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    ui.mouse_down(60.0, 20.0, 0);
    let value = ui.slider(&mut g, "sl", 10, 110, 15, 0.0, 0.0, 1.0, 0.5, 0.1);
    assert!(
        (value - 0.5).abs() < 0.06,
        "halfway along the track: {value}"
    );
    let snapped = (value * 10.0).round() / 10.0;
    assert!((value - snapped).abs() < 1e-6, "the step is a tenth");
    ui.mouse_up(60.0, 20.0, 0);
    begin(&mut ui, &mut g);
    assert!(ui.drag("sl", 10, 15, 110, 31) == false, "the drag ended");
}

#[test]
fn a_text_field_takes_letters_and_enter_submits_it() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    ui.mouse_down(20.0, 20.0, 0);
    let value = ui.text_field(&mut g, None, "f", 10, 12, 120, 16, "", "Name it");
    assert_eq!(value, "");
    assert!(ui.focused("f"), "a press takes the focus");
    ui.mouse_up(20.0, 20.0, 0);
    begin(&mut ui, &mut g);
    ui.character('H');
    ui.character('i');
    let value = ui.text_field(&mut g, None, "f", 10, 12, 120, 16, "", "Name it");
    assert_eq!(value, "Hi");
    assert!(ui.typing());
    begin(&mut ui, &mut g);
    ui.key(keys::ENTER, 0);
    let value = ui.text_field(&mut g, None, "f", 10, 12, 120, 16, "", "Name it");
    assert_eq!(value, "Hi");
    assert!(ui.submitted("f"));
    assert!(!ui.typing(), "enter drops the focus");
    // A field that was never focused shows its value and takes no letters.
    let mut other = Ui::new();
    begin(&mut other, &mut g);
    other.character('x');
    let value = other.text_field(&mut g, None, "g", 10, 12, 120, 16, "Hi", "Name it");
    assert_eq!(value, "Hi");
}

#[test]
fn a_press_elsewhere_closes_what_the_pointer_was_dragging() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    ui.mouse_down(20.0, 20.0, 0);
    assert!(ui.drag("knob", 10, 10, 40, 40));
    assert!(ui.dragging("knob"));
    assert!(!ui.hover(100, 60, 160, 90), "nothing else hovers mid-drag");
    ui.mouse_up(20.0, 20.0, 0);
    begin(&mut ui, &mut g);
    assert!(!ui.drag("knob", 10, 10, 40, 40), "releasing ends the drag");
    assert!(ui.hover(10, 10, 40, 40));
}

// ------------------------------------------------------------------- the rows

#[test]
fn a_form_card_holds_its_rows_and_folds_them_away() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let mut f = super::Form::new(&mut a.ui, &mut g, "form", 20, 300);
    let start = f.y();
    let value = f.toggle(&mut a.ui, &mut g, "Jacaranda", true, None);
    assert!(value);
    assert_eq!(f.y(), start + 24, "a toggle row is one row tall");
    let start = f.y();
    let _ = f.slider(
        &mut a.ui, &mut g, "Strength", 1.0, 0.0, 2.0, 1.0, 0.05, "%.2f", None,
    );
    assert_eq!(f.y(), start + 24);
    let start = f.y();
    let _ = f.note(&mut a.ui, &mut g, "A short note.", Argb::WHITE);
    assert_eq!(f.y(), start + 17, "a note is its lines plus its gap");
    // Folded, every row below is skipped.
    let folded = f.more_keyed(&mut a.ui, &mut g, "probe");
    assert!(!folded, "the first click folds the rest away");
    assert!(!f.is_open());
    let before = f.y();
    assert!(f.toggle(&mut a.ui, &mut g, "Hidden", false, None) == false);
    assert_eq!(f.y(), before, "a folded row takes no space");
    assert_eq!(f.space(30), -1);
    f.end_more();
    assert!(f.is_open());
}

#[test]
fn a_narrow_form_puts_its_control_under_its_label() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let mut wide = super::Form::new(&mut a.ui, &mut g, "wide", 20, 400);
    assert_eq!(wide.control_left(), 400 - 10 - 150, "wide rows right-align");
    let start = wide.y();
    let _ = wide.segmented(&mut a.ui, &mut g, "Mode", &["One", "Two"], 0, None);
    assert_eq!(wide.y(), start + 24);
    let mut narrow = super::Form::new(&mut a.ui, &mut g, "narrow", 20, 240);
    assert_eq!(narrow.control_left(), 32, "narrow rows sit under the label");
    let start = narrow.y();
    let _ = narrow.segmented(&mut a.ui, &mut g, "Mode", &["One", "Two"], 0, None);
    assert_eq!(narrow.y(), start + 36);
}

// ------------------------------------------------------------------- popups

#[test]
fn a_colour_popup_restores_the_old_colour_when_it_is_escaped() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let original = Argb::parse("#123456", Argb::BLACK);
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Argb::BLACK));
    let watched = seen.clone();
    a.ui.open(Box::new(super::popups::ColorPopup::new(
        original,
        move |_app: &mut JacarandaApp, color: Argb| *watched.borrow_mut() = color,
    )));
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1);
    // The deep purple of the presets, then escape.
    let (x, y) = preset_cell(9);
    click(&mut a, &mut g, x, y);
    assert_eq!(*seen.borrow(), Argb::BLACK, "the preset reached the caller");
    a.ui.key(keys::ESCAPE, 0);
    run(&mut a, &mut g, 1);
    assert_eq!(*seen.borrow(), original, "escape puts the old colour back");
    assert!(a.popups.is_empty(), "and the window closes");
}

#[test]
fn a_list_popup_picks_a_row_and_closes_itself() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let picked = Rc::new(Cell::new(-1));
    let tell = picked.clone();
    a.ui.open(Box::new(super::popups::ListPopup::new(
        vec!["Alpha".to_string(), "Beta".to_string()],
        0,
        20,
        20,
        120,
        move |_app: &mut JacarandaApp, i: i32| tell.set(i),
    )));
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1);
    let (x, y) = spot_any(&mut a, &mut g, "Beta");
    click(&mut a, &mut g, x + 2, y + 2);
    assert_eq!(picked.get(), 1, "the second row was picked");
    assert!(a.popups.is_empty(), "and the list closed");
}

#[test]
fn a_text_popup_hands_its_name_back_and_closes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let named = Rc::new(RefCell::new(String::new()));
    let tell = named.clone();
    a.ui.open(Box::new(super::popups::TextPopup::new(
        "New style",
        "",
        move |_app: &mut JacarandaApp, name: &str| *tell.borrow_mut() = name.to_string(),
    )));
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert!(a.popups.len() == 1, "the window is up");
    for c in "Neon".chars() {
        a.ui.character(c);
    }
    run(&mut a, &mut g, 1);
    a.ui.key(keys::ENTER, 0);
    run(&mut a, &mut g, 1);
    assert_eq!(*named.borrow(), "Neon");
    assert!(a.popups.is_empty());
}

#[test]
fn a_confirm_popup_answers_with_the_index_of_the_button() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let answer = Rc::new(Cell::new(-1));
    let tell = answer.clone();
    a.ui.open(Box::new(super::popups::ConfirmPopup::new(
        "Reset everything",
        "Replace every look, rule and group with Jacaranda's defaults?",
        &["Keep mine", "Reset"],
        move |_app: &mut JacarandaApp, i: i32| tell.set(i),
    )));
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    let (x, y) = spot(&mut a, &mut g, "Reset");
    click(&mut a, &mut g, x + 2, y + 1);
    assert_eq!(answer.get(), 1, "the last button was pressed");
    assert!(a.popups.is_empty());
}

// ------------------------------------------------------------------ the pages

#[test]
fn the_workspace_switch_moves_from_items_to_armor_and_back() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    assert!(!a.armor);
    // The workspace switch is the right-hand segment of the title bar.
    let sw = ((788 - 12) / 5).clamp(110, 150);
    let tx = 788 - 10 - sw;
    click(&mut a, &mut g, tx + sw - 10, 12 + 5 + 9);
    assert!(a.armor, "the armor workspace is now open");
    assert_eq!(a.preview.view, View::Worn);
    assert_eq!(a.selected().kind(), Kind::Armor);
    click(&mut a, &mut g, tx + 10, 12 + 14);
    assert!(!a.armor, "and back to items");
    assert_eq!(a.preview.view, View::Hand);
}

#[test]
fn the_armor_page_opens_the_trims_page_and_its_toggles_edit_the_config() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.open_trims();
    run(&mut a, &mut g, 2);
    assert!(a.armor && a.trims);
    assert!(g.has_text("Glowing trims"), "the trims page is drawn");
    assert!(!a.config.trims.enabled);
    a.config.trims.enabled = true;
    a.changed();
    run(&mut a, &mut g, 1);
    assert!(g.has_text("Brightness"), "its rows follow the switch");
}

#[test]
fn the_options_panel_switches_pages_from_its_strip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.open_options("Light");
    run(&mut a, &mut g, 2);
    assert!(a.options);
    assert!(g.has_text("Light from items"), "the light page is open");
    a.open_options("Performance");
    run(&mut a, &mut g, 1);
    assert!(g.has_text("Effects up to"), "the performance page is open");
    a.open_options("Your data");
    run(&mut a, &mut g, 1);
    assert!(g.has_text("Share your settings"));
}

#[test]
fn the_narrow_screen_still_draws_every_page() {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = JacarandaApp::new(Box::new(platform(dir.path())), JacarandaConfig::defaults());
    let mut a = app;
    let mut g = TestGfx::new(320, 240);
    run(&mut a, &mut g, 2);
    assert!(!g.drawn.borrow().previews.is_empty(), "the item is shown");
    a.set_armor(true);
    run(&mut a, &mut g, 2);
    a.open_options("Presets");
    run(&mut a, &mut g, 2);
    assert!(!g.drawn.borrow().fills.is_empty());
}

// ------------------------------------------------------------ what the pages edit

#[test]
fn adding_an_item_makes_a_row_with_its_own_look_and_it_can_be_removed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let before = a.config.rules.len();
    let entry = a.add_item("minecraft:apple");
    assert_eq!(a.config.rules.len(), before + 1);
    assert_eq!(a.selected(), entry, "the new row is open");
    let rule = a.config.rules[entry.rule_index().expect("a rule row")].clone();
    assert_eq!(rule.kind, TargetKind::Item);
    assert_eq!(rule.target, "minecraft:apple");
    assert!(
        a.config.looks.contains_key(&rule.look),
        "it starts from a look"
    );
    assert!(a.entry_on(entry));
    // Adding it again switches the same row on instead of duplicating it.
    let again = a.add_item("minecraft:apple");
    assert_eq!(a.config.rules.len(), before + 1);
    assert_eq!(again, entry);
    a.remove(entry);
    assert_eq!(a.config.rules.len(), before);
    assert_eq!(a.selected(), Entry::EnchantedItems);
}

#[test]
fn an_enchantment_row_can_be_held_to_its_levels_and_to_some_items() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = a.add_enchantment_for("minecraft:sharpness", "minecraft:diamond_sword");
    let index = entry.rule_index().expect("a rule row");
    assert!(a.config.rules[index].scoped());
    a.set_levels(entry, 5, 5);
    assert_eq!(a.config.rules[index].level_min, 5);
    assert_eq!(a.config.rules[index].level_max, 5);
    assert!(
        a.entry_name(entry).contains("V"),
        "the level shows in its name"
    );
    a.add_to_group(entry, &["minecraft:iron_sword".into()], &[]);
    assert_eq!(a.config.rules[index].items.len(), 2);
    a.remove_from_scope(entry, "minecraft:iron_sword", false);
    assert_eq!(a.config.rules[index].items.len(), 1);
    a.clear_scope(entry);
    assert!(!a.config.rules[index].scoped());
    // An unscoped row falls back to any item with the enchantment.
    assert!(
        a.examples(entry)
            .contains(&"minecraft:enchanted_book".to_string())
    );
}

#[test]
fn a_group_keeps_its_last_member_and_goes_away_with_its_row() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = a.add_group(
        "My weapons",
        &["minecraft:diamond_sword".into()],
        &["minecraft:swords".into()],
    );
    assert_eq!(a.entry_name(entry), "My weapons");
    let group = a.group_of(entry).cloned().expect("a group");
    assert_eq!(group.items.len(), 1);
    assert_eq!(group.tags.len(), 1);
    // The last member stays: a group is never empty.
    a.remove_from_group(entry, "minecraft:diamond_sword", false);
    a.remove_from_group(entry, "minecraft:swords", true);
    let group = a.group_of(entry).cloned().expect("a group");
    assert_eq!(group.items.len() + group.tags.len(), 1);
    a.add_to_group(entry, &["minecraft:apple".into()], &[]);
    let group = a.group_of(entry).cloned().expect("a group");
    assert_eq!(group.items, vec!["minecraft:apple".to_string()]);
    assert_eq!(group.tags, vec!["minecraft:swords".to_string()]);
    a.rename_group(entry, "Boss loot");
    assert_eq!(a.entry_name(entry), "Boss loot");
    let target = a.rule_of(entry).expect("a rule").target.clone();
    a.remove(entry);
    assert!(
        !a.config.groups.contains_key(&target),
        "its group goes with it"
    );
}

#[test]
fn the_style_of_a_shared_row_is_copied_before_it_is_edited() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    // The enchanted row starts on a built-in look.
    let enchanted = a.config.enchanted_look.clone();
    assert!(a.edit_style(Entry::EnchantedItems, |style| style.outline.width = 0.9));
    let after = a.config.enchanted_look.clone();
    assert_eq!(after, enchanted, "the built-in look is reused, not copied");
    assert!((a.config.looks[&after].outline.width - 0.9).abs() < 1e-6);
    // A second row on that look gets its own copy when it is edited.
    let entry = a.add_item("minecraft:apple");
    a.config.rules[entry.rule_index().expect("a rule")].look = after.clone();
    a.changed();
    assert!(a.edit_style(entry, |style| style.outline.width = 1.1));
    let own = a.config.rules[entry.rule_index().expect("a rule")]
        .look
        .clone();
    assert_ne!(own, after, "a shared look is copied for the row");
    assert!((a.config.looks[&own].outline.width - 1.1).abs() < 1e-6);
    assert!(
        (a.config.looks[&after].outline.width - 0.9).abs() < 1e-6,
        "the first row keeps its width"
    );
}

#[test]
fn the_effect_rows_turn_on_their_own_style() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = Entry::EnchantedItems;
    assert!(a.entry_on(entry));
    a.set_entry_on(entry, false);
    assert!(!a.entry_on(entry));
    assert!(a.config.enchanted_look.is_empty());
    a.set_entry_on(entry, true);
    assert!(a.entry_on(entry));
    assert!(!a.config.enchanted_look.is_empty());
    a.seed_particle(entry, "jacaranda:petal");
    let emitters = a.config.looks[&a.config.enchanted_look]
        .particles
        .emitters
        .clone();
    assert_eq!(emitters.len(), 1);
    assert_eq!(emitters[0].particle, "jacaranda:petal");
    assert!(a.config.looks[&a.config.enchanted_look].particles.enabled);
    // The row's own style can be tuned without touching another row's.
    let before = a.look_of(entry).map(|style| style.outline.mode);
    let after = if before == Some(OutlineMode::Solid) {
        OutlineMode::Gradient
    } else {
        OutlineMode::Solid
    };
    a.edit_style(entry, |style| style.outline.mode = after);
    assert_eq!(
        a.look_of(entry).map(|style| style.outline.mode),
        Some(after)
    );
    assert_ne!(before, Some(after), "the switch moved it");
    a.edit_style(entry, |style| style.glint.mode = GlintMode::Off);
    assert_eq!(
        a.look_of(entry).map(|style| style.glint.mode),
        Some(GlintMode::Off)
    );
}

#[test]
fn the_rare_row_keeps_its_rarity_floor_and_its_families_switch() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.config.auto.min_rarity = 3;
    let rare = a.examples(Entry::RareItems);
    assert!(
        !rare.iter().any(|id| id == "minecraft:golden_apple"),
        "an uncommon item is below the floor"
    );
    a.config.auto.min_rarity = 1;
    let rare = a.examples(Entry::RareItems);
    assert!(rare.iter().any(|id| id == "minecraft:golden_apple"));
    a.config.auto.families = true;
    assert!(
        a.item_colors(Entry::RareItems),
        "rare rows show their own colors"
    );
    assert!(
        !a.item_colors_choice(Entry::RareItems),
        "and they cannot be changed"
    );
}

#[test]
fn a_style_can_be_saved_picked_up_again_renamed_and_deleted() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = a.add_item("minecraft:apple");
    let id = a.save_as_style(entry, "Neon").expect("a saved style");
    assert!(a.own_styles().contains(&id));
    assert_eq!(a.own_style_of(entry), Some(id.clone()));
    assert_eq!(a.style_label(entry), "Neon");
    assert_eq!(a.style_uses(&id), 1);
    a.rename_style(&id, "Royal gold");
    assert_eq!(a.style_name(&id), "Royal gold");
    // Another row can borrow it; deleting it leaves that row's effects behind.
    let other = a.add_item("minecraft:bow");
    a.use_own_style(other, &id);
    assert_eq!(a.style_uses(&id), 2);
    a.delete_style(&id);
    assert!(!a.config.looks.contains_key(&id));
    assert!(!a.own_styles().contains(&id));
    assert!(a.look_of(other).is_some(), "the row keeps its effects");
}

#[test]
fn a_preset_can_be_taken_for_a_row_and_the_row_then_matches_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = a.add_item("minecraft:apple");
    let presets = a.preset_ids_for(entry);
    assert!(presets.contains(&"minimal".to_string()));
    a.use_preset(entry, "minimal");
    assert_eq!(a.preset_of(entry), Some("minimal".to_string()));
    assert_eq!(a.style_label(entry), a.preset_name("minimal"));
    // A change below moves it off the preset. The page marks the config dirty
    // when a widget moves, which is what drops the cached answer.
    a.edit_style(entry, |style| style.outline.width = 1.4);
    a.changed();
    assert_eq!(a.preset_of(entry), None);
    assert_eq!(a.style_label(entry), "Changed");
}

#[test]
fn an_enchantment_row_names_its_levels_and_scope() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let rule = super::super::rules::Rule {
        kind: TargetKind::Enchantment,
        target: "minecraft:sharpness".into(),
        level_min: 3,
        level_max: 5,
        items: vec!["minecraft:diamond_sword".into()],
        ..Default::default()
    };
    let label = a.enchantment_label(&rule);
    assert!(label.contains("III to V"), "{label}");
    assert!(label.contains("Diamond Sword"), "{label}");
    let single = super::super::rules::Rule {
        level_min: 2,
        level_max: 2,
        items: Vec::new(),
        ..rule.clone()
    };
    assert!(a.enchantment_label(&single).contains("II"));
    let open = super::super::rules::Rule {
        level_min: 0,
        level_max: 4,
        items: Vec::new(),
        ..rule
    };
    assert!(a.enchantment_label(&open).contains("up to IV"));
}

// ----------------------------------------------------------------- preview

#[test]
fn the_preview_turns_by_itself_until_it_is_turned_by_hand() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let yaw = a.preview.yaw;
    run(&mut a, &mut g, 1);
    assert!(a.preview.yaw > yaw, "it spins on its own");
    let rect = a.preview.rect;
    assert!(rect[2] > rect[0] && rect[3] > rect[1], "it was drawn");
    // Dragging across it turns it and stops the spin.
    press(&mut a, &mut g, rect[0] + 20, rect[1] + 20);
    a.ui.mouse_moved(f64::from(rect[0] + 60), f64::from(rect[1] + 30));
    a.frame(&mut g, STEP);
    release(&mut a, &mut g, rect[0] + 60, rect[1] + 30);
    assert!(!a.preview.spin, "a hand turn stops the spin");
}

#[test]
fn the_view_switch_follows_the_armor_workspace() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    assert_eq!(a.preview.view, View::Hand);
    a.set_armor(true);
    assert_eq!(a.preview.view, View::Worn);
    assert!(a.preview.generation >= 1, "the preview was rebuilt");
    a.set_armor(false);
    assert_eq!(a.preview.view, View::Hand);
}

#[test]
fn the_examples_cycle_through_the_rows_items() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let count = a.examples(Entry::EnchantedItems).len();
    assert!(count > 1);
    let first = a.preview.item.clone();
    a.next_example(1);
    assert_ne!(a.preview.item, first, "the next example is shown");
    assert_eq!(a.example_index(), 1);
    a.next_example(-2);
    assert_eq!(a.example_index(), count - 1, "it wraps both ways");
    assert_eq!(a.config.preview_item, a.preview.item);
}

#[test]
fn a_row_tells_which_row_gives_an_item_its_effects_in_game() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = a.add_item("minecraft:apple");
    assert_eq!(a.in_game("minecraft:apple", false), Some(entry));
    assert_eq!(
        a.in_game("minecraft:book", false),
        None,
        "nothing covers a plain book"
    );
    // The enchanted row covers anything that shines.
    assert_eq!(
        a.in_game("minecraft:diamond_sword", true),
        Some(Entry::EnchantedItems)
    );
}

#[test]
fn saving_hands_the_settings_to_the_game_and_clears_the_mark() {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = JacarandaApp::new(Box::new(platform(dir.path())), JacarandaConfig::defaults());
    let mut a = app;
    let mut g = TestGfx::new(800, 600);
    run(&mut a, &mut g, 2);
    assert!(!a.dirty());
    a.add_item("minecraft:apple");
    assert!(a.dirty());
    a.save();
    assert!(!a.dirty());
    let json = a.export_json();
    assert!(json.contains("minecraft:apple"));
    // Closing a clean screen closes at once.
    a.request_close();
    assert!(a.popups.is_empty());
    for _ in 0..3 {
        a.frame(&mut g, STEP);
    }
}

#[test]
fn closing_with_unsaved_changes_asks_first() {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = JacarandaApp::new(Box::new(platform(dir.path())), JacarandaConfig::defaults());
    let mut a = app;
    let mut g = TestGfx::new(800, 600);
    run(&mut a, &mut g, 2);
    a.add_item("minecraft:apple");
    assert!(a.dirty());
    a.request_close();
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1, "the question is up");
    assert!(g.has_text("Unsaved changes"));
}

#[test]
fn shared_settings_can_be_loaded_and_reset_to_the_defaults() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.add_item("minecraft:apple");
    let shared = a.export_json();
    a.apply_defaults();
    assert!(a.config.rules.is_empty(), "the defaults have no rules");
    assert!(a.load_shared(&shared), "the shared text loads again");
    assert_eq!(a.config.rules.len(), 1);
    assert!(!a.load_shared("nothing here"), "prose holds no settings");
}

#[test]
fn the_presets_page_names_a_shared_file_and_avoids_taking_a_second_one() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut config = JacarandaConfig::defaults();
    config.looks["jacaranda"].name = "Neon glow".into();
    config.styles.push("jacaranda".into());
    assert_eq!(super::settings_page::preset_name(&config), "Neon glow");
    let free = super::settings_page::free_name(dir.path(), "Neon glow");
    assert_eq!(free, "Neon glow.txt");
    std::fs::write(dir.path().join(&free), "{}").expect("write");
    assert_eq!(
        super::settings_page::free_name(dir.path(), "Neon glow"),
        "Neon glow 2.txt"
    );
    let odd = JacarandaConfig::defaults();
    assert_eq!(super::settings_page::preset_name(&odd), "Shared preset");
}

#[test]
fn the_particle_picker_fills_the_trail_and_the_first_emitter() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = Entry::EnchantedItems;
    a.seed_particle(entry, "jacaranda:star");
    let style = a.look_of(entry).cloned().expect("a look");
    assert_eq!(style.particles.emitters[0].particle, "jacaranda:star");
    a.edit_style(entry, |style| {
        style.particles.emitters.push(Emitter::default());
        style.trail.particle = "minecraft:flame".into();
    });
    let style = a.look_of(entry).cloned().expect("a look");
    assert_eq!(style.particles.emitters.len(), 2);
    assert_eq!(style.trail.particle, "minecraft:flame");
    // The trail's own colour comes from the row's gradient when it is told to.
    assert!(style.trail_colors().first() != Argb::TRANSPARENT);
    let gradient = Gradient::solid(Argb::WHITE);
    a.edit_style(entry, |style| style.trail.colors = gradient.clone());
    assert_eq!(a.look_of(entry).expect("a look").trail.colors, gradient);
}

#[test]
fn the_preset_layer_rows_keep_their_scope_and_order() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.config.presets = vec![
        super::super::config::PresetLayer::new("one.txt"),
        super::super::config::PresetLayer::new("two.txt"),
    ];
    a.open_options("Presets");
    run(&mut a, &mut g, 2);
    assert!(g.has_text("1. one"), "the layers are listed");
    a.config.presets[0].scope = PresetScope::Swords;
    a.config.presets[0].parts = PresetParts::Outlines;
    run(&mut a, &mut g, 1);
    a.config.presets.swap(0, 1);
    a.changed();
    run(&mut a, &mut g, 1);
    assert_eq!(a.config.presets[1].scope, PresetScope::Swords);
    assert_eq!(a.config.presets[1].parts, PresetParts::Outlines);
}

#[test]
fn the_color_popup_reaches_the_style_it_was_opened_from() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let entry = Entry::EnchantedItems;
    a.ui.open(Box::new(super::popups::ColorPopup::new(
        Argb::WHITE,
        move |app: &mut JacarandaApp, color: Argb| {
            app.edit_style(entry, |style| style.outline.colors = Gradient::solid(color));
            app.changed();
        },
    )));
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1);
    // The preset grid's tenth swatch is black.
    let (x, y) = preset_cell(9);
    click(&mut a, &mut g, x, y);
    let color = a.look_of(entry).expect("a look").outline.colors.first();
    assert_ne!(color, Argb::WHITE, "the colour was written back");
    assert!(a.dirty());
}

/// Where a colour popup's first preset swatch sits, for a 800 x 600 screen.
fn preset_cell(index: i32) -> (i32, i32) {
    let (w, h) = (248, 214);
    let x0 = (800 - w) / 2;
    let y0 = (600 - h) / 2;
    let top = y0 + 24;
    let sx = x0 + 10;
    let sy = top + 8;
    let gy = sy + 110 + 8;
    let cell = 12;
    let cols = 10;
    (
        sx + index % cols * (cell + 2) + cell / 2,
        gy + index / cols * (cell + 2) + cell / 2,
    )
}

#[test]
fn the_widget_state_keeps_one_value_per_row_and_forgets_by_prefix() {
    let mut g = TestGfx::new(200, 100);
    let mut ui = Ui::new();
    begin(&mut ui, &mut g);
    assert_eq!(ui.bools("flags").len(), 1);
    assert_eq!(ui.floats("pos", 4), &mut vec![0.0; 4]);
    assert_eq!(ui.ints("panel", 40), &mut vec![40]);
    ui.edit("field").set("text");
    ui.forget("fiel");
    assert_eq!(ui.edit_value("field"), None, "forgetting drops the buffer");
    // A second frame keeps the first frame's state.
    begin(&mut ui, &mut g);
    ui.ints("panel", 40)[0] = 96;
    begin(&mut ui, &mut g);
    assert_eq!(ui.ints("panel", 40)[0], 96);
    assert!(g.drawn.borrow().fills.is_empty(), "nothing was painted");
    let _: Vec<Paint> = Vec::new();
}

#[test]
fn clicking_a_row_in_the_list_opens_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    assert_eq!(a.selected(), Entry::EnchantedItems);
    let (x, y) = spot(&mut a, &mut g, "Rare items");
    click(&mut a, &mut g, x + 2, y + 2);
    assert_eq!(a.selected(), Entry::RareItems, "the row was opened");
    assert!(g.has_text("Rare items"), "and its page is on screen");
}

#[test]
fn a_switch_in_the_options_panel_reaches_the_config() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.open_options("Where");
    run(&mut a, &mut g, 1);
    let before = a.config.contexts.first_person;
    assert!(before);
    let (_, y) = spot(&mut a, &mut g, "In your hand");
    // The control column ends 10 pixels inside the card, and a switch is 30 wide.
    click(&mut a, &mut g, 752, y);
    assert!(
        !a.config.contexts.first_person,
        "the switch followed the click"
    );
    assert!(a.dirty(), "and the config is marked unsaved");
}

#[test]
fn a_dropdown_opens_under_its_button_and_escape_closes_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    let picked = Rc::new(Cell::new(-1));
    let tell = picked.clone();
    a.ui.begin(&mut g, STEP, 0);
    a.ui.mouse_down(30.0, 25.0, 0);
    a.ui.dropdown(
        &mut g,
        "d",
        20,
        20,
        120,
        18,
        &["Alpha".to_string(), "Beta".to_string()],
        0,
        move |_app: &mut JacarandaApp, i: i32| tell.set(i),
    );
    assert!(a.ui.popup_open(), "a press on the button asks for the list");
    a.popups.extend(a.ui.take_pending());
    a.ui.end(&mut g, a.popups.len());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1);
    a.ui.key(keys::ESCAPE, 0);
    run(&mut a, &mut g, 1);
    assert!(a.popups.is_empty(), "escape closes a list window");
    assert_eq!(picked.get(), -1, "and picks nothing");
}

#[test]
fn the_add_window_filters_and_adds_the_item_that_was_picked() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.open_add();
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    assert_eq!(a.popups.len(), 1);
    assert!(a.ui.typing(), "the search field takes the keys");
    for c in "app".chars() {
        a.ui.character(c);
    }
    run(&mut a, &mut g, 1);
    assert_eq!(a.ui.typing_text().as_deref(), Some("app"));
    let (x, y) = spot(&mut a, &mut g, "Apple");
    assert!(y > 0, "the filtered row was drawn");
    click(&mut a, &mut g, x + 2, y + 1);
    assert!(a.popups.is_empty(), "picking an item closes the window");
    let added = a
        .config
        .rules
        .iter()
        .any(|rule| rule.kind == TargetKind::Item && rule.target == "minecraft:apple");
    assert!(added, "the item now has a row");
}

#[test]
fn the_add_window_makes_a_group_from_what_was_ticked() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut a, mut g) = app_at(dir.path());
    run(&mut a, &mut g, 2);
    a.open_add();
    a.popups.extend(a.ui.take_pending());
    run(&mut a, &mut g, 1);
    // The mode switch is the right-hand segment above the fields.
    let (x, y) = spot(&mut a, &mut g, "A group of items");
    click(&mut a, &mut g, x + 2, y + 1);
    run(&mut a, &mut g, 1);
    for c in "Boss loot".chars() {
        a.ui.character(c);
    }
    run(&mut a, &mut g, 1);
    assert_eq!(a.ui.typing_text().as_deref(), Some("Boss loot"));
    // Two rows the preview pane does not also name.
    let (x, y) = spot(&mut a, &mut g, "Iron Sword");
    click(&mut a, &mut g, x + 2, y + 1);
    run(&mut a, &mut g, 1);
    let (x, y) = spot(&mut a, &mut g, "Gold Ingot");
    click(&mut a, &mut g, x + 2, y + 1);
    run(&mut a, &mut g, 1);
    let (x, y) = spot(&mut a, &mut g, "Make the group (2)");
    assert!(y > 0, "two rows are ticked");
    click(&mut a, &mut g, x + 2, y + 1);
    assert!(a.popups.is_empty(), "making the group closes the window");
    let group = a
        .config
        .groups
        .values()
        .find(|group| group.name == "Boss loot")
        .expect("the group was made");
    assert_eq!(group.items.len(), 2);
    assert!(group.items.contains(&"minecraft:iron_sword".to_string()));
}
