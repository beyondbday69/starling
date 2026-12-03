//! `JacarandaScreen`: the mod's own screen, as the game runs it. It owns the
//! portable app, the frame clock and the two requests the app may make of the
//! game (`Platform::apply`, `Platform::close`), and it maps the game's input
//! to the codes the app reads — the same mapping the Fabric screen does, which
//! translates SDL's scancodes to the codes the core names.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use horizon_client::hud::HudBatch;
use winit::keyboard::{KeyCode, ModifiersState};

use crate::game::Game;
use crate::game::Screen;
use crate::game::jacaranda::core::{
    config::JacarandaConfig,
    ui::{app::JacarandaApp, keys},
};

use super::{
    gfx::GfxImpl,
    platform::{ApplyRequest, CloseRequest, PlatformImpl},
};

/// `Screen.maxDelta`: a stall does not jump the app's animations.
const MAX_STEP: f32 = 0.1;

pub(in crate::game) struct JacarandaScreen {
    /// The screen the game returns to when this one closes (`Screen.parent`).
    parent: Screen,
    app: JacarandaApp,
    apply: ApplyRequest,
    close: CloseRequest,
    last: Option<Instant>,
    /// The screen's own clock: the app's `millis`, which its blinks run on.
    start: Instant,
    /// Closed once: a second frame after the close draws nothing.
    closed: bool,
}

impl JacarandaScreen {
    /// The screen over `parent`, holding a copy of the mod's live settings.
    pub(in crate::game) fn new(game: &Game<'_>, parent: Screen) -> Self {
        let apply: ApplyRequest = Rc::new(RefCell::new(None));
        let close: CloseRequest = Rc::new(Cell::new(false));
        // What the app reads is the game's at the moment it opens: the item
        // registry, the language's names and the mods list are the screen's
        // for as long as it runs, so the app can own them.
        let mods = game
            .settings
            .mods
            .installed
            .iter()
            .map(|installed| (installed.id.clone(), installed.title.clone()))
            .collect();
        let platform = PlatformImpl::new(
            game.res.clone(),
            game.pack.names.clone(),
            mods,
            game.shader_choice.is_some(),
            apply.clone(),
            close.clone(),
        );
        Self {
            parent,
            app: JacarandaApp::new(Box::new(platform), live_config()),
            apply,
            close,
            last: None,
            start: Instant::now(),
            closed: false,
        }
    }

    pub(in crate::game) fn parent(&self) -> Screen {
        self.parent
    }

    /// A frame of the app's clock: zero on the first frame, then the time
    /// since the last, capped so a stall does not skip its animations.
    fn step(&mut self) -> f32 {
        let now = Instant::now();
        let step = self
            .last
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32())
            .min(MAX_STEP);
        self.last = Some(now);
        step
    }

    /// One frame: the app draws itself through `batch`, and answers whether
    /// it is still open. The typing field's box goes to the input method, so
    /// its candidate window sits under the caret
    /// (`TextInputManager.setTextInputArea`).
    pub(in crate::game) fn frame(&mut self, game: &Game<'_>, batch: &mut HudBatch) -> bool {
        let step = self.step();
        let open = {
            let mut gfx = GfxImpl::new(game, batch, self.start);
            self.app.frame(&mut gfx, step)
        };
        if self.app.ui.typing() {
            let [x0, y0, x1, y1] = self.app.ui.typing_box();
            horizon_client::preedit::report_field([x0 as f32, y0 as f32, x1 as f32, y1 as f32]);
            horizon_client::preedit::report_caret(x0 as f32, y0 as f32, (y1 - y0) as f32);
        }
        open && !self.closed
    }

    /// The cursor moved: the app reads the pointer at its next frame.
    pub(in crate::game) fn mouse_moved(&mut self, x: f64, y: f64) {
        self.app.ui.mouse_moved(x, y);
    }

    /// A press, held until its release: `Ui` reads the one-shot press on the
    /// frame that follows.
    pub(in crate::game) fn mouse_down(&mut self, x: f64, y: f64, button: i32) {
        self.app.ui.mouse_down(x, y, button);
    }

    pub(in crate::game) fn mouse_up(&mut self, x: f64, y: f64, button: i32) {
        self.app.ui.mouse_up(x, y, button);
    }

    pub(in crate::game) fn scroll(&mut self, x: f64, y: f64, amount: f64) {
        self.app.ui.scroll(x, y, amount);
    }

    /// A key, in the app's own codes: false when the screen has no use for it
    /// and the game should hear it.
    pub(in crate::game) fn key(&mut self, key: KeyCode, mods: ModifiersState) -> bool {
        let Some(code) = winit_key(key) else {
            return false;
        };
        self.app.ui.key(code, winit_mods(mods));
        true
    }

    /// Text typed into the screen: `charTyped`, one character at a time.
    pub(in crate::game) fn character(&mut self, text: &str) {
        for ch in text.chars() {
            self.app.ui.character(ch);
        }
    }

    pub(in crate::game) fn typing(&self) -> bool {
        self.app.ui.typing()
    }

    /// A configuration the app saved, for the game to keep (`Jacaranda.apply`).
    pub(in crate::game) fn take_applied(&mut self) -> Option<JacarandaConfig> {
        self.apply.borrow_mut().take()
    }

    /// Whether the app asked to close (`JacarandaScreen.closeNow`).
    pub(in crate::game) fn close_requested(&self) -> bool {
        self.close.get()
    }

    /// The game closes the screen: the app decides whether it has unsaved
    /// changes to ask about first (`Screen.onClose` -> `requestClose`).
    pub(in crate::game) fn close(&mut self) {
        self.app.request_close();
    }

    /// A mouse button as the app numbers them: left, right, middle.
    pub(in crate::game) fn button(button: winit::event::MouseButton) -> i32 {
        winit_button(button)
    }
}

/// A mouse button as Jacaranda's `Ui` numbers them: left, right, middle.
pub(in crate::game) fn winit_button(button: winit::event::MouseButton) -> i32 {
    match button {
        winit::event::MouseButton::Left => 0,
        winit::event::MouseButton::Right => 1,
        winit::event::MouseButton::Middle => 2,
        _ => -1,
    }
}

/// The mod's live configuration, as a new screen starts from it.
fn live_config() -> JacarandaConfig {
    let dir = crate::game::jacaranda::config_dir();
    crate::game::jacaranda::mc::state::Jacaranda::with(&dir, |state| state.config.clone())
}

/// [`winit_key`], for the engine half's own tests.
#[cfg(test)]
pub(super) fn ui_key_of(key: KeyCode) -> Option<i32> {
    winit_key(key)
}

/// [`winit_mods`], for the engine half's own tests.
#[cfg(test)]
pub(super) fn ui_mods_of(mods: ModifiersState) -> i32 {
    winit_mods(mods)
}

/// The key codes the app reads. The Fabric screen translates SDL's scancodes
/// to these; winit's names stand in for the scancodes here, and the codes
/// themselves are the ones the core names (`ui::keys`).
pub(in crate::game) fn winit_key(key: KeyCode) -> Option<i32> {
    Some(match key {
        KeyCode::KeyA => keys::A,
        KeyCode::KeyC => keys::C,
        KeyCode::KeyV => keys::V,
        KeyCode::KeyX => keys::X,
        KeyCode::KeyZ => keys::Z,
        KeyCode::Escape => keys::ESCAPE,
        KeyCode::Enter => keys::ENTER,
        KeyCode::Tab => keys::TAB,
        KeyCode::Backspace => keys::BACKSPACE,
        KeyCode::Delete => keys::DELETE,
        KeyCode::ArrowRight => keys::RIGHT,
        KeyCode::ArrowLeft => keys::LEFT,
        KeyCode::ArrowDown => keys::DOWN,
        KeyCode::ArrowUp => keys::UP,
        KeyCode::PageUp => keys::PAGE_UP,
        KeyCode::PageDown => keys::PAGE_DOWN,
        KeyCode::Home => keys::HOME,
        KeyCode::End => keys::END,
        KeyCode::NumpadEnter => keys::KP_ENTER,
        _ => return None,
    })
}

/// The modifier bits the app reads (`GLFW`'s, as the Fabric screen packs them).
pub(in crate::game) fn winit_mods(mods: ModifiersState) -> i32 {
    let mut out = 0;
    if mods.shift_key() {
        out |= keys::MOD_SHIFT;
    }
    if mods.control_key() {
        out |= keys::MOD_CONTROL;
    }
    if mods.alt_key() {
        out |= keys::MOD_ALT;
    }
    if mods.super_key() {
        out |= keys::MOD_SUPER;
    }
    out
}
