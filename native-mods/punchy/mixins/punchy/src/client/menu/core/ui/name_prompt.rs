//! Port of `punchy.client.menu.core.ui.NamePrompt`: the name
//! prompt (profile naming) model.

//! A name prompt.
#[derive(Clone, Debug, Default)]
pub struct NamePrompt {
    pub text: String,
    pub error_key: Option<&'static str>,
}

impl NamePrompt {
    /// Validate the current text as a profile name.
    pub fn validate(&mut self) -> bool {
        let name = crate::client::config::config_profile_manager::sanitize_profile_name(&self.text);
        if name.is_empty() {
            self.error_key = Some("punchy.menu.profiles.name_empty");
            return false;
        }
        self.error_key = None;
        true
    }
}
