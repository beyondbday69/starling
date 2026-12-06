//! Port of `punchy.client.menu.core.ui.StepSlider`: a slider that
//! moves in discrete steps.

use super::control::Control;
use crate::client::menu::core::input_event::InputEvent;
use crate::client::menu::core::painter::Painter;
use crate::client::menu::core::rect::Rect;

/// A stepped slider.
#[derive(Clone, Copy, Debug)]
pub struct StepSlider {
    pub rect: Rect,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl StepSlider {
    /// Snap a value to the step grid, clamped to the range.
    pub fn snap(&self, value: f64) -> f64 {
        if self.step <= 0.0 {
            return value.clamp(self.min, self.max);
        }
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    pub fn fraction(&self) -> f64 {
        if self.max <= self.min {
            return 0.0;
        }
        (self.value - self.min) / (self.max - self.min)
    }
}

impl Control for StepSlider {
    fn rect(&self) -> Rect {
        self.rect
    }

    fn paint(&self, painter: &mut Painter) {
        let theme = painter.theme;
        painter.gfx.fill(self.rect, theme.panel_light);
        let knob_x = self.rect.x + (self.rect.w as f64 * self.fraction()) as i32 - 2;
        painter.gfx.fill(
            Rect::new(knob_x, self.rect.y - 2, 4, self.rect.h + 4),
            theme.accent,
        );
    }

    fn input(&mut self, event: &InputEvent) -> bool {
        let x = match event {
            InputEvent::Click { x, y, .. } | InputEvent::Drag { x, y } => {
                if !self.rect.contains(*x, *y) {
                    return false;
                }
                *x
            }
            _ => return false,
        };
        let frac = (x - self.rect.x) as f64 / self.rect.w.max(1) as f64;
        let next = self.snap(self.min + frac.clamp(0.0, 1.0) * (self.max - self.min));
        if next != self.value {
            self.value = next;
            return true;
        }
        false
    }
}
