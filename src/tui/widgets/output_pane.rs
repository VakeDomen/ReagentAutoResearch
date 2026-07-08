use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{
        Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget,
        Widget, Wrap,
    },
};

pub struct OutputPane<'a> {
    pub content: &'a [Line<'a>],
    pub scroll_offset: usize,
    pub title: &'a str,
}

impl Widget for &OutputPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner_height = area.height.saturating_sub(2) as usize;
        let inner_width_without_scrollbar = area.width.saturating_sub(3) as usize;
        let content_height = wrapped_content_height(self.content, inner_width_without_scrollbar);
        let show_scrollbar = content_height > inner_height && area.width > 1;

        let block_area = Rect::new(
            area.x,
            area.y,
            if show_scrollbar {
                area.width.saturating_sub(1)
            } else {
                area.width
            },
            area.height,
        );

        let block = Block::default()
            .title(self.title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));

        let inner = block.inner(block_area);
        let visible_height = inner.height as usize;
        let content_height = wrapped_content_height(self.content, inner.width as usize);
        let max_scroll = content_height.saturating_sub(visible_height);
        let scroll_offset = self.scroll_offset.min(max_scroll);

        let paragraph = Paragraph::new(self.content.to_vec())
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((scroll_offset as u16, 0));
        paragraph.render(block_area, buf);

        if show_scrollbar && visible_height > 0 {
            let scrollbar_area = Rect::new(block_area.right(), area.y, 1, area.height);

            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .style(Style::default().fg(Color::DarkGray))
                .thumb_style(Style::default().fg(Color::Cyan));

            let mut scrollbar_state = ScrollbarState::new(content_height).position(scroll_offset);
            scrollbar.render(scrollbar_area, buf, &mut scrollbar_state);
        }
    }
}

pub fn wrapped_content_height(content: &[Line<'_>], width: usize) -> usize {
    if width == 0 {
        return content.len();
    }

    content
        .iter()
        .map(|line| {
            let width_chars: usize = line
                .spans
                .iter()
                .map(|span| span.content.chars().count())
                .sum();
            width_chars.div_ceil(width).max(1)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::text::Span;

    #[test]
    fn render_clamps_scroll_offset() {
        let lines = vec![
            Line::from(Span::raw("one")),
            Line::from(Span::raw("two")),
            Line::from(Span::raw("three")),
        ];
        let pane = OutputPane {
            content: &lines,
            scroll_offset: usize::MAX,
            title: " Output ",
        };
        let backend = TestBackend::new(20, 5);
        let mut terminal = Terminal::new(backend).unwrap();

        terminal
            .draw(|frame| frame.render_widget(&pane, frame.area()))
            .unwrap();
    }

    #[test]
    fn wrapped_height_counts_rendered_rows() {
        let lines = vec![
            Line::from(Span::raw("abcdefghij")),
            Line::from(Span::raw("")),
        ];

        assert_eq!(wrapped_content_height(&lines, 4), 4);
    }
}
