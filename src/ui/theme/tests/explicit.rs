use super::super::data::{AUTO_THEME_SEEDS, theme_specs};
use super::super::{
    ColorCapability, Terminal, contrast_ratio, detect_color_capability_from, min_contrast_ratio,
    quantize, temp_color, theme_for,
};
use super::{as_rgb, warning_accent_distance};
use crate::cli::{ColorArg, ThemeArg};
use crate::domain::weather::WeatherCategory;
use ratatui::style::Color;

#[test]
fn basic16_explicit_themes_are_distinct() {
    let aurora = theme_for(
        WeatherCategory::Clear,
        true,
        ColorCapability::Basic16,
        ThemeArg::Aurora,
    );
    let mono = theme_for(
        WeatherCategory::Clear,
        true,
        ColorCapability::Basic16,
        ThemeArg::Mono,
    );

    assert!(
        aurora.surface != mono.surface
            || aurora.accent != mono.accent
            || aurora.border != mono.border
    );
}

/// Every named colour that a 16 colour theme writes text in must differ from the
/// ground it is written on, whichever panel or dialog that is.
#[test]
fn sixteen_colours_never_write_on_their_own_colour() {
    for (mode, is_day) in themes_by_name()
        .map(|mode| (mode, true))
        .chain([(ThemeArg::Auto, true), (ThemeArg::Auto, false)])
    {
        let theme = theme_for(
            WeatherCategory::Clear,
            is_day,
            ColorCapability::Basic16,
            mode,
        );
        let written = [
            theme.text,
            theme.muted_text,
            theme.accent,
            theme.border,
            theme.popup_border,
            theme.info,
            theme.success,
            theme.warning,
            theme.danger,
            theme.temp_freezing,
            theme.temp_cold,
            theme.temp_mild,
            theme.temp_warm,
            theme.temp_hot,
        ];
        let is_light = theme.text == Color::Black;
        let ground = if is_light { Color::White } else { Color::Black };
        for surface in [
            theme.top,
            theme.bottom,
            theme.surface,
            theme.surface_alt,
            theme.popup_surface,
        ] {
            assert_eq!(surface, ground, "{mode:?}");
        }
        assert!(!written.contains(&ground), "{mode:?}");
        if is_light {
            assert!(!written.contains(&Color::Yellow), "{mode:?}");
        }
    }
}

#[test]
fn auto_basic16_clear_day_and_night_are_distinct() {
    let day = theme_for(
        WeatherCategory::Clear,
        true,
        ColorCapability::Basic16,
        ThemeArg::Auto,
    );
    let night = theme_for(
        WeatherCategory::Clear,
        false,
        ColorCapability::Basic16,
        ThemeArg::Auto,
    );
    assert_ne!(day.accent, night.accent);
}

#[test]
fn auto_theme_seed_matrix_is_complete_and_unique() {
    let categories = [
        WeatherCategory::Clear,
        WeatherCategory::Cloudy,
        WeatherCategory::Rain,
        WeatherCategory::Snow,
        WeatherCategory::Fog,
        WeatherCategory::Thunder,
        WeatherCategory::Unknown,
    ];

    for category in categories {
        for is_day in [true, false] {
            let count = AUTO_THEME_SEEDS
                .iter()
                .filter(|((candidate_category, candidate_is_day), _)| {
                    *candidate_category == category && *candidate_is_day == is_day
                })
                .count();
            assert_eq!(
                count, 1,
                "expected one AUTO_THEME_SEEDS entry for {category:?}, is_day={is_day}"
            );
        }
    }
}

/// Every theme but the automatic one.
fn themes_by_name() -> impl Iterator<Item = ThemeArg> {
    let all = <ThemeArg as clap::ValueEnum>::value_variants().iter();
    all.copied().filter(|theme| *theme != ThemeArg::Auto)
}

#[test]
fn every_non_auto_theme_has_exactly_one_spec_and_basic16_palette() {
    for mode in themes_by_name() {
        let matches = theme_specs()
            .filter(|spec| spec.mode == mode)
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "expected one ThemeSpec for {mode:?}");
        let spec = matches[0];
        assert!(!spec.label.is_empty());
        assert!(!spec.mood_note.is_empty());
    }
}

#[test]
fn basic16_light_themes_keep_expected_semantic_polarity() {
    for mode in [ThemeArg::AyuLight, ThemeArg::Hoth] {
        let theme = theme_for(
            WeatherCategory::Cloudy,
            true,
            ColorCapability::Basic16,
            mode,
        );
        assert_eq!(theme.text, Color::Black);
        assert_eq!(theme.muted_text, Color::DarkGray);
        assert_eq!(theme.popup_text, Color::Black);
        assert_eq!(theme.popup_muted_text, Color::DarkGray);
        assert_eq!(theme.info, Color::Blue);
        assert_eq!(theme.warning, Color::Magenta);
        assert_eq!(theme.danger, Color::Red);
        assert_eq!(theme.temp_hot, Color::Red);
        assert_eq!(theme.landmark_cool, Color::Blue);
        assert_eq!(theme.range_track, Color::DarkGray);
    }
}

/// Every TrueColor theme must have readable text, accent, and semantic colors
/// against all background surfaces.
#[test]
fn all_themes_have_readable_contrast() {
    for mode in themes_by_name() {
        assert_mode_readable_contrast(mode);
    }
}

fn assert_mode_readable_contrast(mode: ThemeArg) {
    let theme = theme_for(
        WeatherCategory::Cloudy,
        true,
        ColorCapability::TrueColor,
        mode,
    );
    let backgrounds = [
        as_rgb(theme.top),
        as_rgb(theme.bottom),
        as_rgb(theme.surface),
        as_rgb(theme.surface_alt),
    ];

    let text_ratio = min_contrast_ratio(as_rgb(theme.text), &backgrounds);
    assert!(
        text_ratio >= 4.5,
        "mode={mode:?} text ratio={text_ratio:.2} < 4.5"
    );

    let accent_ratio = min_contrast_ratio(as_rgb(theme.accent), &backgrounds);
    assert!(
        accent_ratio >= 3.0,
        "mode={mode:?} accent ratio={accent_ratio:.2} < 3.0"
    );

    let popup_ratio = contrast_ratio(as_rgb(theme.popup_text), as_rgb(theme.popup_surface));
    assert!(
        popup_ratio >= 4.5,
        "mode={mode:?} popup ratio={popup_ratio:.2} < 4.5"
    );

    if let Some(distance) = warning_accent_distance(theme) {
        assert!(
            distance >= 50.0,
            "mode={mode:?} warning≈accent dist={distance:.1}"
        );
    }
}

#[test]
fn light_themes_keep_semantic_tokens_legible() {
    for mode in [ThemeArg::AyuLight, ThemeArg::Hoth] {
        let theme = theme_for(
            WeatherCategory::Cloudy,
            true,
            ColorCapability::TrueColor,
            mode,
        );
        let backgrounds = [
            as_rgb(theme.top),
            as_rgb(theme.bottom),
            as_rgb(theme.surface),
            as_rgb(theme.surface_alt),
            as_rgb(theme.popup_surface),
        ];

        let checks = [
            (as_rgb(theme.text), 4.8),
            (as_rgb(theme.muted_text), 4.1),
            (as_rgb(theme.accent), 3.9),
            (as_rgb(theme.info), 4.4),
            (as_rgb(theme.success), 4.4),
            (as_rgb(theme.warning), 4.4),
            (as_rgb(theme.danger), 4.4),
            (as_rgb(theme.temp_cold), 3.5),
            (as_rgb(theme.temp_warm), 3.5),
            (as_rgb(theme.temp_hot), 3.5),
            (as_rgb(theme.landmark_cool), 3.4),
            (as_rgb(theme.landmark_warm), 3.4),
        ];

        for (color, minimum) in checks {
            let ratio = min_contrast_ratio(color, &backgrounds);
            assert!(
                ratio >= minimum,
                "mode={mode:?} color={color:?} ratio={ratio:.2} minimum={minimum}"
            );
        }

        let popup_ratio = contrast_ratio(as_rgb(theme.popup_text), as_rgb(theme.popup_surface));
        assert!(
            popup_ratio >= 4.7,
            "mode={mode:?} popup_ratio={popup_ratio:.2}"
        );
    }
}

#[test]
fn detect_color_capability_respects_mode_and_env_overrides() {
    use ColorCapability::{Basic16, TrueColor};
    let cases = [
        (ColorArg::Auto, "xterm-256color", "truecolor", "", TrueColor),
        (ColorArg::Auto, "xterm-256color", "truecolor", "1", Basic16),
        (ColorArg::Always, "xterm-256color", "24bit", "1", TrueColor),
        (ColorArg::Auto, "xterm-direct", "", "", TrueColor),
        (ColorArg::Auto, "xterm-kitty", "", "", TrueColor),
        (ColorArg::Never, "xterm-256color", "truecolor", "", Basic16),
    ];
    for (mode, term, colorterm, no_color, expected) in cases {
        let terminal = Terminal {
            term: Some(term.to_string()),
            colorterm: Some(colorterm.to_string()),
            no_color: Some(no_color.to_string()),
            ..Terminal::default()
        };
        let capability = detect_color_capability_from(mode, &terminal);
        assert_eq!(capability, expected, "{mode:?} {term} {colorterm}");
    }
}

#[test]
fn consoles_of_windows_get_true_colour() {
    let detect = |on_windows, session: Option<&str>, term: Option<&str>| {
        let terminal = Terminal {
            term: term.map(str::to_string),
            windows_session: session.map(str::to_string),
            on_windows,
            ..Terminal::default()
        };
        detect_color_capability_from(ColorArg::Auto, &terminal)
    };
    let id = Some("b2e4");
    assert_eq!(detect(true, id, None), ColorCapability::TrueColor);
    assert_eq!(detect(true, None, None), ColorCapability::TrueColor);
    // WSL and Git Bash in Windows Terminal.
    let xterm = Some("xterm-256color");
    assert_eq!(detect(false, id, xterm), ColorCapability::TrueColor);
    assert_eq!(detect(true, id, xterm), ColorCapability::TrueColor);
    // The colours of tmux depend on how it is set up.
    let tmux = Some("tmux-256color");
    assert_eq!(detect(false, id, tmux), ColorCapability::Xterm256);
    // A service on Linux has no terminal at all.
    assert_eq!(detect(false, None, None), ColorCapability::Basic16);
    assert_eq!(detect(true, id, Some("dumb")), ColorCapability::Basic16);
}

#[test]
fn terminals_made_with_xterm_js_get_few_colours() {
    let detect = |term: &str, program: &str| {
        let terminal = Terminal {
            term: Some(term.to_string()),
            program: Some(program.to_string()),
            ..Terminal::default()
        };
        detect_color_capability_from(ColorArg::Auto, &terminal)
    };
    let stepped = ColorCapability::SteppedTrueColor;
    assert_eq!(detect("xterm-direct", "vscode"), stepped);
    assert_eq!(detect("xterm-direct", "Hyper"), stepped);
    assert_eq!(
        detect("xterm-direct", "iTerm.app"),
        ColorCapability::TrueColor
    );
    assert_eq!(
        detect("xterm-256color", "vscode"),
        ColorCapability::Xterm256
    );
}

#[test]
fn temp_color_covers_all_five_bands() {
    let theme = theme_for(
        WeatherCategory::Clear,
        true,
        ColorCapability::TrueColor,
        ThemeArg::Nord,
    );
    // The five theme colours are the stops of the scale.
    assert_eq!(temp_color(&theme, -12.0), theme.temp_freezing);
    assert_eq!(temp_color(&theme, -1.0), theme.temp_cold);
    assert_eq!(temp_color(&theme, 10.0), theme.temp_mild);
    assert_eq!(temp_color(&theme, 21.0), theme.temp_warm);
    assert_eq!(temp_color(&theme, 32.0), theme.temp_hot);
    // Beyond them the outer colours stay.
    assert_eq!(temp_color(&theme, -40.0), theme.temp_freezing);
    assert_eq!(temp_color(&theme, 50.0), theme.temp_hot);
    // Every degree in between has its own shade.
    assert_ne!(temp_color(&theme, 14.0), temp_color(&theme, 15.0));
}

#[test]
fn quantize_basic16_covers_achromatic_and_hue_paths() {
    // Very dark color → Black (achromatic, light < 0.20)
    assert_eq!(
        quantize(Color::Rgb(10, 10, 10), ColorCapability::Basic16),
        Color::Black
    );
    // Dark-gray range (light 0.20..0.40)
    assert_eq!(
        quantize(Color::Rgb(70, 70, 70), ColorCapability::Basic16),
        Color::DarkGray
    );
    // Gray range (light 0.40..0.72)
    assert_eq!(
        quantize(Color::Rgb(140, 140, 140), ColorCapability::Basic16),
        Color::Gray
    );
    // White (light >= 0.72)
    assert_eq!(
        quantize(Color::Rgb(220, 220, 220), ColorCapability::Basic16),
        Color::White
    );
    // Red hue (max=R, hue near 0)
    let red = quantize(Color::Rgb(200, 50, 50), ColorCapability::Basic16);
    assert!(matches!(red, Color::Red | Color::LightRed));
    // Green hue (max=G)
    let green = quantize(Color::Rgb(50, 200, 50), ColorCapability::Basic16);
    assert!(matches!(green, Color::Green | Color::LightGreen));
    // Blue hue (max=B)
    let blue = quantize(Color::Rgb(50, 50, 200), ColorCapability::Basic16);
    assert!(matches!(blue, Color::Blue | Color::LightBlue));
}

#[test]
fn quantize_truecolor_passes_through() {
    let color = Color::Rgb(123, 45, 67);
    assert_eq!(quantize(color, ColorCapability::TrueColor), color);
}
