use crate::agent::types::ResearchMode;
use crate::config::AppConfig;

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    SelectMode,
    ConfigScreen,
    ResearchSession,
    DockerConfirm,
}

pub struct App {
    pub screen: Screen,
    pub previous_screen: Screen,
    pub config: AppConfig,
    pub selected_mode: Option<ResearchMode>,
    pub should_quit: bool,
    /// Whether the user has confirmed the Docker sandbox warning.
    pub docker_confirmed: bool,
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
        }
    }
}
