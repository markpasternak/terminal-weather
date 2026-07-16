#![allow(clippy::missing_errors_doc, clippy::wildcard_imports)]

pub mod app;
pub mod cli;
pub mod data;
pub mod domain;
mod one_shot;
pub mod resilience;
#[cfg(test)]
mod test_support;
pub mod ui;
pub mod update;

use std::io::{self, IsTerminal, Stdout};

use anyhow::Result;
use app::events::{AppEvent, spawn_input_task};
use app::state::{AppMode, AppState};
use cli::Cli;
use crossterm::{
    event::DisableMouseCapture,
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use futures::StreamExt;
use ratatui::{Terminal, backend::CrosstermBackend};
use tokio::sync::mpsc;

pub async fn run(cli: Cli) -> Result<()> {
    if let Some(shell) = cli.completions {
        print_completions(shell);
        return Ok(());
    }
    if cli.config_path {
        return print_config_path();
    }
    if cli.one_shot {
        return one_shot::run(&cli).await;
    }
    let mut terminal = setup_terminal()?;
    let result = run_inner(&mut terminal, cli).await;
    restore_terminal(&mut terminal)?;
    result
}

fn print_completions(shell: clap_complete::Shell) {
    use clap::CommandFactory;

    let mut command = Cli::command();
    let name = command.get_name().to_string();
    clap_complete::generate(shell, &mut command, name, &mut io::stdout());
}

fn print_config_path() -> Result<()> {
    match app::settings::settings_path() {
        Some(path) => {
            println!("{}", path.display());
            Ok(())
        }
        None => {
            anyhow::bail!("No settings path available. Set TERMINAL_WEATHER_CONFIG_DIR or HOME.")
        }
    }
}

async fn run_inner(terminal: &mut Terminal<CrosstermBackend<Stdout>>, cli: Cli) -> Result<()> {
    let (tx, mut rx) = mpsc::channel::<AppEvent>(256);
    let input_stream = spawn_input_task();
    tokio::pin!(input_stream);
    let mut app = AppState::new(&cli);

    tx.send(AppEvent::Bootstrap).await?;

    while app.running {
        tokio::select! {
            maybe_input = input_stream.next() => {
                handle_input_event(&mut app, maybe_input, &tx, &cli).await?;
            }
            maybe_event = rx.recv() => {
                handle_app_event(terminal, &mut app, maybe_event, &tx, &cli).await?;
            }
        }

        app.viewport_width = terminal.size()?.width;
        terminal.draw(|frame| ui::render(frame, &app, &cli))?;

        if app.mode == AppMode::Quit {
            app.running = false;
        }
    }

    Ok(())
}

async fn handle_input_event(
    app: &mut AppState,
    maybe_input: Option<crossterm::event::Event>,
    tx: &mpsc::Sender<AppEvent>,
    cli: &Cli,
) -> Result<()> {
    if let Some(input) = maybe_input {
        app.handle_event(AppEvent::Input(input), tx, cli).await?;
    }
    Ok(())
}

async fn handle_app_event(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut AppState,
    maybe_event: Option<AppEvent>,
    tx: &mpsc::Sender<AppEvent>,
    cli: &Cli,
) -> Result<()> {
    if let Some(event) = maybe_event {
        if matches!(event, AppEvent::ForceRedraw) {
            terminal.clear()?;
        }
        app.handle_event(event, tx, cli).await?;
    }
    Ok(())
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>> {
    if !io::stdout().is_terminal() {
        anyhow::bail!(
            "terminal-weather requires an interactive TTY. Run it in a terminal, or use --one-shot for scriptable output."
        );
    }
    install_panic_hook();
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn install_panic_hook() {
    let existing = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
        existing(panic);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_terminal_errors_when_stdout_is_not_a_tty() {
        let err = setup_terminal().expect_err("tests should not have interactive stdout");
        assert!(format!("{err}").contains("interactive TTY"));
    }

    #[tokio::test]
    async fn handle_input_event_updates_viewport_on_resize_and_accepts_none() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        let cli = crate::test_support::state_test_cli();
        let (tx, _rx) = mpsc::channel(4);

        handle_input_event(
            &mut state,
            Some(crossterm::event::Event::Resize(123, 40)),
            &tx,
            &cli,
        )
        .await
        .expect("resize input should be handled");
        assert_eq!(state.viewport_width, 123);

        handle_input_event(&mut state, None, &tx, &cli)
            .await
            .expect("none input should be a no-op");
    }

    #[tokio::test]
    async fn run_errors_without_tty_in_interactive_mode() {
        let cli = crate::test_support::state_test_cli();
        let err = run(cli)
            .await
            .expect_err("interactive run should fail without tty");
        assert!(format!("{err}").contains("interactive TTY"));
    }
}
