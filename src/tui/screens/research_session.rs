use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use tokio::sync::mpsc;

use crate::agent::types::{AgentMessage, ResearchMode};
use crate::tui::widgets::input_field::InputField;
use crate::tui::widgets::markdown::render_markdown;
use crate::tui::widgets::output_pane::OutputPane;
use crate::tui::widgets::status_bar::StatusBar;

pub struct ResearchSessionScreen {
    pub mode: ResearchMode,
    pub prompt_history: Vec<String>,
    pub output_lines: Vec<Line<'static>>,
    pub output_buffer: String,
    pub input_buffer: String,
    pub input_cursor: usize,
    pub scroll_offset: usize,
    pub auto_scroll: bool,
    pub tokens_used: u64,
    pub steps_completed: usize,
    pub is_running: bool,
    pub tick: u64,
    pub status_text: String,
    pub agent_rx: Option<mpsc::Receiver<AgentMessage>>,
    empty_history: Vec<Line<'static>>,
    empty_output: Vec<Line<'static>>,
}

impl ResearchSessionScreen {
    pub fn new(mode: ResearchMode) -> Self {
        Self {
            mode,
            prompt_history: Vec::new(),
            output_lines: Vec::new(),
            output_buffer: String::new(),
            input_buffer: String::new(),
            input_cursor: 0,
            scroll_offset: 0,
            auto_scroll: true,
            tokens_used: 0,
            steps_completed: 0,
            is_running: false,
            tick: 0,
            status_text: "Ready".to_string(),
            agent_rx: None,
            empty_history: vec![Line::from(Span::styled(
                " No prompts yet",
                Style::default().fg(Color::DarkGray).italic(),
            ))],
            empty_output: vec![Line::from(Span::styled(
                " Output will appear here",
                Style::default().fg(Color::DarkGray).italic(),
            ))],
        }
    }

    pub fn handle_message(&mut self, msg: AgentMessage) {
        match msg {
            AgentMessage::OutputChunk { text } => {
                self.output_buffer.push_str(&text);
                while let Some(pos) = self.output_buffer.find('\n') {
                    let raw_line = self.output_buffer[..pos].to_string();
                    let line = raw_line.trim_end_matches('\r').to_string();
                    let colored = color_line(&line);
                    self.push_output_line(colored);
                    self.output_buffer = self.output_buffer[pos + 1..].to_string();
                }
                if self.auto_scroll {
                    self.scroll_offset = self.output_lines.len().saturating_sub(1);
                }
            }
            AgentMessage::StepStarted { step_number, description } => {
                self.push_output_line(Line::from(
                    Span::styled(
                        format!("> Step {}: {}", step_number, description),
                        Style::default().fg(Color::Yellow).add_modifier(ratatui::style::Modifier::BOLD),
                    ),
                ));
                self.status_text = description;
            }
            AgentMessage::StepCompleted { step_number, result_summary } => {
                self.steps_completed = step_number;
                self.push_output_line(Line::from(
                    Span::styled(
                        format!("[OK] Step {} complete: {}", step_number, result_summary),
                        Style::default().fg(Color::Green),
                    ),
                ));
            }
            AgentMessage::ToolCalled { tool_name, args } => {
                let args_str = serde_json::to_string(&args).unwrap_or_default();
                let truncated = if args_str.len() > 200 {
                    format!("{}...", &args_str[..200])
                } else {
                    args_str
                };
                self.push_output_line(Line::from(
                    Span::styled(
                        format!("[TOOL] {} with {}", tool_name, truncated),
                        Style::default().fg(Color::Cyan).add_modifier(ratatui::style::Modifier::BOLD),
                    ),
                ));
            }
            AgentMessage::ToolResult { tool_name, result } => {
                let truncated = if result.len() > 100 {
                    format!("{}...", &result[..100])
                } else {
                    result.clone()
                };
                self.push_output_line(Line::from(
                    Span::styled(
                        format!("[RESULT] {} returned: {}", tool_name, truncated),
                        Style::default().fg(Color::DarkGray),
                    ),
                ));
            }
            AgentMessage::Completed { response } => {
                if !self.output_buffer.is_empty() {
                    let raw = std::mem::take(&mut self.output_buffer);
                    let colored = color_line(&raw);
                    self.push_output_line(colored);
                }
                self.push_output_line(Line::from(
                    Span::styled(
                        "[DONE] Research Complete",
                        Style::default().fg(Color::Green).bg(Color::Rgb(0, 60, 0)),
                    ),
                ));
                for md_line in render_markdown(&response) {
                    self.push_output_line(md_line);
                }
                self.is_running = false;
                self.status_text = "Complete".to_string();
            }
            AgentMessage::Error { message } => {
                if !self.output_buffer.is_empty() {
                    let raw = std::mem::take(&mut self.output_buffer);
                    let colored = color_line(&raw);
                    self.push_output_line(colored);
                }
                self.push_output_line(Line::from(
                    Span::styled(
                        format!("[ERROR] {}", message),
                        Style::default().fg(Color::Red).add_modifier(ratatui::style::Modifier::BOLD),
                    ),
                ));
                self.is_running = false;
                self.status_text = "Error".to_string();
            }
        }
    }

    fn push_output_line(&mut self, line: Line<'static>) {
        self.output_lines.push(line);
        if self.output_lines.len() > 10000 {
            self.output_lines.remove(0);
        }
    }

    pub fn insert_char(&mut self, c: char) {
        self.input_buffer.insert(self.input_cursor, c);
        self.input_cursor += 1;
    }

    pub fn delete_char(&mut self) {
        if self.input_cursor > 0 {
            self.input_buffer.remove(self.input_cursor - 1);
            self.input_cursor -= 1;
        }
    }

    pub fn cursor_left(&mut self) {
        self.input_cursor = self.input_cursor.saturating_sub(1);
    }

    pub fn cursor_right(&mut self) {
        if self.input_cursor < self.input_buffer.len() {
            self.input_cursor += 1;
        }
    }

    pub fn get_prompt(&mut self) -> Option<String> {
        let prompt = self.input_buffer.trim().to_string();
        if prompt.is_empty() {
            return None;
        }
        self.prompt_history.push(prompt.clone());
        self.input_buffer.clear();
        self.input_cursor = 0;
        Some(prompt)
    }

    pub fn scroll_up(&mut self) {
        self.auto_scroll = false;
        self.scroll_offset = self.scroll_offset.saturating_sub(3);
    }

    pub fn scroll_down(&mut self) {
        let max_offset = self.output_lines.len().saturating_sub(1);
        let new_offset = self.scroll_offset.saturating_add(3).min(max_offset);
        if new_offset >= max_offset {
            self.auto_scroll = true;
        }
        self.scroll_offset = new_offset;
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }
}

fn color_line(line: &str) -> Line<'static> {
    let trimmed = line.trim();
    if trimmed.starts_with('#') || trimmed.starts_with("##") || trimmed.starts_with("###") {
        let content = trimmed.trim_start_matches('#').trim().to_string();
        Line::from(Span::styled(
            content,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
    } else if trimmed.starts_with('-') || trimmed.starts_with('*') || trimmed.starts_with('+') {
        let content = trimmed[1..].trim().to_string();
        Line::from(vec![
            Span::styled(" • ", Style::default().fg(Color::DarkGray)),
            Span::styled(content, Style::default().fg(Color::White)),
        ])
    } else if trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() > 1 {
        let content = trimmed[1..trimmed.len() - 1].to_string();
        Line::from(Span::styled(
            content,
            Style::default()
                .fg(Color::Green)
                .bg(Color::Rgb(30, 30, 30)),
        ))
    } else if trimmed.starts_with("|") && trimmed.ends_with("|") {
        Line::from(Span::styled(line.to_string(), Style::default().fg(Color::Blue)))
    } else if trimmed.chars().all(|c| c == '=' || c == '-' || c == ' ') {
        Line::from(Span::styled(line.to_string(), Style::default().fg(Color::DarkGray)))
    } else {
        Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(Color::White),
        ))
    }
}

impl Widget for &ResearchSessionScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(area);

        let title = Line::from(vec![
            Span::styled(
                format!(" {} ", self.mode.label()),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw(" | "),
            Span::styled("F1: Config", Style::default().fg(Color::DarkGray)),
            Span::raw(" | "),
            Span::styled("Esc: Back", Style::default().fg(Color::DarkGray)),
        ]);
        Paragraph::new(title)
            .style(Style::default().bg(Color::Rgb(20, 20, 30)))
            .render(chunks[0], buf);

        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(chunks[1]);

        let history_lines: Vec<Line> = self
            .prompt_history
            .iter()
            .map(|p| Line::from(Span::raw(p.clone())))
            .collect();

        let history_pane = OutputPane {
            content: if history_lines.is_empty() {
                &self.empty_history
            } else {
                &history_lines
            },
            scroll_offset: 0,
            title: " History ",
        };
        history_pane.render(main_chunks[0], buf);

        let output_pane = OutputPane {
            content: if self.output_lines.is_empty() {
                &self.empty_output
            } else {
                &self.output_lines
            },
            scroll_offset: self.scroll_offset,
            title: " Agent Output ",
        };
        output_pane.render(main_chunks[1], buf);

        let input = InputField {
            value: &self.input_buffer,
            placeholder: "Type your research question...",
            cursor_position: self.input_cursor,
            title: " Input ",
            focused: !self.is_running,
        };
        input.render(chunks[2], buf);

        let status = StatusBar {
            tokens: self.tokens_used,
            steps: self.steps_completed,
            spinning: self.is_running,
            tick: self.tick,
            status_text: &self.status_text,
        };
        status.render(chunks[3], buf);
    }
}
