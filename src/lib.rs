#![allow(clippy::missing_errors_doc, clippy::wildcard_imports)]

pub mod app;
pub mod cli;
pub mod data;
pub mod domain;
mod one_shot;
pub mod resilience;
pub mod sound;
mod terminal_check;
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
    event::{DisableMouseCapture, Event},
    execute, queue,
    terminal::{
        BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
        disable_raw_mode, enable_raw_mode,
    },
};
use futures::{Stream, StreamExt};
use ratatui::{Terminal, backend::CrosstermBackend};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep_until},
};

/// Upper bound on events handled between two frames, so a flood of input can
/// never starve drawing.
const MAX_EVENTS_PER_FRAME: usize = 64;

pub async fn run(cli: Cli) -> Result<()> {
    if let Some(shell) = cli.completions {
        print_completions(shell);
        return Ok(());
    }
    if cli.config_path {
        return print_config_path();
    }
    if cli.check {
        return terminal_check::run(&cli);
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
    app.handle_event(AppEvent::Bootstrap, &tx, &cli).await?;

    let mut last_tick = Instant::now();
    while app.running {
        let next_tick = last_tick + app.frame_interval(cli.fps);
        tokio::select! {
            maybe_input = input_stream.next() => {
                handle_input_event(&mut app, maybe_input, &tx, &cli).await?;
            }
            maybe_event = rx.recv() => {
                handle_app_event(terminal, &mut app, maybe_event, &tx, &cli).await?;
            }
            () = sleep_until(next_tick) => {
                last_tick = Instant::now();
                app.handle_event(AppEvent::TickFrame, &tx, &cli).await?;
            }
        }
        drain_ready_input(&mut app, &mut input_stream, &tx, &cli).await?;
        draw_frame(terminal, &mut app, &cli)?;
        app.running = app.mode != AppMode::Quit;
    }

    Ok(())
}

/// Handles input that is already waiting, so held keys and pasted text cost one
/// frame instead of one frame per key.
async fn drain_ready_input<S>(
    app: &mut AppState,
    input_stream: &mut S,
    tx: &mpsc::Sender<AppEvent>,
    cli: &Cli,
) -> Result<()>
where
    S: Stream<Item = Event> + Unpin,
{
    for _ in 0..MAX_EVENTS_PER_FRAME {
        if app.mode == AppMode::Quit {
            break;
        }
        // Polls with this task's waker, so input that arrives later still wakes the loop.
        let std::task::Poll::Ready(Some(input)) = futures::poll!(input_stream.next()) else {
            break;
        };
        handle_input_event(app, Some(input), tx, cli).await?;
    }
    Ok(())
}

/// Draws one frame inside a synchronized update, so terminals that support it
/// never show a half-painted screen. Others ignore the markers.
fn draw_frame(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut AppState,
    cli: &Cli,
) -> Result<()> {
    app.viewport_width = terminal.size()?.width;
    queue!(terminal.backend_mut(), BeginSynchronizedUpdate)?;
    let drawn = terminal
        .draw(|frame| ui::render(frame, app, cli))
        .map(|_| ());
    execute!(terminal.backend_mut(), EndSynchronizedUpdate)?;
    Ok(drawn?)
}

async fn handle_input_event(
    app: &mut AppState,
    maybe_input: Option<Event>,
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
    async fn queued_input_is_handled_before_the_next_frame() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        let cli = crate::test_support::state_test_cli();
        let (tx, _rx) = mpsc::channel(4);
        let resizes = (1..=3).map(|step| Event::Resize(100 + step, 40));
        let mut input = futures::stream::iter(resizes).chain(futures::stream::pending());

        drain_ready_input(&mut state, &mut input, &tx, &cli)
            .await
            .expect("queued input should be handled");

        assert_eq!(state.viewport_width, 103);
    }

    #[tokio::test]
    async fn draining_input_is_bounded_and_stops_on_quit() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        let cli = crate::test_support::state_test_cli();
        let (tx, _rx) = mpsc::channel(4);
        let mut width = 0;
        let mut flood = futures::stream::repeat_with(|| {
            width += 1;
            Event::Resize(width, 40)
        });

        drain_ready_input(&mut state, &mut flood, &tx, &cli)
            .await
            .expect("bounded drain");
        assert_eq!(usize::from(state.viewport_width), MAX_EVENTS_PER_FRAME);

        state.mode = AppMode::Quit;
        drain_ready_input(&mut state, &mut flood, &tx, &cli)
            .await
            .expect("no-op after quit");
        assert_eq!(usize::from(state.viewport_width), MAX_EVENTS_PER_FRAME);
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
