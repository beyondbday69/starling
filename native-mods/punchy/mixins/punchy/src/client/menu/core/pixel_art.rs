//! Port of `punchy.client.menu.core.PixelArt`: tiny pixel-art
//! bitmaps drawn as fills (the menu's fallback icons).

//! A pixel bitmap: rows of palette indices (`0` = transparent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelArt {
    pub rows: Vec<&'static str>,
    pub palette: Vec<u32>,
}

impl PixelArt {
    pub fn width(&self) -> i32 {
        self.rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0) as i32
    }

    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    /// Draw at (x, y) with a per-pixel scale.
    pub fn draw(&self, gfx: &mut dyn super::gfx::Gfx, x: i32, y: i32, scale: i32) {
        for (row_i, row) in self.rows.iter().enumerate() {
            for (col_i, c) in row.chars().enumerate() {
                let idx = c.to_digit(16).unwrap_or(0) as usize;
                if idx == 0 {
                    continue;
                }
                if let Some(color) = self.palette.get(idx) {
                    gfx.fill(
                        super::rect::Rect::new(
                            x + col_i as i32 * scale,
                            y + row_i as i32 * scale,
                            scale,
                            scale,
                        ),
                        *color,
                    );
                }
            }
        }
    }
}
