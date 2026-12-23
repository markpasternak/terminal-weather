#![allow(
    clippy::cast_possible_truncation,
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
        let columns = usize::from(stage.margin) + usize::from(stage.columns);
        let rows = usize::from(stage.rows);
        Self {
            stage,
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

    /// The left edge of the margin in units, zero or less.
    #[must_use]
    pub fn left(&self) -> f32 {
        -f32::from(self.stage.margin)
    }

    /// Width of the margin and the stage together.
    #[must_use]
    pub fn full_width(&self) -> f32 {
        self.columns as f32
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

    /// Like [`Self::cover`], from one height down to another.
    pub fn cover_rows(
        &mut self,
        top: f32,
        bottom: f32,
        paint: impl FnMut(Point) -> Option<(Rgb, f32)>,
    ) {
        let (left, right) = (self.left(), self.width());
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

    /// Changes every colour in the scene, glyphs included.
    pub fn recolor(&mut self, change: impl Fn(Rgb) -> Rgb) {
        for pixel in &mut self.pixels {
            *pixel = change(*pixel);
        }
        for glyph in self.glyphs.iter_mut().flatten() {
            glyph.color = change(glyph.color);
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
mod tests {
    use super::*;

    const RED: Rgb = Rgb::hex(0x00ff_0000);
    const BLUE: Rgb = Rgb::hex(0x0000_00ff);

    fn draw(canvas: &PixelCanvas, reveal: f32) -> Buffer {
        let area = Rect::new(0, 0, 2, 1);
        let mut buf = Buffer::empty(area);
        for x in 0..2 {
            buf[(x, 0)].set_bg(Color::Rgb(0, 0, 0));
        }
        canvas.render(area, &mut buf, ColorCapability::TrueColor, |_, _| reveal);
        buf
    }

    #[test]
    fn quadrants_match_two_color_cells_exactly() {
        for (mask, symbol) in QUADRANTS.into_iter().enumerate().skip(1) {
            let pixels = std::array::from_fn(|bit| if (mask >> bit) & 1 == 1 { RED } else { BLUE });
            assert_eq!(fit_quadrant(pixels), (symbol, RED, BLUE));
        }
        assert_eq!(fit_quadrant([RED; 4]), (' ', RED, RED));
    }

    #[test]
    fn nearly_flat_cells_stay_blank() {
        let mut pixels = [RED; 4];
        pixels[0] = Rgb::new(254.0, 1.0, 0.0);
        assert_eq!(fit_quadrant(pixels).0, ' ');
    }

    #[test]
    fn shapes_keep_their_proportions() {
        let canvas = PixelCanvas::new(10, 4);
        assert!((canvas.width() - 10.0).abs() < f32::EPSILON);
        assert!((canvas.height() - 8.0).abs() < f32::EPSILON);
        assert_eq!((canvas.pixel_columns(), canvas.pixel_rows()), (20, 8));
    }

    #[test]
    fn margin_lies_left_of_the_stage() {
        let mut canvas = PixelCanvas::on_stage(Stage {
            margin: 1,
            columns: 1,
            rows: 1,
        });
        canvas.shade(|at, _| if at.x < 0.0 { RED } else { BLUE });
        canvas.glyph(Point { x: -0.5, y: 0.5 }, '*', BLUE, 1.0);
        let shown = draw(&canvas, 1.0);
        assert_eq!(shown[(0, 0)].symbol(), "*");
        assert_eq!(shown[(0, 0)].bg, Color::Rgb(255, 0, 0));
        assert_eq!(shown[(1, 0)].bg, Color::Rgb(0, 0, 255));
        assert_eq!(canvas.sample(Point { x: -0.5, y: 0.5 }), RED);
        assert!((canvas.width() - 1.0).abs() < f32::EPSILON);
        assert!((canvas.full_width() - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn glyphs_sit_on_the_scene_and_fade_behind_layers() {
        let mut canvas = PixelCanvas::new(2, 1);
        canvas.shade(|_, _| BLUE);
        canvas.glyph(Point { x: 0.5, y: 0.5 }, '*', RED, 1.0);
        let shown = draw(&canvas, 1.0);
        assert_eq!(shown[(0, 0)].symbol(), "*");
        assert_eq!(shown[(0, 0)].fg, Color::Rgb(255, 0, 0));
        assert_eq!(shown[(0, 0)].bg, Color::Rgb(0, 0, 255));

        canvas.cover(|_| Some((BLUE, 1.0)));
        assert_eq!(draw(&canvas, 1.0)[(0, 0)].symbol(), " ");
    }

    #[test]
    fn reveal_blends_with_the_buffer() {
        let mut canvas = PixelCanvas::new(2, 1);
        canvas.shade(|_, _| Rgb::new(240.0, 240.0, 240.0));
        assert_eq!(draw(&canvas, 0.0)[(1, 0)].bg, Color::Rgb(0, 0, 0));
        assert_eq!(draw(&canvas, 0.5)[(1, 0)].bg, Color::Rgb(120, 120, 120));
    }

    #[test]
    fn palettes_get_clean_greys_and_strong_hues() {
        let cloud = for_palette(Rgb::new(120.0, 126.0, 131.0));
        assert!((cloud.r - cloud.b).abs() < 0.5, "{cloud:?}");
        let woods = Rgb::new(37.0, 70.0, 56.0);
        let shown = for_palette(woods);
        assert!(shown.g - shown.r > woods.g - woods.r);
    }

    #[test]
    fn boxes_and_samples_clamp_to_the_scene() {
        let mut canvas = PixelCanvas::new(4, 2);
        let from = Point { x: -5.0, y: -5.0 };
        canvas.cover_box(from, Point { x: 1.0, y: 1.0 }, |_| Some((RED, 1.0)));
        assert_eq!(canvas.sample(from), RED);
        assert_eq!(canvas.sample(Point { x: 99.0, y: 99.0 }), Rgb::default());
        canvas.glyph(Point { x: 99.0, y: 0.0 }, '*', RED, 1.0);
        assert!(canvas.glyphs.iter().all(Option::is_none));
    }
}
