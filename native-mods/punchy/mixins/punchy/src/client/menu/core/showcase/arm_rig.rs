//! Port of `punchy.client.menu.core.showcase.ArmRig`: the
//! showcase's arm rig — the bone names of one arm and its rest pose.

//! One arm's rig.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmRig {
    pub side: &'static str,
    pub bones: Vec<&'static str>,
}

/// The right arm's rig (the left mirrors it with `_left` bones).
pub fn right() -> ArmRig {
    ArmRig {
        side: "right",
        bones: vec!["arm_right", "item_right", "grip_right"],
    }
}

/// The left arm's rig.
pub fn left() -> ArmRig {
    ArmRig {
        side: "left",
        bones: vec!["arm_left", "item_left", "grip_left"],
    }
}
