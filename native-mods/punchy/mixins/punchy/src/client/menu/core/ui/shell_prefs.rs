//! Port of `punchy.client.menu.core.ui.ShellPrefs`: the shell's
//! own preferences (menu size, reduce motion, sounds, pause).

//! The shell preferences (the General page's Menu section).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellPrefs {
    pub reduce_motion: String,
    pub menu_size: String,
    pub pause: bool,
    pub sounds: bool,
}

impl Default for ShellPrefs {
    fn default() -> Self {
        Self {
            reduce_motion: "auto".to_string(),
            menu_size: "auto".to_string(),
            pause: false,
            sounds: true,
        }
    }
}
