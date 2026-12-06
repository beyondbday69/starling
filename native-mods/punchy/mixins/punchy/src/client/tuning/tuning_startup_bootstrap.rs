//! Port of `punchy.client.tuning.TuningStartupBootstrap`: what loads
//! at startup — the bundled tuning template becomes the live tuning
//! data when tuning is enabled and no user file exists yet.

use crate::config::punchy_tuning_config::TuningData;

/// Parse the bundled template text into live tuning data.
pub fn from_template(template_text: &str) -> TuningData {
    TuningData::from_json(template_text)
}

/// Whether startup should seed from the template: tuning enabled and
/// the user data empty (Java's first-run path).
pub fn should_seed(tuning_enabled: bool, user: &TuningData) -> bool {
    tuning_enabled && user == &TuningData::default()
}
