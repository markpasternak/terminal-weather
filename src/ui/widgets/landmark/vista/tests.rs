use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use ratatui::{buffer::Buffer, layout::Rect};

use super::{Vista, VistaCache, fits, model::Moon};
use crate::domain::weather::ForecastBundle;
use crate::test_support::sample_bundle;
use crate::ui::animation::{MotionMode, SeededMotion, UiMotionContext};
use crate::ui::particles::Strike;
use crate::ui::pixel::{PixelCanvas, Rgb, Stage};
use crate::ui::theme::ColorCapability;

const SUNRISE: u32 = 6;
const SUNSET: u32 = 18;
const SIZE: Stage = stage(60, 14);

const fn stage(columns: u16, rows: u16) -> Stage {
    Stage {
        margin: 0,
        columns,
        rows,
    }
}

pub(super) fn motion(seconds: f32) -> UiMotionContext {
    UiMotionContext {
        elapsed_seconds: seconds,
        dt_seconds: 0.05,
        frame_index: 1,
        motion_mode: MotionMode::Cinematic,
        seed: SeededMotion::new(7),
        weather_profile: None,
        transition_progress: None,
        animate: true,
    }
}

/// A forecast for `code` at a full hour on 14 March 2025, a night with a full
/// moon.
fn bundle(code: u8, hour: u32) -> ForecastBundle {
    let date = NaiveDate::from_ymd_opt(2025, 3, 14).expect("valid date");
    let at = |hour| date.and_time(NaiveTime::from_hms_opt(hour, 0, 0).expect("valid time"));
    let mut bundle = sample_bundle();
    bundle.fetched_at = Utc
        .with_ymd_and_hms(2025, 3, 14, 12, 0, 0)
        .single()
        .expect("valid time");
    bundle.current.weather_code = code;
    bundle.current.is_day = (SUNRISE..SUNSET).contains(&hour);
    bundle.current.cloud_cover = if code > 2 { 95.0 } else { 5.0 };
    bundle.current.visibility_m = 20_000.0;
    bundle.current.temperature_2m_c = 12.0;
    bundle.current.wind_speed_10m = 20.0;
    bundle.current.wind_direction_10m = 270.0;
    bundle.hourly.truncate(1);
    bundle.hourly[0].time = at(hour);
    bundle.hourly[0].cloud_cover_low = None;
    bundle.hourly[0].cloud_cover_mid = None;
    bundle.hourly[0].cloud_cover_high = None;
    bundle.daily[0].date = date;
    bundle.daily[0].sunrise = Some(at(SUNRISE));
    bundle.daily[0].sunset = Some(at(SUNSET));
    bundle
}

fn scene(bundle: &ForecastBundle, seconds: f32) -> PixelCanvas {
    let vista = Vista::from_bundle(bundle, motion(seconds), None);
    VistaCache::default().paint(&vista, SIZE)
}

fn cells(canvas: &PixelCanvas) -> Buffer {
    let Stage {
        margin,
        columns,
        rows,
    } = canvas.stage();
    let area = Rect::new(0, 0, margin + columns, rows);
    let mut buf = Buffer::empty(area);
    canvas.render(area, &mut buf, ColorCapability::TrueColor, |_, _| 1.0);
    buf
}

fn brightness(buf: &Buffer) -> f32 {
    let lumas = buf
        .content
        .iter()
        .filter_map(|cell| Rgb::from_color(cell.bg))
        .map(Rgb::luma);
    let count = f32::from(SIZE.columns) * f32::from(SIZE.rows);
    lumas.sum::<f32>() / count
}

fn count_symbols(buf: &Buffer, symbols: &[&str]) -> usize {
    buf.content
        .iter()
        .filter(|cell| symbols.contains(&cell.symbol()))
        .count()
}

#[test]
fn every_condition_paints_at_every_hour_and_size() {
    for code in [0, 2, 3, 45, 56, 61, 65, 71, 75, 77, 95, 99, 200] {
        for hour in [0, 5, 6, 12, 17, 18, 23] {
            for size in [stage(22, 6), SIZE, Stage { margin: 50, ..SIZE }] {
                let bundle = bundle(code, hour);
                let strike = Some(Strike { age: 0.0, id: 3 });
                let vista = Vista::from_bundle(&bundle, motion(40.0), strike);
                let canvas = VistaCache::default().paint(&vista, size);
                assert_eq!(canvas.stage(), size);
            }
        }
    }
}

#[test]
fn missing_data_still_gives_a_scene() {
    let mut bundle = bundle(3, 12);
    bundle.hourly.clear();
    bundle.daily.clear();
    assert!(brightness(&cells(&scene(&bundle, 0.0))) > 60.0);
}

#[test]
fn small_panels_are_refused() {
    assert!(fits(Rect::new(0, 0, 22, 6)));
    assert!(!fits(Rect::new(0, 0, 21, 6)));
    assert!(!fits(Rect::new(0, 0, 22, 5)));
}

#[test]
fn light_follows_the_sun() {
    let at = |hour| brightness(&cells(&scene(&bundle(0, hour), 0.0)));
    let (noon, dusk, night) = (at(12), at(18), at(23));
    assert!(noon > dusk && dusk > night, "{noon} {dusk} {night}");
}

#[test]
fn sunset_turns_the_horizon_warm() {
    let warmth = |hour| {
        let sky = scene(&bundle(0, hour), 0.0)
            .sample(crate::ui::pixel::canvas::Point { x: 50.0, y: 9.0 });
        sky.r - sky.b
    };
    assert!(warmth(17) > 20.0, "{}", warmth(17));
    assert!(warmth(12) < 0.0, "{}", warmth(12));
}

#[test]
fn the_forecast_decides_between_day_and_night() {
    // The clock says evening, but the forecast says that it is still light.
    let mut late = bundle(0, 20);
    late.current.is_day = true;
    let vista = Vista::from_bundle(&late, motion(0.0), None);
    assert!(vista.sun.hours_up > 0.0);
    assert_eq!(vista.moon, None);
}

#[test]
fn full_moon_is_high_at_midnight_and_new_moon_is_hidden() {
    let full = Vista::from_bundle(&bundle(0, 0), motion(0.0), None);
    let Some(Moon { progress, phase }) = full.moon else {
        panic!("a full moon is up at midnight");
    };
    assert!((progress - 0.5).abs() < 0.1, "{progress}");
    assert!((phase - 0.5).abs() < 0.05, "{phase}");

    let mut dark = bundle(0, 0);
    let new_moon = NaiveDate::from_ymd_opt(2024, 4, 8).expect("valid date");
    dark.hourly[0].time = new_moon.and_time(NaiveTime::MIN);
    assert_eq!(Vista::from_bundle(&dark, motion(0.0), None).moon, None);
}

#[test]
fn stars_need_a_clear_night() {
    const STARS: [&str; 4] = ["·", "•", "✦", "✧"];
    let stars = |code, hour| count_symbols(&cells(&scene(&bundle(code, hour), 0.0)), &STARS);
    assert!(stars(0, 23) > 15, "{}", stars(0, 23));
    assert_eq!(stars(0, 12), 0);
    assert_eq!(stars(3, 23), 0);
}

#[test]
fn rain_leans_with_the_wind() {
    let mut westerly = bundle(63, 12);
    westerly.current.wind_speed_10m = 40.0;
    let mut easterly = westerly.clone();
    easterly.current.wind_direction_10m = 90.0;
    let (west, east) = (cells(&scene(&westerly, 3.0)), cells(&scene(&easterly, 3.0)));
    assert!(count_symbols(&west, &["╲"]) > 10);
    assert!(count_symbols(&east, &["╱"]) > 10);
    assert_eq!(count_symbols(&west, &["╱"]), 0);
}

#[test]
fn heavier_rain_draws_more_drops() {
    let drops = |precipitation: f32| {
        let mut wet = bundle(63, 12);
        wet.current.precipitation_mm = precipitation;
        count_symbols(&cells(&scene(&wet, 3.0)), &["╲", "╱", "│"])
    };
    assert!(drops(5.0) > drops(0.1));
}

#[test]
fn snow_falls_and_covers_the_ground() {
    let mut cold = bundle(73, 12);
    cold.current.temperature_2m_c = -4.0;
    let buf = cells(&scene(&cold, 3.0));
    assert!(count_symbols(&buf, &["·", "•", "*", "❅"]) > 20);
    let ground = Rgb::from_color(buf[(59, 13)].bg).expect("a color");
    assert!(ground.luma() > 130.0, "{ground:?}");
}

#[test]
fn lightning_lights_up_storms_only() {
    let strike = Some(Strike { age: 0.02, id: 4 });
    let shown = |code, strike| {
        let vista = Vista::from_bundle(&bundle(code, 23), motion(1.0), strike);
        brightness(&cells(&VistaCache::default().paint(&vista, SIZE)))
    };
    assert!(shown(95, strike) > shown(95, None) + 15.0);
    assert!((shown(0, strike) - shown(0, None)).abs() < f32::EPSILON);
}

#[test]
fn every_place_has_its_own_skyline() {
    let here = bundle(0, 12);
    let mut there = here.clone();
    there.location.latitude += 5.0;
    let (first, again) = (scene(&here, 0.0), scene(&here, 0.0));
    assert_eq!(cells(&first), cells(&again));
    assert_ne!(cells(&first), cells(&scene(&there, 0.0)));
}

#[test]
fn cached_backdrop_matches_a_fresh_scene() {
    let cache = VistaCache::default();
    let wet = bundle(63, 12);
    // Two frames within one step of the slow clock are exactly the same.
    for seconds in [5.01, 5.04] {
        let vista = Vista::from_bundle(&wet, motion(seconds), None);
        let cached = cells(&cache.paint(&vista, SIZE));
        assert_eq!(cached, cells(&scene(&wet, seconds)), "at {seconds}");
    }
    // Later steps may keep old pixels, but never ones that look different.
    for step in 1..40u8 {
        let seconds = 5.04 + f32::from(step) * 0.2;
        let vista = Vista::from_bundle(&wet, motion(seconds), None);
        let (cached, fresh) = (cache.paint(&vista, SIZE), scene(&wet, seconds));
        for index in 0..u16::from(u8::MAX) {
            let at = crate::ui::pixel::canvas::Point {
                x: f32::from(index * 7 % SIZE.columns) + 0.5,
                y: f32::from(index / 9 % (SIZE.rows * 2)) + 0.5,
            };
            let gap = cached.sample(at).differs_by(fresh.sample(at));
            assert!(gap < 4.5, "{gap} at {seconds}");
        }
    }
    let resized = Vista::from_bundle(&wet, motion(5.21), None);
    assert_eq!(cache.paint(&resized, stage(30, 8)).stage(), stage(30, 8));
}

#[test]
fn scenery_runs_on_through_the_margin() {
    let bundle = bundle(0, 12);
    let wide = Stage { margin: 40, ..SIZE };
    let vista = Vista::from_bundle(&bundle, motion(0.0), None);
    let canvas = VistaCache::default().paint(&vista, wide);
    let plain = scene(&bundle, 0.0);
    let point = |x: f32| crate::ui::pixel::canvas::Point { x, y: 25.0 };
    // The stage itself does not change, and the lake continues to its left.
    assert_eq!(canvas.sample(point(20.0)), plain.sample(point(20.0)));
    assert!(canvas.sample(point(-30.0)).luma() > 10.0);
}
