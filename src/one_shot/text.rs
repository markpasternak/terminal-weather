//! Styled text rendering for `--one-shot` (the default `--format text`).

use std::fmt::Write as _;

use super::{
    HOURLY_STRIP_HOURS, MAX_ALERT_LINES, PRECIP_COLOR, Paint, RAIN_CHANCE_VISIBLE_THRESHOLD,
    RenderOptions, compass_label, severity_color, temp_color_c,
};
use crate::cli::IconMode;
use crate::domain::alerts::{WeatherAlert, scan_alerts};
use crate::domain::weather::{
    ForecastBundle, NowcastInsight, RefreshMetadata, Units, convert_temp, derive_nowcast_insight,
    round_temp, round_wind_speed, weather_icon, weather_label,
};
use crate::resilience::freshness::FreshnessState;
use crate::ui::blocks::{BLOCK_RAMP, DOTTED_BLOCK_RAMP, normalized, ramp_char, value_bounds};

pub(crate) fn render_text(bundle: &ForecastBundle, options: &RenderOptions) -> String {
    let mut out = String::new();
    render_current(&mut out, bundle, options);
    render_advisories(&mut out, bundle, options);
    render_hourly_strip(&mut out, bundle, options);
    render_daily(&mut out, bundle, options);
    let paint = options.paint;
    let _ = writeln!(out, "  {}", paint.dim(&format!("data: {}", options.source)));
    out
}

fn render_current(out: &mut String, bundle: &ForecastBundle, options: &RenderOptions) {
    let paint = options.paint;
    let units = options.units;
    let current = &bundle.current;

    let temp = round_temp(convert_temp(current.temperature_2m_c, units));
    let feels = round_temp(convert_temp(current.apparent_temperature_c, units));
    let symbol = units.symbol();
    let icon = weather_icon(current.weather_code, options.icon_mode, current.is_day);
    let condition = weather_label(current.weather_code);
    let temp_color = temp_color_c(current.temperature_2m_c);

    let _ = writeln!(out, "  {}", paint.bold(&bundle.location.display_name()));
    let _ = writeln!(
        out,
        "  {icon}  {}  {condition} · feels {}",
        paint.bold_fg(temp_color, &format!("{temp}°{symbol}")),
        paint.fg(
            temp_color_c(current.apparent_temperature_c),
            &format!("{feels}°")
        ),
    );

    let wind = round_wind_speed(current.wind_speed_10m);
    let gusts = round_wind_speed(current.wind_gusts_10m);
    let direction = compass_label(current.wind_direction_10m);
    let _ = writeln!(
        out,
        "     {} {:.0}% · {} {wind}-{gusts} m/s {direction} · {} {:.0} hPa",
        paint.dim("Humidity"),
        current.relative_humidity_2m,
        paint.dim("Wind"),
        paint.dim("Pressure"),
        current.pressure_msl_hpa,
    );

    let _ = writeln!(out, "{}", daylight_line(bundle, paint));
    render_air_quality(out, bundle, paint);
    out.push('\n');
}

/// Visibility plus sunrise/sunset/UV from today's daily entry, when present.
fn daylight_line(bundle: &ForecastBundle, paint: Paint) -> String {
    let mut line = format!(
        "     {} {:.0} km",
        paint.dim("Visibility"),
        bundle.current.visibility_m / 1000.0
    );
    let Some(today) = bundle.daily.first() else {
        return line;
    };
    if let Some(sunrise) = today.sunrise {
        let _ = write!(
            line,
            " · {} {}",
            paint.dim("Sunrise"),
            sunrise.format("%H:%M")
        );
    }
    if let Some(sunset) = today.sunset {
        let _ = write!(
            line,
            " · {} {}",
            paint.dim("Sunset"),
            sunset.format("%H:%M")
        );
    }
    if let Some(uv) = today.uv_index_max {
        let _ = write!(line, " · {} {uv:.0}", paint.dim("UV"));
    }
    line
}

fn render_air_quality(out: &mut String, bundle: &ForecastBundle, paint: Paint) {
    let Some(air) = &bundle.air_quality else {
        return;
    };
    let Some(aqi) = air.us_aqi.or(air.european_aqi) else {
        return;
    };
    let color = match air.category {
        crate::domain::weather::AirQualityCategory::Good => 32,
        crate::domain::weather::AirQualityCategory::Moderate => 33,
        crate::domain::weather::AirQualityCategory::Unknown => 90,
        _ => 31,
    };
    let _ = writeln!(
        out,
        "     {} {}",
        paint.dim("Air quality"),
        paint.fg(color, &format!("{aqi} {}", air.category.label())),
    );
}

fn render_advisories(out: &mut String, bundle: &ForecastBundle, options: &RenderOptions) {
    let paint = options.paint;
    let alerts = scan_alerts(bundle, options.units);
    let mut wrote = false;

    for alert in alerts.iter().take(MAX_ALERT_LINES) {
        let _ = writeln!(
            out,
            "  {}",
            paint.fg(severity_color(alert.severity), &alert_line(alert)),
        );
        wrote = true;
    }

    let insight = one_shot_insight(bundle, options.units);
    if let Some(change) = &insight.next_change {
        let eta = if change.hours_from_now == 0 {
            "now".to_string()
        } else {
            format!("in ~{} h", change.hours_from_now)
        };
        let _ = writeln!(
            out,
            "  {} {}",
            paint.fg(36, "→"),
            format_args!("{} {eta}", change.message),
        );
        wrote = true;
    }

    if wrote {
        out.push('\n');
    }
}

fn alert_line(alert: &WeatherAlert) -> String {
    match alert.eta_hours {
        Some(0) | None => format!("{} {}", alert.icon, alert.message),
        Some(hours) => format!("{} {} (in ~{hours} h)", alert.icon, alert.message),
    }
}

fn one_shot_insight(bundle: &ForecastBundle, units: Units) -> NowcastInsight {
    let refresh_meta = RefreshMetadata {
        state: FreshnessState::Fresh,
        ..Default::default()
    };
    derive_nowcast_insight(bundle, units, &refresh_meta)
}

fn render_hourly_strip(out: &mut String, bundle: &ForecastBundle, options: &RenderOptions) {
    let paint = options.paint;
    let hours = &bundle.hourly[..bundle.hourly.len().min(HOURLY_STRIP_HOURS)];
    if hours.is_empty() {
        return;
    }

    let temps: Vec<Option<f32>> = hours.iter().map(|h| h.temperature_2m_c).collect();
    let Some((min, max)) = value_bounds(temps.iter().flatten().copied()) else {
        return;
    };

    let units = options.units;
    let min_label = round_temp(convert_temp(min, units));
    let max_label = round_temp(convert_temp(max, units));
    let _ = writeln!(
        out,
        "  {}   {} → {}",
        paint.bold(&format!("Next {} hours", hours.len())),
        paint.fg(temp_color_c(min), &format!("{min_label}°")),
        paint.fg(temp_color_c(max), &format!("{max_label}°")),
    );

    let strip: String = temps
        .iter()
        .map(|maybe_temp| match maybe_temp {
            Some(temp) => paint.fg(
                temp_color_c(*temp),
                &ramp_char(normalized(*temp, min, max), &BLOCK_RAMP).to_string(),
            ),
            None => paint.dim("·"),
        })
        .collect();
    let _ = writeln!(out, "  {strip}");
    let _ = writeln!(out, "  {}", paint.dim(&hour_axis(hours)));

    render_rain_chance(out, hours, paint);
    out.push('\n');
}

pub(super) fn hour_axis(hours: &[crate::domain::weather::HourlyForecast]) -> String {
    let mut axis: Vec<char> = vec![' '; hours.len()];
    place_label(&mut axis, 0, "now");
    for idx in [6, 12, 18] {
        if let Some(hour) = hours.get(idx) {
            place_label(&mut axis, idx, &hour.time.format("%H").to_string());
        }
    }
    axis.into_iter().collect::<String>().trim_end().to_string()
}

fn place_label(axis: &mut [char], at: usize, label: &str) {
    for (offset, ch) in label.chars().enumerate() {
        if let Some(slot) = axis.get_mut(at + offset) {
            *slot = ch;
        }
    }
}

fn render_rain_chance(
    out: &mut String,
    hours: &[crate::domain::weather::HourlyForecast],
    paint: Paint,
) {
    let probabilities: Vec<f32> = hours
        .iter()
        .map(|h| h.precipitation_probability.unwrap_or(0.0).clamp(0.0, 100.0))
        .collect();
    let peak = probabilities.iter().copied().fold(0.0f32, f32::max);
    if peak < RAIN_CHANCE_VISIBLE_THRESHOLD {
        return;
    }

    let band: String = probabilities
        .iter()
        .map(|p| ramp_char(p / 100.0, &DOTTED_BLOCK_RAMP))
        .collect();
    let peak_idx = probabilities
        .iter()
        .position(|p| (*p - peak).abs() < f32::EPSILON)
        .unwrap_or(0);
    let peak_time = hours
        .get(peak_idx)
        .map_or_else(String::new, |h| format!(" ~{}", h.time.format("%H:%M")));
    let _ = writeln!(
        out,
        "  {} {}  {}",
        paint.dim("Rain chance"),
        paint.fg(PRECIP_COLOR, &band),
        paint.dim(&format!("peak {peak:.0}%{peak_time}")),
    );
}

fn render_daily(out: &mut String, bundle: &ForecastBundle, options: &RenderOptions) {
    let paint = options.paint;
    let units = options.units;
    let days = &bundle.daily[..bundle.daily.len().min(options.days)];
    if days.is_empty() {
        return;
    }

    let _ = writeln!(
        out,
        "  {}",
        paint.bold(&format!("{}-day forecast", days.len()))
    );

    let week_bounds = value_bounds(
        days.iter()
            .flat_map(|d| [d.temperature_min_c, d.temperature_max_c])
            .flatten(),
    );

    for day in days {
        out.push_str(&daily_line(
            day,
            week_bounds,
            units,
            options.icon_mode,
            paint,
        ));
    }
    out.push('\n');
}

fn daily_line(
    day: &crate::domain::weather::DailyForecast,
    week_bounds: Option<(f32, f32)>,
    units: Units,
    icon_mode: IconMode,
    paint: Paint,
) -> String {
    let day_name = day.date.format("%a %d").to_string();
    let icon = day
        .weather_code
        .map_or("--", |code| weather_icon(code, icon_mode, true));

    let min_text = temp_cell(day.temperature_min_c, units, paint);
    let max_text = temp_cell(day.temperature_max_c, units, paint);
    let bar = week_bounds.map_or_else(String::new, |(week_min, week_max)| {
        range_bar(
            day.temperature_min_c,
            day.temperature_max_c,
            week_min,
            week_max,
            paint,
        )
    });

    format!(
        "  {day_name:<7} {icon:<2} {min_text} {bar} {max_text}  {}\n",
        precip_cell(day, paint),
    )
}

pub(super) const RANGE_BAR_WIDTH: usize = 14;

/// A min→max span drawn on a fixed track scaled to the whole week, so day rows
/// are comparable at a glance.
pub(super) fn range_bar(
    min_c: Option<f32>,
    max_c: Option<f32>,
    week_min: f32,
    week_max: f32,
    paint: Paint,
) -> String {
    let (Some(min_c), Some(max_c)) = (min_c, max_c) else {
        return paint.dim(&"·".repeat(RANGE_BAR_WIDTH));
    };

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let cell = |value: f32| -> usize {
        (normalized(value, week_min, week_max) * (RANGE_BAR_WIDTH - 1) as f32).round() as usize
    };
    let start = cell(min_c);
    let end = cell(max_c).max(start);
    let mid_color = temp_color_c(f32::midpoint(min_c, max_c));

    let mut bar = String::new();
    for idx in 0..RANGE_BAR_WIDTH {
        if idx >= start && idx <= end {
            bar.push_str(&paint.fg(mid_color, "█"));
        } else {
            bar.push_str(&paint.dim("·"));
        }
    }
    bar
}

fn temp_cell(value_c: Option<f32>, units: Units, paint: Paint) -> String {
    value_c.map_or_else(
        || paint.dim(&format!("{:>4}", "--")),
        |celsius| {
            let rounded = round_temp(convert_temp(celsius, units));
            paint.fg(
                temp_color_c(celsius),
                &format!("{:>4}", format!("{rounded}°")),
            )
        },
    )
}

fn precip_cell(day: &crate::domain::weather::DailyForecast, paint: Paint) -> String {
    let amount = day.precipitation_sum_mm.unwrap_or(0.0);
    let mut cell = if amount > 0.0 {
        paint.fg(PRECIP_COLOR, &format!("{amount:.1} mm"))
    } else {
        paint.dim("0.0 mm")
    };
    if let Some(prob) = day.precipitation_probability_max
        && prob >= RAIN_CHANCE_VISIBLE_THRESHOLD
    {
        cell.push_str(&paint.dim(&format!(" ({prob:.0}%)")));
    }
    cell
}
