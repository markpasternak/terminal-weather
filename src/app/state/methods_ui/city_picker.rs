use crate::app::settings::RECENT_LOCATIONS_MAX;
use crate::app::state::input::is_city_char;
use crate::app::state::{AppEvent, AppMode, AppState, LocationKey, RecentLocation};
use crate::cli::Cli;
use crate::domain::weather::Location;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

/// Brings back places, together with Ctrl.
const UNDO: KeyCode = KeyCode::Char('z');

/// What a row of the picker does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerRow {
    /// Goes to a recent place, by its index.
    Recent(usize),
    /// Searches for what is typed.
    Search,
    /// Forgets all recent places.
    Clear,
}

pub(crate) fn handle_vertical_nav(selected: &mut usize, max_index: usize, code: KeyCode) -> bool {
    match code {
        KeyCode::Up => {
            if *selected == 0 {
                *selected = max_index;
            } else {
                *selected = selected.saturating_sub(1);
            }
            true
        }
        KeyCode::Down => {
            if *selected >= max_index {
                *selected = 0;
            } else {
                *selected = (*selected + 1).min(max_index);
            }
            true
        }
        _ => false,
    }
}

impl AppState {
    pub(crate) fn handle_city_picker_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) {
        self.city_history_selected = self.city_history_selected.min(self.city_picker_max_index());
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == UNDO {
                self.bring_back_recent_locations();
            }
            return;
        }
        if self.handle_city_picker_nav_key(key.code, tx, cli) {
            return;
        }
        match key.code {
            KeyCode::Backspace => {
                self.city_query.pop();
                self.city_query_changed();
            }
            KeyCode::Delete => self.remove_selected_place(),
            KeyCode::Char(ch) => self.type_into_city_picker(key, ch, tx),
            _ => {}
        }
    }

    /// A digit at the start goes to a place. Elsewhere it is part of a name or a
    /// postal code.
    fn type_into_city_picker(&mut self, key: KeyEvent, ch: char, tx: &mpsc::Sender<AppEvent>) {
        let digit = ch.to_digit(10).filter(|_| self.city_query.is_empty());
        let index = digit.and_then(|digit| (digit as usize).checked_sub(1));
        match index.filter(|index| *index < self.settings.recent_locations.len()) {
            Some(index) => self.select_recent_city_by_index(tx, index),
            None => self.push_city_query_char(key, ch),
        }
    }

    pub(crate) fn handle_city_picker_nav_key(
        &mut self,
        code: KeyCode,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> bool {
        let max_index = self.city_picker_max_index();
        if handle_vertical_nav(&mut self.city_history_selected, max_index, code) {
            return true;
        }
        match code {
            KeyCode::Esc => {
                self.city_picker_open = false;
                self.city_status = None;
                true
            }
            KeyCode::Enter => {
                self.submit_city_picker(tx, cli);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn select_recent_city_by_index(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        index: usize,
    ) {
        if let Some(saved) = self.settings.recent_locations.get(index).cloned() {
            self.switch_to_location(tx, saved.to_location());
        }
    }

    pub(crate) fn submit_city_picker(&mut self, tx: &mpsc::Sender<AppEvent>, cli: &Cli) {
        match self.city_picker_rows().get(self.city_history_selected) {
            Some(PickerRow::Recent(index)) => self.select_recent_city_by_index(tx, *index),
            Some(PickerRow::Search) => {
                let query = self.city_query.trim().to_string();
                self.city_status = Some(format!("Searching {query}..."));
                self.start_city_search(tx, query, cli.country_code.clone());
            }
            Some(PickerRow::Clear) => self.clear_recent_locations(),
            None => {}
        }
    }

    pub(crate) fn push_city_query_char(&mut self, key: KeyEvent, ch: char) {
        if !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::SUPER)
            && is_city_char(ch)
            && self.city_query.chars().count() < 50
        {
            self.city_query.push(ch);
            self.city_query_changed();
        }
    }

    fn city_query_changed(&mut self) {
        self.city_history_selected = 0;
        self.city_status = None;
    }

    pub(crate) fn push_recent_location(&mut self, location: &Location) {
        let entry = RecentLocation::from_location(location);
        self.settings
            .recent_locations
            .retain(|existing| !existing.same_place(&entry));
        self.settings.recent_locations.insert(0, entry);
        // Bringing back an older list would lose this place.
        self.forgotten_locations.clear();
        self.settings
            .recent_locations
            .truncate(RECENT_LOCATIONS_MAX);
        self.city_history_selected = self
            .city_history_selected
            .min(self.settings.recent_locations.len().saturating_sub(1));
    }

    pub(crate) fn clear_recent_locations(&mut self) {
        if self.settings.recent_locations.is_empty() {
            self.city_status = Some("No recent places to clear".to_string());
            self.city_history_selected = 0;
            return;
        }
        self.remember_recent_locations();
        self.settings.recent_locations.clear();
        self.city_history_selected = 0;
        self.city_status = Some("Cleared all recent places · Ctrl+Z brings them back".to_string());
        self.persist_settings();
    }

    /// Forgets the selected place.
    fn remove_selected_place(&mut self) {
        let rows = self.city_picker_rows();
        let Some(PickerRow::Recent(index)) = rows.get(self.city_history_selected) else {
            self.city_status = Some("Pick a place to remove it".to_string());
            return;
        };
        self.remember_recent_locations();
        let place = self.settings.recent_locations.remove(*index);
        self.city_history_selected = self.city_history_selected.min(rows.len().saturating_sub(3));
        self.city_status = Some(format!("Removed {} · Ctrl+Z brings it back", place.name));
        self.persist_settings();
    }

    fn remember_recent_locations(&mut self) {
        let list = self.settings.recent_locations.clone();
        self.forgotten_locations.push(list);
    }

    fn bring_back_recent_locations(&mut self) {
        if let Some(list) = self.forgotten_locations.pop() {
            self.settings.recent_locations = list;
            self.city_status = Some("Brought back your recent places".to_string());
            self.persist_settings();
        } else {
            self.city_status = Some("There is nothing to bring back".to_string());
        }
    }

    /// The rows of the picker: recent places that fit what is typed, and what
    /// else there is to do.
    pub(crate) fn city_picker_rows(&self) -> Vec<PickerRow> {
        let query = plain(self.city_query.trim());
        let recent = self.settings.recent_locations.iter().enumerate();
        let mut rows: Vec<PickerRow> = recent
            .filter(|(_, place)| fits(place, &query))
            .map(|(index, _)| PickerRow::Recent(index))
            .collect();
        if !query.is_empty() {
            rows.push(PickerRow::Search);
        } else if !rows.is_empty() {
            rows.push(PickerRow::Clear);
        }
        rows
    }

    pub(crate) fn city_picker_max_index(&self) -> usize {
        self.city_picker_rows().len().saturating_sub(1)
    }

    pub(crate) fn switch_to_location(&mut self, tx: &mpsc::Sender<AppEvent>, location: Location) {
        let previous_location = self
            .selected_location
            .as_ref()
            .map(crate::domain::weather::Location::display_name);
        let next_location = location.display_name();
        self.selected_location = Some(location.clone());
        self.pending_locations.clear();
        self.auto_locate_failed = false;
        if previous_location.as_deref() != Some(next_location.as_str()) {
            self.begin_transition(crate::ui::animation::SceneTransitionState::city_switch(
                self.motion_mode,
            ));
        }
        self.last_render_signature = Some(self.render_signature());

        let key: LocationKey = (&location).into();
        if let Some(bundle) = self.forecast_cache.get(&key).cloned() {
            let is_old = chrono::Utc::now() - bundle.fetched_at > chrono::Duration::minutes(10);
            self.city_picker_open = false;
            self.city_status = None;
            self.cancel_lookup();
            self.handle_fetch_succeeded(bundle);
            if is_old {
                self.handle_fetch_started();
                self.fetch_forecast(tx, location);
            }
            return;
        }

        self.mode = AppMode::Loading;
        self.fetch_in_flight = true;
        self.city_status = Some(format!("Switching to {}", location.display_name()));
        self.fetch_forecast(tx, location);
    }

    pub(crate) fn start_city_search(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        city: String,
        country_code: Option<String>,
    ) {
        self.pending_locations.clear();
        self.mode = AppMode::Loading;
        self.fetch_in_flight = true;
        self.loading_message = format!("Searching {city}...");
        self.refresh_meta.last_attempt = Some(chrono::Utc::now());

        self.start_city_lookup(tx, city, country_code);
    }
}

/// Whether each word of the query starts a word in the name or the region of a
/// place.
fn fits(place: &RecentLocation, query: &str) -> bool {
    let parts = [
        Some(place.name.as_str()),
        place.admin1.as_deref(),
        place.country.as_deref(),
    ];
    let text = plain(&parts.into_iter().flatten().collect::<Vec<_>>().join(" "));
    let starts_a_word = |start: &str| text.split_whitespace().any(|word| word.starts_with(start));
    query.split_whitespace().all(starts_a_word)
}

/// Letters that also match without their marks.
const MARKED: [(char, &str); 9] = [
    ('a', "àáâãäåā"),
    ('c', "çćč"),
    ('e', "èéêëēę"),
    ('i', "ìíîïī"),
    ('l', "ł"),
    ('n', "ñńň"),
    ('o', "òóôõöøō"),
    ('s', "śš"),
    ('u', "ùúûüū"),
];

/// Text in small letters, without marks and punctuation.
fn plain(text: &str) -> String {
    let letter = |ch: char| {
        let is_marked = |(_, marked): &&(char, &str)| marked.contains(ch);
        MARKED
            .iter()
            .find(is_marked)
            .map_or(ch, |(plain, _)| *plain)
    };
    text.to_lowercase()
        .replace(|ch: char| !ch.is_alphanumeric(), " ")
        .chars()
        .map(letter)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{state_test_cli, stockholm_location};

    fn picker(names: &[&str]) -> AppState {
        let mut state = AppState::new(&state_test_cli());
        state.city_picker_open = true;
        state.settings.recent_locations = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let mut location = stockholm_location();
                location.name = (*name).to_string();
                location.latitude -= f64::from(u8::try_from(index).unwrap_or(0));
                RecentLocation::from_location(&location)
            })
            .collect();
        state
    }

    fn press(state: &mut AppState, code: KeyCode, modifiers: KeyModifiers) {
        let (tx, _rx) = mpsc::channel(2);
        state.handle_city_picker_key(KeyEvent::new(code, modifiers), &tx, &state_test_cli());
    }

    fn write(state: &mut AppState, text: &str) {
        for ch in text.chars() {
            press(state, KeyCode::Char(ch), KeyModifiers::NONE);
        }
    }

    fn names(state: &AppState) -> Vec<&str> {
        let recent = &state.settings.recent_locations;
        recent.iter().map(|place| place.name.as_str()).collect()
    }

    #[test]
    fn typing_narrows_the_list_and_offers_a_search() {
        let mut state = picker(&["Oslo", "Malmö", "New York"]);
        assert_eq!(state.city_picker_rows().len(), 4);
        write(&mut state, "malmo");
        let rows = [PickerRow::Recent(1), PickerRow::Search];
        assert_eq!(state.city_picker_rows(), rows);
        write(&mut state, "x");
        assert_eq!(state.city_picker_rows(), [PickerRow::Search]);
        state.city_query = "york swe".to_string();
        assert_eq!(state.city_picker_rows()[0], PickerRow::Recent(2));
    }

    #[test]
    fn delete_removes_one_place_and_can_be_undone() {
        let mut state = picker(&["Oslo", "Malmö", "Paris"]);
        state.city_history_selected = 2;
        press(&mut state, KeyCode::Delete, KeyModifiers::NONE);
        assert_eq!(names(&state), ["Oslo", "Malmö"]);
        assert_eq!(state.city_history_selected, 1, "it stays on a place");
        press(&mut state, KeyCode::Delete, KeyModifiers::NONE);
        press(&mut state, UNDO, KeyModifiers::CONTROL);
        press(&mut state, UNDO, KeyModifiers::CONTROL);
        assert_eq!(names(&state), ["Oslo", "Malmö", "Paris"]);
        press(&mut state, UNDO, KeyModifiers::CONTROL);
        assert_eq!(names(&state).len(), 3);
    }

    #[test]
    fn delete_never_clears_the_list() {
        let mut state = picker(&["Oslo"]);
        state.city_history_selected = 1;
        press(&mut state, KeyCode::Delete, KeyModifiers::NONE);
        assert_eq!(names(&state), ["Oslo"]);
    }

    #[test]
    fn a_cleared_list_comes_back_until_there_is_a_new_place() {
        let mut state = picker(&["Oslo", "Malmö"]);
        state.clear_recent_locations();
        press(&mut state, UNDO, KeyModifiers::CONTROL);
        assert_eq!(names(&state).len(), 2);
        state.clear_recent_locations();
        state.push_recent_location(&stockholm_location());
        press(&mut state, UNDO, KeyModifiers::CONTROL);
        assert_eq!(names(&state), ["Stockholm"]);
    }

    #[tokio::test]
    async fn digits_go_to_a_place_only_while_nothing_is_typed() {
        let mut state = picker(&["Oslo", "Malmö"]);
        write(&mut state, "o1");
        assert_eq!(
            (state.city_query.as_str(), state.selected_location.is_none()),
            ("o1", true)
        );
        state.city_query.clear();
        write(&mut state, "2");
        let place = state.selected_location.expect("a place");
        assert_eq!(place.name, "Malmö");
    }
}
