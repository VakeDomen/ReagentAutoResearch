use crate::agent::types::ResearchMode;
use crate::tui::widgets::mode_list::ModeList;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Widget},
};

pub struct ModeSelectScreen {
    pub selected_index: usize,
    pub modes: Vec<(String, String)>,
}

impl ModeSelectScreen {
    pub fn new() -> Self {
        let modes = ResearchMode::all()
            .into_iter()
            .map(|m| (m.label().to_string(), m.description().to_string()))
            .collect();
        Self {
            selected_index: 0,
            modes,
        }
    }

    pub fn previous(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);
    }

    pub fn next(&mut self) {
        self.selected_index = (self.selected_index + 1) % self.modes.len();
    }

    pub fn selected_mode(&self) -> ResearchMode {
        ResearchMode::all()[self.selected_index].clone()
    }
}

impl Widget for &mut ModeSelectScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(1),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new(Line::from(" Reagent Auto Research "))
            .style(Style::default().fg(Color::Cyan).bg(Color::Rgb(30, 30, 40)))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan)),
            );
        title.render(chunks[0], buf);

        let items: Vec<(&str, &str)> = self
            .modes
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_str()))
            .collect();

        let mut mode_list = ModeList {
            items: &items,
            title: " Select Research Mode ",
            selected: Some(self.selected_index),
        };
        mode_list.render(chunks[1], buf);

        let footer = Paragraph::new(Line::from(
            " ↑/↓ Navigate  |  Enter Select  |  F1 Config  |  q Quit",
        ))
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL));
        footer.render(chunks[2], buf);
    }
}
