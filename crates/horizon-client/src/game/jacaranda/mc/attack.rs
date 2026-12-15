//! The attack and swing triggers: a swing lays a ribbon along the blade and
//! sheds trail particles from it; a hit bursts particles where it lands.

use std::sync::Arc;

use super::super::{
    core::{
        fx::{SwingTrails, TrailParticles, TrailShed},
        particle::{ParticleSim, VanillaSpawner},
        style::Style,
    },
    stack_facts::StackFacts,
};
use super::item_hook;
use super::state::Jacaranda;
use crate::game::Game;

/// A swing of `key`'s item: sample the blade this frame, so the ribbon follows
/// it (`SwingTrails.sample`).
pub(in crate::game) fn swing(
    trails: &mut SwingTrails,
    key: &str,
    blade: [[f64; 3]; 2],
    now: f64,
    look: &Arc<Style>,
) {
    trails.sample(key, blade, now, look);
}

/// The particles a swing sheds, from the blade's model-space ends
/// (`TrailParticles.shed`).
pub(in crate::game) fn shed(
    particles: &mut TrailParticles,
    look: &Style,
    swing: f32,
    dt: f32,
    blade: [[f32; 3]; 2],
    to_world: Option<&super::super::core::particle::ToWorld<'_>>,
    eye: Option<[f64; 3]>,
    sim: &mut ParticleSim,
    vanilla: Option<&mut dyn VanillaSpawner>,
) {
    particles.shed(
        look,
        TrailShed {
            swing,
            dt,
            blade,
            to_world,
            eye,
        },
        sim,
        vanilla,
    );
}

/// The burst a hit makes, at the point it landed (`ItemHook`'s hit particles).
pub(in crate::game) fn hit(
    particles: &mut TrailParticles,
    look: &Style,
    at: [f64; 3],
    crit: bool,
    sim: &mut ParticleSim,
    vanilla: Option<&mut dyn VanillaSpawner>,
) {
    particles.burst(look, at, crit, sim, vanilla);
}

/// The swing's progress while an item is held: `SwingTrails.swing`'s 0..1.
pub(in crate::game) fn progress(trails: &SwingTrails, key: &str) -> f32 {
    trails.swing(key)
}

/// Forget the trails of items nobody holds any more.
pub(in crate::game) fn forget(trails: &mut SwingTrails, now: f64) {
    trails.forget(now);
}

impl Game<'_> {
    /// The burst a blow makes where it landed (`ItemHook.hit`), from the
    /// player's own main hand against the mob at `index`.
    pub(in crate::game) fn jacaranda_hit(&mut self, index: usize, crit: bool) {
        let Some(stack) = self.stack_in(self.selected).cloned() else {
            return;
        };
        let Some(mob) = self.mobs.get(index) else {
            return;
        };
        let at = [
            mob.position.x,
            mob.position.y + f64::from(mob.height()) * 0.5,
            mob.position.z,
        ];
        let dir = crate::game::jacaranda::config_dir();
        Jacaranda::with(&dir, |state| {
            let settings = &state.config;
            if !settings.enabled || !settings.trails.enabled || !settings.trails.impacts {
                return;
            }
            let facts = StackFacts::new(&stack, self.res.items());
            let Some(look) = state.resolver.look_for(&facts) else {
                return;
            };
            let trail = &look.trail;
            if !trail.enabled || (trail.weapons_only && !item_hook::weapon(&facts)) {
                return;
            }
            hit(
                &mut state.hit_particles,
                &look,
                at,
                crit,
                state.emitters.sim_mut(),
                None,
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::core::{
        fx::TrailTexture,
        style::{Style, TrailShape},
    };
    use super::*;

    fn style() -> Arc<Style> {
        let mut style = Style::default();
        style.trail.enabled = true;
        style.trail.shape = TrailShape::Streak;
        style.trail.particle = "minecraft:dust".into();
        Arc::new(style)
    }

    /// A swing starts the trail and forgets it again once the style's window
    /// has passed, so a trail never outlives the item that swung.
    #[test]
    fn a_swing_lays_a_trail_that_the_clock_takes_away() {
        let look = style();
        let mut trails = SwingTrails::default();
        swing(
            &mut trails,
            "hand",
            [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            1.0,
            &look,
        );
        assert!(progress(&trails, "hand") >= 0.0);
        forget(&mut trails, 1000.0);
        let mut quads = 0;
        trails.render("hand", &mut |_quad| quads += 1, 1000.0);
        assert_eq!(quads, 0);
    }

    /// A hit with no world position or style particles still runs, and draws
    /// nothing: the burst is the look's, not the hook's.
    #[test]
    fn a_hit_bursts_only_what_the_look_asks_for() {
        let look = style();
        let mut particles = TrailParticles::new();
        let mut sim = ParticleSim::new(64);
        hit(&mut particles, &look, [0.0; 3], true, &mut sim, None);
        // The look asks for `minecraft:dust`, a vanilla particle: with no
        // spawner it adds no extra particles, leaving only the twinkle and
        // crit flare in `sim`.
        assert_eq!(sim.count(), 2);
        let texture = TrailTexture::band(look.trail.shape);
        assert_eq!(texture, TrailTexture::Streaks);
    }
}
