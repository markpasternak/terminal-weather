//! The Atmos canvas landscape: a lit scene drawn from the current weather.
//!
//! Sun height, moon phase, cloud layers, wind, rain, snow, fog and temperature
//! all come from the forecast. Each place gets its own skyline.

use std::cell::RefCell;

use ratatui::layout::Rect;

use crate::ui::pixel::{PixelCanvas, Stage};

mod clouds;
pub mod dome;
pub mod gallery;
mod land;
mod light;
mod model;
pub mod panorama;
mod sky;
mod small;
mod water;
mod weather;

pub use gallery::GalleryCache;
pub use model::Vista;
pub use panorama::PanoramaCache;
pub use small::paint_small;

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
    pub fn paint(&self, vista: &Vista, stage: Stage) -> PixelCanvas {
        let mut slot = self.0.borrow_mut();
        let earlier = slot.take().filter(|old| old.canvas.stage() == stage);
        let backdrop = match earlier {
            Some(old) if old.vista.same_backdrop(vista) => old,
            old => {
                let mut canvas = paint_backdrop(vista, PixelCanvas::on_stage(stage));
                if let Some(old) = old {
                    canvas.settle(&old.canvas);
                }
                let vista = *vista;
                Backdrop { vista, canvas }
            }
        };
        let mut canvas = backdrop.canvas.clone();
        *slot = Some(backdrop);
        weather::paint_falling(&mut canvas, vista);
        canvas
    }
}

/// Paints everything except falling rain and snow, from the sky at the back to
/// the shore in front.
fn paint_backdrop(vista: &Vista, mut canvas: PixelCanvas) -> PixelCanvas {
    let light = light::Light::new(vista);
    let ground = land::Ground::new(vista, &canvas);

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
