use super::*;
use crate::ui::{
    blocks::{BLOCK_RAMP, DOTTED_BLOCK_RAMP, normalized, ramp_char, value_bounds},
    pixel::blend,
    theme::temp_color,
};

const LABEL_COLUMNS: u16 = 8;
const RANGE_COLUMNS: u16 = 14;
const HOURS: usize = 24;

/// One value over the next 24 hours, drawn as a row of bars.
struct Trend {
    label: &'static str,
    values: Vec<f32>,
    range: String,
    color: TrendColor,
}

#[derive(Clone, Copy)]
enum TrendColor {
    /// Bars take the colour of their temperature. Values are in Celsius.
    Temperature,
    /// Bars go from a muted shade at the lowest value to the full colour.
    Shade(Color),
}

/// Trends in order of importance, then the summary lines. Short areas cut them
/// from the bottom.
pub(super) fn build_expanded_trend_lines(
    weather: &ForecastBundle,
    units: crate::domain::weather::Units,
    area: Rect,
    max_width: u16,
    theme: Theme,
) -> Vec<Line<'static>> {
    let width = area
        .width
        .saturating_sub(LABEL_COLUMNS + RANGE_COLUMNS)
        .clamp(12, max_width);
    let mut lines: Vec<_> = trends(weather, units, theme)
        .iter()
        .map(|trend| trend_line(trend, usize::from(width), theme))
        .collect();
    append_next_precip_line(&mut lines, weather, theme);
    append_peak_gust_line(&mut lines, weather, theme);
    lines.truncate(usize::from(area.height));
    lines
}

fn trends(
    weather: &ForecastBundle,
    units: crate::domain::weather::Units,
    theme: Theme,
) -> Vec<Trend> {
    let hourly = &weather.hourly;
    let temperatures = hourly_series(hourly, |hour| hour.temperature_2m_c);
    let shown: Vec<_> = temperatures
        .iter()
        .map(|celsius| convert_temp(*celsius, units))
        .collect();
    let shade = |label, unit, color, pick: fn(&HourlyForecast) -> Option<f32>| {
        let values = hourly_series(hourly, pick);
        Trend {
            label,
            range: range_label(&values, unit),
            values,
            color: TrendColor::Shade(color),
        }
    };
    vec![
        Trend {
            label: "Temp",
            values: temperatures,
            range: range_label(&shown, "°"),
            color: TrendColor::Temperature,
        },
        shade("Precip", "mm", theme.info, |hour| hour.precipitation_mm),
        shade("Gust", "m/s", theme.warning, |hour| {
            hour.wind_gusts_10m.map(|kmh| kmh / 3.6)
        }),
        shade("Cloud", "%", theme.landmark_neutral, |hour| {
            hour.cloud_cover
        }),
        shade("Press", "hPa", theme.accent, |hour| hour.pressure_msl_hpa),
        shade("Vis", "km", theme.success, |hour| {
            hour.visibility_m.map(|metres| metres / 1000.0)
        }),
    ]
}

fn hourly_series(
    hourly: &[HourlyForecast],
    pick: impl Fn(&HourlyForecast) -> Option<f32>,
) -> Vec<f32> {
    hourly.iter().take(HOURS).filter_map(pick).collect()
}

fn range_label(values: &[f32], unit: &str) -> String {
    let Some((min, max)) = value_bounds(values.iter().copied()) else {
        return "--".to_string();
    };
    if max > 0.0 && max < 10.0 && unit == "mm" {
        return format!("{min:.1}–{max:.1}{unit}");
    }
    let (min, max) = (min.round() as i32, max.round() as i32);
    if min == max {
        format!("{max}{unit}")
    } else if min < 0 {
        // A dash after a minus sign is hard to read.
        format!("{min}..{max}{unit}")
    } else {
        format!("{min}–{max}{unit}")
    }
}

fn trend_line(trend: &Trend, width: usize, theme: Theme) -> Line<'static> {
    let muted = Style::default().fg(theme.muted_text);
    let label = format!("{:<1$}", trend.label, usize::from(LABEL_COLUMNS));
    let mut spans = vec![Span::styled(label, muted)];
    spans.extend(trend_bars(trend, width, theme));
    spans.push(Span::styled(format!("  {}", trend.range), muted));
    Line::from(spans)
}

fn trend_bars(trend: &Trend, width: usize, theme: Theme) -> Vec<Span<'static>> {
    let muted = Style::default().fg(theme.muted_text);
    let Some((min, max)) = value_bounds(trend.values.iter().copied()) else {
        return vec![Span::styled("·".repeat(width), muted)];
    };
    // Rain starts at nothing. The others only show how they change.
    let (min, ramp) = if trend.label == "Precip" {
        (0.0, &DOTTED_BLOCK_RAMP)
    } else {
        (min, &BLOCK_RAMP)
    };
    (0..width)
        .map(|cell| {
            let value = value_at(&trend.values, cell as f32 / width.max(2) as f32);
            let level = normalized(value, min, max);
            let color = match trend.color {
                TrendColor::Temperature => temp_color(&theme, value),
                TrendColor::Shade(color) => blend(theme.border, color, 0.35 + level * 0.65),
            };
            Span::styled(
                ramp_char(level, ramp).to_string(),
                Style::default().fg(color),
            )
        })
        .collect()
}

/// The value at a share of the series, between two hours if need be.
fn value_at(values: &[f32], share: f32) -> f32 {
    let at = share * values.len().saturating_sub(1) as f32;
    let index = at as usize;
    let here = values.get(index).copied().unwrap_or_default();
    let next = values.get(index + 1).copied().unwrap_or(here);
    here + (next - here) * at.fract()
}

fn append_next_precip_line(lines: &mut Vec<Line<'static>>, weather: &ForecastBundle, theme: Theme) {
    lines.push(Line::from(vec![
        Span::styled("Next precip ", Style::default().fg(theme.muted_text)),
        Span::styled(
            next_precip_summary(&weather.hourly),
            Style::default().fg(theme.info),
        ),
    ]));
}

fn append_peak_gust_line(lines: &mut Vec<Line<'static>>, weather: &ForecastBundle, theme: Theme) {
    lines.push(Line::from(vec![
        Span::styled("Peak gust ", Style::default().fg(theme.muted_text)),
        Span::styled(
            peak_gust_summary(&weather.hourly),
            Style::default().fg(theme.warning),
        ),
    ]));
}

pub(super) fn next_precip_summary(hourly: &[HourlyForecast]) -> String {
    crate::domain::weather::summarize_precip_window(
        hourly,
        crate::domain::weather::PRECIP_NEAR_TERM_HOURS,
        crate::domain::weather::PRECIP_SIGNIFICANT_THRESHOLD_MM,
    )
    .map_or_else(
        || {
            format!(
                "none in {}h",
                crate::domain::weather::PRECIP_NEAR_TERM_HOURS
            )
        },
        |summary| {
            if summary.has_precip_now() {
                format!("now ({:.1}mm)", summary.first_amount_mm)
            } else {
                format!(
                    "in {}h ({:.1}mm)",
                    summary.first_idx, summary.first_amount_mm
                )
            }
        },
    )
}

pub(super) fn peak_gust_summary(hourly: &[HourlyForecast]) -> String {
    hourly
        .iter()
        .take(24)
        .filter_map(|h| h.wind_gusts_10m.map(|g| (g, h.time)))
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(gust, time)| format!("{}m/s @ {}", round_wind_speed(gust), time.format("%H:%M")))
        .unwrap_or_else(|| "--".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::weather::HourlyForecast;
    use chrono::NaiveDate;

    fn blank_hour() -> HourlyForecast {
        let time = NaiveDate::from_ymd_opt(2026, 2, 12)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap();
        HourlyForecast {
            time,
            temperature_2m_c: None,
            weather_code: None,
            is_day: None,
            relative_humidity_2m: None,
            precipitation_probability: None,
            precipitation_mm: None,
            rain_mm: None,
            snowfall_cm: None,
            wind_speed_10m: None,
            wind_gusts_10m: None,
            pressure_msl_hpa: None,
            visibility_m: None,
            cloud_cover: None,
            cloud_cover_low: None,
            cloud_cover_mid: None,
            cloud_cover_high: None,
        }
    }

    fn bars(values: &[f32], width: usize) -> Vec<Span<'static>> {
        let trend = Trend {
            label: "Temp",
            values: values.to_vec(),
            range: String::new(),
            color: TrendColor::Temperature,
        };
        let state = crate::app::state::AppState::new(&crate::test_support::state_test_cli());
        trend_bars(&trend, width, crate::ui::theme::resolved_theme(&state))
    }

    fn text(spans: &[Span]) -> String {
        spans.iter().map(|span| span.content.as_ref()).collect()
    }

    #[test]
    fn bars_with_zero_width_are_empty() {
        assert_eq!(text(&bars(&[1.0, 2.0, 3.0], 0)), "");
    }

    #[test]
    fn missing_values_show_as_dots() {
        assert_eq!(text(&bars(&[], 5)), "·····");
    }

    #[test]
    fn bars_fill_the_width_and_follow_the_values() {
        let shown = text(&bars(&[1.0, 2.0, 3.0], 8));
        assert_eq!(shown.chars().count(), 8);
        assert!(shown.starts_with('▁') && !shown.ends_with('▁'), "{shown}");
    }

    #[test]
    fn warm_hours_look_different_from_cold_hours() {
        let bars = bars(&[-15.0, 35.0], 12);
        assert_ne!(bars[0].style.fg, bars[11].style.fg);
    }

    #[test]
    fn values_run_smoothly_between_hours() {
        assert!((value_at(&[0.0, 10.0], 0.5) - 5.0).abs() < 0.001);
        assert!((value_at(&[4.0], 0.9) - 4.0).abs() < 0.001);
        assert!(value_at(&[], 0.5).abs() < 0.001);
    }

    #[test]
    fn range_labels_name_both_ends() {
        assert_eq!(range_label(&[], "hPa"), "--");
        assert_eq!(
            range_label(&[1008.2, 1012.9, 1010.0], "hPa"),
            "1008–1013hPa"
        );
        assert_eq!(range_label(&[5.0], "°"), "5°");
        assert_eq!(range_label(&[-4.0, 3.0], "°"), "-4..3°");
        assert_eq!(range_label(&[0.0, 2.44], "mm"), "0.0–2.4mm");
        assert_eq!(range_label(&[0.0, 0.0], "mm"), "0mm");
    }

    #[test]
    fn peak_gust_summary_returns_placeholder_when_no_gusts() {
        let hourly = vec![blank_hour()];
        assert_eq!(peak_gust_summary(&hourly), "--");
    }

    #[test]
    fn peak_gust_summary_formats_max_gust() {
        let mut h = blank_hour();
        h.wind_gusts_10m = Some(72.0);
        let out = peak_gust_summary(&[h]);
        assert!(out.contains("m/s"));
    }

    #[test]
    fn next_precip_summary_returns_none_message_for_empty() {
        let out = next_precip_summary(&[]);
        assert!(out.contains("none"));
    }
}
