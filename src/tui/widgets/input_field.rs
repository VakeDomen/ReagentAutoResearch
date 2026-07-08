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
            visible_text_around_cursor(self.value, self.cursor_position, input_width)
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

fn visible_text_around_cursor(
    value: &str,
    cursor_position: usize,
    width: usize,
) -> (String, usize) {
    if width == 0 {
        return (String::new(), 0);
    }

    let cursor_position = cursor_position.min(value.len());
    let cursor_char = value[..cursor_position].chars().count();
    let scroll_chars = cursor_char.saturating_sub(width.saturating_sub(1));
    let display_text: String = value.chars().skip(scroll_chars).take(width).collect();

    (display_text, cursor_char - scroll_chars)
}

#[cfg(test)]
mod tests {
    use super::visible_text_around_cursor;

    #[test]
    fn visible_text_uses_character_offsets_for_utf8() {
        let value = "abé中d";
        let cursor = "abé中".len();

        let (text, cursor_column) = visible_text_around_cursor(value, cursor, 4);

        assert_eq!(text, "bé中d");
        assert_eq!(cursor_column, 3);
    }
}
