//! Old paintings and prints of the weather that there is. Clouds drift over the
//! skyline of a painting, its water moves, its light follows the clock, and the
//! rain and snow of the forecast fall in front of it.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::{cell::RefCell, f32::consts::TAU, ptr};

use chrono::Datelike;

use super::{land::Ground, light::Light, model::Vista, weather};
use crate::{
    domain::weather::{ForecastBundle, WeatherCategory, weather_code_to_category},
    ui::{
        particles::Strike,
        pixel::{PixelCanvas, Rgb, Stage, noise::smoothstep},
    },
};

mod collection;
mod paintings;

use paintings::{Mood, Painting, Picture, choose};

/// Smaller stages would show nothing but a few colours.
const NEEDS: (u16, u16) = (34, 8);

/// Clouds move from one place to the next in this many seconds. A second copy of
/// them, half the time ahead, fades in while the first one fades out, so that
/// they never jump back.
const DRIFT_SECONDS: f32 = 16.0;

/// How long one painting takes to turn into the next.
const FADE_SECONDS: f32 = 1.5;

/// Hours that the sun is up or down while it counts as low.
const LOW_SUN: std::ops::Range<f32> = -0.8..1.1;

/// The light that a painting of a bright day is seen in at night.
const NIGHT: Rgb = Rgb::hex(0x0038_4c80);

const FLASH: Rgb = Rgb::hex(0x00c4_ccff);

#[must_use]
pub fn fits(stage: Stage) -> bool {
    stage.columns >= NEEDS.0 && stage.rows >= NEEDS.1
}

/// Keeps the painting at the size of the stage, and its last frame.
#[derive(Debug, Default)]
pub struct GalleryCache(RefCell<Option<Shown>>);

#[derive(Debug)]
struct Shown {
    hung: Hung,
    vista: Vista,
    canvas: PixelCanvas,
    /// The painting before this one, and when it began to fade.
    earlier: Option<(PixelCanvas, f32)>,
}

impl GalleryCache {
    /// The painting for the weather of now and its credit, or `None` if there is
    /// none to show.
    #[must_use]
    pub fn paint(
        &self,
        bundle: &ForecastBundle,
        vista: &Vista,
        stage: Stage,
    ) -> Option<(PixelCanvas, &'static str)> {
        let painting = choose(mood(bundle, vista), turn(bundle, vista))?;
        let mut slot = self.0.borrow_mut();
        let before = slot.take().filter(|old| old.canvas.stage() == stage);
        let shown = match before {
            Some(old) if ptr::eq(old.hung.painting, painting) => old.at(vista),
            old => Shown::first(Hung::new(painting, stage)?, vista, stage, old),
        };
        let mut canvas = shown.canvas.clone();
        *slot = Some(shown);
        weather::paint_falling(&mut canvas, vista);
        Some((canvas, painting.credit))
    }
}

impl Shown {
    fn first(hung: Hung, vista: &Vista, stage: Stage, before: Option<Self>) -> Self {
        let earlier = before
            .filter(|_| vista.animate)
            .map(|old| (old.canvas, vista.slow_seconds));
        let mut canvas = hung.paint(vista, stage);
        fade(&mut canvas, earlier.as_ref(), vista);
        Self {
            hung,
            vista: *vista,
            canvas,
            earlier,
        }
    }

    /// The same painting a moment later.
    fn at(mut self, vista: &Vista) -> Self {
        if self.vista.same_backdrop(vista) {
            return self;
        }
        let mut canvas = self.hung.paint(vista, self.canvas.stage());
        if !fade(&mut canvas, self.earlier.as_ref(), vista) {
            self.earlier = None;
        }
        canvas.settle(&self.canvas);
        self.canvas = canvas;
        self.vista = *vista;
        self
    }
}

/// Lays what is left of the painting before over this one. False once nothing is.
fn fade(canvas: &mut PixelCanvas, earlier: Option<&(PixelCanvas, f32)>, vista: &Vista) -> bool {
    let Some((old, since)) = earlier else {
        return false;
    };
    let left = 1.0 - (vista.slow_seconds - since) / FADE_SECONDS;
    if !(0.0..=1.0).contains(&left) {
        return false;
    }
    canvas.overlay(old, |_| left);
    true
}

fn mood(bundle: &ForecastBundle, vista: &Vista) -> Mood {
    let is_day = bundle.current.is_day;
    match weather_code_to_category(bundle.current.weather_code) {
        WeatherCategory::Rain if is_day => Mood::RainyDay,
        WeatherCategory::Rain => Mood::RainyNight,
        WeatherCategory::Snow if is_day => Mood::SnowyDay,
        WeatherCategory::Snow => Mood::SnowyNight,
        WeatherCategory::Fog => Mood::Fog,
        WeatherCategory::Thunder => Mood::Thunder,
        sky => dry_mood(bundle, sky == WeatherCategory::Clear, vista),
    }
}

fn dry_mood(bundle: &ForecastBundle, is_clear: bool, vista: &Vista) -> Mood {
    let is_open = bundle.current.weather_code <= 2;
    if is_open && LOW_SUN.contains(&vista.sun.hours_up) {
        return Mood::LowSun;
    }
    match (bundle.current.is_day, is_clear) {
        (true, true) => Mood::ClearDay,
        (false, true) => Mood::ClearNight,
        (false, false) => Mood::CloudyNight,
        (true, false) if is_open => Mood::BrokenClouds,
        (true, false) => Mood::Overcast,
    }
}

/// Another painting every day, and not the same one everywhere.
fn turn(bundle: &ForecastBundle, vista: &Vista) -> u32 {
    let day = bundle.local_now().map_or(0, |now| now.ordinal());
    day.wrapping_add(vista.seed % 7)
}

/// A painting at the size of a stage.
#[derive(Debug)]
struct Hung {
    painting: &'static Painting,
    /// Pixels in a row.
    width: usize,
    colors: Vec<Rgb>,
    /// How far each pixel moves with the clouds, from 0 to 1.
    drift: Vec<f32>,
    /// How far each row moves with the water, from 0 to 1.
    waves: Vec<f32>,
}

impl Hung {
    fn new(painting: &'static Painting, stage: Stage) -> Option<Self> {
        let picture = painting.open()?;
        let (width, height) = (usize::from(stage.columns) * 2, usize::from(stage.rows) * 2);
        let part = visible_part(&picture, stage);
        // Shares of the whole painting at the middle of a pixel.
        let across = |x: usize| part.left + (x as f32 + 0.5) / width as f32 * part.width;
        let down = |y: usize| part.top + (y as f32 + 0.5) / height as f32 * part.height;
        let drift = (0..width * height)
            .map(|index| drift_at(painting, across(index % width), down(index / width)))
            .collect();
        Some(Self {
            painting,
            width,
            colors: scale(&picture, part, (width, height)),
            drift,
            waves: (0..height).map(|y| wave_at(painting, down(y))).collect(),
        })
    }

    fn paint(&self, vista: &Vista, stage: Stage) -> PixelCanvas {
        let mut canvas = PixelCanvas::on_stage(stage);
        let light = Light::new(vista);
        let night = (1.0 - light.daylight) * (1.0 - self.painting.darkness);
        let flash = vista.strike.map_or(0.0, Strike::brightness);
        let ambient = Rgb::WHITE.mix(NIGHT, night);
        let clouds = Clouds::new(vista, self.width);
        canvas.shade(|at, _| {
            let color = self.color(at.x * 2.0 - 0.5, at.y as usize, &clouds);
            color.lit_by(ambient).screen(FLASH, flash * 0.4)
        });
        if vista.fog > 0.05 {
            let ground = Ground::new(vista, &canvas);
            // Real fog would hide the painting.
            let thin = Vista {
                fog: vista.fog * 0.45,
                ..*vista
            };
            weather::paint_mist(&mut canvas, &thin, &light, &ground);
        }
        if vista.strike.is_some() {
            let ground = Ground::new(vista, &canvas);
            weather::paint_lightning(&mut canvas, vista, &ground);
        }
        canvas
    }

    /// The colour in a row at `x`, with everything that moves in its place.
    fn color(&self, x: f32, row: usize, clouds: &Clouds) -> Rgb {
        let row = row.min(self.waves.len() - 1);
        let nearest = (self.mirrored(x).round() as usize).min(self.width - 1);
        let drift = self.drift[row * self.width + nearest];
        if drift > 0.0 {
            let [here, ahead] = clouds
                .shifts
                .map(|shift| self.sample(x - shift * drift, row));
            return here.mix(ahead, clouds.ahead);
        }
        let waves = self.waves[row];
        if waves > 0.0 {
            return self.sample(x + clouds.wave(row) * waves, row);
        }
        self.sample(x, row)
    }

    fn sample(&self, x: f32, row: usize) -> Rgb {
        let x = self.mirrored(x);
        let left = x as usize;
        let right = (left + 1).min(self.width - 1);
        let start = row * self.width;
        self.colors[start + left].mix(self.colors[start + right], x.fract())
    }

    /// Past its edges a painting goes on as its own mirror image, so that the
    /// text next to it has a background too.
    fn mirrored(&self, x: f32) -> f32 {
        let last = (self.width - 1) as f32;
        let there = x.rem_euclid(last * 2.0);
        if there > last {
            last * 2.0 - there
        } else {
            there
        }
    }
}

/// Where the clouds and the waves are, in pixels.
struct Clouds {
    shifts: [f32; 2],
    /// How much shows of the second copy of the clouds.
    ahead: f32,
    seconds: f32,
    width: f32,
}

impl Clouds {
    fn new(vista: &Vista, width: usize) -> Self {
        let width = width as f32;
        // Half way there is only the first copy, in its own place.
        let way = if vista.animate {
            (vista.slow_seconds / DRIFT_SECONDS + 0.5).fract()
        } else {
            0.5
        };
        let reach = width * (0.06 + vista.wind.abs() * 0.12) * vista.wind.signum();
        Self {
            shifts: [way - 0.5, (way + 0.5).fract() - 0.5].map(|share| share * reach),
            ahead: (way * 2.0 - 1.0).abs(),
            seconds: vista.slow_seconds,
            width,
        }
    }

    fn wave(&self, row: usize) -> f32 {
        let row = row as f32;
        let long = (row * 0.31 - self.seconds * 0.17).fract() * TAU;
        let short = (row * 0.83 + self.seconds * 0.26).fract() * TAU;
        (long.sin() * 0.004 + short.sin() * 0.005) * self.width
    }
}

/// Clouds are quick high in the sky and stand still at the skyline.
fn drift_at(painting: &Painting, x: f32, y: f32) -> f32 {
    const REACH: f32 = 0.07;
    let lowest = [x - REACH, x, x + REACH]
        .into_iter()
        .filter_map(|x| painting.sky_ends(x.clamp(0.0, 1.0)))
        .fold(f32::INFINITY, f32::min);
    if lowest.is_finite() {
        smoothstep(0.0, 0.16, lowest - y)
    } else {
        0.0
    }
}

fn wave_at(painting: &Painting, y: f32) -> f32 {
    painting.water.map_or(0.0, |(top, bottom)| {
        smoothstep(top, top + 0.08, y) * smoothstep(bottom + 0.02, bottom - 0.02, y)
    })
}

/// A part of a painting, in shares of its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

/// The largest part from the middle that has the proportions of the stage.
fn visible_part(picture: &Picture, stage: Stage) -> Part {
    let stage = f32::from(stage.columns) / (f32::from(stage.rows) * 2.0);
    let own = picture.width as f32 / picture.height as f32;
    let (width, height) = ((stage / own).min(1.0), (own / stage).min(1.0));
    Part {
        left: (1.0 - width) / 2.0,
        top: (1.0 - height) / 2.0,
        width,
        height,
    }
}

/// Every new pixel is the mean of those that it covers.
fn scale(picture: &Picture, part: Part, (width, height): (usize, usize)) -> Vec<Rgb> {
    let spans = |from: f32, share: f32, count: usize, size: usize| -> Vec<(usize, usize)> {
        let step = share * size as f32 / count as f32;
        let first = from * size as f32;
        (0..count)
            .map(|index| {
                let start = ((first + index as f32 * step).round() as usize).min(size - 1);
                let end = ((first + (index + 1) as f32 * step).round() as usize).min(size);
                (start, end.max(start + 1))
            })
            .collect()
    };
    let columns = spans(part.left, part.width, width, picture.width);
    let rows = spans(part.top, part.height, height, picture.height);
    let mut colors = Vec::with_capacity(width * height);
    for (top, bottom) in rows {
        for (left, right) in &columns {
            let mut sum = Rgb::default();
            for y in top..bottom {
                for color in &picture.colors[y * picture.width + left..y * picture.width + right] {
                    sum.r += color.r;
                    sum.g += color.g;
                    sum.b += color.b;
                }
            }
            let share = 1.0 / ((bottom - top) * (right - left)) as f32;
            colors.push(Rgb {
                r: sum.r * share,
                g: sum.g * share,
                b: sum.b * share,
            });
        }
    }
    colors
}

#[cfg(test)]
mod tests;
