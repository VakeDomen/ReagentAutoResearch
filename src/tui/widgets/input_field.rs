use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Widget},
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

        let text = if self.value.is_empty() {
            Line::from(Span::styled(
                self.placeholder,
                Style::default().fg(Color::DarkGray).italic(),
            ))
        } else {
            Line::from(Span::raw(self.value))
        };

        let paragraph = Paragraph::new(text).block(block);
        paragraph.render(area, buf);

        if self.focused {
            let cursor_x = inner.x + self.cursor_position as u16;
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
