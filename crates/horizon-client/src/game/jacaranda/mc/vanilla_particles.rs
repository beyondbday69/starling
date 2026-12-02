//! `VanillaParticles`: a style's vanilla particle, spawned by the game's own
//! particle engine so it draws and ticks as every other particle does.

use super::super::core::{
    color::Argb,
    particle::{ParticleSim, VanillaParticle, VanillaSpawner},
};
use crate::particles::{ParticleEngine, ParticleOptions, ParticleType};

/// The game's engine and the sim a preview draws into (unused here: a live
/// spawner hands vanilla particles to the game).
pub(in crate::game) struct VanillaParticles<'a> {
    pub engine: &'a mut ParticleEngine,
}

impl VanillaSpawner for VanillaParticles<'_> {
    fn spawn(&mut self, particle: VanillaParticle<'_>, _sim: &mut ParticleSim) -> bool {
        let Some(ty) = ParticleType::from_name(particle.id) else {
            return false;
        };
        let Some(options) = options(ty, particle.color, particle.size) else {
            return false;
        };
        self.engine
            .add(&options, particle.position, particle.velocity);
        true
    }
}

/// The types this spawner can colour, as `VanillaParticles.takesColor` lists them.
pub(in crate::game) fn takes_color(ty: ParticleType) -> bool {
    matches!(
        ty,
        ParticleType::Dust
            | ParticleType::DustColorTransition
            | ParticleType::EntityEffect
            | ParticleType::TintedLeaves
            | ParticleType::Flash
            | ParticleType::Effect
            | ParticleType::InstantEffect
    )
}

/// Whether a style's particle can be shown at all: a simple type, one of the
/// coloured ones, or the dragon's breath (`VanillaParticles.usable`).
pub(in crate::game) fn usable(id: &str) -> bool {
    ParticleType::from_name(id).is_some()
}

/// `VanillaParticles.options`: the parameters a type reads, or the plain type.
fn options(ty: ParticleType, color: Argb, size: f32) -> Option<ParticleOptions> {
    let rgb = [
        f32::from(color.r()) / 255.0,
        f32::from(color.g()) / 255.0,
        f32::from(color.b()) / 255.0,
    ];
    let scale = size.clamp(0.05, 4.0);
    Some(match ty {
        ParticleType::Dust => ParticleOptions::dust(rgb, scale),
        ParticleType::DustColorTransition => {
            // `DustColorTransitionOptions(rgb, Argb.lighten(argb, 0.5))`.
            let lightened = color.lighten(0.5);
            ParticleOptions::dust_transition(
                rgb,
                [
                    f32::from(lightened.r()) / 255.0,
                    f32::from(lightened.g()) / 255.0,
                    f32::from(lightened.b()) / 255.0,
                ],
                scale,
            )
        }
        ParticleType::EntityEffect | ParticleType::TintedLeaves | ParticleType::Flash => {
            ParticleOptions {
                color: [rgb[0], rgb[1], rgb[2], f32::from(color.a()) / 255.0],
                ..ParticleOptions::simple(ty)
            }
        }
        ParticleType::Effect | ParticleType::InstantEffect => ParticleOptions {
            color: [rgb[0], rgb[1], rgb[2], 1.0],
            scale: 1.0,
            ..ParticleOptions::simple(ty)
        },
        ParticleType::DragonBreath => ParticleOptions {
            scale: 1.0,
            ..ParticleOptions::simple(ty)
        },
        ty => ParticleOptions::simple(ty),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coloured_types_carry_their_colour_and_size() {
        let color = Argb(0xff80_4020);
        let dust = options(ParticleType::Dust, color, 2.0).expect("dust takes a colour");
        assert_eq!(dust.ty, ParticleType::Dust);
        assert_eq!(
            dust.color,
            [
                0x80 as f32 / 255.0,
                0x40 as f32 / 255.0,
                0x20 as f32 / 255.0,
                1.0
            ]
        );
        assert_eq!(dust.scale, 2.0);
        // Out-of-range sizes clamp as `DustParticleOptions` does.
        assert_eq!(options(ParticleType::Dust, color, 9.0).unwrap().scale, 4.0);
        assert_eq!(options(ParticleType::Dust, color, 0.0).unwrap().scale, 0.05);
    }

    #[test]
    fn an_uncoloured_type_draws_as_its_plain_particle() {
        let plain = options(ParticleType::Flame, Argb(0xffff_ffff), 1.0).expect("flame");
        assert_eq!(plain, ParticleOptions::simple(ParticleType::Flame));
        assert!(usable("minecraft:flame"));
        assert!(!usable("jacaranda:not_a_particle"));
        assert!(takes_color(ParticleType::DustColorTransition));
        assert!(!takes_color(ParticleType::Flame));
    }
}
