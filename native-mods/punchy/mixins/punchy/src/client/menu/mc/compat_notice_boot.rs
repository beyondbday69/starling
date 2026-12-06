//! Port of `punchy.client.menu.mc.CompatNoticeBoot`: booting the
//! compatibility notice screen at startup when notices apply.

use super::notice_screen::NoticeScreen;
use crate::client::gui::startup_compatibility_warnings::{should_open, startup_notices};

/// Build the startup notice screen, if it should open.
pub fn boot(hmi: bool, locomotion: bool, missing_pack: bool) -> Option<NoticeScreen> {
    let notices = startup_notices(hmi, locomotion, missing_pack);
    if should_open(&notices) {
        Some(NoticeScreen {
            notices,
            dismissed: false,
        })
    } else {
        None
    }
}
