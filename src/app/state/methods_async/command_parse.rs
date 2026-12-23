use clap::ValueEnum;

use crate::{
    cli::ThemeArg,
    domain::weather::{HourlyViewMode, Units},
    sound::SoundMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyCommand {
    Quit,
    OpenSettings,
    OpenCityPicker,
    Refresh,
    SetUnits(Units),
    Cycle(Choice),
    ToggleFullScreen,
    /// By some steps, up or down.
    ChangeVolume(i8),
}

/// Settings that a key switches from one value to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    HourlyView,
    HeroVisual,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CommandAction {
    Refresh,
    Quit,
    Units(Units),
    View(HourlyViewMode),
    Theme(ThemeArg),
    City(String),
    FullScreen,
    Sound(SoundMode),
    Volume(u8),
}

const KEY_COMMANDS: [(char, KeyCommand); 13] = [
    ('q', KeyCommand::Quit),
    ('s', KeyCommand::OpenSettings),
    ('l', KeyCommand::OpenCityPicker),
    ('r', KeyCommand::Refresh),
    ('f', KeyCommand::SetUnits(Units::Fahrenheit)),
    ('c', KeyCommand::SetUnits(Units::Celsius)),
    ('v', KeyCommand::Cycle(Choice::HourlyView)),
    ('h', KeyCommand::Cycle(Choice::HeroVisual)),
    ('z', KeyCommand::ToggleFullScreen),
    ('m', KeyCommand::Cycle(Choice::Sound)),
    ('+', KeyCommand::ChangeVolume(1)),
    ('=', KeyCommand::ChangeVolume(1)),
    ('-', KeyCommand::ChangeVolume(-1)),
];

pub(super) fn command_from_char(cmd: char) -> Option<KeyCommand> {
    KEY_COMMANDS
        .iter()
        .find_map(|(target, action)| (*target == cmd).then_some(*action))
}

pub(super) fn parse_units_command(value: &str) -> Option<Units> {
    if value.eq_ignore_ascii_case("c") || value.eq_ignore_ascii_case("celsius") {
        Some(Units::Celsius)
    } else if value.eq_ignore_ascii_case("f") || value.eq_ignore_ascii_case("fahrenheit") {
        Some(Units::Fahrenheit)
    } else {
        None
    }
}

pub(super) fn parse_hourly_view_command(value: &str) -> Option<HourlyViewMode> {
    if value.eq_ignore_ascii_case("table") {
        Some(HourlyViewMode::Table)
    } else if value.eq_ignore_ascii_case("hybrid") {
        Some(HourlyViewMode::Hybrid)
    } else if value.eq_ignore_ascii_case("chart") {
        Some(HourlyViewMode::Chart)
    } else {
        None
    }
}

type Parsed = std::result::Result<CommandAction, String>;
type Parser = fn(&[&str]) -> Parsed;

/// The verbs of the command bar, and how to read what follows them.
const VERBS: [(&str, Parser); 9] = [
    ("refresh", |_| Ok(CommandAction::Refresh)),
    ("quit", |_| Ok(CommandAction::Quit)),
    ("full", |_| Ok(CommandAction::FullScreen)),
    ("units", cmd_units),
    ("view", cmd_view),
    ("theme", cmd_theme),
    ("city", cmd_city),
    ("sound", cmd_sound),
    ("volume", cmd_volume),
];

pub(super) fn parse_command_action(command: &str) -> Parsed {
    let mut parts = command.split_whitespace();
    let Some(verb) = parts.next().map(str::to_ascii_lowercase) else {
        return Ok(CommandAction::Refresh);
    };
    let rest: Vec<&str> = parts.collect();
    VERBS.iter().find(|(name, _)| *name == verb).map_or_else(
        || Err(format!("unknown command: {verb}")),
        |(_, parse)| parse(&rest),
    )
}

fn cmd_units(args: &[&str]) -> Parsed {
    let value = args
        .first()
        .ok_or_else(|| "usage: :units c|f".to_string())?;
    parse_units_command(value)
        .map(CommandAction::Units)
        .ok_or_else(|| "usage: :units c|f".to_string())
}

fn cmd_view(args: &[&str]) -> Parsed {
    let value = args
        .first()
        .ok_or_else(|| "usage: :view table|hybrid|chart".to_string())?;
    parse_hourly_view_command(value)
        .map(CommandAction::View)
        .ok_or_else(|| "usage: :view table|hybrid|chart".to_string())
}

fn cmd_theme(args: &[&str]) -> Parsed {
    let value = args
        .first()
        .ok_or_else(|| "usage: :theme <name>".to_string())?;
    ThemeArg::from_str(value, true)
        .map(CommandAction::Theme)
        .map_err(|_| format!("unknown theme: {value}"))
}

fn cmd_sound(args: &[&str]) -> Parsed {
    args.first()
        .and_then(|value| SoundMode::from_str(value, true).ok())
        .map(CommandAction::Sound)
        .ok_or_else(|| "usage: :sound off|weather|noise".to_string())
}

fn cmd_volume(args: &[&str]) -> Parsed {
    args.first()
        .and_then(|value| value.trim_end_matches('%').parse().ok())
        .filter(|volume| *volume <= 100)
        .map(CommandAction::Volume)
        .ok_or_else(|| "usage: :volume 0-100".to_string())
}

fn cmd_city(args: &[&str]) -> Parsed {
    let query = args.join(" ");
    if query.trim().is_empty() {
        return Err("usage: :city <name>".to_string());
    }
    Ok(CommandAction::City(query))
}
