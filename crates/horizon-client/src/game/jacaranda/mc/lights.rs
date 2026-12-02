//! `Lights`: the light an item's style sheds. The level feeds Horizon Extras'
//! dynamic lights and the hand light a shader pack reads; the colour feeds the
//! colored light the item casts.

use super::super::core::{color::Argb, config::Lights as Settings, style::Style};
use super::super::stack_facts::StackFacts;
use super::state::Jacaranda;
use crate::game::Game;
use horizon_items::items::ItemStack;

/// `Lights.lightLook`: the look that gives a light, when the feature is on.
pub(in crate::game) fn light_look<'a>(
    settings: &Settings,
    look: Option<&'a Style>,
) -> Option<&'a Style> {
    (settings.enabled)
        .then_some(look)
        .flatten()
        .filter(|look| look.light.enabled)
}

/// `Lights.level`: the block light level the held or dropped item adds.
pub(in crate::game) fn level(settings: &Settings, look: Option<&Style>) -> i32 {
    if !settings.lamb_dynamic_lights {
        return 0;
    }
    light_look(settings, look).map_or(0, |look| look.light.level.clamp(0, 15))
}

/// `Lights.irisEmission`: the hand light a shader pack is asked for, never
/// dimmer than the one the pack already asked for.
pub(in crate::game) fn iris_emission(settings: &Settings, own: i32, look: Option<&Style>) -> i32 {
    if !settings.iris_hand_light {
        return own;
    }
    light_look(settings, look).map_or(own, |look| own.max(look.light.level.clamp(0, 15)))
}

/// `Lights.irisColor`: that light's colour, `own` when the item casts none.
pub(in crate::game) fn iris_color(
    settings: &Settings,
    own: [f32; 3],
    look: Option<&Style>,
) -> [f32; 3] {
    if !settings.iris_hand_light {
        return own;
    }
    let Some(look) = light_look(settings, look) else {
        return own;
    };
    rgb(look.light_color())
}

/// `ItemHook.handLightSpot`: a first-person light sits in front of and below
/// the eye, where the model's centre would put it inside the camera's own body.
/// `side` is -1 for the off hand and 1 for the main hand.
pub(in crate::game) fn hand_spot(eye: [f64; 3], yaw: f32, side: f64) -> [f64; 3] {
    let yaw = f64::from(yaw).to_radians();
    [
        eye[0] - yaw.sin() * 0.45 - yaw.cos() * 0.3 * side,
        eye[1] - 0.55,
        eye[2] + yaw.cos() * 0.45 - yaw.sin() * 0.3 * side,
    ]
}

/// The colour of a light the mod's own projection (`LightPass`) casts.
pub(in crate::game) fn rgb(color: Argb) -> [f32; 3] {
    [
        f32::from(color.r()) / 255.0,
        f32::from(color.g()) / 255.0,
        f32::from(color.b()) / 255.0,
    ]
}

/// The colour as `mod_api::ColoredLight` packs it: `0xRRGGBB`.
pub(in crate::game) fn packed(color: Argb) -> u32 {
    u32::from(color.r()) << 16 | u32::from(color.g()) << 8 | u32::from(color.b())
}

impl Game<'_> {
    /// `Lights.level` for a held or dropped item: the block light level
    /// Horizon Extras' dynamic lights add for it.
    pub(in crate::game) fn jacaranda_item_light(&self, stack: &ItemStack) -> i32 {
        let dir = crate::game::jacaranda::config_dir();
        Jacaranda::with(&dir, |state| {
            let facts = StackFacts::new(stack, self.res.items());
            let look = state.resolver.look_for(&facts);
            level(&state.config.lights, look.as_deref())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            enabled: true,
            built_in: true,
            strength: 1.0,
            max_sources: 8,
            lamb_dynamic_lights: true,
            iris_hand_light: true,
            polytone: false,
        }
    }

    fn look(level: i32, color: Argb) -> Style {
        let mut style = Style::default();
        style.light.enabled = true;
        style.light.level = level;
        style.light.match_look = false;
        style.light.color = color;
        style
    }

    /// The feature's own switch, then the look's: a look without a light never
    /// lights anything, however bright its level field is.
    #[test]
    fn a_look_lights_only_when_both_switches_are_on() {
        let off = Settings {
            enabled: false,
            ..settings()
        };
        let style = look(12, Argb(0xffff_0000));
        assert_eq!(level(&settings(), Some(&style)), 12);
        assert_eq!(level(&off, Some(&style)), 0);
        let mut dark = look(12, Argb::TRANSPARENT);
        dark.light.enabled = false;
        assert_eq!(level(&settings(), Some(&dark)), 0);
        assert!(light_look(&settings(), Some(&dark)).is_none());
        // A level outside 0..15 is a lightmap level, not a light source.
        assert_eq!(level(&settings(), Some(&look(40, Argb::TRANSPARENT))), 15);
    }

    /// A first-person light sits 0.45 in front of the eye and 0.55 below it,
    /// shifted a third of a block to the hand's side.
    #[test]
    fn the_hand_light_sits_in_front_of_and_below_the_eye() {
        let eye = [10.0, 70.0, -3.0];
        let south = hand_spot(eye, 0.0, 1.0);
        assert!((south[0] - (10.0 - 0.3)).abs() < 1e-9);
        assert!((south[1] - 69.45).abs() < 1e-9);
        assert!((south[2] - (-3.0 + 0.45)).abs() < 1e-9);
        // Turning a quarter turn west puts the front along -X.
        let west = hand_spot(eye, 90.0, -1.0);
        assert!((west[0] - (10.0 - 0.45)).abs() < 1e-9);
        assert!((west[2] - (-3.0 + 0.3)).abs() < 1e-9);
    }

    /// A shader pack's own hand light is never dimmed by the item's.
    #[test]
    fn the_hand_light_is_the_brighter_of_the_pack_s_and_the_item_s() {
        let style = look(9, Argb(0xff12_3456));
        assert_eq!(iris_emission(&settings(), 15, Some(&style)), 15);
        assert_eq!(iris_emission(&settings(), 4, Some(&style)), 9);
        assert_eq!(
            iris_color(&settings(), [1.0, 1.0, 1.0], Some(&style)),
            [
                0x12 as f32 / 255.0,
                0x34 as f32 / 255.0,
                0x56 as f32 / 255.0,
            ]
        );
        let off = Settings {
            iris_hand_light: false,
            ..settings()
        };
        assert_eq!(iris_emission(&off, 4, Some(&style)), 4);
        assert_eq!(iris_color(&off, [0.5; 3], Some(&style)), [0.5; 3]);
        assert_eq!(packed(Argb(0xff12_3456)), 0x0012_3456);
    }
}
