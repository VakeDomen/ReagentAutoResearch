use crate::agent::types::ResearchMode;
use crate::config::AppConfig;

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    SelectMode,
    ConfigScreen,
    ResearchSession,
    DockerConfirm,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExecutionTarget {
    /// Run the agent directly on the host machine.
    Host,
    /// Run the agent inside a Docker sandbox container.
    Sandbox,
}

pub struct App {
    pub screen: Screen,
    pub previous_screen: Screen,
    pub config: AppConfig,
    pub selected_mode: Option<ResearchMode>,
    pub should_quit: bool,
    /// Whether the user has confirmed the Docker sandbox warning.
    pub docker_confirmed: bool,
    /// The execution target chosen by the user (Host or Sandbox).
    pub execution_target: Option<ExecutionTarget>,
}

impl App {
    pub fn new(config: AppConfig) -> Self {
        Self {
            screen: Screen::SelectMode,
            previous_screen: Screen::SelectMode,
            config,
            selected_mode: None,
            should_quit: false,
            docker_confirmed: false,
            execution_target: None,
        }
    }
}
