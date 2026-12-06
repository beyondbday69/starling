//! Port of `punchy.client.gui.CompatibilityWarningScreen`: the
//! compatibility warning screen's model — the notices applying to
//! the current setup, as lang keys.

//! A compatibility notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title_key: &'static str,
    pub body_key: &'static str,
}

/// The notices for the detected conditions (Java checks Hold My
/// Items / locomotion mod presence; the glue supplies the flags).
pub fn notices(hmi_present: bool, locomotion_present: bool, missing_pack: bool) -> Vec<Notice> {
    let mut out = Vec::new();
    if missing_pack {
        out.push(Notice {
            title_key: "punchy.compatibility_warning.title",
            body_key: "punchy.compatibility_warning.missing_pack",
        });
    }
    if hmi_present {
        out.push(Notice {
            title_key: "punchy.compatibility_warning.title",
            body_key: "punchy.compatibility_warning.hmi",
        });
    }
    if locomotion_present {
        out.push(Notice {
            title_key: "punchy.compatibility_warning.title",
            body_key: "punchy.compatibility_warning.locomotion",
        });
    }
    out
}
