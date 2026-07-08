use std::collections::BTreeMap;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Widget,
};

const SPINNER_CHARS: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

pub struct StatusBar<'a> {
    pub tokens: u64,
    pub steps: usize,
    pub spinning: bool,
    pub tick: u64,
    pub status_text: &'a str,
    // --- New token tracking fields ---
    /// Running total of output tokens (streamed).
    pub total_output_tokens: u64,
    /// Running total of prompt tokens (from LLM response).
    pub total_prompt_tokens: u64,
    /// Running total of completion tokens (from LLM response).
    pub total_completion_tokens: u64,
    /// Approximate current history size in tokens.
    pub history_tokens: usize,
    /// Maximum context window size.
    pub max_context: u32,
    /// Count of how many times each tool has been called.
    pub tool_call_counts: &'a BTreeMap<String, usize>,
}

impl Widget for &StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(
            area,
            Style::default().bg(Color::Rgb(30, 30, 40)).fg(Color::White),
        );

        let spinner = if self.spinning {
            let idx = (self.tick as usize) % SPINNER_CHARS.len();
            Span::styled(
                SPINNER_CHARS[idx].to_string(),
                Style::default().fg(Color::Cyan),
            )
        } else {
            Span::raw(" ")
        };

        let tokens_text = Span::styled(
            format!(" Tokens: {}", self.tokens),
            Style::default().fg(Color::Green),
        );
        let steps_text = Span::styled(
            format!(" Steps: {}", self.steps),
            Style::default().fg(Color::Yellow),
        );

        // Token breakdown: prompt + completion
        let token_detail = if self.total_prompt_tokens > 0 || self.total_completion_tokens > 0 {
            Span::styled(
                format!(
                    " (↑{} ↓{})",
                    self.total_prompt_tokens, self.total_completion_tokens
                ),
                Style::default().fg(Color::DarkGray),
            )
        } else if self.total_output_tokens > 0 {
            Span::styled(
                format!(" (↓{})", self.total_output_tokens),
                Style::default().fg(Color::DarkGray),
            )
        } else {
            Span::raw("")
        };

        // Context usage: history_tokens / max_context
        let context_text = if self.max_context > 0 {
            let pct = (self.history_tokens as f64 / self.max_context as f64 * 100.0) as u8;
            let context_color = if pct > 90 {
                Color::Red
            } else if pct > 70 {
                Color::Yellow
            } else {
                Color::DarkGray
            };
            Span::styled(
                format!(
                    " Context: {}/{} ({}%)",
                    self.history_tokens, self.max_context, pct
                ),
                Style::default().fg(context_color),
            )
        } else if self.history_tokens > 0 {
            Span::styled(
                format!(" Context: {} tokens", self.history_tokens),
                Style::default().fg(Color::DarkGray),
            )
        } else {
            Span::raw("")
        };

        let status = Span::styled(
            format!(" {}", self.status_text),
            Style::default().fg(Color::Gray),
        );

        // Build tool call counts string (right-aligned)
        let tool_counts_text = if !self.tool_call_counts.is_empty() {
            let mut parts: Vec<String> = Vec::new();
            for (name, count) in self.tool_call_counts.iter() {
                parts.push(format!("{}:{}", name, count));
            }
            Span::styled(
                format!(" [{}]", parts.join(" ")),
                Style::default().fg(Color::Magenta),
            )
        } else {
            Span::raw("")
        };

        let line = Line::from(vec![
            spinner,
            tokens_text,
            token_detail,
            steps_text,
            context_text,
            status,
            tool_counts_text,
        ]);

        let max_width = area.width as usize;
        let mut spans = line.spans;

        // Calculate total length of all spans
        let total_len: usize = spans.iter().map(|s| s.content.chars().count()).sum();

        if total_len > max_width {
            // We need to truncate. Strategy: keep left-side info, truncate the middle (status_text).
            // First, compute the length of the tool_counts_text (rightmost part) to see if we can
            // keep it fully visible on the right.
            let tool_idx = spans.len() - 1; // last span
            let tool_len = spans[tool_idx].content.chars().count();

            // Compute length of everything except the tool counts
            let left_len: usize = spans[..tool_idx]
                .iter()
                .map(|s| s.content.chars().count())
                .sum();

            if tool_len > 0 && left_len + tool_len > max_width {
                // We need to truncate the left side to make room for tool counts on the right.
                // Reserve space for tool counts, then truncate the remaining spans.
                let available_for_left = max_width.saturating_sub(tool_len);
                let mut remaining = available_for_left;
                for span in &mut spans[..tool_idx] {
                    let span_len = span.content.chars().count();
                    if span_len > remaining {
                        span.content = span
                            .content
                            .chars()
                            .take(remaining)
                            .collect::<String>()
                            .into();
                        break;
                    }
                    remaining = remaining.saturating_sub(span_len);
                }
                // After truncating left spans, if there's any remaining space, we can try to
                // keep the tool counts fully. The tool counts span stays as-is.
            } else if total_len > max_width {
                // Fallback: just truncate from the leftmost spans
                let mut remaining = max_width;
                for span in &mut spans {
                    let span_len = span.content.chars().count();
                    if span_len > remaining {
                        span.content = span
                            .content
                            .chars()
                            .take(remaining)
                            .collect::<String>()
                            .into();
                        break;
                    }
                    remaining = remaining.saturating_sub(span_len);
                }
            }
        }

        Line::from(spans).render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn render_truncates_utf8_status_without_panicking() {
        let backend = TestBackend::new(12, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let status_text = "é".repeat(20);
        let counts = BTreeMap::new();
        let status = StatusBar {
            tokens: 1,
            steps: 2,
            spinning: true,
            tick: 0,
            status_text: &status_text,
            total_output_tokens: 0,
            total_prompt_tokens: 0,
            total_completion_tokens: 0,
            history_tokens: 0,
            max_context: 0,
            tool_call_counts: &counts,
        };

        terminal
            .draw(|frame| frame.render_widget(&status, frame.area()))
            .unwrap();
    }

    #[test]
    fn render_with_context_info() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let counts = BTreeMap::new();
        let status = StatusBar {
            tokens: 150,
            steps: 3,
            spinning: true,
            tick: 1,
            status_text: "Researching...",
            total_output_tokens: 100,
            total_prompt_tokens: 50,
            total_completion_tokens: 100,
            history_tokens: 3000,
            max_context: 8192,
            tool_call_counts: &counts,
        };

        terminal
            .draw(|frame| frame.render_widget(&status, frame.area()))
            .unwrap();
    }

    #[test]
    fn render_with_tool_counts() {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut counts = BTreeMap::new();
        counts.insert("grep_search".to_string(), 5);
        counts.insert("read_file".to_string(), 3);
        counts.insert("bash".to_string(), 12);
        let status = StatusBar {
            tokens: 1500,
            steps: 8,
            spinning: false,
            tick: 0,
            status_text: "Complete",
            total_output_tokens: 0,
            total_prompt_tokens: 500,
            total_completion_tokens: 1000,
            history_tokens: 4000,
            max_context: 8192,
            tool_call_counts: &counts,
        };

        terminal
            .draw(|frame| frame.render_widget(&status, frame.area()))
            .unwrap();
    }

    #[test]
    fn tool_counts_stay_on_right_when_truncated() {
        let backend = TestBackend::new(40, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut counts = BTreeMap::new();
        counts.insert("grep_search".to_string(), 5);
        counts.insert("read_file".to_string(), 3);
        counts.insert("bash".to_string(), 12);
        let status = StatusBar {
            tokens: 1500,
            steps: 8,
            spinning: false,
            tick: 0,
            status_text: "Very long status text that will need truncation here",
            total_output_tokens: 0,
            total_prompt_tokens: 500,
            total_completion_tokens: 1000,
            history_tokens: 4000,
            max_context: 8192,
            tool_call_counts: &counts,
        };

        terminal
            .draw(|frame| frame.render_widget(&status, frame.area()))
            .unwrap();
    }
}
