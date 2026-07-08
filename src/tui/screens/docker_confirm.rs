use crate::tui::app::ExecutionTarget;
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, Paragraph, Widget, Wrap},
};

/// A confirmation screen that asks the user whether to run in Docker sandbox or on the host machine.
pub struct DockerConfirmScreen {
    pub selected_index: usize, // 0 = Sandbox, 1 = Host
    pub confirmed: bool,
    pub cancelled: bool,
}

impl DockerConfirmScreen {
    pub fn new() -> Self {
        Self {
            selected_index: 0,
            confirmed: false,
            cancelled: false,
        }
    }

    pub fn previous(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);
    }

    pub fn next(&mut self) {
        self.selected_index = (self.selected_index + 1) % 2;
    }

    /// Returns the chosen execution target.
    pub fn confirm(&mut self) -> ExecutionTarget {
        self.confirmed = true;
        if self.selected_index == 0 {
            ExecutionTarget::Sandbox
        } else {
            ExecutionTarget::Host
        }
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
                Constraint::Length(7),
            ])
            .margin(4)
            .split(area);

        // Title
        let title = Paragraph::new(Line::from(vec![
            Span::styled("⚙️  ", Style::default().fg(Color::Cyan)),
            Span::styled(
                "EXECUTION TARGET",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("  ⚙️", Style::default().fg(Color::Cyan)),
        ]))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        );
        title.render(chunks[0], buf);

        // Separator
        let separator = Paragraph::new(Line::from(""));
        separator.render(chunks[1], buf);

        // Choice body
        let sandbox_style = if self.selected_index == 0 {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let host_style = if self.selected_index == 1 {
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let choice_text = Text::from(vec![
            Line::from(Span::styled(
                "How do you want to run this agent?",
                Style::default().fg(Color::White),
            )),
            Line::from(Span::styled("", Style::default())),
            Line::from(vec![
                Span::styled(
                    if self.selected_index == 0 { " ▸ " } else { "   " },
                    sandbox_style,
                ),
                Span::styled(
                    "🐳  Run in Docker Sandbox (isolated container)",
                    sandbox_style,
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • Full root access inside container",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • Project dir mounted at /workspace",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • Can install packages, run servers",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::from(Span::styled("", Style::default())),
            Line::from(vec![
                Span::styled(
                    if self.selected_index == 1 { " ▸ " } else { "   " },
                    host_style,
                ),
                Span::styled(
                    "💻  Run on Host Machine (direct execution)",
                    host_style,
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • Agent runs directly on your system",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • Uses local tools (bash, grep, git, etc.)",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::from(vec![
                Span::styled("    ", Style::default()),
                Span::styled(
                    "   • No Docker required",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
        ]);

        let body = Paragraph::new(choice_text)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(" CHOOSE EXECUTION MODE ")
                    .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            )
            .wrap(Wrap { trim: false });
        body.render(chunks[2], buf);

        // Footer with instructions
        let footer_text = Text::from(vec![
            Line::from(Span::styled(
                "↑/↓  Navigate  |  Enter  Confirm  |  Esc  Cancel",
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(Span::styled(
                if self.selected_index == 0 {
                    "▶  Press Enter to run in Docker Sandbox"
                } else {
                    "▶  Press Enter to run on Host Machine"
                },
                Style::default()
                    .fg(if self.selected_index == 0 {
                        Color::Yellow
                    } else {
                        Color::Green
                    })
                    .add_modifier(Modifier::BOLD),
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
