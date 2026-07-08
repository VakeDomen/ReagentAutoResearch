use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, Paragraph, Widget, Wrap},
};

/// A confirmation screen that warns the user about Docker sandbox mode.
pub struct DockerConfirmScreen {
    pub confirmed: bool,
    pub cancelled: bool,
}

impl DockerConfirmScreen {
    pub fn new() -> Self {
        Self {
            confirmed: false,
            cancelled: false,
        }
    }

    /// Returns true if the user confirmed.
    pub fn confirm(&mut self) -> bool {
        self.confirmed = true;
        true
    }

    /// Returns true if the user cancelled.
    pub fn cancel(&mut self) -> bool {
        self.cancelled = true;
        false
    }
}

impl Widget for &DockerConfirmScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Clear the area with a semi-transparent overlay
        Clear.render(area, buf);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(2),
                Constraint::Min(3),
                Constraint::Length(5),
            ])
            .margin(4)
            .split(area);

        // Warning title
        let title = Paragraph::new(Line::from(vec![
            Span::styled("⚠️  ", Style::default().fg(Color::Yellow)),
            Span::styled(
                "DOCKER SANDBOX MODE",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("  ⚠️", Style::default().fg(Color::Yellow)),
        ]))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow)),
        );
        title.render(chunks[0], buf);

        // Separator
        let separator = Paragraph::new(Line::from(""));
        separator.render(chunks[1], buf);

        // Warning body
        let warning_text = Text::from(vec![
            Line::from(Span::styled(
                "You are about to launch the agent inside a Docker container.",
                Style::default().fg(Color::White),
            )),
            Line::from(Span::styled("", Style::default())),
            Line::from(vec![
                Span::styled("• ", Style::default().fg(Color::Red)),
                Span::styled(
                    "The current project directory will be volume-mounted into the container.",
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("• ", Style::default().fg(Color::Red)),
                Span::styled(
                    "The agent will have FULL ROOT ACCESS inside the container.",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("• ", Style::default().fg(Color::Red)),
                Span::styled(
                    "The agent can modify, create, or delete ANY file in the project directory.",
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("• ", Style::default().fg(Color::Red)),
                Span::styled(
                    "The agent can install packages, run servers, and access the internet.",
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(Span::styled("", Style::default())),
            Line::from(Span::styled(
                "Only proceed if you trust the agent and understand the risks.",
                Style::default()
                    .fg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            )),
        ]);

        let body = Paragraph::new(warning_text)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(" WARNING ")
                    .title_style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            )
            .wrap(Wrap { trim: false });
        body.render(chunks[2], buf);

        // Footer with instructions
        let footer_text = Text::from(vec![
            Line::from(Span::styled(
                "Press ENTER to confirm and proceed",
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "Press ESC to cancel",
                Style::default().fg(Color::DarkGray),
            )),
        ]);

        let footer = Paragraph::new(footer_text)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray)),
            );
        footer.render(chunks[3], buf);
    }
}
