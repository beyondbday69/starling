//! Port of `punchy.client.renderer.layer.PlayerArmModelLayer`:
//! the arm model layer — the player's arm geometry (the geo
//! model's arm bones) posed by the engine. This module holds the
//! layer's bone assignment: which geo bones form the arm, the
//! item and the grip for each side, which is the whole contract
//! the pose pass needs from the layer.

use crate::client::state::Arm;

/// The geo bones of one side's arm assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmBones {
    pub arm: &'static str,
    pub item: &'static str,
    pub grip: &'static str,
    pub base: &'static str,
    pub top: &'static str,
}

pub const RIGHT_ARM_BONES: ArmBones = ArmBones {
    arm: "right_arm",
    item: "item_right",
    grip: "itemgrip_right",
    base: "base_right",
    top: "top_right",
};

pub const LEFT_ARM_BONES: ArmBones = ArmBones {
    arm: "left_arm",
    item: "item_left",
    grip: "itemgrip_left",
    base: "base_left",
    top: "top_left",
};

/// The bone set of a side.
pub fn bones_for(arm: Arm) -> ArmBones {
    match arm {
        Arm::Right => RIGHT_ARM_BONES,
        Arm::Left => LEFT_ARM_BONES,
    }
}

/// Every bone the first-person pose pass drives, in chain order
/// (camera first, then per side arm → grip).
pub const DRIVEN_BONES: [&str; 5] = [
    "camera",
    "right_arm",
    "itemgrip_right",
    "left_arm",
    "itemgrip_left",
];
