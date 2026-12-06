//! Port of `punchy.client.menu.api.Format`: how a slider value is
//! displayed.

//! Slider value formats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// `5.5` — one decimal.
    #[default]
    OneDecimal,
    /// `60°` — whole degrees.
    Degrees,
    /// `100%` — a 0..=1 fraction as a percent.
    Percent,
    /// `1.00×` — a multiplier.
    Multiplier,
    /// `60` — a whole number (Java's `Format.INTEGER`; the FPM angle
    /// slider's `labelAbove(85, "Never", INTEGER)` label is a
    /// display nicety the port's format does not carry — see
    /// STAGE5_NOTES.md).
    Integer,
}

impl Format {
    pub fn apply(&self, value: f64) -> String {
        match self {
            Self::OneDecimal => format!("{value:.1}"),
            Self::Degrees => format!("{}°", value.round() as i64),
            Self::Percent => format!("{}%", (value * 100.0).round() as i64),
            Self::Multiplier => format!("{value:.2}×"),
            Self::Integer => format!("{}", value.round() as i64),
        }
    }
}
