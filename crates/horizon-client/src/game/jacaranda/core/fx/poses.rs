//! Reject poses collapsed to a plane or nearly coplanar by shear. Scaling by
//! the lengths of the three axes makes this independent of overall item size.

use super::math::{cross, dot, length};

pub fn flattened([a, b, c]: [[f32; 3]; 3]) -> bool {
    let volume = length(a) * length(b) * length(c);
    !matches!(
        volume.partial_cmp(&1e-12),
        Some(std::cmp::Ordering::Greater)
    ) || dot(a, cross(b, c)).abs() < 0.05 * volume
}

#[cfg(test)]
mod tests {
    use super::flattened;

    #[test]
    fn scaled_and_reflected_axes_are_not_flat_but_nearly_coplanar_axes_are() {
        let x = [8.0, 0.0, 0.0];
        let y = [0.0, 0.25, 0.0];
        assert!(!flattened([x, y, [0.0, 0.0, -0.5]]));
        assert!(flattened([x, y, [0.0; 3]]));
        assert!(flattened([x, y, [0.0, 1.0, 0.04]]));
        assert!(!flattened([x, y, [0.0, 1.0, 0.06]]));
    }
}
