//! Port of `punchy.client.menu.mc.PackNoticeBoot`: booting the
//! missing-pack notice.

use super::notice_screen::NoticeScreen;
use crate::client::gui::missing_animation_pack_state;

/// Build the missing-pack notice screen, if it applies.
pub fn boot(first_person_clip_count: usize) -> Option<NoticeScreen> {
    if missing_animation_pack_state::is_missing(first_person_clip_count) {
        Some(NoticeScreen {
            notices: crate::client::gui::compatibility_warning_screen::notices(false, false, true),
            dismissed: false,
        })
    } else {
        None
    }
}
