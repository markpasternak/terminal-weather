//! The commands of the command bar: what they are called, what may follow them,
//! and what they do.

use clap::ValueEnum;

use crate::{
    app::settings::Details,
    cli::{HeroVisualArg, ThemeArg},
    domain::weather::{HourlyViewMode, Units},
    sound::SoundMode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CommandAction {
    Refresh,
    Quit,
    City(String),
    FullScreen,
    Set(Setting),
}

/// A setting and its new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Setting {
    Units(Units),
    View(HourlyViewMode),
    Hero(HeroVisualArg),
    Details(Details),
    Theme(ThemeArg),
    Sound(SoundMode),
    Volume(u8),
}

struct Verb {
    name: &'static str,
    /// What it does, in a few words.
    help: &'static str,
    /// What follows it, for the message about a mistake.
    usage: &'static str,
    /// Values to choose from. It gets the names of the recent places.
    values: fn(&[String]) -> Vec<String>,
    /// Reads what follows it.
    read: fn(&str) -> Option<CommandAction>,
}

const VERBS: [Verb; 11] = [
    Verb {
        name: "city",
        help: "the weather somewhere else",
        usage: "<name>",
        values: <[String]>::to_vec,
        read: |name| (!name.is_empty()).then(|| CommandAction::City(name.to_string())),
    },
    Verb {
        name: "theme",
        help: "colours, with a preview",
        usage: "<name>",
        values: |_| names::<ThemeArg>(),
        read: |name| set(choice(name).map(Setting::Theme)),
    },
    Verb {
        name: "hero",
        help: "landscape, paintings, instruments or sun path",
        usage: "atmos-canvas|gallery|gauge-cluster|sky-observatory",
        values: |_| names::<HeroVisualArg>(),
        read: |name| set(choice(name).map(Setting::Hero)),
    },
    Verb {
        name: "details",
        help: "how much the current panel says",
        usage: "few|all",
        values: |_| names::<Details>(),
        read: |name| set(choice(name).map(Setting::Details)),
    },
    Verb {
        name: "view",
        help: "how the hours look",
        usage: "table|hybrid|chart",
        values: |_| words(&["chart", "table", "hybrid"]),
        read: |name| set(parse_hourly_view_command(name).map(Setting::View)),
    },
    Verb {
        name: "full",
        help: "the scene on the whole terminal, or back",
        usage: "",
        values: |_| Vec::new(),
        read: |_| Some(CommandAction::FullScreen),
    },
    Verb {
        name: "sound",
        help: "what there is to hear",
        usage: "off|weather|noise",
        values: |_| names::<SoundMode>(),
        read: |name| set(choice(name).map(Setting::Sound)),
    },
    Verb {
        name: "volume",
        help: "how loud it is",
        usage: "0-100",
        values: |_| words(&["0", "20", "40", "60", "80", "100"]),
        read: read_volume,
    },
    Verb {
        name: "units",
        help: "Celsius or Fahrenheit",
        usage: "c|f",
        values: |_| words(&["celsius", "fahrenheit"]),
        read: |name| set(parse_units_command(name).map(Setting::Units)),
    },
    Verb {
        name: "refresh",
        help: "fetch the forecast now",
        usage: "",
        values: |_| Vec::new(),
        read: |_| Some(CommandAction::Refresh),
    },
    Verb {
        name: "quit",
        help: "leave",
        usage: "",
        values: |_| Vec::new(),
        read: |_| Some(CommandAction::Quit),
    },
];

/// Something that could complete a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// The whole line with it.
    pub line: String,
    /// The part that it adds.
    pub label: String,
    pub help: &'static str,
}

/// Reads a line, with or without its colon.
pub(super) fn parse_command_action(line: &str) -> Result<CommandAction, String> {
    let (name, value) = split(line);
    let verb = find(name).ok_or_else(|| format!("unknown command: {name}"))?;
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    (verb.read)(&value).ok_or_else(|| format!("usage: :{} {}", verb.name, verb.usage))
}

/// What could complete a line, the best ones first.
pub(super) fn suggestions(line: &str, places: &[String]) -> Vec<Suggestion> {
    let (name, value) = split(line);
    let has_value = line.trim_start().contains(char::is_whitespace);
    if !has_value {
        let is_like = |verb: &&Verb| verb.name.starts_with(&name.to_lowercase());
        return VERBS.iter().filter(is_like).map(suggest_verb).collect();
    }
    let Some(verb) = find(name) else {
        return Vec::new();
    };
    best_first((verb.values)(places), &value.trim().to_lowercase())
        .into_iter()
        .map(|value| Suggestion {
            line: format!(":{} {value}", verb.name),
            label: value,
            help: "",
        })
        .collect()
}

fn suggest_verb(verb: &Verb) -> Suggestion {
    let space = if verb.usage.is_empty() { "" } else { " " };
    Suggestion {
        line: format!(":{}{space}", verb.name),
        label: verb.name.to_string(),
        help: verb.help,
    }
}

/// Values that start with the text, then those that have it anywhere else.
fn best_first(values: Vec<String>, text: &str) -> Vec<String> {
    let (mut best, others): (Vec<_>, Vec<_>) = values
        .into_iter()
        .partition(|value| value.to_lowercase().starts_with(text));
    let contains = |value: &String| value.to_lowercase().contains(text);
    best.extend(others.into_iter().filter(contains));
    best
}

/// The first word of a line, and the rest.
fn split(line: &str) -> (&str, &str) {
    let line = line.trim_start().trim_start_matches(':').trim_start();
    line.split_once(char::is_whitespace).unwrap_or((line, ""))
}

/// A verb by its name, or by its first letters if no other verb has them.
fn find(name: &str) -> Option<&'static Verb> {
    let name = name.to_lowercase();
    if let Some(verb) = VERBS.iter().find(|verb| verb.name == name) {
        return Some(verb);
    }
    let mut alike = VERBS.iter().filter(|verb| verb.name.starts_with(&name));
    alike.next().filter(|_| alike.next().is_none())
}

fn names<T: ValueEnum>() -> Vec<String> {
    T::value_variants()
        .iter()
        .filter_map(ValueEnum::to_possible_value)
        .map(|value| value.get_name().to_string())
        .collect()
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

fn set(setting: Option<Setting>) -> Option<CommandAction> {
    setting.map(CommandAction::Set)
}

fn choice<T: ValueEnum>(name: &str) -> Option<T> {
    T::from_str(name, true).ok()
}

fn read_volume(value: &str) -> Option<CommandAction> {
    let volume = value.trim_end_matches('%').parse().ok()?;
    set((volume <= 100).then_some(Setting::Volume(volume)))
}

fn parse_units_command(value: &str) -> Option<Units> {
    match value.to_lowercase().as_str() {
        "c" | "celsius" => Some(Units::Celsius),
        "f" | "fahrenheit" => Some(Units::Fahrenheit),
        _ => None,
    }
}

fn parse_hourly_view_command(value: &str) -> Option<HourlyViewMode> {
    match value.to_lowercase().as_str() {
        "table" => Some(HourlyViewMode::Table),
        "hybrid" => Some(HourlyViewMode::Hybrid),
        "chart" => Some(HourlyViewMode::Chart),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(line: &str) -> Vec<String> {
        let places = words(&["Malmö", "Stockholm", "Oslo"]);
        let all = suggestions(line, &places);
        all.into_iter().map(|it| it.label).collect()
    }

    #[test]
    fn parse_helpers_accept_known_values() {
        assert_eq!(parse_units_command("c"), Some(Units::Celsius));
        assert_eq!(parse_units_command("fahrenheit"), Some(Units::Fahrenheit));
        assert_eq!(parse_units_command("kelvin"), None);

        assert_eq!(
            parse_hourly_view_command("table"),
            Some(HourlyViewMode::Table)
        );
        assert_eq!(
            parse_hourly_view_command("hybrid"),
            Some(HourlyViewMode::Hybrid)
        );
        assert_eq!(parse_hourly_view_command("bad"), None);
    }

    #[test]
    fn verbs_work_by_their_first_letters() {
        assert_eq!(parse_command_action(":q"), Ok(CommandAction::Quit));
        let city = CommandAction::City("New York".to_string());
        assert_eq!(parse_command_action(":CI  New   York "), Ok(city));
        assert!(parse_command_action(":v table").is_err(), "view or volume");
    }

    #[test]
    fn mistakes_say_how_it_goes() {
        let error = |line| parse_command_action(line).expect_err("a mistake");
        assert_eq!(error(":volume loud"), "usage: :volume 0-100");
        assert_eq!(error(":volume 101"), "usage: :volume 0-100");
        assert_eq!(error(":city "), "usage: :city <name>");
        assert_eq!(error(":fly"), "unknown command: fly");
    }

    #[test]
    fn everything_suggested_can_be_run() {
        for verb in suggestions(":", &[]) {
            let values = suggestions(&format!(":{} ", verb.label), &words(&["Oslo"]));
            if values.is_empty() {
                assert!(parse_command_action(&verb.line).is_ok(), "{}", verb.line);
            }
            for value in values {
                assert!(parse_command_action(&value.line).is_ok(), "{}", value.line);
            }
        }
    }

    #[test]
    fn suggestions_fit_what_is_typed() {
        assert_eq!(labels(":").len(), VERBS.len());
        assert_eq!(labels(":v"), ["view", "volume"]);
        assert_eq!(labels(":view h"), ["hybrid", "chart"]);
        assert_eq!(labels(":city o"), ["Oslo", "Stockholm"].map(String::from));
        assert_eq!(labels(":city MAL"), ["Malmö"]);
        assert!(labels(":fly ").is_empty() && labels(":quit ").is_empty());
    }
}
