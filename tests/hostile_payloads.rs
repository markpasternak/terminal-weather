//! A compromised or broken endpoint controls every number the UI draws. These
//! tests feed extreme values through every renderer and require that nothing
//! panics, which would take the terminal down with it.

mod common;

use common::{FixtureProfile, fixture_bundle, ready_state_with_weather, stockholm_cli};
use proptest::prelude::*;
use ratatui::{Terminal, backend::TestBackend};
use terminal_weather::{
    cli::HeroVisualArg,
    domain::weather::{ForecastBundle, HourlyViewMode, Units},
    ui,
};

const HERO_VISUALS: [HeroVisualArg; 4] = [
    HeroVisualArg::AtmosCanvas,
    HeroVisualArg::Gallery,
    HeroVisualArg::GaugeCluster,
    HeroVisualArg::SkyObservatory,
];
const HOURLY_VIEWS: [HourlyViewMode; 3] = [
    HourlyViewMode::Table,
    HourlyViewMode::Hybrid,
    HourlyViewMode::Chart,
];

fn hostile_value() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::MAX),
        Just(f32::MIN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(f32::NAN),
        Just(0.0),
        Just(-1.0),
        -1.0e6_f32..1.0e6_f32,
    ]
}

/// Cycles through `values` so every field sees every extreme across cases.
fn hostile_bundle(code: u8, hours: usize, days: usize, values: &[f32]) -> ForecastBundle {
    let mut source = values.iter().copied().cycle();
    let mut next = move || source.next().unwrap_or(f32::NAN);
    let mut bundle = fixture_bundle(FixtureProfile::Flow, code);

    let current = &mut bundle.current;
    for field in [
        &mut current.temperature_2m_c,
        &mut current.relative_humidity_2m,
        &mut current.apparent_temperature_c,
        &mut current.dew_point_2m_c,
        &mut current.precipitation_mm,
        &mut current.cloud_cover,
        &mut current.pressure_msl_hpa,
        &mut current.visibility_m,
        &mut current.wind_speed_10m,
        &mut current.wind_gusts_10m,
        &mut current.wind_direction_10m,
    ] {
        *field = next();
    }
    current.high_today_c = Some(next());
    current.low_today_c = Some(next());

    bundle.hourly.truncate(hours);
    for hour in &mut bundle.hourly {
        for field in [
            &mut hour.temperature_2m_c,
            &mut hour.relative_humidity_2m,
            &mut hour.precipitation_probability,
            &mut hour.precipitation_mm,
            &mut hour.rain_mm,
            &mut hour.snowfall_cm,
            &mut hour.wind_speed_10m,
            &mut hour.wind_gusts_10m,
            &mut hour.pressure_msl_hpa,
            &mut hour.visibility_m,
            &mut hour.cloud_cover,
            &mut hour.cloud_cover_low,
            &mut hour.cloud_cover_mid,
            &mut hour.cloud_cover_high,
        ] {
            *field = Some(next());
        }
    }

    bundle.daily.truncate(days);
    for day in &mut bundle.daily {
        for field in [
            &mut day.temperature_max_c,
            &mut day.temperature_min_c,
            &mut day.uv_index_max,
            &mut day.precipitation_probability_max,
            &mut day.precipitation_sum_mm,
            &mut day.rain_sum_mm,
            &mut day.snowfall_sum_cm,
            &mut day.precipitation_hours,
            &mut day.wind_gusts_10m_max,
            &mut day.daylight_duration_s,
            &mut day.sunshine_duration_s,
        ] {
            *field = Some(next());
        }
    }
    bundle
}

fn render_every_view(bundle: &ForecastBundle, width: u16, height: u16, units: Units) {
    let cli = stockholm_cli();
    for hero_visual in HERO_VISUALS {
        for hourly_view in HOURLY_VIEWS {
            let mut state = ready_state_with_weather(&cli, bundle.clone());
            state.units = units;
            state.settings.hero_visual = hero_visual;
            state.hourly_view_mode = hourly_view;
            let mut terminal =
                Terminal::new(TestBackend::new(width, height)).expect("test terminal");
            terminal
                .draw(|frame| ui::render(frame, &state, &cli))
                .expect("draw");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn rendering_never_panics_on_hostile_values(
        code in any::<u8>(),
        hours in 0_usize..=24,
        days in 0_usize..=7,
        values in prop::collection::vec(hostile_value(), 1..40),
        width in 1_u16..200,
        height in 1_u16..70,
        fahrenheit in any::<bool>(),
    ) {
        let units = if fahrenheit { Units::Fahrenheit } else { Units::Celsius };
        render_every_view(&hostile_bundle(code, hours, days, &values), width, height, units);
    }
}
