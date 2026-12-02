//! The screen's light and dark palettes and the bevel each control draws with.

use std::cell::Cell;

use super::super::color::Argb;

/// Java's signed colour literals stay readable as written.
const fn c(value: i32) -> Argb {
    Argb(value as u32)
}

/// A raised face: its outline, the fill, the lit edges and the recessed lip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bevel {
    pub outline: Argb,
    pub face: Argb,
    pub highlight: Argb,
    pub shine: Argb,
    pub depth: Argb,
}

impl Bevel {
    pub const fn new(outline: Argb, face: Argb, highlight: Argb, shine: Argb, depth: Argb) -> Self {
        Self {
            outline,
            face,
            highlight,
            shine,
            depth,
        }
    }

    pub const fn with_face(self, face: Argb) -> Self {
        Self { face, ..self }
    }
}

/// Every colour the screen paints with, plus the two bevels that follow the theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub j50: Argb,
    pub j100: Argb,
    pub backdrop: Argb,
    pub shadow: Argb,
    pub edge: Argb,
    pub window_edge: Argb,
    pub window: Argb,
    pub titlebar: Argb,
    pub titlebar_edge: Argb,
    pub rail: Argb,
    pub rail_hover: Argb,
    pub pane: Argb,
    pub card: Argb,
    pub card_edge: Argb,
    pub row_hover: Argb,
    pub row_selected: Argb,
    pub sep: Argb,
    pub well: Argb,
    pub well_edge: Argb,
    pub ink_1: Argb,
    pub ink_2: Argb,
    pub ink_3: Argb,
    pub ink_off: Argb,
    pub ink_accent: Argb,
    pub letterpress: Argb,
    pub face: Argb,
    pub chip: Argb,
    pub field: Argb,
    pub face_off: Argb,
    pub face_off_main: Argb,
    pub slider_top: Argb,
    pub slider: Argb,
    pub knob: Argb,
    pub knob_hot: Argb,
    pub track: Argb,
    pub track_top: Argb,
    pub off_fill: Argb,
    pub danger: Argb,
    pub danger_hot: Argb,
    pub scroll_thumb: Argb,
    pub scroll_thumb_hot: Argb,
    pub scroll_track: Argb,
    pub light: Bevel,
    pub accent: Bevel,
    pub knob_bevel: Bevel,
    pub pressed: Bevel,
    pub danger_bevel: Bevel,
}

impl Theme {
    pub const LIP: i32 = 2;
    pub const TITLE_H: i32 = 28;
    pub const ROW_H: i32 = 22;
    pub const TOGGLE_W: i32 = 30;
    pub const TOGGLE_H: i32 = 14;
    pub const KNOB_W: i32 = 16;
    pub const KNOB_H: i32 = 16;
    pub const TRACK_H: i32 = 6;
    pub const THUMB_W: i32 = 10;
    pub const THUMB_H: i32 = 12;
    pub const TAB_BAR: i32 = 3;
    pub const PAD: i32 = 8;
    pub const PAGE_HEAD: i32 = 40;
    /// The accent a primary button's label is drawn in.
    pub const INK_ON_ACCENT: Argb = c(-14_937_552);
    /// A primary button's face while the pointer is over it.
    pub const FACE_HOT_MAIN: Argb = c(-5_465_616);

    const fn light() -> Self {
        Self {
            dark: false,
            j50: c(-527_617),
            j100: c(-1_186_562),
            backdrop: c(-1_944_316_888),
            shadow: c(974_918_696),
            edge: c(-13_425_075),
            window_edge: c(-13_425_075),
            window: c(-526_853),
            titlebar: c(-1),
            titlebar_edge: c(-2_304_789),
            rail: c(-1_053_706),
            rail_hover: c(-1_580_558),
            pane: c(-526_853),
            card: c(-1),
            card_edge: c(-1_909_524),
            row_hover: c(-527_362),
            row_selected: c(-1_186_562),
            sep: c(-1_448_719),
            well: c(-922_121),
            well_edge: c(-3_555_110),
            ink_1: c(-14_411_211),
            ink_2: c(-11_647_902),
            ink_3: c(-10_068_872),
            ink_off: c(-8_752_496),
            ink_accent: c(-10_931_046),
            letterpress: c(-1_711_276_033),
            face: c(-1),
            chip: c(-263_682),
            field: c(-1),
            face_off: c(-724_488),
            face_off_main: c(-1_646_858),
            slider_top: c(-2_041_616),
            slider: c(-2_963_226),
            knob: c(-1),
            knob_hot: c(-527_617),
            track: c(-1_777_938),
            track_top: c(-2_962_720),
            off_fill: c(-1_777_938),
            danger: c(-4_968_374),
            danger_hot: c(-3_587_748),
            scroll_thumb: c(-2_140_775_304),
            scroll_thumb_hot: c(-867_285_918),
            scroll_track: c(507_193_948),
            light: Bevel::new(c(-13_425_075), c(-1), c(-1), c(-922_121), c(-3_884_330)),
            accent: Bevel::new(
                c(-13_425_075),
                c(-6_782_229),
                c(-4_479_243),
                c(-2_504_962),
                c(-9_485_385),
            ),
            knob_bevel: Bevel::new(c(-13_425_075), c(-1), c(-1), c(-790_535), c(-4_344_880)),
            pressed: Bevel::new(
                c(-13_425_075),
                c(-1_186_562),
                c(-1_186_562),
                c(-1_186_562),
                c(-1_186_562),
            ),
            danger_bevel: Bevel::new(
                c(-13_425_075),
                c(-4_968_374),
                c(-2_990_732),
                c(-1_733_475),
                c(-8_511_693),
            ),
        }
    }

    const fn dark() -> Self {
        Self {
            dark: true,
            j50: c(-13_818_560),
            j100: c(-12_767_645),
            backdrop: c(-1_945_499_888),
            shadow: c(1_509_949_440),
            edge: c(-15_922_926),
            window_edge: c(-15_922_926),
            window: c(-14_936_028),
            titlebar: c(-14_541_524),
            titlebar_edge: c(-12_963_255),
            rail: c(-15_133_408),
            rail_hover: c(-14_278_605),
            pane: c(-14_936_028),
            card: c(-14_344_144),
            card_edge: c(-13_094_839),
            row_hover: c(-14_015_688),
            row_selected: c(-12_767_645),
            sep: c(-13_620_674),
            well: c(-15_396_324),
            well_edge: c(-11_911_072),
            ink_1: c(-856_326),
            ink_2: c(-2_896_925),
            ink_3: c(-5_002_809),
            ink_off: c(-7_568_741),
            ink_accent: c(-2_504_962),
            letterpress: c(1_711_276_032),
            face: c(-13_686_723),
            chip: c(-14_015_688),
            field: c(-15_396_324),
            face_off: c(-14_278_605),
            face_off_main: c(-12_963_498),
            slider_top: c(-11_911_072),
            slider: c(-12_963_255),
            knob: c(-1_514_511),
            knob_hot: c(-1),
            track: c(-12_963_255),
            track_top: c(-13_949_896),
            off_fill: c(-12_963_255),
            danger: c(-4_046_758),
            danger_hot: c(-2_730_640),
            scroll_thumb: c(-2_135_709_241),
            scroll_thumb_hot: c(-858_534_941),
            scroll_track: c(520_093_695),
            light: Bevel::new(
                c(-15_922_926),
                c(-13_686_723),
                c(-12_568_497),
                c(-13_226_426),
                c(-15_396_580),
            ),
            accent: Bevel::new(
                c(-15_922_926),
                c(-6_782_229),
                c(-4_479_243),
                c(-2_504_962),
                c(-9_485_385),
            ),
            knob_bevel: Bevel::new(
                c(-15_922_926),
                c(-1_514_511),
                c(-1),
                c(-790_535),
                c(-7_437_149),
            ),
            pressed: Bevel::new(
                c(-15_922_926),
                c(-12_767_645),
                c(-12_767_645),
                c(-12_767_645),
                c(-12_767_645),
            ),
            danger_bevel: Bevel::new(
                c(-15_922_926),
                c(-4_046_758),
                c(-2_990_732),
                c(-1_733_475),
                c(-10_611_676),
            ),
        }
    }

    pub fn build(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

thread_local! {
    /// The screen's palette. It follows the window, not the world, so a new
    /// screen in another test thread starts light again.
    static CURRENT: Cell<Theme> = const { Cell::new(Theme::light()) };
}

pub fn theme() -> Theme {
    CURRENT.with(Cell::get)
}

pub fn set_dark(on: bool) {
    CURRENT.with(|current| current.set(Theme::build(on)));
}

pub fn dark() -> bool {
    theme().dark
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_palettes_differ_and_darkness_is_a_thread_local_choice() {
        set_dark(false);
        let light = theme();
        set_dark(true);
        let night = theme();
        assert!(!light.dark && night.dark);
        assert_ne!(light.ink_1, night.ink_1);
        // A bevel keeps the accent's own face across themes.
        assert_eq!(light.accent.face, night.accent.face);
        assert_eq!(light.accent.shine, night.accent.shine);
        // Deriving a bevel keeps every other channel.
        let hot = light.light.with_face(light.j50);
        assert_eq!(hot.face, light.j50);
        assert_eq!(hot.shine, light.light.shine);
        set_dark(false);
    }
}
