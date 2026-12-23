//! Round instruments in front of the landscape, one per reading.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::f32::consts::{PI, TAU};

use crate::domain::weather::{ForecastBundle, Units};
use crate::ui::pixel::{PixelCanvas, Rgb, canvas::Point, noise::smoothstep};
use crate::ui::theme::Theme;

mod face;
mod readings;

use face::Face;

/// Smallest radius at which a name, a value and a note fit into the ring. One
/// unit is a column, or half a row.
const MIN_RADIUS: f32 = 5.5;

/// Smallest radius with room for longer notes.
const ROOMY_RADIUS: f32 = 6.8;

/// Rings are open at the bottom. They start here and go round clockwise.
const RING_START: f32 = 0.75 * PI;
const RING_SPAN: f32 = 1.5 * PI;

const GLASS: Rgb = Rgb::hex(0x0009_1020);
const TEXT: Rgb = Rgb::hex(0x00f6_f8ff);
const QUIET: Rgb = Rgb::hex(0x00a9_b6cc);

/// One round instrument.
#[derive(Debug, Clone)]
struct Dial {
    name: String,
    value: String,
    note: String,
    /// Place of the reading on the ring, from 0 to 1.
    at: f32,
    lit: Lit,
    /// Colours along the ring, evenly spaced.
    ramp: Vec<Rgb>,
    face: Face,
}

/// Which part of the ring is lit.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lit {
    /// From one place to another.
    Span(f32, f32),
    /// A full circle with a pointer. In gusts it sways, from 0 to 1.
    Compass { sway: f32 },
}

/// Text on top of the instruments. The position is in cells from the top left of
/// the picture, and `x` is the middle of the text.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui::widgets) struct Label {
    pub x: f32,
    pub y: u16,
    pub text: String,
    pub color: Rgb,
}

/// How instruments share the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid {
    across: usize,
    down: usize,
    radius: f32,
}

impl Grid {
    /// Shows as many of the instruments as fit, as large as they fit.
    fn new(columns: f32, height: f32, dials: usize) -> Option<Self> {
        (1..=3)
            .filter_map(|down| {
                let box_height = height / down as f32;
                let most = dials.div_ceil(down);
                let narrowest = box_height.clamp(MIN_RADIUS * 2.0, 24.0);
                let across = ((columns / narrowest) as usize).clamp(1, most);
                let box_width = columns / across as f32;
                let radius = (box_width.min(box_height) / 2.0 - 0.3).min(12.0);
                (radius >= MIN_RADIUS - 0.3).then_some(Self {
                    across,
                    down,
                    radius,
                })
            })
            .max_by(|a, b| {
                let shown = |grid: &Self| (grid.across * grid.down).min(dials);
                shown(a).cmp(&shown(b)).then(a.radius.total_cmp(&b.radius))
            })
    }

    /// Centres of the instruments, row by row. A row with fewer is centred.
    fn centers(self, columns: f32, height: f32, dials: usize) -> impl Iterator<Item = Point> {
        let shown = dials.min(self.across * self.down);
        (0..shown).map(move |index| {
            let row = index / self.across;
            let in_row = (shown - row * self.across).min(self.across);
            let width = columns / in_row as f32;
            let row_height = height / self.down as f32;
            Point {
                x: ((index % self.across) as f32 + 0.5) * width,
                // On the middle of a text row, so that the value sits in the
                // centre of the ring.
                y: ((row as f32 + 0.5) * row_height / 2.0 - 0.5).round() * 2.0 + 1.0,
            }
        })
    }
}

/// Whether there is room for at least one instrument.
pub(super) fn fit(columns: u16, rows: u16) -> bool {
    Grid::new(f32::from(columns), f32::from(rows) * 2.0, 1).is_some()
}

/// Puts the instruments on the stage of a canvas and returns their labels.
/// `shown` goes from 0 to 1 as the needles swing to their readings.
pub(super) fn paint(
    canvas: &mut PixelCanvas,
    (bundle, units, theme): (&ForecastBundle, Units, &Theme),
    seconds: f32,
    shown: f32,
) -> Vec<Label> {
    canvas.recolor(|color| color.saturate(0.7).mix(GLASS, 0.42));
    let dials = readings::dials(bundle, units, theme);
    let (columns, height) = (canvas.width(), canvas.height());
    let Some(grid) = Grid::new(columns, height, dials.len()) else {
        return Vec::new();
    };
    let centers = grid.centers(columns, height, dials.len());
    dials
        .iter()
        .zip(centers)
        .flat_map(|(dial, center)| {
            dial.paint(canvas, center, grid.radius, seconds, shown);
            dial.labels(center, grid.radius)
        })
        .collect()
}

impl Dial {
    fn paint(
        &self,
        canvas: &mut PixelCanvas,
        center: Point,
        radius: f32,
        seconds: f32,
        shown: f32,
    ) {
        let reach = radius + 2.5;
        let corner = |sign: f32| Point {
            x: center.x + reach * sign,
            y: center.y + reach * sign,
        };
        let glass = radius - 1.1;
        canvas.clear_glyphs(|at| (at.x - center.x).hypot(at.y - center.y) < radius + 1.0);
        canvas.cover_box(corner(-1.0), corner(1.0), |at| {
            let (dx, dy) = (at.x - center.x, at.y - center.y);
            let distance = dx.hypot(dy);
            let shadow = smoothstep(reach, radius - 0.5, distance) * 0.55;
            if distance > glass + 0.6 {
                return Some((GLASS, shadow));
            }
            let (color, opacity) = self.face.paint(dx / glass, dy / glass, seconds);
            // A faint shine at the top left makes it look like glass.
            let shine =
                smoothstep(0.75, 1.05, distance / glass) * smoothstep(0.2, -1.0, (dx + dy) / glass);
            let face = GLASS.mix(color, opacity).screen(Rgb::WHITE, shine * 0.16);
            Some((face, 0.9))
        });
        canvas.cover_box(corner(-1.0), corner(1.0), |at| {
            self.ring(at.x - center.x, at.y - center.y, radius, (seconds, shown))
        });
    }

    fn ring(
        &self,
        dx: f32,
        dy: f32,
        radius: f32,
        (seconds, shown): (f32, f32),
    ) -> Option<(Rgb, f32)> {
        let middle = radius - 0.7;
        let distance = dx.hypot(dy);
        let on_ring = smoothstep(1.0, 0.5, (distance - middle).abs());
        match self.lit {
            Lit::Compass { sway } => {
                let gusts = (seconds * 1.7).sin() * 0.6 + (seconds * 4.3).sin() * 0.4;
                let from = self.at * TAU + gusts * (0.03 + sway * 0.22);
                self.compass(dx, dy, radius, from, on_ring)
            }
            Lit::Span(low, high) => {
                let along = (dy.atan2(dx) - RING_START).rem_euclid(TAU) / RING_SPAN;
                let at = self.at * shown;
                let lit = along >= low.min(at) && along <= high * shown;
                let color = self.color(along);
                let strength = if along > 1.0 { 0.0 } else { on_ring };
                let color = if lit { color } else { color.mix(GLASS, 0.70) };
                let angle = RING_START + at * RING_SPAN;
                let bead = (dx - angle.cos() * middle).hypot(dy - angle.sin() * middle);
                let glow = (-bead / 1.3).exp() * 0.8;
                let color = color.mix(
                    self.color(at).mix(Rgb::WHITE, 0.8),
                    smoothstep(1.25, 0.6, bead),
                );
                Some((
                    color,
                    strength
                        .max(glow * on_ring)
                        .max(smoothstep(1.35, 0.8, bead)),
                ))
                .filter(|(_, opacity)| *opacity > 0.0)
            }
        }
    }

    /// A ring with ticks and a pointer at the rim, where the wind comes from.
    fn compass(
        &self,
        dx: f32,
        dy: f32,
        radius: f32,
        from: f32,
        on_ring: f32,
    ) -> Option<(Rgb, f32)> {
        let distance = dx.hypot(dy) / radius;
        let angle = dx.atan2(-dy);
        let tick = (angle / TAU * 8.0).rem_euclid(1.0);
        let is_tick = tick.min(1.0 - tick) < 0.07;
        let base = self.ramp[0].mix(GLASS, if is_tick { 0.1 } else { 0.70 });
        // The pointer is a wedge that gets narrower towards the centre.
        let aside = ((angle - from + PI).rem_euclid(TAU) - PI) * distance * radius;
        let half = (distance - 0.52) * radius * 0.46;
        let wedge = smoothstep(half + 0.35, half - 0.35, aside.abs())
            * smoothstep(0.50, 0.62, distance)
            * smoothstep(1.06, 1.0, distance);
        let color = base.mix(self.ramp[1], wedge);
        Some((color, on_ring.max(wedge))).filter(|(_, opacity)| *opacity > 0.0)
    }

    fn color(&self, along: f32) -> Rgb {
        let last = self.ramp.len() - 1;
        let place = along.clamp(0.0, 1.0) * last as f32;
        let index = (place as usize).min(last.saturating_sub(1));
        self.ramp[index].mix(self.ramp[(index + 1).min(last)], place - index as f32)
    }

    /// The name, the value and the note in the middle of the ring.
    fn labels(&self, center: Point, radius: f32) -> Vec<Label> {
        let row = (center.y / 2.0) as u16;
        let label = |y, text: &str, color| Label {
            x: center.x,
            y,
            text: text.to_string(),
            color,
        };
        let mut labels = vec![
            label(row.saturating_sub(1), &self.name, QUIET),
            label(row, &self.value, TEXT),
        ];
        let room = if radius >= ROOMY_RADIUS { 10 } else { 7 };
        if !self.note.is_empty() && self.note.chars().count() <= room {
            labels.push(label(row + 1, &self.note, QUIET));
        }
        if matches!(self.lit, Lit::Compass { .. }) {
            labels.extend(cardinal_points(center, radius));
        }
        labels
    }
}

/// North, east, south and west on the ring.
fn cardinal_points(center: Point, radius: f32) -> impl Iterator<Item = Label> {
    let reach = radius - 0.7;
    let points = [
        ("N", 0.0, -1.0),
        ("E", 1.0, 0.0),
        ("S", 0.0, 1.0),
        ("W", -1.0, 0.0),
    ];
    points.into_iter().map(move |(name, dx, dy)| Label {
        x: center.x + dx * reach,
        y: f32::midpoint(center.y, dy * reach).max(0.0) as u16,
        text: name.to_string(),
        color: if dy < 0.0 { TEXT } else { QUIET },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, test_theme};

    #[test]
    fn grids_show_what_fits() {
        let shown = |columns: f32, height: f32| {
            Grid::new(columns, height, 8).map(|grid| (grid.across * grid.down).min(8))
        };
        assert_eq!(shown(75.0, 34.0), Some(8));
        assert_eq!(shown(32.0, 16.0), Some(2));
        assert_eq!(shown(12.0, 12.0), Some(1));
        assert_eq!(shown(9.0, 12.0), None);
        assert!(fit(12, 6) && !fit(30, 4));
    }

    #[test]
    fn instruments_do_not_overlap_or_leave_the_picture() {
        for (columns, height) in [(75.0, 34.0), (50.0, 16.0), (110.0, 40.0), (30.0, 30.0)] {
            for dials in [7, 8] {
                let grid = Grid::new(columns, height, dials).expect("fits");
                let centers: Vec<_> = grid.centers(columns, height, dials).collect();
                for (index, a) in centers.iter().enumerate() {
                    assert!(a.x - grid.radius >= -0.5 && a.x + grid.radius <= columns + 0.5);
                    assert!(a.y - grid.radius >= -1.0 && a.y + grid.radius <= height + 1.0);
                    for b in &centers[index + 1..] {
                        let gap = (a.x - b.x).hypot(a.y - b.y);
                        assert!(gap >= grid.radius * 2.0 - 1.5, "{columns}x{height}: {gap}");
                    }
                }
            }
        }
    }

    #[test]
    fn labels_name_every_instrument() {
        let mut canvas = PixelCanvas::new(75, 17);
        let theme = test_theme();
        let bundle = sample_bundle();
        let labels = paint(&mut canvas, (&bundle, Units::Celsius, &theme), 1.0, 1.0);
        let all: Vec<_> = labels.iter().map(|label| label.text.as_str()).collect();
        for name in ["Temp", "Rain", "Humidity", "Pressure", "Sight", "N"] {
            assert!(all.contains(&name), "{name} in {all:?}");
        }
        assert!(labels.iter().all(|label| label.y < 17));
    }

    #[test]
    fn needles_swing_from_the_start_of_the_ring() {
        let theme = test_theme();
        let bundle = sample_bundle();
        let draw = |shown| {
            let mut canvas = PixelCanvas::new(75, 17);
            paint(&mut canvas, (&bundle, Units::Celsius, &theme), 1.0, shown);
            canvas
        };
        let (start, end) = (draw(0.0), draw(1.0));
        let changed = (0..75 * 34).any(|index| {
            let at = Point {
                x: (index % 75) as f32 + 0.5,
                y: (index / 75) as f32 + 0.5,
            };
            start.sample(at) != end.sample(at)
        });
        assert!(changed);
    }
}
