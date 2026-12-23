use super::*;
use crate::test_support::sample_bundle;

const STAGE: Stage = Stage {
    margin: 10,
    columns: 96,
    rows: 16,
};

/// Stockholm on a summer day, at an hour of the day.
fn dome(hour: u32) -> Dome {
    let mut bundle = sample_bundle();
    let date = NaiveDate::from_ymd_opt(2026, 6, 21).expect("valid date");
    bundle.hourly[0].time = date.and_hms_opt(hour, 0, 0).expect("valid hour");
    let day = &mut bundle.daily[0];
    day.date = date;
    day.sunrise = date.and_hms_opt(3, 31, 0);
    day.sunset = date.and_hms_opt(22, 8, 0);
    Dome::new(&bundle, 0.0).expect("has hours")
}

fn sample(canvas: &PixelCanvas, hour: f32, y: f32) -> Rgb {
    canvas.sample(Point {
        x: hour / 24.0 * canvas.width(),
        y,
    })
}

#[test]
fn sky_is_bright_by_day_and_dark_by_night() {
    let canvas = dome(12).paint(STAGE);
    let luma = |hour| sample(&canvas, hour, 1.0).luma();
    assert!(luma(9.0) > luma(0.5) * 3.0);
    // The margin on the left belongs to the night before.
    let margin = canvas.sample(Point { x: -6.0, y: 1.0 });
    assert!(margin.luma() < 40.0);
}

#[test]
fn labels_use_the_times_of_the_forecast() {
    let dome = dome(12);
    let [rise, set] = dome.crossings(STAGE).map(|mark| mark.expect("crosses"));
    assert!((rise.hour - 3.517).abs() < 0.01 && (set.hour - 22.133).abs() < 0.01);
    assert!((rise.at.x / 96.0 * 24.0 - rise.hour).abs() < 0.4);
    let (noon, height) = dome.noon(STAGE);
    assert!(noon.at.x > rise.at.x && noon.at.x < set.at.x);
    assert!((height - 54.0).abs() < 1.0);
    assert!(noon.at.y > 0.0 && noon.at.y < rise.at.y);
}

#[test]
fn polar_day_has_no_sunrise() {
    let mut bundle = sample_bundle();
    bundle.location.latitude = 78.2;
    let date = NaiveDate::from_ymd_opt(2026, 6, 21).expect("valid date");
    bundle.hourly[0].time = date.and_hms_opt(1, 0, 0).expect("valid hour");
    bundle.daily.clear();
    let dome = Dome::new(&bundle, 0.0).expect("has hours");
    assert_eq!(dome.crossings(STAGE), [None, None]);
    assert!(sample(&dome.paint(STAGE), 1.0, 1.0).luma() > 40.0);
}

#[test]
fn the_sun_moves_with_the_clock() {
    let light = |now: u32, hour: f32| {
        let dome = dome(now);
        let y = dome.view(STAGE).mark(hour, dome.orbits.sun(hour)).at.y;
        sample(&dome.paint(STAGE), hour, y + 2.5).luma()
    };
    assert!(light(9, 9.0) > light(15, 9.0));
    assert!(light(15, 15.0) > light(9, 15.0));
    assert!(!dome(9).is_late() && dome(15).is_late());
}

#[test]
fn the_picture_is_kept_until_something_changes() {
    let cache = DomeCache::default();
    let kept = |cache: &DomeCache| cache.0.borrow().as_ref().map(|(dome, _)| *dome);
    let _ = cache.paint(&dome(9), STAGE);
    assert_eq!(kept(&cache), Some(dome(9)));
    let later = cache.paint(&dome(15), STAGE);
    assert_eq!(kept(&cache), Some(dome(15)));
    let small = Stage { rows: 8, ..STAGE };
    assert_eq!(cache.paint(&dome(15), small).stage(), small);
    assert_eq!(later.stage(), STAGE);
}
