//! What the game does with Jacaranda's screen: opens it on its key and from
//! Options > Mods, feeds it the mouse, the wheel, the keys and the typed text,
//! and hands what it saved back to the mod's live state once the frame is over.

use horizon_client::hud::HudBatch;
use winit::{event::MouseButton, keyboard::KeyCode};

use crate::game::Screen;
use crate::game::jacaranda::mc::state::Jacaranda;
use crate::game::jacaranda::{KEY_OPEN, config_dir};

use super::screen::JacarandaScreen;

impl crate::game::Game<'_> {
    /// Opens the screen over `parent`, keeping the one already open.
    pub(in crate::game) fn open_jacaranda(&mut self, parent: Screen) {
        if self.jacaranda_screen.is_some() {
            return;
        }
        let screen = JacarandaScreen::new(self, parent);
        self.jacaranda_screen = Some(screen);
        self.set_screen(Screen::Jacaranda);
    }

    /// `key.jacaranda.open`: the key the player bound to it, over the world
    /// (up `Options > Controls > Jacaranda` and shown in Options > Mods).
    /// The screens' own keys are the screen's, so only the world opens it.
    pub(in crate::game) fn jacaranda_key_press(&mut self, key: KeyCode) -> bool {
        if self.screen != Screen::Playing {
            return false;
        }
        let bound = self.settings.keys.get(KEY_OPEN);
        if horizon_client::keybinds::key_name(key) != Some(bound) {
            return false;
        }
        self.open_jacaranda(Screen::Playing);
        // A keybinding screen releases an item in use, as vanilla's do.
        self.release_use_for_keybind_screen();
        true
    }

    /// One frame of the screen: the app draws, then the game keeps what it
    /// asked for — its settings, or its close.
    pub(in crate::game) fn draw_jacaranda(&mut self, batch: &mut HudBatch) {
        let Some(mut screen) = self.jacaranda_screen.take() else {
            self.set_screen(Screen::Playing);
            return;
        };
        let open = screen.frame(self, batch);
        let applied = screen.take_applied();
        let closed = screen.close_requested() || !open;
        let parent = screen.parent();
        if let Some(config) = applied {
            Jacaranda::with(&config_dir(), |state| state.apply(config));
        }
        if closed {
            self.jacaranda_screen = None;
            self.set_screen(parent);
        } else {
            self.jacaranda_screen = Some(screen);
        }
    }

    /// The pointer moved: the app reads it at its next frame.
    pub(in crate::game) fn jacaranda_cursor_moved(&mut self) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.jacaranda_screen {
            screen.mouse_moved(x, y);
        }
    }

    /// A mouse button, pressed or released.
    pub(in crate::game) fn jacaranda_mouse(&mut self, pressed: bool, button: MouseButton) {
        let index = JacarandaScreen::button(button);
        if index < 0 {
            return;
        }
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.jacaranda_screen {
            if pressed {
                screen.mouse_down(x, y, index);
            } else {
                screen.mouse_up(x, y, index);
            }
        }
    }

    /// The wheel: a list, a slider or a page scrolls.
    pub(in crate::game) fn jacaranda_scroll(&mut self, amount: f64) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.jacaranda_screen {
            screen.scroll(x, y, amount);
        }
    }

    /// A key: false when the screen has no use for it and the game should
    /// hear it too (its own Escape handling of the world's keys stops here).
    pub(in crate::game) fn jacaranda_key(&mut self, key: KeyCode) -> bool {
        let mods = self.modifiers;
        let Some(screen) = &mut self.jacaranda_screen else {
            return false;
        };
        screen.key(key, mods)
    }

    /// Text typed into the screen's focused box (`charTyped`).
    pub(in crate::game) fn jacaranda_text(&mut self, text: &str) {
        if let Some(screen) = &mut self.jacaranda_screen {
            screen.character(text);
        }
    }

    /// Whether one of the screen's boxes has the focus, so the input method
    /// and the keys' own text reach it.
    pub(in crate::game) fn jacaranda_typing(&self) -> bool {
        self.jacaranda_screen
            .as_ref()
            .is_some_and(JacarandaScreen::typing)
    }

    /// The game closes the screen for its own reasons (the world closing):
    /// the app asks about unsaved changes first.
    pub(in crate::game) fn jacaranda_close(&mut self) {
        if let Some(screen) = &mut self.jacaranda_screen {
            screen.close();
        }
    }
}
