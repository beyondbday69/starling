//! Port of `punchy.client.menu.core.showcase.ShowcaseSurface`:
//! the surface the scene renders into (a flat surface plus its size).

use super::flat_surface::FlatSurface;

/// The showcase's render surface.
#[derive(Clone, Debug, Default)]
pub struct ShowcaseSurface {
    pub flat: FlatSurface,
    pub width: i32,
    pub height: i32,
}
