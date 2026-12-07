// 3D GUI engine: renders the inventory screen as a floating 3D panel.
//
// The tree is written as many small modules mirroring the mod's concerns:
//   config  - user settings (tilt, distance, parallax) and their defaults
//   vec3    - the small amount of 3D math the panel needs
//   panel   - panel placement in front of the camera, perspective
//             projection to screen corners, and the inverse mapping that
//             turns a screen tap back into inventory GUI coordinates
//
// The game-facing glue lives in ../runtime.rs and the generated
// single-file module ../gui3d_engine.rs (see ../../tools/amalgamate.py);
// this tree is the source of truth and what `cargo test` exercises.

pub mod aim;
pub mod config;
pub mod panel;
pub mod vec3;
