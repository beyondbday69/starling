//! Jacaranda's Rust implementation and its built-in client resources.

use crate::game::{Game, native_hooks::NativeMod};

pub(super) mod assets;

#[allow(
    dead_code,
    unused_imports,
    reason = "visual consumers are added in subsequent Jacaranda port steps"
)]
pub mod core;

#[allow(
    dead_code,
    unused_imports,
    reason = "the item capture and draw hooks consume these CPU helpers"
)]
mod geometry;

#[allow(dead_code, reason = "used by the Jacaranda item and armor hooks")]
mod stack_facts;

#[allow(
    dead_code,
    reason = "the settings and preview screens that call the rest are ported next"
)]
pub(in crate::game) mod mc;

/// The mod's name, as Options > Mods and its own key category show it.
pub(in crate::game) const NAME: &str = "Jacaranda";
pub(in crate::game) const VERSION: &str = "1.0.7";
pub(in crate::game) const KEY_OPEN: &str = "key.jacaranda.open";

/// The folder the mod's own configuration lives in (`config/jacaranda.json`).
pub(in crate::game) fn config_dir() -> std::path::PathBuf {
    crate::logging::player_dir().join("config")
}

impl Game<'_> {
    /// Options > Mods lists the mods built into the client: Jacaranda among them.
    pub(in crate::game) fn jacaranda_listed(&self, mods: &mut Vec<NativeMod>) {
        mods.push(NativeMod {
            id: "jacaranda".into(),
            title: format!("{NAME} {VERSION}"),
            description:
                "Item effects, outlines, glints, particles and colored lights, styled per item."
                    .into(),
            keys: vec![[
                KEY_OPEN.into(),
                "Open Jacaranda".into(),
                "key.keyboard.unknown".into(),
            ]],
        });
    }

    /// Once a frame: Jacaranda's clock, its particle simulation and the batch
    /// the item hooks fill. The silhouette atlas is staged after the frame's
    /// draws, so a mask captured this frame is uploaded for it.
    pub(in crate::game) fn jacaranda_frame(&mut self) {
        let paused = self.pause;
        let dir = config_dir();
        let images = self
            .jacaranda_images
            .get_or_insert_with(|| std::cell::RefCell::new(Default::default()));
        self.jacaranda_batch
            .get_or_insert_with(|| std::cell::RefCell::new(Default::default()))
            .borrow_mut()
            .new_frame();
        if !images.borrow().loaded() {
            images.borrow_mut().load_sheets(&self.pack.source);
        }
        let glint = &self.gui.atlas.glint;
        images.borrow_mut().load_glint(&glint.0, [glint.1, glint.2]);
        mc::state::Jacaranda::with(&dir, |state| state.frame_start(paused));
    }

    /// The frame's Jacaranda draws, when the mod has run at least one frame.
    pub(in crate::game) fn jacaranda_draws(
        &self,
    ) -> Option<std::cell::Ref<'_, mc::batch::FxBatch>> {
        self.jacaranda_batch
            .as_ref()
            .map(std::cell::RefCell::borrow)
    }

    /// The frame's images, for the renderer's upload.
    pub(in crate::game) fn jacaranda_images_field(
        &self,
    ) -> Option<std::cell::Ref<'_, mc::images::Images>> {
        self.jacaranda_images
            .as_ref()
            .map(std::cell::RefCell::borrow)
    }

    /// The GUI's item effects join the HUD batch (its `Gui` list and the
    /// per-item runs that ride on the item's depth pass).
    pub(in crate::game) fn jacaranda_gui(&self) -> Option<crate::gfx::jacaranda::Gui> {
        self.jacaranda_batch
            .as_ref()
            .map(|batch| batch.borrow().gui().clone())
    }
}
