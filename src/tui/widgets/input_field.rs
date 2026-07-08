use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Widget, Wrap},
};

pub struct InputField<'a> {
    pub value: &'a str,
    pub placeholder: &'a str,
    pub cursor_position: usize,
    pub title: &'a str,
    pub focused: bool,
}

impl Widget for &InputField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let border_style = if self.focused {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::Gray)
        };

        let block = Block::default()
            .title(self.title)
            .borders(Borders::ALL)
            .border_style(border_style);

        let inner = block.inner(area);
        let input_width = inner.width as usize;

        let (display_text, display_cursor) = if self.value.is_empty() {
            (self.placeholder.to_string(), 0)
        } else {
            let cursor = self.cursor_position;
            let scroll_offset = cursor.saturating_sub(input_width.saturating_sub(1));
            let end = scroll_offset.saturating_add(input_width).min(self.value.len());
            (
                self.value[scroll_offset..end].to_string(),
                cursor - scroll_offset,
            )
        };

        let text = if self.value.is_empty() {
            Line::from(Span::styled(
                &display_text,
                Style::default().fg(Color::DarkGray).italic(),
            ))
        } else {
            Line::from(Span::raw(&display_text))
        };

        let paragraph = Paragraph::new(text).block(block).wrap(Wrap { trim: false });
        paragraph.render(area, buf);

        if self.focused {
            let cursor_x = inner.x + display_cursor as u16;
            let cursor_y = inner.y;
            if cursor_x < inner.right() {
                buf.set_style(
                    Rect::new(cursor_x, cursor_y, 1, 1),
                    Style::default().bg(Color::Yellow).fg(Color::Black),
                );
            }
        }
    }
}
