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
        let status = Span::styled(
            format!(" {}", self.status_text),
            Style::default().fg(Color::Gray),
        );

        let line = Line::from(vec![spinner, tokens_text, steps_text, status]);
        let max_width = area.width as usize;
        let mut spans = line.spans;
        let total_len: usize = spans.iter().map(|s| s.content.chars().count()).sum();
        if total_len > max_width {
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
                remaining -= span_len;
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
        let status = StatusBar {
            tokens: 1,
            steps: 2,
            spinning: true,
            tick: 0,
            status_text: &status_text,
        };

        terminal
            .draw(|frame| frame.render_widget(&status, frame.area()))
            .unwrap();
    }
}
