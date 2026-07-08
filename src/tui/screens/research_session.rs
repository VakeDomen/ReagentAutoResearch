use std::collections::BTreeMap;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use tokio::sync::mpsc;

use crate::agent::types::{AgentMessage, ResearchMode};
use crate::tui::widgets::context_view::ContextView;
use crate::tui::widgets::input_field::InputField;
use crate::tui::widgets::markdown::render_markdown;
use crate::tui::widgets::output_pane::{OutputPane, wrapped_content_height};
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
    output_viewport_height: usize,
    output_viewport_width: usize,
    empty_output: Vec<Line<'static>>,
    /// Number of lines to scroll per arrow key press.
    scroll_step: usize,
    // --- Token and context tracking ---
    /// Running total of output tokens (from TokenCounted messages).
    pub total_output_tokens: u64,
    /// Running total of prompt tokens (from UsageInfo messages).
    pub total_prompt_tokens: u64,
    /// Running total of completion tokens (from UsageInfo messages).
    pub total_completion_tokens: u64,
    /// Tokens used in the most recent prompt.
    pub last_prompt_tokens: u32,
    /// Tokens generated in the most recent completion.
    pub last_completion_tokens: u32,
    /// Approximate current history size in tokens (from ContextInfo).
    pub history_tokens: usize,
    /// Maximum context window size (from ContextInfo / num_ctx).
    pub max_context: u32,
    /// Token count per message role (e.g. "system", "user", "assistant", "tool").
    pub role_breakdown: BTreeMap<String, usize>,
    /// Count of how many times each tool has been called.
    pub tool_call_counts: BTreeMap<String, usize>,
}

impl ResearchSessionScreen {
    pub fn new(mode: ResearchMode, scroll_step: usize) -> Self {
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
            output_viewport_height: 0,
            output_viewport_width: 0,
            empty_output: vec![Line::from(Span::styled(
                " Output will appear here",
                Style::default().fg(Color::DarkGray).italic(),
            ))],
            total_output_tokens: 0,
            total_prompt_tokens: 0,
            total_completion_tokens: 0,
            last_prompt_tokens: 0,
            last_completion_tokens: 0,
            history_tokens: 0,
            max_context: 0,
            role_breakdown: BTreeMap::new(),
            scroll_step,
            tool_call_counts: BTreeMap::new(),
        }
    }

    pub fn handle_message(&mut self, msg: AgentMessage) {
        match msg {
            AgentMessage::OutputChunk { text } => {
                self.output_buffer.push_str(&sanitize_terminal_text(&text));
                while let Some(pos) = self.output_buffer.find('\n') {
                    let raw_line = self.output_buffer[..pos].to_string();
                    let line = raw_line.trim_end_matches('\r').to_string();
                    let colored = color_line(&line);
                    self.push_output_line(colored);
                    self.output_buffer = self.output_buffer[pos + 1..].to_string();
                }
            }
            AgentMessage::TokenCounted {
                total_output_tokens,
            } => {
                self.total_output_tokens = total_output_tokens;
                self.tokens_used = total_output_tokens;
            }
            AgentMessage::UsageInfo {
                prompt_tokens,
                completion_tokens,
                total_tokens: _,
                total_prompt_tokens,
                total_completion_tokens,
            } => {
                self.last_prompt_tokens = prompt_tokens;
                self.last_completion_tokens = completion_tokens;
                self.total_prompt_tokens = total_prompt_tokens;
                self.total_completion_tokens = total_completion_tokens;
                self.tokens_used = total_prompt_tokens + total_completion_tokens;
            }
            AgentMessage::ContextInfo {
                history_tokens,
                max_context,
                role_breakdown,
            } => {
                self.history_tokens = history_tokens;
                self.max_context = max_context;
                self.role_breakdown = role_breakdown;
            }
            AgentMessage::StepStarted {
                step_number,
                description,
            } => {
                let description = sanitize_terminal_text(&description);
                self.push_output_line(Line::from(Span::styled(
                    format!("> Step {}: {}", step_number, description),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(ratatui::style::Modifier::BOLD),
                )));
                self.status_text = description;
            }
            AgentMessage::StepCompleted {
                step_number,
                result_summary,
            } => {
                let result_summary = sanitize_terminal_text(&result_summary);
                self.steps_completed = step_number;
                self.push_output_line(Line::from(Span::styled(
                    format!("[OK] Step {} complete: {}", step_number, result_summary),
                    Style::default().fg(Color::Green),
                )));
            }
            AgentMessage::ToolCalled { tool_name, args } => {
                *self.tool_call_counts.entry(tool_name.clone()).or_insert(0) += 1;
                self.push_tool_call(&tool_name, &args);
            }
            AgentMessage::ToolResult { tool_name, result } => {
                self.push_tool_result(&tool_name, &result);
            }
            AgentMessage::Completed { response } => {
                if !self.output_buffer.is_empty() {
                    let raw = std::mem::take(&mut self.output_buffer);
                    let colored = color_line(&raw);
                    self.push_output_line(colored);
                }
                self.push_output_line(Line::from(Span::styled(
                    "[DONE] Research Complete",
                    Style::default().fg(Color::Green).bg(Color::Rgb(0, 60, 0)),
                )));
                for md_line in render_markdown(&sanitize_terminal_text(&response)) {
                    self.push_output_line(md_line);
                }
                self.is_running = false;
                self.status_text = "Complete".to_string();
            }
            AgentMessage::Error { message } => {
                let message = sanitize_terminal_text(&message);
                if !self.output_buffer.is_empty() {
                    let raw = std::mem::take(&mut self.output_buffer);
                    let colored = color_line(&raw);
                    self.push_output_line(colored);
                }
                self.push_output_line(Line::from(Span::styled(
                    format!("[ERROR] {}", message),
                    Style::default()
                        .fg(Color::Red)
                        .add_modifier(ratatui::style::Modifier::BOLD),
                )));
                self.is_running = false;
                self.status_text = "Error".to_string();
            }
            AgentMessage::CompactionInfo {
                compacted_count,
                remaining_count,
            } => {
                self.push_output_line(Line::from(Span::styled(
                    format!(
                        "[COMPACT] Compressed {} messages into summary. {} messages remaining.",
                        compacted_count, remaining_count
                    ),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(ratatui::style::Modifier::DIM),
                )));
            }
        }
    }

    fn push_output_line(&mut self, line: Line<'static>) {
        self.output_lines.push(line);
        if self.auto_scroll {
            self.scroll_offset = self.max_scroll_offset();
        }
        if self.output_lines.len() > 10000 {
            self.output_lines.remove(0);
            if self.auto_scroll {
                self.scroll_offset = self.max_scroll_offset();
            } else if self.scroll_offset > 0 {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
            }
        }
    }

    fn push_output_lines(&mut self, lines: Vec<Line<'static>>) {
        for line in lines {
            self.push_output_line(line);
        }
    }

    fn push_tool_call(&mut self, tool_name: &str, args: &serde_json::Value) {
        self.push_output_line(Line::from(vec![
            Span::styled("╭─ ", Style::default().fg(Color::Cyan)),
            Span::styled(
                "Tool ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::styled(
                tool_name.to_string(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
        ]));

        let pretty_args = serde_json::to_string_pretty(args).unwrap_or_else(|_| args.to_string());
        for line in pretty_args.lines().take(12) {
            self.push_output_line(Line::from(vec![
                Span::styled("│  ", Style::default().fg(Color::Cyan)),
                Span::styled(line.to_string(), Style::default().fg(Color::DarkGray)),
            ]));
        }
        if pretty_args.lines().count() > 12 {
            self.push_output_line(Line::from(vec![
                Span::styled("│  ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    "… arguments truncated",
                    Style::default().fg(Color::DarkGray),
                ),
            ]));
        }
    }

    fn push_tool_result(&mut self, tool_name: &str, result: &str) {
        let result = sanitize_terminal_text(result);
        self.push_output_line(Line::from(vec![
            Span::styled("╰─ ", Style::default().fg(Color::Green)),
            Span::styled(
                "Result ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::styled(
                tool_name.to_string(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
        ]));

        let rendered = render_markdown(&result);
        let total = rendered.len();
        let limit = 500usize;
        self.push_output_lines(rendered.into_iter().take(limit).collect());
        if total > limit {
            self.push_output_line(Line::from(Span::styled(
                format!("… result truncated after {limit} rendered lines"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(ratatui::style::Modifier::ITALIC),
            )));
        }
    }

    fn set_output_viewport(&mut self, width: usize, height: usize) {
        self.output_viewport_width = width;
        self.output_viewport_height = height;
        // Note: clamping / auto-scroll is deferred to render() where we compute
        // wrapped_content_height once and reuse it for both viewport adjustment
        // and the OutputPane widget.
    }

    fn max_scroll_offset(&self) -> usize {
        wrapped_content_height(&self.output_lines, self.output_viewport_width)
            .saturating_sub(self.output_viewport_height)
    }

    pub fn insert_char(&mut self, c: char) {
        if self.is_running {
            return;
        }
        self.input_buffer.insert(self.input_cursor, c);
        self.input_cursor += c.len_utf8();
    }

    pub fn delete_char(&mut self) {
        if self.is_running {
            return;
        }
        if self.input_cursor > 0 {
            if let Some(prev) = previous_char_boundary(&self.input_buffer, self.input_cursor) {
                self.input_buffer.drain(prev..self.input_cursor);
                self.input_cursor = prev;
            }
        }
    }

    pub fn cursor_left(&mut self) {
        if self.is_running {
            return;
        }
        self.input_cursor =
            previous_char_boundary(&self.input_buffer, self.input_cursor).unwrap_or(0);
    }

    pub fn cursor_right(&mut self) {
        if self.is_running {
            return;
        }
        if self.input_cursor < self.input_buffer.len() {
            self.input_cursor = next_char_boundary(&self.input_buffer, self.input_cursor);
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
        self.scroll_offset = self.scroll_offset.saturating_sub(self.scroll_step);
    }

    pub fn scroll_down(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_add(self.scroll_step);
        let max = self.max_scroll_offset();
        self.scroll_offset = self.scroll_offset.min(max);
        self.auto_scroll = self.scroll_offset == max;
    }

    pub fn scroll_page_up(&mut self) {
        self.auto_scroll = false;
        let amount = self.output_viewport_height.max(1);
        self.scroll_offset = self.scroll_offset.saturating_sub(amount);
    }

    pub fn scroll_page_down(&mut self) {
        let amount = self.output_viewport_height.max(1);
        self.scroll_offset = self.scroll_offset.saturating_add(amount);
        let max = self.max_scroll_offset();
        self.scroll_offset = self.scroll_offset.min(max);
        self.auto_scroll = self.scroll_offset == max;
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }
}

fn sanitize_terminal_text(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            consume_ansi_escape(&mut chars);
            continue;
        }

        if ch == '\n' || ch == '\t' || !ch.is_control() {
            output.push(ch);
        }
    }

    output
}

fn consume_ansi_escape<I>(chars: &mut std::iter::Peekable<I>)
where
    I: Iterator<Item = char>,
{
    match chars.peek().copied() {
        Some('[') => {
            chars.next();
            for ch in chars.by_ref() {
                if ('@'..='~').contains(&ch) {
                    break;
                }
            }
        }
        Some(']') => {
            chars.next();
            let mut saw_escape = false;
            for ch in chars.by_ref() {
                if saw_escape && ch == '\\' {
                    break;
                }
                saw_escape = ch == '\x1b';
                if ch == '\x07' {
                    break;
                }
            }
        }
        Some(_) => {
            chars.next();
        }
        None => {}
    }
}

fn previous_char_boundary(text: &str, cursor: usize) -> Option<usize> {
    text[..cursor].char_indices().last().map(|(idx, _)| idx)
}

fn next_char_boundary(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .chars()
        .next()
        .map(|c| cursor + c.len_utf8())
        .unwrap_or(cursor)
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
            Style::default().fg(Color::Green).bg(Color::Rgb(30, 30, 30)),
        ))
    } else if trimmed.starts_with("|") && trimmed.ends_with("|") && trimmed.chars().all(|c| c == ' ' || c == '|' || c == '-' || c == ':') {
        Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(Color::DarkGray),
        ))
    } else if trimmed.starts_with("|") && trimmed.ends_with("|") {
        Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(Color::Blue).bg(Color::Rgb(20, 25, 35)),
        ))
    } else if trimmed.chars().all(|c| c == '=' || c == '-' || c == ' ') {
        Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(Color::DarkGray),
        ))
    } else {
        Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(Color::White),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_cursor_moves_and_deletes_by_utf8_character() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);

        screen.insert_char('a');
        screen.insert_char('é');
        screen.insert_char('中');

        assert_eq!(screen.input_buffer, "aé中");
        assert_eq!(screen.input_cursor, screen.input_buffer.len());

        screen.cursor_left();
        assert_eq!(screen.input_cursor, "aé".len());

        screen.delete_char();
        assert_eq!(screen.input_buffer, "a中");
        assert_eq!(screen.input_cursor, "a".len());
    }

    #[test]
    fn tool_result_preserves_full_utf8_content() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);
        let text = "é".repeat(150);

        screen.handle_message(AgentMessage::ToolResult {
            tool_name: "utf8_tool".to_string(),
            result: text,
        });

        assert!(screen.output_lines.len() >= 2);
        let rendered = screen
            .output_lines
            .iter()
            .flat_map(|line| line.spans.iter())
            .map(|span| span.content.as_ref())
            .collect::<String>();
        assert!(rendered.contains(&"é".repeat(150)));
    }

    #[test]
    fn input_is_not_mutated_while_running() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);
        screen.input_buffer = "question".to_string();
        screen.input_cursor = screen.input_buffer.len();
        screen.is_running = true;

        screen.insert_char('x');
        screen.delete_char();
        screen.cursor_left();

        assert_eq!(screen.input_buffer, "question");
        assert_eq!(screen.input_cursor, "question".len());
    }

    #[test]
    fn streamed_output_strips_ansi_and_control_sequences() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);

        screen.handle_message(AgentMessage::OutputChunk {
            text: "\x1b[31mred\x1b[0m\x08\n".to_string(),
        });

        assert_eq!(screen.output_lines.len(), 1);
        assert!(screen.output_buffer.is_empty());
    }

    #[test]
    fn auto_scroll_targets_first_line_of_bottom_viewport() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);
        screen.set_output_viewport(80, 4);

        for idx in 0..10 {
            screen.push_output_line(Line::from(format!("line {idx}")));
        }

        assert_eq!(screen.scroll_offset, 6);
    }

    #[test]
    fn auto_scroll_bottom_accounts_for_wrapped_rows() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);
        screen.set_output_viewport(10, 3);

        screen.push_output_line(Line::from("a".repeat(50)));

        assert_eq!(screen.scroll_offset, 2);
    }

    #[test]
    fn scrolling_down_to_bottom_reenables_auto_scroll() {
        let mut screen = ResearchSessionScreen::new(ResearchMode::General, 1);
        screen.set_output_viewport(80, 3);

        for idx in 0..5 {
            screen.push_output_line(Line::from(format!("line {idx}")));
        }

        screen.scroll_up();
        assert!(!screen.auto_scroll);
        screen.scroll_page_down();
        assert_eq!(screen.scroll_offset, 2);
        assert!(screen.auto_scroll);

        screen.push_output_line(Line::from("new"));
        assert_eq!(screen.scroll_offset, 3);
    }
}

impl Widget for &mut ResearchSessionScreen {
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
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(chunks[1]);
        // Account for block borders (2) and potential scrollbar column (1)
        // so that wrapped_content_height matches what OutputPane::render computes
        // when a scrollbar is present.
        let viewport_width = main_chunks[0].width.saturating_sub(3) as usize;
        let viewport_height = main_chunks[0].height.saturating_sub(2) as usize;
        self.set_output_viewport(viewport_width, viewport_height);

        // Compute wrapped content height once and reuse it for both viewport
        // clamping/auto-scroll and the OutputPane widget.
        let content = if self.output_lines.is_empty() {
            &self.empty_output
        } else {
            &self.output_lines
        };
        let content_height = wrapped_content_height(content, viewport_width);

        // Apply auto-scroll or clamp using the pre-computed content_height
        if self.auto_scroll {
            self.scroll_offset = content_height.saturating_sub(viewport_height);
        } else {
            self.scroll_offset = self.scroll_offset.min(content_height.saturating_sub(viewport_height));
        }

        let context_view = ContextView {
            prompt_history: &self.prompt_history,
            history_tokens: self.history_tokens,
            max_context: self.max_context,
            steps_completed: self.steps_completed,
            is_running: self.is_running,
            role_breakdown: &self.role_breakdown,
            tool_call_counts: &self.tool_call_counts,
        };
        context_view.render(main_chunks[1], buf);

        let output_pane = OutputPane {
            content,
            scroll_offset: self.scroll_offset,
            title: " Agent Output ",
            content_height: Some(content_height),
        };
        output_pane.render(main_chunks[0], buf);

        let input = InputField {
            value: if self.is_running {
                ""
            } else {
                &self.input_buffer
            },
            placeholder: if self.is_running {
                "Processing..."
            } else {
                "Type your research question..."
            },
            cursor_position: if self.is_running {
                0
            } else {
                self.input_cursor
            },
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
            total_output_tokens: self.total_output_tokens,
            total_prompt_tokens: self.total_prompt_tokens,
            total_completion_tokens: self.total_completion_tokens,
            history_tokens: self.history_tokens,
            max_context: self.max_context,
        };
        status.render(chunks[3], buf);
    }
}
