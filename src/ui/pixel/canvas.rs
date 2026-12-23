#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use super::{Rgb, noise::smoothstep};
use crate::ui::theme::ColorCapability;

/// Quadrant blocks by the pixels they fill: bit 0 is top left, bit 1 top right
/// and bit 2 bottom left. The bottom right pixel is always background, because
/// swapping the two colours covers the other eight shapes.
const QUADRANTS: [char; 8] = [' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛'];

/// Glyphs that end up fainter than this are left out.
const MIN_GLYPH_OPACITY: f32 = 0.12;

#[derive(Debug, Clone, Copy)]
struct Glyph {
    symbol: char,
    color: Rgb,
    opacity: f32,
}

/// Where a point is in the scene. One unit is the width of a terminal column,
/// and a row is two units tall, so shapes keep their proportions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Size of a scene in terminal cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    /// Columns to the left of the stage. Sky and land run on through them, but
    /// nothing of interest is placed there. Their points have a negative `x`.
    pub margin: u16,
    pub columns: u16,
    pub rows: u16,
}

#[derive(Debug, Clone)]
pub struct PixelCanvas {
    stage: Stage,
    /// Column of the stage that this canvas starts at.
    first: i32,
    columns: usize,
    rows: usize,
    pixels: Vec<Rgb>,
    glyphs: Vec<Option<Glyph>>,
}

impl PixelCanvas {
    #[must_use]
    pub fn new(columns: u16, rows: u16) -> Self {
        Self::on_stage(Stage {
            margin: 0,
            columns,
            rows,
        })
    }

    #[must_use]
    pub fn on_stage(stage: Stage) -> Self {
        let first = -i32::from(stage.margin);
        Self::window(stage, first, stage.margin + stage.columns)
    }

    /// A canvas for some columns of a stage. Whatever is painted on it matches
    /// the same columns of the whole stage.
    #[must_use]
    pub fn window(stage: Stage, first: i32, columns: u16) -> Self {
        let (columns, rows) = (usize::from(columns), usize::from(stage.rows));
        Self {
            stage,
            first,
            columns,
            rows,
            pixels: vec![Rgb::default(); columns * rows * 4],
            glyphs: vec![None; columns * rows],
        }
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Stage width in units, without the margin.
    #[must_use]
    pub fn width(&self) -> f32 {
        f32::from(self.stage.columns)
    }

    /// The left edge of the canvas in units. Zero is where the stage starts.
    #[must_use]
    pub fn left(&self) -> f32 {
        self.first as f32
    }

    /// Width of the canvas, with its margin.
    #[must_use]
    pub fn full_width(&self) -> f32 {
        self.columns as f32
    }

    /// Differs between the windows of a stage. Mixed into random seeds, it keeps
    /// stars and drops from repeating in every window.
    #[must_use]
    pub fn salt(&self) -> u32 {
        const SPREAD: u32 = 0x9E37_79B1;
        (self.first + i32::from(self.stage.margin))
            .unsigned_abs()
            .wrapping_mul(SPREAD)
    }

    /// Scene height in units.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.rows as f32 * 2.0
    }

    #[must_use]
    pub fn pixel_columns(&self) -> usize {
        self.columns * 2
    }

    #[must_use]
    pub fn pixel_rows(&self) -> usize {
        self.rows * 2
    }

    /// Runs `paint` on every pixel. It gets the pixel centre and the current
    /// colour, and returns the new colour.
    pub fn shade(&mut self, mut paint: impl FnMut(Point, Rgb) -> Rgb) {
        let (width, left) = (self.pixel_columns(), self.left());
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            *pixel = paint(center(index % width, index / width, left), *pixel);
        }
    }

    /// Paints a solid layer over every pixel. `paint` returns the colour and how
    /// opaque it is, or `None` where the layer is empty. Glyphs behind the layer
    /// fade with it.
    pub fn cover(&mut self, paint: impl FnMut(Point) -> Option<(Rgb, f32)>) {
        self.cover_rows(0.0, self.height(), paint);
    }

    /// Like [`Self::cover`] for soft layers such as clouds and fog. It asks for
    /// one colour per two pixels next to each other, which takes half the time.
    pub fn cover_softly(&mut self, mut paint: impl FnMut(Point) -> Option<(Rgb, f32)>) {
        let left = self.left();
        for y in 0..self.pixel_rows() {
            for column in 0..self.columns {
                let middle = Point {
                    x: left + column as f32 + 0.5,
                    y: y as f32 + 0.5,
                };
                if let Some((color, opacity)) = paint(middle) {
                    self.blend(column * 2, y, color, opacity);
                    self.blend(column * 2 + 1, y, color, opacity);
                }
            }
        }
    }

    /// Like [`Self::cover`], from one height down to another.
    pub fn cover_rows(
        &mut self,
        top: f32,
        bottom: f32,
        paint: impl FnMut(Point) -> Option<(Rgb, f32)>,
    ) {
        let left = self.left();
        let right = left + self.full_width();
        let from = Point { x: left, y: top };
        let to = Point {
            x: right,
            y: bottom,
        };
        self.cover_box(from, to, paint);
    }

    /// Like [`Self::cover`], for the part of the scene inside a box.
    pub fn cover_box(
        &mut self,
        from: Point,
        to: Point,
        mut paint: impl FnMut(Point) -> Option<(Rgb, f32)>,
    ) {
        let left = self.left();
        let columns = pixel_range(
            (from.x - left) * 2.0,
            (to.x - left) * 2.0,
            self.pixel_columns(),
        );
        for y in pixel_range(from.y, to.y, self.pixel_rows()) {
            for x in columns.clone() {
                if let Some((color, opacity)) = paint(center(x, y, left)) {
                    self.blend(x, y, color, opacity);
                }
            }
        }
    }

    /// Removes glyphs that would hide something drawn after them.
    pub fn clear_glyphs(&mut self, hides: impl Fn(Point) -> bool) {
        let (columns, left) = (self.columns, self.left());
        for (index, glyph) in self.glyphs.iter_mut().enumerate() {
            let at = Point {
                x: left + (index % columns) as f32 + 0.5,
                y: (index / columns) as f32 * 2.0 + 1.0,
            };
            if glyph.is_some() && hides(at) {
                *glyph = None;
            }
        }
    }

    /// Keeps the pixels of an earlier frame that hardly changed. The eye cannot
    /// tell, and their cells need not be sent to the terminal again.
    pub fn settle(&mut self, earlier: &Self) {
        const UNSEEN: f32 = 4.5;
        if earlier.pixels.len() != self.pixels.len() {
            return;
        }
        for (pixel, old) in self.pixels.iter_mut().zip(&earlier.pixels) {
            if pixel.differs_by(*old) < UNSEEN {
                *pixel = *old;
            }
        }
    }

    /// Changes every colour in the scene, glyphs included.
    pub fn recolor(&mut self, change: impl Fn(Rgb) -> Rgb) {
        for pixel in &mut self.pixels {
            *pixel = change(*pixel);
        }
        for glyph in self.glyphs.iter_mut().flatten() {
            glyph.color = change(glyph.color);
        }
    }

    /// Lays a window of the same stage over this canvas. `weight` says how much
    /// of it shows at a column, from 0 to 1.
    pub fn overlay(&mut self, window: &Self, weight: impl Fn(f32) -> f32) {
        for column in 0..window.columns {
            let Ok(target) = usize::try_from(window.first + column as i32 - self.first) else {
                continue;
            };
            if target >= self.columns {
                continue;
            }
            for row in 0..self.rows.min(window.rows) {
                self.overlay_cell(window, (column, target, row), &weight);
            }
        }
    }

    fn overlay_cell(
        &mut self,
        window: &Self,
        (column, target, row): (usize, usize, usize),
        weight: &impl Fn(f32) -> f32,
    ) {
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let from = (row * 2 + dy) * window.pixel_columns() + column * 2 + dx;
            let to = (row * 2 + dy) * self.pixel_columns() + target * 2 + dx;
            let share = weight(center(column * 2 + dx, 0, window.left()).x);
            self.pixels[to] = self.pixels[to].mix(window.pixels[from], share);
        }
        let share = weight(window.left() + column as f32 + 0.5);
        if share >= 0.5 {
            self.glyphs[row * self.columns + target] = window.glyphs[row * window.columns + column];
        }
    }

    /// The colour at a point, clamped to the scene.
    #[must_use]
    pub fn sample(&self, point: Point) -> Rgb {
        let x = (((point.x - self.left()) * 2.0).max(0.0) as usize)
            .min(self.pixel_columns().saturating_sub(1));
        let y = (point.y.max(0.0) as usize).min(self.pixel_rows().saturating_sub(1));
        self.pixels
            .get(y * self.pixel_columns() + x)
            .copied()
            .unwrap_or_default()
    }

    /// Puts a character on top of the scene. The strongest glyph wins a cell.
    pub fn glyph(&mut self, point: Point, symbol: char, color: Rgb, opacity: f32) {
        let x = point.x - self.left();
        if x < 0.0 || point.y < 0.0 || opacity < MIN_GLYPH_OPACITY {
            return;
        }
        let (column, row) = (x as usize, (point.y / 2.0) as usize);
        if column >= self.columns || row >= self.rows {
            return;
        }
        let slot = &mut self.glyphs[row * self.columns + column];
        if slot.is_none_or(|glyph| glyph.opacity <= opacity) {
            *slot = Some(Glyph {
                symbol,
                color,
                opacity,
            });
        }
    }

    /// Draws the scene. `reveal` says how much of the scene shows at each
    /// column and row, from 0 to 1, over what is already in the buffer.
    pub fn render(
        &self,
        area: Rect,
        buf: &mut Buffer,
        capability: ColorCapability,
        reveal: impl Fn(usize, usize) -> f32,
    ) {
        for row in 0..self.rows.min(usize::from(area.height)) {
            for column in 0..self.columns.min(usize::from(area.width)) {
                let position = (area.x + column as u16, area.y + row as u16);
                let Some(cell) = buf.cell_mut(position) else {
                    continue;
                };
                let shown = reveal(column, row);
                let pixels = self.cell_pixels(column, row);
                let behind = Rgb::from_color(cell.bg).filter(|_| shown < 1.0);
                let pixels = behind.map_or(pixels, |behind| {
                    pixels.map(|pixel| behind.mix(pixel, shown))
                });
                let glyph = self.glyphs[row * self.columns + column]
                    .filter(|glyph| glyph.opacity * shown >= MIN_GLYPH_OPACITY);
                let (symbol, fg, bg) = match glyph {
                    Some(glyph) => {
                        let bg = average(pixels);
                        let fg = bg.mix(glyph.color, glyph.opacity * shown);
                        (glyph.symbol, fg, bg)
                    }
                    None => fit_quadrant(pixels),
                };
                cell.set_char(symbol)
                    .set_fg(to_cell_color(fg, capability))
                    .set_bg(to_cell_color(bg, capability));
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, color: Rgb, opacity: f32) {
        let index = y * self.pixel_columns() + x;
        self.pixels[index] = self.pixels[index].mix(color, opacity);
        if let Some(glyph) = &mut self.glyphs[(y / 2) * self.columns + x / 2] {
            // Four pixels cover a cell, so four opaque ones hide the glyph.
            glyph.opacity *= 1.0 - opacity.clamp(0.0, 1.0) * 0.45;
        }
    }

    fn cell_pixels(&self, column: usize, row: usize) -> [Rgb; 4] {
        let width = self.pixel_columns();
        let top = row * 2 * width + column * 2;
        let bottom = top + width;
        [
            self.pixels[top],
            self.pixels[top + 1],
            self.pixels[bottom],
            self.pixels[bottom + 1],
        ]
    }
}

fn center(x: usize, y: usize, left: f32) -> Point {
    Point {
        x: left + x as f32 / 2.0 + 0.25,
        y: y as f32 + 0.5,
    }
}

fn pixel_range(from: f32, to: f32, limit: usize) -> std::ops::Range<usize> {
    let start = (from.floor().max(0.0) as usize).min(limit);
    let end = (to.ceil().max(0.0) as usize).min(limit);
    start..end.max(start)
}

/// Finds the quadrant block and two colours closest to the four pixels.
fn fit_quadrant(pixels: [Rgb; 4]) -> (char, Rgb, Rgb) {
    let mean = average(pixels);
    let all = mean.scale_raw(4.0);
    if pixels.iter().all(|pixel| pixel.is_near(mean)) {
        return (' ', mean, mean);
    }
    let mut best = (0, f32::NEG_INFINITY, mean, mean);
    for mask in 1..QUADRANTS.len() {
        let mut filled = Rgb::default();
        let mut count = 0.0;
        for (bit, pixel) in pixels.iter().enumerate().take(3) {
            if (mask >> bit) & 1 == 1 {
                filled = filled.plus(*pixel);
                count += 1.0;
            }
        }
        // The squared error of a split is a constant minus this score.
        let rest = all.minus(filled);
        let score = filled.dot(filled) / count + rest.dot(rest) / (4.0 - count);
        if score > best.1 {
            let (fg, bg) = (
                filled.scale_raw(1.0 / count),
                rest.scale_raw(1.0 / (4.0 - count)),
            );
            best = (mask, score, fg, bg);
        }
    }
    (QUADRANTS[best.0], best.2, best.3)
}

fn average(pixels: [Rgb; 4]) -> Rgb {
    pixels
        .iter()
        .fold(Rgb::default(), |sum, pixel| sum.plus(*pixel))
        .scale_raw(0.25)
}

/// Rounds true colour to steps the eye cannot tell apart. Cells that barely
/// change then stay equal between frames and are not sent to the terminal again.
fn to_cell_color(color: Rgb, capability: ColorCapability) -> Color {
    const STEP: f32 = 3.0;
    if capability != ColorCapability::TrueColor {
        return for_palette(color).to_color(capability);
    }
    let round = |value: f32| (value / STEP).round() * STEP;
    Rgb::new(round(color.r), round(color.g), round(color.b)).to_color(capability)
}

/// Small palettes have no muted or dark colours to speak of. Clear hues get
/// stronger and brighter so they survive, and near greys turn into clean greys
/// instead of a patchwork of pastels.
fn for_palette(color: Rgb) -> Rgb {
    let chroma = color.r.max(color.g).max(color.b) - color.r.min(color.g).min(color.b);
    let lift = |value: f32| (value / 255.0).powf(0.84) * 255.0;
    Rgb::new(lift(color.r), lift(color.g), lift(color.b))
        .saturate(smoothstep(13.0, 34.0, chroma) * 1.75)
}

#[cfg(test)]
mod tests;
