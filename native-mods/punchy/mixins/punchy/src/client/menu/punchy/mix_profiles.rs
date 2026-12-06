//! Port of `punchy.client.menu.punchy.MixProfiles`: the Mix
//! page's profile actions over the mix profile manager.

use crate::client::tuning::mix_profile_manager::MixProfile;
use crate::config::punchy_config::PunchyConfig;

/// Snapshot the config's selections as a mix profile.
pub fn snapshot(config: &PunchyConfig) -> MixProfile {
    config
        .animation_pack_selections
        .clone()
        .into_iter()
        .collect()
}

/// Apply a mix profile to the config.
pub fn apply(config: &mut PunchyConfig, profile: &MixProfile) {
    config.animation_pack_selections = profile.clone().into_iter().collect();
}
