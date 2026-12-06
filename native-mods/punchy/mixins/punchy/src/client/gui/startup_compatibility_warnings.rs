//! Port of `punchy.client.gui.StartupCompatibilityWarnings`: the
//! startup decision — whether the compatibility warning screen
//! should open at all, and with what.

use super::compatibility_warning_screen::{Notice, notices};

/// The notices to show at startup, if any.
pub fn startup_notices(
    hmi_present: bool,
    locomotion_present: bool,
    missing_pack: bool,
) -> Vec<Notice> {
    notices(hmi_present, locomotion_present, missing_pack)
}

/// Java shows the screen only when at least one notice applies.
pub fn should_open(notices: &[Notice]) -> bool {
    !notices.is_empty()
}
