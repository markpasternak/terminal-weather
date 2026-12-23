//! A smooth line through points, drawn over a scene.

#![allow(clippy::cast_precision_loss)]

use super::{PixelCanvas, Rgb, canvas::Point, noise::smoothstep};

/// Darkens the scene around a line, so that it shows on bright skies too.
const SHADE: Rgb = Rgb::hex(0x0006_0a16);

/// Runs through all of its points and never beyond them: peaks and dips stay
/// where the values are.
#[derive(Debug, Clone, Default)]
pub struct Curve {
    points: Vec<Point>,
    slopes: Vec<f32>,
}

impl Curve {
    /// `points` must be sorted from left to right.
    #[must_use]
    pub fn new(points: Vec<Point>) -> Self {
        let rise = |from: Point, to: Point| (to.y - from.y) / (to.x - from.x).max(f32::EPSILON);
        let slopes = (0..points.len())
            .map(|index| {
                let before = index.checked_sub(1).map(|i| rise(points[i], points[index]));
                let after = points.get(index + 1).map(|next| rise(points[index], *next));
                before
                    .zip(after)
                    .map_or(0.0, |(before, after)| gentle_slope(before, after))
            })
            .collect();
        Self { points, slopes }
    }

    /// Height of the line at `x`, or `None` past either end.
    #[must_use]
    pub fn at(&self, x: f32) -> Option<f32> {
        let next = self.points.partition_point(|point| point.x < x);
        let to = self.points.get(next)?;
        let Some(before) = next.checked_sub(1) else {
            return ((to.x - x).abs() < f32::EPSILON).then_some(to.y);
        };
        let from = self.points[before];
        let width = to.x - from.x;
        let t = (x - from.x) / width.max(f32::EPSILON);
        let (t2, t3) = (t * t, t * t * t);
        Some(
            from.y * (2.0 * t3 - 3.0 * t2 + 1.0)
                + self.slopes[before] * width * (t3 - 2.0 * t2 + t)
                + to.y * (3.0 * t2 - 2.0 * t3)
                + self.slopes[next] * width * (t3 - t2),
        )
    }

    /// Draws the line. `color` gets the height of the line where it is drawn.
    pub fn draw(&self, canvas: &mut PixelCanvas, color: impl Fn(f32) -> Rgb) {
        const STEP: f32 = 0.25;
        canvas.shade(|at, scene| {
            let Some(height) = self.at(at.x) else {
                return scene;
            };
            let ahead = self.at(at.x + STEP).unwrap_or(height);
            let slope = (ahead - height) / STEP;
            // Steep stretches would look thicker without this.
            let distance = (at.y - height).abs() / slope.hypot(1.0);
            let shaded = scene.mix(SHADE, (-distance / 1.5).exp() * 0.62);
            shaded.mix(color(height), smoothstep(0.95, 0.30, distance))
        });
        canvas.clear_glyphs(|at| {
            let near = |x| self.at(x).is_some_and(|y| (at.y - y).abs() < 2.0);
            near(at.x - 0.5) || near(at.x + 0.5)
        });
    }
}

/// Flat at peaks and dips. Elsewhere the harmonic mean keeps the line from
/// overshooting.
fn gentle_slope(before: f32, after: f32) -> f32 {
    if before * after <= 0.0 {
        0.0
    } else {
        2.0 * before * after / (before + after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(points: &[(f32, f32)]) -> Curve {
        Curve::new(points.iter().map(|(x, y)| Point { x: *x, y: *y }).collect())
    }

    #[test]
    fn line_meets_its_points_and_stays_between_them() {
        let line = curve(&[(0.0, 5.0), (4.0, 9.0), (8.0, 9.5), (12.0, 2.0)]);
        assert_eq!(line.at(4.0), Some(9.0));
        assert_eq!(line.at(0.0), Some(5.0));
        for step in 0..=48 {
            let y = line.at(step as f32 / 4.0).expect("inside");
            assert!((2.0..=9.5).contains(&y), "{y}");
        }
        assert_eq!(line.at(-0.1), None);
        assert_eq!(line.at(12.1), None);
        assert_eq!(curve(&[]).at(1.0), None);
    }

    #[test]
    fn drawing_colours_the_line_and_shades_around_it() {
        let mut canvas = PixelCanvas::new(10, 6);
        canvas.shade(|_, _| Rgb::new(200.0, 200.0, 200.0));
        let red = Rgb::new(255.0, 0.0, 0.0);
        curve(&[(0.0, 6.5), (10.0, 6.5)]).draw(&mut canvas, |_| red);
        let at = |y| canvas.sample(Point { x: 5.0, y });
        assert_eq!(at(6.5), red);
        assert!(at(5.5).luma() < 200.0);
        assert!(at(0.5).luma() > 180.0);
    }
}
