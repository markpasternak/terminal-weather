use super::{
    super::commands::{CommandAction, Setting, parse_command_action},
    *,
};

type Edit = fn(&mut CommandBarState);

/// The shortcuts with Ctrl that shells have for deleting.
const SHORTCUTS: [(char, Edit); 2] = [
    ('w', CommandBarState::delete_word),
    ('u', CommandBarState::delete_all),
];

impl AppState {
    pub(super) async fn handle_command_bar_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> Result<()> {
        if key.code == KeyCode::Enter {
            self.execute_command_bar(tx, cli).await;
        } else if key.modifiers.contains(KeyModifiers::CONTROL) {
            self.edit_command_bar_by_shortcut(key.code);
        } else {
            self.edit_command_bar(key);
        }
        Ok(())
    }

    fn edit_command_bar(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab => self.go_through_suggestions(true),
            KeyCode::BackTab => self.go_through_suggestions(false),
            KeyCode::Up => self.command_bar.go_through_earlier(true),
            KeyCode::Down => self.command_bar.go_through_earlier(false),
            _ => self.type_into_command_bar(key),
        }
    }

    fn type_into_command_bar(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.command_bar.close(),
            KeyCode::Backspace => self.command_bar.delete(),
            KeyCode::Char(ch) if command_char(key).is_some() => self.command_bar.push(ch),
            _ => {}
        }
    }

    fn edit_command_bar_by_shortcut(&mut self, code: KeyCode) {
        for (key, edit) in SHORTCUTS {
            if code == KeyCode::Char(key) {
                edit(&mut self.command_bar);
            }
        }
    }

    pub(crate) async fn execute_command_bar(&mut self, tx: &mpsc::Sender<AppEvent>, cli: &Cli) {
        let raw = self
            .command_bar
            .buffer
            .trim()
            .trim_start_matches(':')
            .to_string();
        if raw.is_empty() {
            self.command_bar.close();
            return;
        }
        self.command_bar.remember();
        match self.run_command(&raw, tx, cli).await {
            Ok(()) => self.command_bar.close(),
            Err(err) => self.command_bar.parse_error = Some(err),
        }
    }

    async fn run_command(
        &mut self,
        command: &str,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> std::result::Result<(), String> {
        let action = parse_command_action(command)?;
        self.execute_command_action(action, tx, cli).await
    }

    async fn execute_command_action(
        &mut self,
        action: CommandAction,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> std::result::Result<(), String> {
        if self.execute_command_action_async(&action, tx, cli).await? {
            return Ok(());
        }
        self.execute_command_action_sync(action, tx, cli);
        Ok(())
    }

    async fn execute_command_action_async(
        &mut self,
        action: &CommandAction,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> std::result::Result<bool, String> {
        match action {
            CommandAction::Refresh => {
                self.command_action_refresh(tx, cli).await?;
                Ok(true)
            }
            CommandAction::Quit => {
                self.command_action_quit(tx).await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn execute_command_action_sync(
        &mut self,
        action: CommandAction,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) {
        match action {
            CommandAction::City(query) => {
                self.start_city_search(tx, query, cli.country_code.clone());
            }
            CommandAction::FullScreen => self.full_screen.toggle(),
            CommandAction::Set(setting) => self.command_action_set(setting),
            CommandAction::Refresh | CommandAction::Quit => {}
        }
    }

    fn command_action_set(&mut self, setting: Setting) {
        match setting {
            Setting::Units(units) => self.set_units(units),
            Setting::Sound(mode) => self.set_sound(mode),
            Setting::Volume(volume) => self.set_volume(volume),
            Setting::View(mode) => self.settings.hourly_view = mode,
            Setting::Hero(visual) => self.settings.hero_visual = visual,
            Setting::Details(details) => self.settings.details = details,
            Setting::Theme(theme) => self.settings.theme = theme,
        }
        self.apply_runtime_settings();
        self.persist_settings();
    }

    async fn command_action_refresh(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> std::result::Result<(), String> {
        self.start_fetch(tx, cli)
            .await
            .map_err(|err| format!("refresh failed: {err}"))
    }

    async fn command_action_quit(
        &self,
        tx: &mpsc::Sender<AppEvent>,
    ) -> std::result::Result<(), String> {
        tx.send(AppEvent::Quit)
            .await
            .map_err(|err| format!("quit failed: {err}"))
    }
}
