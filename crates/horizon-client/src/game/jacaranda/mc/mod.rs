//! The engine side of Jacaranda: what the game hands the portable core (item
//! state, level queries, the frame's clock) and what the core hands the
//! renderer (quads, images, light levels).

pub(in crate::game) mod armor;
pub(in crate::game) mod attack;
pub(in crate::game) mod batch;
pub(in crate::game) mod glints;
pub(in crate::game) mod images;
pub(in crate::game) mod item_hook;
pub(in crate::game) mod items;
pub(in crate::game) mod light_pass;
pub(in crate::game) mod lights;
pub(in crate::game) mod materials;
pub(in crate::game) mod state;
pub(in crate::game) mod ui;
pub(in crate::game) mod vanilla_particles;
pub(in crate::game) mod world_pass;
