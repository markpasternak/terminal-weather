use super::*;
use crate::test_support::sample_bundle;
use crate::ui::widgets::landmark::vista::model::CloudCover;

const STAGE: Stage = Stage {
    margin: 12,
    columns: 60,
    rows: 16,
};

/// The scene of the sample at a time of day, in hours that the sun is up.
fn vista(hours_up: f32, seconds: f32) -> Vista {
    let motion = crate::test_support::test_motion_context();
    let mut vista = Vista::daybreak(motion, 1.0);
    vista.sun.hours_up = hours_up;
    vista.slow_seconds = seconds;
    vista.seconds = seconds;
    vista.wind = 0.6;
    vista.clouds = CloudCover {
        total: 0.2,
        low: 0.1,
        mid: 0.1,
        high: 0.1,
    };
    vista
}

fn bundle(code: u8, is_day: bool) -> ForecastBundle {
    let mut bundle = sample_bundle();
    bundle.current.weather_code = code;
    bundle.current.is_day = is_day;
    bundle
}

fn hang(mood: Mood) -> Hung {
    Hung::new(choose(mood, 0).expect("a painting"), STAGE).expect("a file")
}

/// Mean brightness of some rows.
fn luma(canvas: &PixelCanvas, rows: std::ops::Range<u16>) -> f32 {
    use crate::ui::pixel::canvas::Point;
    let count = f32::from(STAGE.columns) * rows.len() as f32;
    let points = rows.flat_map(|y| (0..STAGE.columns).map(move |x| (f32::from(x), f32::from(y))));
    let sum: f32 = points
        .map(|(x, y)| canvas.sample(Point { x, y }).luma())
        .sum();
    sum / count
}

/// Share of the pixels of some rows that differ between two pictures.
fn changed(a: &PixelCanvas, b: &PixelCanvas, rows: std::ops::Range<u16>) -> f32 {
    use crate::ui::pixel::canvas::Point;
    let count = f32::from(STAGE.columns) * rows.len() as f32;
    let points = rows.flat_map(|y| (0..STAGE.columns).map(move |x| (f32::from(x), f32::from(y))));
    let differ = points.filter(|(x, y)| {
        let at = Point { x: *x, y: *y };
        (a.sample(at).luma() - b.sample(at).luma()).abs() > 1.0
    });
    differ.count() as f32 / count
}

#[test]
fn the_weather_chooses_the_painting() {
    let noon = vista(5.0, 0.0);
    let night = vista(-5.0, 0.0);
    for (code, is_day, scene, expected) in [
        (0, true, &noon, Mood::ClearDay),
        (0, false, &night, Mood::ClearNight),
        (1, true, &vista(0.4, 0.0), Mood::LowSun),
        (3, true, &vista(0.4, 0.0), Mood::Overcast),
        (2, true, &noon, Mood::BrokenClouds),
        (3, true, &noon, Mood::Overcast),
        (3, false, &night, Mood::CloudyNight),
        (61, true, &noon, Mood::RainyDay),
        (53, false, &night, Mood::RainyNight),
        (73, true, &noon, Mood::SnowyDay),
        (73, false, &night, Mood::SnowyNight),
        (45, true, &noon, Mood::Fog),
        (95, true, &noon, Mood::Thunder),
    ] {
        assert_eq!(mood(&bundle(code, is_day), scene), expected, "{code}");
    }
}

#[test]
fn clouds_drift_and_the_land_stands_still() {
    let hung = hang(Mood::ClearDay);
    let first = hung.paint(&vista(5.0, 0.0), STAGE);
    let later = hung.paint(&vista(5.0, 5.0), STAGE);
    assert!(changed(&first, &later, 0..6) > 0.2);
    assert!(changed(&first, &later, 31..32) < 0.05);
}

#[test]
fn drifting_clouds_never_jump() {
    let hung = hang(Mood::BrokenClouds);
    let mut before = hung.paint(&vista(5.0, 0.0), STAGE);
    for step in 1..=120_u8 {
        let now = hung.paint(&vista(5.0, f32::from(step) / 6.0), STAGE);
        let differ = (luma(&now, 0..32) - luma(&before, 0..32)).abs();
        assert!(differ < 2.0, "{differ} at step {step}");
        before = now;
    }
}

#[test]
fn water_moves_below_a_sky_that_does_not() {
    let hung = hang(Mood::ClearNight);
    let first = hung.paint(&vista(-5.0, 0.0), STAGE);
    let later = hung.paint(&vista(-5.0, 1.0), STAGE);
    assert!(changed(&first, &later, 0..20) < 0.001);
    assert!(changed(&first, &later, 29..32) > 0.1);
}

#[test]
fn nothing_moves_without_motion() {
    let hung = hang(Mood::BrokenClouds);
    let still = |seconds| Vista {
        animate: false,
        slow_seconds: seconds,
        ..vista(5.0, 0.0)
    };
    let first = hung.paint(&still(0.0), STAGE);
    assert!(changed(&first, &hung.paint(&still(4.0), STAGE), 0..32) < 0.001);
}

#[test]
fn paintings_get_dark_at_night_unless_they_are() {
    let ratio = |mood| {
        let hung = hang(mood);
        let night = luma(&hung.paint(&vista(-6.0, 0.0), STAGE), 0..32);
        night / luma(&hung.paint(&vista(6.0, 0.0), STAGE), 0..32)
    };
    assert!(ratio(Mood::Overcast) < 0.5);
    assert!(ratio(Mood::ClearNight) > 0.5);
}

#[test]
fn the_text_stands_on_a_mirror_image() {
    use crate::ui::pixel::canvas::Point;
    let canvas = hang(Mood::SnowyDay).paint(&vista(5.0, 0.0), STAGE);
    let column = |x: f32| (0..32_u8).map(move |y| (x, f32::from(y)));
    let luma = |(x, y)| canvas.sample(Point { x, y }).luma();
    let differ = |a, b| {
        let pairs = column(a).zip(column(b));
        pairs.map(|(a, b)| (luma(a) - luma(b)).abs()).sum::<f32>() / 32.0
    };
    // The pixel at the edge is not repeated, so its neighbours match.
    assert!(differ(-10.0, 9.5) < differ(-10.0, 20.0) * 0.5);
}

#[test]
fn one_painting_fades_into_the_next() {
    let cache = GalleryCache::default();
    let paint = |code, seconds| {
        cache
            .paint(&bundle(code, true), &vista(5.0, seconds), STAGE)
            .expect("a painting")
    };
    let (snow, snow_credit) = paint(75, 1.0);
    let (fading, fog_credit) = paint(45, 2.0);
    assert_ne!(snow_credit, fog_credit);
    assert!(changed(&snow, &fading, 0..32) < 0.05);
    let _ = paint(45, 2.8);
    let (fog, _) = paint(45, 9.0);
    assert!(changed(&snow, &fog, 0..32) > 0.5);
    assert!(
        cache
            .0
            .borrow()
            .as_ref()
            .is_some_and(|it| it.earlier.is_none())
    );
}

#[test]
fn a_part_keeps_the_proportions() {
    let picture = Picture {
        width: 200,
        height: 100,
        colors: vec![Rgb::WHITE; 20_000],
    };
    let stage = |columns, rows| Stage {
        margin: 0,
        columns,
        rows,
    };
    let wide = visible_part(&picture, stage(80, 10));
    assert_eq!((wide.width, wide.height, wide.top), (1.0, 0.5, 0.25));
    let tall = visible_part(&picture, stage(20, 20));
    assert_eq!((tall.width, tall.height, tall.left), (0.25, 1.0, 0.375));
    let scaled = scale(&picture, tall, (40, 40));
    assert_eq!(scaled.len(), 1600);
    assert!(scaled.iter().all(|color| (color.r - 255.0).abs() < 0.01));
}

#[test]
fn small_stages_have_no_painting() {
    assert!(fits(STAGE));
    assert!(!fits(Stage { rows: 7, ..STAGE }));
    assert!(!fits(Stage {
        columns: 30,
        ..STAGE
    }));
}
