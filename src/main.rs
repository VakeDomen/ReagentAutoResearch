mod agent;
mod config;
mod tui;

use agent::types::{AgentCommand, ResearchMode};
use color_eyre::eyre::Result;
use config::AppConfig;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::time::Duration;
use tokio::sync::mpsc;
use tui::app::{App, ExecutionTarget, Screen};
use tui::event::{Event, EventLoop, Key};
use tui::screens::config_screen::ConfigScreen;
use tui::screens::docker_confirm::DockerConfirmScreen;
use tui::screens::mode_select::ModeSelectScreen;
use tui::screens::research_session::ResearchSessionScreen;

#[tokio::main]
async fn main() -> Result<()> {
    let panic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let _ = disable_raw_mode();
        let _ = execute!(std::io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        panic_hook(panic);
        std::process::exit(1);
    }));

    color_eyre::install()?;

    // Log to file instead of stdout to avoid corrupting the TUI
    let log_dir = AppConfig::config_path()
        .parent()
        .unwrap_or(&std::path::PathBuf::from("."))
        .to_owned();
    std::fs::create_dir_all(&log_dir).ok();
    let log_file =
        std::fs::File::create(log_dir.join("research.log")).expect("Failed to create log file");
    let log_writer = std::sync::Mutex::new(log_file);

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(log_writer)
        .with_ansi(false)
        .init();

    // Initialize terminal
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Load config
    let config = AppConfig::load();
    let mut app = App::new(config);

    // Event loop
    let mut event_loop = EventLoop::new(Duration::from_millis(16));

    // Screens
    let mut mode_select = ModeSelectScreen::new();
    let mut config_screen: Option<ConfigScreen> = None;
    let mut research_session: Option<ResearchSessionScreen> = None;
    let mut agent_runner: Option<agent::AgentRunner> = None;
    let mut agent_message_tx: Option<mpsc::Sender<crate::agent::types::AgentMessage>> = None;
    let mut docker_confirm: Option<DockerConfirmScreen> = None;

    let result = run_app(
        &mut terminal,
        &mut event_loop,
        &mut app,
        &mut mode_select,
        &mut config_screen,
        &mut research_session,
        &mut agent_runner,
        &mut agent_message_tx,
        &mut docker_confirm,
    )
    .await;

    // Cleanup
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        tracing::error!("Application error: {e:?}");
    }

    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    event_loop: &mut EventLoop,
    app: &mut App,
    mode_select: &mut ModeSelectScreen,
    config_screen: &mut Option<ConfigScreen>,
    research_session: &mut Option<ResearchSessionScreen>,
    agent_runner: &mut Option<agent::AgentRunner>,
    agent_message_tx: &mut Option<mpsc::Sender<crate::agent::types::AgentMessage>>,
    docker_confirm: &mut Option<DockerConfirmScreen>,
) -> Result<()> {
    loop {
        // Drain agent messages from the session's receiver (non-blocking)
        if let Some(session) = research_session.as_mut() {
            if let Some(rx) = &mut session.agent_rx {
                let mut messages = Vec::new();
                while let Ok(msg) = rx.try_recv() {
                    messages.push(msg);
                }
                for msg in messages {
                    session.handle_message(msg);
                }
            }
        }

        terminal.draw(|f| {
            let size = f.area();
            match app.screen {
                Screen::SelectMode => {
                    f.render_widget(&mut *mode_select, size);
                }
                Screen::ConfigScreen => {
                    if let Some(cs) = config_screen.as_ref() {
                        f.render_widget(cs, size);
                    }
                }
                Screen::ResearchSession => {
                    if let Some(rs) = research_session.as_mut() {
                        f.render_widget(rs, size);
                    }
                }
                Screen::DockerConfirm => {
                    // Render the mode select in background
                    f.render_widget(&mut *mode_select, size);
                    // Render confirmation overlay
                    if let Some(dc) = docker_confirm.as_ref() {
                        f.render_widget(dc, size);
                    }
                }
            }
        })?;

        // Handle events
        if let Some(event) = event_loop.next().await {
            match event {
                Event::Key(key) => match app.screen {
                    Screen::SelectMode => handle_mode_select_key(
                        key,
                        app,
                        mode_select,
                        config_screen,
                        research_session,
                        agent_runner,
                        agent_message_tx,
                        docker_confirm,
                    ),
                    Screen::ConfigScreen => {
                        handle_config_key(key, app, config_screen.as_mut().unwrap());
                    }
                    Screen::ResearchSession => {
                        handle_research_key(
                            key,
                            app,
                            research_session.as_mut().unwrap(),
                            agent_runner.as_mut().unwrap(),
                            agent_message_tx,
                            config_screen,
                        )
                        .await;
                    }
                    Screen::DockerConfirm => {
                        handle_docker_confirm_key(
                            key,
                            app,
                            mode_select,
                            research_session,
                            agent_runner,
                            agent_message_tx,
                            docker_confirm,
                        );
                    }
                },
                Event::MouseWheelUp => {
                    if app.screen == Screen::ResearchSession {
                        if let Some(rs) = research_session.as_mut() {
                            rs.scroll_up();
                        }
                    }
                }
                Event::MouseWheelDown => {
                    if app.screen == Screen::ResearchSession {
                        if let Some(rs) = research_session.as_mut() {
                            rs.scroll_down();
                        }
                    }
                }
                Event::Tick => {
                    if let Some(rs) = research_session.as_mut() {
                        rs.tick();
                    }
                }
                Event::Resize(_, _) => {}
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

fn handle_mode_select_key(
    key: Key,
    app: &mut App,
    mode_select: &mut ModeSelectScreen,
    config_screen: &mut Option<ConfigScreen>,
    _research_session: &mut Option<ResearchSessionScreen>,
    _agent_runner: &mut Option<agent::AgentRunner>,
    _agent_message_tx: &mut Option<mpsc::Sender<crate::agent::types::AgentMessage>>,
    docker_confirm: &mut Option<DockerConfirmScreen>,
) {
    match key {
        Key::Up | Key::Char('k') => mode_select.previous(),
        Key::Down | Key::Char('j') => mode_select.next(),
        Key::Enter => {
            let mode = mode_select.selected_mode();

            // Always show the execution target prompt (sandbox vs host)
            app.previous_screen = Screen::SelectMode;
            app.screen = Screen::DockerConfirm;
            *docker_confirm = Some(DockerConfirmScreen::new());
            app.selected_mode = Some(mode);
        }
        Key::F(1) => {
            app.previous_screen = app.screen.clone();
            app.screen = Screen::ConfigScreen;
            *config_screen = Some(ConfigScreen::new(app.config.clone()));
        }
        Key::Char('q') | Key::Esc => {
            app.should_quit = true;
        }
        _ => {}
    }
}

fn handle_docker_confirm_key(
    key: Key,
    app: &mut App,
    _mode_select: &mut ModeSelectScreen,
    research_session: &mut Option<ResearchSessionScreen>,
    agent_runner: &mut Option<agent::AgentRunner>,
    agent_message_tx: &mut Option<mpsc::Sender<crate::agent::types::AgentMessage>>,
    docker_confirm: &mut Option<DockerConfirmScreen>,
) {
    match key {
        Key::Up | Key::Char('k') => {
            if let Some(dc) = docker_confirm.as_mut() {
                dc.previous();
            }
        }
        Key::Down | Key::Char('j') => {
            if let Some(dc) = docker_confirm.as_mut() {
                dc.next();
            }
        }
        Key::Enter => {
            let execution_target = if let Some(dc) = docker_confirm.as_mut() {
                dc.confirm()
            } else {
                ExecutionTarget::Host
            };
            app.execution_target = Some(execution_target);
            app.docker_confirmed = true;

            let mode = app.selected_mode.clone().unwrap_or(ResearchMode::General);

            // If the user chose Sandbox, override the mode to DockerSandbox
            let actual_mode = if execution_target == ExecutionTarget::Sandbox {
                ResearchMode::DockerSandbox
            } else {
                mode
            };

            app.selected_mode = Some(actual_mode.clone());
            app.screen = Screen::ResearchSession;

            let (tx, rx) = mpsc::channel(256);

            let mut session = ResearchSessionScreen::new(actual_mode.clone(), app.config.ui.scroll_step);
            session.agent_rx = Some(rx);
            *research_session = Some(session);
            *agent_message_tx = Some(tx);

            *agent_runner = Some(agent::AgentRunner::new(app.config.clone()));
        }
        Key::Esc => {
            // User cancelled — go back to mode select
            app.screen = Screen::SelectMode;
            *docker_confirm = None;
            app.execution_target = None;
        }
        _ => {}
    }
}

fn handle_config_key(key: Key, app: &mut App, cs: &mut ConfigScreen) {
    match key {
        Key::Up => cs.previous(),
        Key::Down => cs.next(),
        Key::Left => cs.cursor_left(),
        Key::Right => cs.cursor_right(),
        Key::Enter => cs.toggle_edit(),
        Key::Char(c) => cs.insert_char(c),
        Key::Backspace => cs.delete_char(),
        Key::Ctrl('s') => {
            cs.apply_config();
            app.config = cs.config.clone();
        }
        Key::Esc => {
            app.screen = app.previous_screen.clone();
        }
        _ => {}
    }
}

async fn handle_research_key(
    key: Key,
    app: &mut App,
    rs: &mut ResearchSessionScreen,
    runner: &mut agent::AgentRunner,
    agent_message_tx: &mut Option<mpsc::Sender<crate::agent::types::AgentMessage>>,
    config_screen: &mut Option<ConfigScreen>,
) {
    match key {
        Key::Up => rs.scroll_up(),
        Key::Down => rs.scroll_down(),
        Key::PageUp => rs.scroll_page_up(),
        Key::PageDown => rs.scroll_page_down(),
        Key::Left => rs.cursor_left(),
        Key::Right => rs.cursor_right(),
        Key::Char(c) => rs.insert_char(c),
        Key::Backspace => rs.delete_char(),
        Key::Enter => {
            if !rs.is_running {
                if let Some(prompt) = rs.get_prompt() {
                    rs.is_running = true;
                    rs.status_text = "Running...".to_string();
                    let mode = app.selected_mode.clone().unwrap_or(ResearchMode::General);
                    let message_tx = agent_message_tx.clone().unwrap();
                    runner
                        .send_command(AgentCommand::Start {
                            mode,
                            prompt,
                            system_prompt: None,
                            message_tx,
                        })
                        .await;
                }
            }
        }
        Key::Esc => {
            app.screen = Screen::SelectMode;
            runner.send_command(AgentCommand::Cancel).await;
            *rs = ResearchSessionScreen::new(rs.mode.clone(), app.config.ui.scroll_step);
        }
        Key::F(1) => {
            app.previous_screen = Screen::ResearchSession;
            app.screen = Screen::ConfigScreen;
            *config_screen = Some(ConfigScreen::new(app.config.clone()));
        }
        _ => {}
    }
}
