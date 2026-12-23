//! The Atmos canvas landscape: a lit scene drawn from the current weather.
//!
//! Sun height, moon phase, cloud layers, wind, rain, snow, fog and temperature
//! all come from the forecast. Each place gets its own skyline.

use std::cell::RefCell;

use ratatui::{Frame, layout::Rect};

use crate::ui::pixel::PixelCanvas;
use crate::ui::theme::ColorCapability;

mod clouds;
mod land;
mod light;
mod model;
mod sky;
mod water;
mod weather;

pub use model::Vista;

/// Columns over which the scene fades in from the panel to its left.
const FEATHER_COLUMNS: f32 = 7.0;

/// The scene needs room for a sky, a skyline and some ground.
#[must_use]
pub fn fits(area: Rect) -> bool {
    area.width >= 22 && area.height >= 6
}

/// Keeps the slow part of the scene between frames. Clouds, light and water move
/// a few times per second, so most frames only add new drops or flakes.
#[derive(Debug, Default)]
pub struct VistaCache(RefCell<Option<Backdrop>>);

#[derive(Debug)]
struct Backdrop {
    vista: Vista,
    canvas: PixelCanvas,
}

impl VistaCache {
    /// The whole scene at the given size, ready to draw.
    #[must_use]
    pub fn paint(&self, vista: &Vista, columns: u16, rows: u16) -> PixelCanvas {
        let mut slot = self.0.borrow_mut();
        let backdrop = slot
            .take()
            .filter(|old| old.canvas.size() == (columns, rows) && old.vista.same_backdrop(vista))
            .unwrap_or_else(|| Backdrop {
                vista: *vista,
                canvas: paint_backdrop(vista, columns, rows),
            });
        let mut canvas = backdrop.canvas.clone();
        *slot = Some(backdrop);
        weather::paint_falling(&mut canvas, vista);
        canvas
    }
}

/// Draws a scene into `area`, over the panel background that is already there.
#[allow(clippy::cast_precision_loss)]
pub fn render(
    frame: &mut Frame,
    area: Rect,
    canvas: &PixelCanvas,
    capability: ColorCapability,
    reveal: f32,
) {
    canvas.render(area, frame.buffer_mut(), capability, |column, _| {
        ((column as f32 + 0.5) / FEATHER_COLUMNS).min(1.0) * reveal
    });
}

/// Paints everything except falling rain and snow, from the sky at the back to
/// the shore in front.
fn paint_backdrop(vista: &Vista, columns: u16, rows: u16) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(columns, rows);
    let light = light::Light::new(vista);
    let ground = land::Ground::new(vista, canvas.width(), canvas.height());

    sky::paint(&mut canvas, vista, &light, &ground);
    clouds::paint(&mut canvas, vista, &light, &ground);
    sky::paint_birds(&mut canvas, vista, &light, &ground);
    land::paint_distance(&mut canvas, vista, &light, &ground);
    weather::paint_mist(&mut canvas, vista, &light, &ground);
    weather::paint_lightning(&mut canvas, vista, &ground);
    water::paint(&mut canvas, vista, &light, &ground);
    land::paint_shore(&mut canvas, vista, &light, &ground);
    weather::paint_air(&mut canvas, vista, &light, &ground);
    canvas
}

#[cfg(test)]
mod tests;
