//! `WorldPass`: where in the frame an item is drawn. The item hooks read the
//! level's camera and matrices to place trails and projected effects, and the
//! pass counters to draw at the moment and into the targets vanilla would.

use glam::{Mat4, Vec3};

/// Which pass the frame is in, and what it can see (`WorldPass`'s counters).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct WorldPass {
    /// A level is being drawn (not the title screen or a preview).
    pub in_level: bool,
    /// The first-person hand is being drawn.
    pub in_hand: bool,
    /// The hand's own pass, after the world.
    pub hand_pass: bool,
    /// How many level-entities passes have run this frame.
    pub level_entities: u32,
    /// `RenderLevelStageEvent.AfterLevel` has run.
    pub after_level: u32,
    /// The level's camera is detached from the body.
    pub camera_detached: bool,
    /// A shader pack draws the world, so a pack's own item pipelines are kept.
    pub pack_world: bool,
    /// The pack draws item outlines itself.
    pub outlines_in_pack: bool,
}

impl WorldPass {
    /// The hands' pass, or the level's first-person one.
    pub fn first_person(&self) -> bool {
        self.in_hand || self.hand_pass
    }

    /// `WorldPass.cameraBody`: the camera is inside the body it would show.
    pub fn camera_body(at: Vec3) -> bool {
        at.x.abs() < 0.35 && at.z.abs() < 0.35 && (-1.9..0.35).contains(&at.y)
    }

    /// The level's view and projection, or identity before the first frame.
    pub fn view_projection(&self, view: Mat4, projection: Mat4) -> Mat4 {
        if self.in_level {
            projection * view
        } else {
            Mat4::IDENTITY
        }
    }

    /// Reset at the start of a frame, before the sky and the terrain.
    pub fn begin_frame(&mut self) {
        self.in_level = false;
        self.in_hand = false;
        self.hand_pass = false;
        self.level_entities = 0;
        self.after_level = 0;
        self.camera_detached = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_around_the_camera_s_feet_and_a_detached_camera_is_not_in_it() {
        assert!(WorldPass::camera_body(Vec3::new(0.1, -1.0, -0.2)));
        assert!(WorldPass::camera_body(Vec3::new(0.0, 0.3, 0.0)));
        assert!(!WorldPass::camera_body(Vec3::new(0.5, -1.0, 0.0)));
        assert!(!WorldPass::camera_body(Vec3::new(0.0, 0.5, 0.0)));
        assert!(!WorldPass::camera_body(Vec3::new(0.0, -2.0, 0.0)));
    }

    #[test]
    fn the_counters_reset_every_frame_and_name_the_first_person_pass() {
        let mut pass = WorldPass {
            in_level: true,
            in_hand: true,
            hand_pass: true,
            level_entities: 2,
            after_level: 1,
            ..Default::default()
        };
        assert!(pass.first_person());
        assert_eq!(
            pass.view_projection(Mat4::IDENTITY, Mat4::IDENTITY),
            Mat4::IDENTITY
        );
        pass.begin_frame();
        assert!(!pass.first_person());
        assert_eq!(pass.level_entities, 0);
        assert_eq!(pass.after_level, 0);
        assert_eq!(
            pass.view_projection(Mat4::IDENTITY, Mat4::IDENTITY),
            Mat4::IDENTITY
        );
    }
}
