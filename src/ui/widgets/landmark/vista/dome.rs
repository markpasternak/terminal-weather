//! One day of sky from midnight to midnight, with the paths of the sun and the
//! moon as they really are at the place and the date.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::{cell::RefCell, f32::consts::TAU};

use chrono::{DateTime, NaiveDate, Timelike, Utc};

use super::{
    light::clear_sky,
    model::{known_sun_times, place_seed},
    sky::paint_moon_disc,
};
use crate::domain::weather::{ForecastBundle, Location};
use crate::ui::pixel::{
    PixelCanvas, Rgb, Stage,
    canvas::Point,
    curve::Curve,
    noise::{fbm, hash, smoothstep},
};

mod orbit;

use orbit::Orbits;

/// Degrees that the sun moves up in about an hour, away from the poles.
const DEGREES_PER_HOUR: f32 = 8.5;

/// How many times per second the stars change.
const TWINKLES: f32 = 3.0;

/// Room above the highest path, as a share of the sky.
const HEADROOM: f32 = 0.16;

const SUN_PATH: Rgb = Rgb::hex(0x00ff_d27a);
const SUN_BELOW: Rgb = Rgb::hex(0x004a_4a5e);
const MOON_PATH: Rgb = Rgb::hex(0x00c4_d2f4);

/// The sky over one place on one day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dome {
    orbits: Orbits,
    /// Hour of day now.
    now: f32,
    seed: u32,
    southern: bool,
    /// Clock for twinkling stars.
    seconds: f32,
    /// Hours of sunrise and sunset, if the forecast knows them.
    turns: Option<[f32; 2]>,
}

/// Hours since the sun came up over a place, or until it goes down, whichever is
/// less. Negative at night.
pub(super) fn hours_up(location: &Location, now: DateTime<Utc>) -> f32 {
    let hour = now.hour() as f32 + now.minute() as f32 / 60.0;
    Orbits::over(location, now.date_naive()).sun(hour) / DEGREES_PER_HOUR
}

/// Keeps the picture until the stars twinkle or the clock moves on.
#[derive(Debug, Default)]
pub struct DomeCache(RefCell<Option<(Dome, PixelCanvas)>>);

impl DomeCache {
    #[must_use]
    pub fn paint(&self, dome: &Dome, stage: Stage) -> PixelCanvas {
        let mut slot = self.0.borrow_mut();
        let known = slot
            .take()
            .filter(|(old, canvas)| old == dome && canvas.stage() == stage);
        let (_, canvas) = slot.insert(known.unwrap_or_else(|| (*dome, dome.paint(stage))));
        canvas.clone()
    }
}

/// Something worth a label: where it is on the stage, and at what time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub at: Point,
    pub hour: f32,
}

impl Dome {
    #[must_use]
    pub fn new(bundle: &ForecastBundle, seconds: f32) -> Option<Self> {
        let now = bundle.local_now()?;
        let date: NaiveDate = now.date();
        Some(Self {
            orbits: Orbits::new(bundle, date),
            now: now.hour() as f32 + now.minute() as f32 / 60.0,
            seed: place_seed(bundle),
            southern: bundle.location.latitude < 0.0,
            seconds: (seconds * TWINKLES).floor() / TWINKLES,
            turns: known_sun_times(bundle, date),
        })
    }

    /// Share of the moon's face that is lit.
    #[must_use]
    pub fn moonlight(&self) -> f32 {
        (1.0 - (self.orbits.phase * TAU).cos()) / 2.0
    }

    #[must_use]
    pub fn moon_grows(&self) -> bool {
        self.orbits.phase < 0.5
    }

    /// Whether the later half of the day has begun. The sun and the moon now stand
    /// in the right half of the picture then.
    #[must_use]
    pub fn is_late(&self) -> bool {
        self.now >= 12.0
    }

    /// The highest point of the sun, and its height there in degrees.
    #[must_use]
    pub fn noon(&self, stage: Stage) -> (Mark, f32) {
        let hour = self.orbits.noon;
        let height = self.orbits.sun(hour);
        (self.view(stage).mark(hour, height), height)
    }

    /// Where the sun crosses the horizon, on its way up and on its way down.
    #[must_use]
    pub fn crossings(&self, stage: Stage) -> [Option<Mark>; 2] {
        let view = self.view(stage);
        let noon = self.orbits.noon;
        let place = |midnight, turn: usize| {
            let hour = self.crossing(midnight, noon)?;
            let at = view.mark(hour, 0.0).at;
            let hour = self.turns.map_or(hour, |hours| hours[turn]);
            Some(Mark { at, hour })
        };
        [place(noon - 12.0, 0), place(noon + 12.0, 1)]
    }

    /// The hour between midnight and noon when the sun passes the horizon.
    fn crossing(&self, midnight: f32, noon: f32) -> Option<f32> {
        let is_up = |hour| self.orbits.sun(hour) > RISES_AT;
        if is_up(midnight) || !is_up(noon) {
            return None;
        }
        let (mut down, mut up) = (midnight, noon);
        for _ in 0..16 {
            let middle = f32::midpoint(down, up);
            if is_up(middle) {
                up = middle;
            } else {
                down = middle;
            }
        }
        Some(up)
    }

    fn paint(&self, stage: Stage) -> PixelCanvas {
        let mut canvas = PixelCanvas::on_stage(stage);
        let view = self.view(stage);
        self.paint_sky(&mut canvas, &view);
        self.paint_stars(&mut canvas, &view);
        let moon = view.mark(self.now, self.orbits.moon(self.now));
        if moon.at.y < view.horizon {
            let radius = (canvas.height() * 0.09).clamp(1.8, 3.4);
            paint_moon_disc(
                &mut canvas,
                moon.at,
                radius,
                (self.orbits.phase, self.southern),
                1.0,
            );
        }
        self.paint_ground(&mut canvas, &view);
        self.paint_moon_path(&mut canvas, &view);
        self.paint_sun_path(&mut canvas, &view);
        self.paint_now(&mut canvas, &view);
        canvas
    }

    fn view(&self, stage: Stage) -> View {
        let height = f32::from(stage.rows) * 2.0;
        let horizon = (height * 0.68).round();
        let highest = (0..48_u8)
            .map(|half| f32::from(half) / 2.0)
            .map(|hour| self.orbits.sun(hour).max(self.orbits.moon(hour)))
            .fold(20.0, f32::max);
        let lowest = -self.orbits.sun(self.orbits.noon + 12.0);
        View {
            width: f32::from(stage.columns),
            horizon,
            above: horizon * (1.0 - HEADROOM) / highest,
            // The night has less room, and the hours stand below it.
            below: (height - horizon - 3.2).max(1.0) / lowest.max(20.0),
        }
    }

    fn paint_sky(&self, canvas: &mut PixelCanvas, view: &View) {
        canvas.shade(|at, _| {
            let hours = self.orbits.sun(view.hour(at.x)) / DEGREES_PER_HOUR;
            let height = 1.0 - at.y / (view.horizon * 0.96);
            clear_sky(hours).at(height.clamp(0.0, 1.0))
        });
    }

    fn paint_stars(&self, canvas: &mut PixelCanvas, view: &View) {
        let count = (canvas.full_width() * view.horizon / 11.0) as i32;
        for star in 0..count {
            let roll = |lane: i32| hash(star, lane, self.seed ^ 0x57A2);
            let at = Point {
                x: canvas.left() + roll(0) * canvas.full_width(),
                y: roll(1) * view.horizon * 0.92,
            };
            let darkness = smoothstep(-6.0, -15.0, self.orbits.sun(view.hour(at.x)));
            let size = roll(2).powi(3);
            let twinkle = (self.seconds * (0.6 + roll(3) * 1.6) + roll(4) * TAU).sin();
            let symbol = match size {
                size if size > 0.55 => '✦',
                size if size > 0.2 => '•',
                _ => '·',
            };
            let color = Rgb::hex(0x00ff_e3c2).mix(Rgb::hex(0x00c8_dcff), roll(5));
            let brightness = (0.35 + size * 0.65) * (0.82 + twinkle * 0.24);
            canvas.glyph(at, symbol, color, brightness * darkness);
        }
    }

    /// Hills in the light of their hour.
    fn paint_ground(&self, canvas: &mut PixelCanvas, view: &View) {
        let layers = [(1.0, 2.6, 0.10, 0.62), (0.0, 1.8, 0.21, 0.34)];
        for (index, (lift, size, scale, far)) in layers.into_iter().enumerate() {
            let seed = self.seed.wrapping_add(index as u32);
            let bottom = canvas.height();
            canvas.cover_rows(view.horizon - lift - size, bottom, |at| {
                let hill = fbm(at.x * scale, 3.7, seed, 3) * size;
                let top = view.horizon + index as f32 * 1.4 - lift - hill;
                let inside = smoothstep(top - 0.5, top + 0.5, at.y);
                let hours = self.orbits.sun(view.hour(at.x)) / DEGREES_PER_HOUR;
                let daylight = smoothstep(-1.2, 1.6, hours);
                let land = Rgb::hex(0x000a_0f1d).mix(Rgb::hex(0x0036_5a44), daylight);
                let hazy = land.mix(clear_sky(hours).at(0.05), far * 0.5);
                let depth = smoothstep(0.0, bottom - view.horizon, at.y - view.horizon);
                (inside > 0.0).then_some((hazy.scale(1.0 - depth * 0.55), inside))
            });
        }
    }

    fn paint_moon_path(&self, canvas: &mut PixelCanvas, view: &View) {
        for column in 0..canvas.width() as u16 {
            let x = f32::from(column) + 0.5;
            let height = self.orbits.moon(view.hour(x));
            let at = view.point(x, height);
            if height > 0.0 && column % 2 == 0 {
                canvas.glyph(at, '•', MOON_PATH, 0.5);
            }
        }
    }

    fn paint_sun_path(&self, canvas: &mut PixelCanvas, view: &View) {
        let steps = 48;
        let points = (0..=steps).map(|step| {
            let hour = step as f32 * 24.0 / steps as f32;
            view.mark(hour, self.orbits.sun(hour)).at
        });
        Curve::new(points.collect()).draw(canvas, |y| {
            SUN_PATH.mix(
                SUN_BELOW,
                smoothstep(view.horizon - 0.6, view.horizon + 0.8, y),
            )
        });
    }

    /// The sun where it is now, with a faint line down to its hour.
    fn paint_now(&self, canvas: &mut PixelCanvas, view: &View) {
        let height = self.orbits.sun(self.now);
        let sun = view.mark(self.now, height).at;
        let is_up = smoothstep(-1.5, 1.0, height);
        let radius = (canvas.height() * 0.07).clamp(1.5, 2.8);
        let color = Rgb::hex(0x00ff_a14f).mix(Rgb::hex(0x00ff_f6d6), smoothstep(0.0, 14.0, height));
        let color = SUN_BELOW.mix(color, is_up);
        canvas.shade(|at, scene| {
            let distance = (at.x - sun.x).hypot(at.y - sun.y);
            let edge = (distance - radius).max(0.0);
            let halo = (-edge / 2.4).exp() * 0.6 + (-edge / 9.0).exp() * 0.3;
            let line = smoothstep(0.55, 0.2, (at.x - sun.x).abs()) * 0.22;
            let lit = scene
                .screen(Rgb::WHITE, line)
                .screen(color, halo * (0.12 + is_up * 0.88));
            let body = color.mix(Rgb::WHITE, 0.35 * is_up);
            lit.mix(body, smoothstep(radius + 0.35, radius - 0.35, distance))
        });
        canvas.clear_glyphs(|at| (at.x - sun.x).hypot(at.y - sun.y) < radius + 1.0);
    }
}

/// Refraction and the size of the disc put sunrise a little before the centre of
/// the sun reaches the horizon.
const RISES_AT: f32 = -0.83;

/// Turns hours and degrees into places on the stage.
struct View {
    width: f32,
    horizon: f32,
    /// Units per degree above the horizon.
    above: f32,
    /// Units per degree below it.
    below: f32,
}

impl View {
    /// The hour at `x`. The margin to the left stays at midnight.
    fn hour(&self, x: f32) -> f32 {
        (x / self.width * 24.0).clamp(0.0, 24.0)
    }

    fn point(&self, x: f32, height: f32) -> Point {
        let scale = if height > 0.0 { self.above } else { self.below };
        Point {
            x,
            y: self.horizon - height * scale,
        }
    }

    fn mark(&self, hour: f32, height: f32) -> Mark {
        let hour = hour.rem_euclid(24.001);
        Mark {
            at: self.point(hour / 24.0 * self.width, height),
            hour,
        }
    }
}

#[cfg(test)]
mod tests;
