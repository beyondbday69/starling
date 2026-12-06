//! Port of `punchy.client.render.FishingLineProjection`: the
//! fishing line's projected curve — from the rod tip attachment
//! to the bobber, the line sags in a catenary-ish arc; the
//! projection samples the sag curve the line renderer draws.
//! Kept as the sampling math (the host draws the segments).

use crate::client::animation::data::math::Vec3;

/// Sample the line between two points: `segments` points along
/// the sag curve (a quadratic dip proportional to the span's
/// length, as Java's projection computes it).
pub fn project_line(from: Vec3, to: Vec3, segments: usize) -> Vec<Vec3> {
    if segments == 0 {
        return Vec::new();
    }
    let span = to.sub(from);
    let span_length = (span.x * span.x + span.y * span.y + span.z * span.z).sqrt();
    let sag = (span.x * span.x + span.z * span.z).sqrt() * 0.08 + span_length * 0.02;
    (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let mut point = from.add(span.scale(t));
            point.y -= sag * 4.0 * t * (1.0 - t);
            point
        })
        .collect()
}
