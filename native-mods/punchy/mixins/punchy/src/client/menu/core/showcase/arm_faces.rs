//! Port of `punchy.client.menu.core.showcase.ArmFaces`: the arm
//! model's face set for the flat preview renderer (cube faces by
//! direction).

//! The six cube face directions.
pub const FACES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];

/// A face's normal.
pub fn normal(face: &str) -> [f32; 3] {
    match face {
        "down" => [0.0, -1.0, 0.0],
        "up" => [0.0, 1.0, 0.0],
        "north" => [0.0, 0.0, -1.0],
        "south" => [0.0, 0.0, 1.0],
        "west" => [-1.0, 0.0, 0.0],
        _ => [1.0, 0.0, 0.0],
    }
}
