//! The keys that work while no dialog is open.

use crate::domain::weather::Units;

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
    Details,
    Sound,
}

const KEY_COMMANDS: [(char, KeyCommand); 14] = [
    ('q', KeyCommand::Quit),
    ('s', KeyCommand::OpenSettings),
    ('l', KeyCommand::OpenCityPicker),
    ('r', KeyCommand::Refresh),
    ('f', KeyCommand::SetUnits(Units::Fahrenheit)),
    ('c', KeyCommand::SetUnits(Units::Celsius)),
    ('v', KeyCommand::Cycle(Choice::HourlyView)),
    ('h', KeyCommand::Cycle(Choice::HeroVisual)),
    ('d', KeyCommand::Cycle(Choice::Details)),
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
