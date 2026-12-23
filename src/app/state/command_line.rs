//! What stands in the command bar. Tab goes through what could complete it, the
//! arrows go through earlier commands.

use super::{
    AppState,
    commands::{self, CommandAction, Setting, Suggestion},
};
use crate::cli::ThemeArg;

/// Earlier commands to keep.
const REMEMBERED: usize = 50;

const LONGEST: usize = 100;

#[derive(Debug, Clone, Default)]
pub struct CommandBarState {
    pub open: bool,
    pub buffer: String,
    pub parse_error: Option<String>,
    picked: Option<Picked>,
    /// Earlier commands, the latest one last.
    earlier: Vec<String>,
}

/// Something that replaced what was typed.
#[derive(Debug, Clone)]
struct Picked {
    typed: String,
    from: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Suggestions(usize),
    Earlier(usize),
}

impl CommandBarState {
    pub fn open(&mut self) {
        self.close();
        self.open = true;
        self.buffer.push(':');
    }

    pub fn close(&mut self) {
        self.open = false;
        self.parse_error = None;
        self.edit(String::clear);
    }

    pub(super) fn push(&mut self, ch: char) {
        let is_second_space = ch == ' ' && self.buffer.ends_with(' ');
        if !is_second_space && self.buffer.chars().count() < LONGEST {
            self.edit(|buffer| buffer.push(ch));
        }
    }

    /// Deletes the last character. Without one, the bar closes.
    pub(super) fn delete(&mut self) {
        if self.buffer.len() > 1 {
            self.edit(|buffer| _ = buffer.pop());
        } else {
            self.close();
        }
    }

    pub(super) fn delete_word(&mut self) {
        self.edit(|buffer| {
            let rest = buffer.trim_end();
            let end = rest.rfind(char::is_whitespace).map_or(1, |space| space + 1);
            buffer.truncate(end);
        });
    }

    pub(super) fn delete_all(&mut self) {
        self.edit(|buffer| buffer.truncate(1));
    }

    fn edit(&mut self, change: impl FnOnce(&mut String)) {
        self.picked = None;
        self.parse_error = None;
        change(&mut self.buffer);
    }

    pub(super) fn remember(&mut self) {
        let line = self.buffer.trim().to_string();
        self.earlier.retain(|earlier| *earlier != line);
        self.earlier.push(line);
        if self.earlier.len() > REMEMBERED {
            self.earlier.remove(0);
        }
    }

    /// Goes to an earlier command, or back towards what was typed.
    pub(super) fn go_through_earlier(&mut self, back: bool) {
        let count = self.earlier.len();
        let now = match self.source() {
            Some(Source::Earlier(index)) => index,
            _ => count,
        };
        let next = if back {
            now.checked_sub(1)
        } else {
            Some(now + 1)
        };
        let Some(next) = next else {
            return;
        };
        if let Some(line) = self.earlier.get(next).cloned() {
            self.pick(line, Source::Earlier(next));
        } else {
            self.buffer = self.typed().to_string();
            self.picked = None;
        }
    }

    /// Goes to the next suggestion or the one before. A single one is taken, so
    /// the next step goes through what may follow it.
    fn go_through(&mut self, suggestions: &[Suggestion], forward: bool) {
        let count = suggestions.len();
        // Before the first one comes the last one.
        let next = if forward {
            self.chosen().map_or(0, |index| index + 1)
        } else {
            self.chosen().unwrap_or(0) + count.saturating_sub(1)
        };
        let index = next % count.max(1);
        if let Some(suggestion) = suggestions.get(index) {
            self.pick(suggestion.line.clone(), Source::Suggestions(index));
        }
        if count == 1 {
            self.picked = None;
        }
    }

    fn pick(&mut self, line: String, from: Source) {
        self.parse_error = None;
        let typed = self.typed().to_string();
        self.picked = Some(Picked { typed, from });
        self.buffer = line;
    }

    /// What was typed before something replaced it.
    fn typed(&self) -> &str {
        self.picked.as_ref().map_or(&self.buffer, |it| &it.typed)
    }

    /// Which suggestion stands in the bar.
    #[must_use]
    pub fn chosen(&self) -> Option<usize> {
        match self.source()? {
            Source::Suggestions(index) => Some(index),
            Source::Earlier(_) => None,
        }
    }

    fn source(&self) -> Option<Source> {
        self.picked.as_ref().map(|picked| picked.from)
    }
}

impl AppState {
    /// What could complete the command that was typed.
    #[must_use]
    pub fn command_suggestions(&self) -> Vec<Suggestion> {
        let recent = &self.settings.recent_locations;
        let places: Vec<String> = recent.iter().map(|place| place.name.clone()).collect();
        commands::suggestions(self.command_bar.typed(), &places)
    }

    pub(super) fn go_through_suggestions(&mut self, forward: bool) {
        let suggestions = self.command_suggestions();
        self.command_bar.go_through(&suggestions, forward);
    }

    /// The theme that was set, or the one to have a look at.
    #[must_use]
    pub fn theme_on_screen(&self) -> ThemeArg {
        let bar = &self.command_bar;
        if bar.open
            && bar.chosen().is_some()
            && let Ok(CommandAction::Set(Setting::Theme(theme))) =
                commands::parse_command_action(&bar.buffer)
        {
            return theme;
        }
        self.settings.theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::state_test_cli;

    fn typing(text: &str) -> AppState {
        let mut state = AppState::new(&state_test_cli());
        state.command_bar.open();
        for ch in text.chars() {
            state.command_bar.push(ch);
        }
        state
    }

    #[test]
    fn tab_goes_through_suggestions_and_around() {
        let mut state = typing("v");
        for line in [":view ", ":volume ", ":view "] {
            state.go_through_suggestions(true);
            assert_eq!(state.command_bar.buffer, line);
        }
        assert_eq!(state.command_suggestions().len(), 2);
        state.go_through_suggestions(false);
        assert_eq!(state.command_bar.chosen(), Some(1));
        for ch in " 6".chars() {
            state.command_bar.push(ch);
        }
        assert_eq!(state.command_bar.buffer, ":volume 6");
        assert_eq!(state.command_bar.chosen(), None);
    }

    #[test]
    fn a_single_suggestion_leads_to_its_values() {
        let mut state = typing("un");
        state.go_through_suggestions(true);
        assert_eq!(state.command_bar.buffer, ":units ");
        state.go_through_suggestions(true);
        assert_eq!(state.command_bar.buffer, ":units celsius");
        let mut state = typing("nothing");
        state.go_through_suggestions(true);
        state.go_through_suggestions(false);
        assert_eq!(state.command_bar.buffer, ":nothing");
    }

    #[test]
    fn arrows_go_through_earlier_commands_and_back() {
        let mut state = typing("");
        for command in [":units c", ":refresh", ":units c"] {
            state.command_bar.buffer = command.to_string();
            state.command_bar.remember();
        }
        state.command_bar.open();
        state.command_bar.push('x');
        let mut line = |back| {
            state.command_bar.go_through_earlier(back);
            state.command_bar.buffer.clone()
        };
        assert_eq!(line(true), ":units c");
        assert_eq!(line(true), ":refresh");
        assert_eq!(line(true), ":refresh", "there is nothing before it");
        assert_eq!(line(false), ":units c");
        assert_eq!(line(false), ":x");
        assert_eq!(line(false), ":x");
    }

    #[test]
    fn it_forgets_the_oldest_commands() {
        let mut bar = CommandBarState::default();
        for number in 0..60 {
            bar.buffer = format!(":volume {number}");
            bar.remember();
        }
        assert_eq!(bar.earlier.len(), REMEMBERED);
        assert_eq!(bar.earlier[0], ":volume 10");
    }

    #[test]
    fn deleting_goes_by_character_word_and_line() {
        let mut bar = typing("city New York").command_bar;
        bar.delete();
        assert_eq!(bar.buffer, ":city New Yor");
        bar.delete_word();
        assert_eq!(bar.buffer, ":city New ");
        bar.delete_word();
        bar.delete_word();
        assert_eq!(bar.buffer, ":");
        bar.push('x');
        bar.delete_all();
        assert_eq!(bar.buffer, ":");
        bar.delete();
        assert!(!bar.open);
    }

    #[test]
    fn a_theme_shows_itself_before_it_is_set() {
        let mut state = typing("theme nord");
        assert_eq!(state.theme_on_screen(), ThemeArg::Auto);
        state.command_bar.delete();
        state.command_bar.delete();
        for _ in 0..names_with(&state, "no") {
            state.go_through_suggestions(true);
            if state.command_bar.buffer.ends_with("nord") {
                break;
            }
        }
        assert_eq!(state.theme_on_screen(), ThemeArg::Nord);
        state.command_bar.close();
        assert_eq!(state.theme_on_screen(), ThemeArg::Auto);
    }

    fn names_with(state: &AppState, text: &str) -> usize {
        let all = state.command_suggestions();
        all.iter().filter(|it| it.label.contains(text)).count()
    }
}
