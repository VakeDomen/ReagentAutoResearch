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
        buf.set_style(area, Style::default().bg(Color::Rgb(30, 30, 40)).fg(Color::White));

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
        let total_len: usize = spans.iter().map(|s| s.content.len()).sum();
        if total_len > max_width {
            let mut remaining = max_width;
            for span in &mut spans {
                let span_len = span.content.len();
                if span_len > remaining {
                    let char_count: usize = span.content.chars().take(remaining).map(|c| c.len_utf8()).sum();
                    span.content = span.content[..char_count].to_string().into();
                    break;
                }
                remaining -= span_len;
            }
        }
        Line::from(spans).render(area, buf);
    }
}
