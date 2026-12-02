use std::f32::consts::TAU;

use super::super::format::choices;

choices! {
    ColorAnimation, None, "animation";
    None => ("NONE", "still"),
    Scroll => ("SCROLL", "scroll"),
    Pulse => ("PULSE", "pulse"),
    Breathe => ("BREATHE", "breathe"),
    Shimmer => ("SHIMMER", "shimmer"),
    Rainbow => ("RAINBOW", "rainbow"),
}

choices! {
    EmitShape, Silhouette, "emit_shape";
    Silhouette => ("SILHOUETTE", "silhouette"),
    Edge => ("EDGE", "edge"),
    Center => ("CENTER", "center"),
    Around => ("AROUND", "around"),
    Tip => ("TIP", "tip"),
}

choices! {
    Falloff, Smooth, "falloff";
    Linear => ("LINEAR", "linear"),
    Smooth => ("SMOOTH", "smooth"),
    Quadratic => ("QUADRATIC", "quadratic"),
    Exponential => ("EXPONENTIAL", "exponential"),
    Gaussian => ("GAUSSIAN", "gaussian"),
    InverseSquare => ("INVERSE_SQUARE", "inverse_square"),
    Hard => ("HARD", "hard"),
}

impl Falloff {
    pub fn at(self, distance: f32) -> f32 {
        if distance <= 0.0 {
            return 1.0;
        }
        if distance >= 1.0 {
            return 0.0;
        }
        let u = 1.0 - distance;
        match self {
            Self::Linear => u,
            Self::Smooth => u * u * (3.0 - 2.0 * u),
            Self::Quadratic => u * u,
            Self::Exponential => normalized_exp(-4.0 * f64::from(distance), -4.0),
            Self::Gaussian => {
                let d = f64::from(distance);
                normalized_exp(-4.5 * d * d, -4.5)
            }
            Self::InverseSquare => {
                let denominator = 1.0 + 8.0 * distance;
                (1.0 / (denominator * denominator) - 0.012_345_679) / 0.987_654_3
            }
            Self::Hard if distance < 0.85 => 1.0,
            Self::Hard => u / 0.15,
        }
    }
}

fn normalized_exp(at: f64, edge: f64) -> f32 {
    let edge = edge.exp();
    ((at.exp() - edge) / (1.0 - edge)) as f32
}

choices! {
    GlintMode, Tinted, "glint_mode";
    Tinted => ("TINTED", "tinted"),
    FullImage => ("FULL_IMAGE", "full_image"),
    Off => ("OFF", "off"),
}

choices! {
    GlyphMotion, Rise, "glyph_motion";
    Rise => ("RISE", "rise"),
    Orbit => ("ORBIT", "orbit"),
    Swirl => ("SWIRL", "swirl"),
    Drift => ("DRIFT", "drift"),
}

choices! {
    GradientAxis, Vertical, "gradient_axis";
    Vertical => ("VERTICAL", "vertical"),
    Horizontal => ("HORIZONTAL", "horizontal"),
    Diagonal => ("DIAGONAL", "diagonal"),
    Radial => ("RADIAL", "radial"),
    Around => ("AROUND", "around"),
}

impl GradientAxis {
    pub fn at(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Vertical => 1.0 - y,
            Self::Horizontal => x,
            Self::Diagonal => (1.0 - y + x) * 0.5,
            Self::Radial => {
                #[allow(
                    clippy::approx_constant,
                    reason = "the original gradient uses this rounded value"
                )]
                const CORNER_DISTANCE: f32 = 0.7071;
                let (dx, dy) = (x - 0.5, y - 0.5);
                ((dx * dx + dy * dy).sqrt() / CORNER_DISTANCE).clamp(0.0, 1.0)
            }
            Self::Around => {
                let a = f64::from(y - 0.5).atan2(f64::from(x - 0.5)) as f32;
                (a / TAU + 1.25) % 1.0
            }
        }
    }
}

choices! {
    HaloShape, Soft, "halo_shape";
    Soft => ("SOFT", "soft"),
    Ring => ("RING", "ring"),
    Rays => ("RAYS", "rays"),
    Star => ("STAR", "star"),
    Diamond => ("DIAMOND", "diamond"),
    Flare => ("FLARE", "flare"),
    Square => ("SQUARE", "square"),
    Custom => ("CUSTOM", "custom"),
}

choices! {
    OutlineMode, Solid, "outline_mode";
    Solid => ("SOLID", "solid"),
    Gradient => ("GRADIENT", "gradient"),
    Glint => ("GLINT", "glint"),
}

choices! {
    Space, Attached, "space";
    Attached => ("ATTACHED", "attached"),
    World => ("WORLD", "world"),
}

choices! {
    TrailMotion, Auto, "trail_motion";
    Auto => ("AUTO", "auto"),
    Rise => ("RISE", "rise"),
    Fall => ("FALL", "fall"),
    Drift => ("DRIFT", "drift"),
    Stay => ("STAY", "stay"),
    Burst => ("BURST", "burst"),
}

choices! {
    TrailShape, Arc, "trail_shape";
    Arc => ("ARC", "arc"),
    Streak => ("STREAK", "streak"),
    Flame => ("FLAME", "flame"),
    Frost => ("FROST", "frost"),
    Lightning => ("LIGHTNING", "lightning"),
    Smoke => ("SMOKE", "smoke"),
    Pixel => ("PIXEL", "pixel"),
    Stardust => ("STARDUST", "stardust"),
    Runes => ("RUNES", "runes"),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falloff_curves_keep_their_edge_and_midpoint_behavior() {
        for &falloff in Falloff::VALUES {
            assert_eq!(falloff.at(-0.5), 1.0);
            assert_eq!(falloff.at(1.0), 0.0);
        }
        assert_eq!(Falloff::Quadratic.at(0.5), 0.25);
        assert!((Falloff::Gaussian.at(0.5) - 0.317_065_75).abs() < 1e-6);
        assert!((Falloff::Hard.at(0.925) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn gradient_axes_follow_the_item_coordinates() {
        assert_eq!(GradientAxis::Vertical.at(0.5, 0.25), 0.75);
        assert_eq!(GradientAxis::Diagonal.at(0.25, 0.75), 0.25);
        assert_eq!(GradientAxis::Radial.at(0.0, 0.0), 1.0);
        assert_eq!(GradientAxis::Around.at(0.5, 0.0), 0.0);
    }
}
