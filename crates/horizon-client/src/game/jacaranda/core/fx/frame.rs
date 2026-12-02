//! Shared per-item inputs. Workers clone the immutable inputs, never borrowing
//! the game renderer or the collection being built this frame.

use std::sync::Arc;

use super::super::particle::{AlphaMask, EmissionFrame, OPAQUE_MASK, ToWorld};
use super::math::{Vec3, cross, length};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Where {
    #[default]
    Gui,
    FirstPerson,
    ThirdPerson,
    Ground,
    ItemFrame,
    OtherEntity,
    Preview,
}

impl Where {
    pub fn in_world(self) -> bool {
        !matches!(self, Self::Gui | Self::Preview)
    }
}

pub type WorldMap = dyn Fn([f32; 3]) -> [f64; 3] + Send + Sync;

#[derive(Clone)]
pub struct FxFrame {
    pub time: f32,
    pub dt: f32,
    pub context: Where,
    pub worn: bool,
    pub seed: i64,
    pub instance: Option<Arc<str>>,
    pub to_world: Option<Arc<WorldMap>>,
    pub distance: f32,
    /// The camera basis in model space. `ray` need not be the camera forward
    /// vector: in perspective it can pass through the item's center.
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub view_known: bool,
    pub ray: Vec3,
    pub eye: Vec3,
    pub eye_known: bool,
    pub pixel: f32,
    pub view_height: f32,
    pub near: f32,
    pub framed: bool,
    pub mask: Option<Arc<dyn AlphaMask>>,
    pub outline: bool,
    pub glow: bool,
    pub halo: bool,
    pub glyphs: bool,
    pub particles: bool,
}

impl Default for FxFrame {
    fn default() -> Self {
        let forward = [0.0, 0.0, -1.0];
        Self {
            time: 0.0,
            dt: 0.0,
            context: Where::Gui,
            worn: false,
            seed: 0,
            instance: None,
            to_world: None,
            distance: 0.0,
            forward,
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            view_known: true,
            ray: forward,
            eye: [0.0; 3],
            eye_known: false,
            pixel: 0.0,
            view_height: 0.0,
            near: 0.0,
            framed: false,
            mask: None,
            outline: true,
            glow: true,
            halo: true,
            glyphs: true,
            particles: true,
        }
    }
}

impl FxFrame {
    pub fn reset(&mut self) {
        *self = Self {
            time: self.time,
            ..Self::default()
        };
    }

    pub fn view(&mut self, forward: Vec3, up: Vec3) {
        let len = length(forward);
        if len < 1e-6 {
            self.view_known = false;
            return;
        }
        let forward = forward.map(|v| v / len);
        let right = cross(forward, up);
        let len = length(right);
        let right = if len < 1e-6 {
            [1.0, 0.0, 0.0]
        } else {
            right.map(|v| v / len)
        };
        self.up = cross(right, forward);
        self.forward = forward;
        self.right = right;
        self.ray = forward;
        self.view_known = true;
    }

    pub fn ray(&mut self, direction: Vec3) {
        let len = length(direction);
        if len >= 1e-6 {
            self.ray = direction.map(|x| x / len);
        }
    }

    pub fn mask(&self) -> &dyn AlphaMask {
        self.mask.as_deref().unwrap_or(OPAQUE_MASK)
    }

    pub fn emission(&self) -> EmissionFrame<'_> {
        EmissionFrame {
            instance: self.instance.as_deref(),
            to_world: self.to_world.as_deref().map(|map| map as &ToWorld<'_>),
            dt: self.dt,
            particles: self.particles,
            glyphs: self.glyphs,
        }
    }
}
