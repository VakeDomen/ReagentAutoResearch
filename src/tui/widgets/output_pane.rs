use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{
        Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
        StatefulWidget, Widget, Wrap,
    },
};

pub struct OutputPane<'a> {
    pub content: &'a [Line<'a>],
    pub scroll_offset: usize,
    pub title: &'a str,
}

impl Widget for &OutputPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let show_scrollbar = self.content.len() > 3;
        let scrollbar_width: u16 = if show_scrollbar { 1 } else { 0 };

        let block_area = Rect::new(
            area.x,
            area.y,
            area.width.saturating_sub(scrollbar_width),
            area.height,
        );

        let block = Block::default()
            .title(self.title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));

        let inner = block.inner(block_area);
        let visible_height = inner.height as usize;

        let paragraph = Paragraph::new(self.content.to_vec())
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((self.scroll_offset as u16, 0));
        paragraph.render(block_area, buf);

        if show_scrollbar && self.content.len() > visible_height && visible_height > 0 {
            let scrollbar_area = Rect::new(
                block_area.right(),
                area.y,
                scrollbar_width,
                area.height,
            );

            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .style(Style::default().fg(Color::DarkGray))
                .thumb_style(Style::default().fg(Color::Cyan));

            let total = self.content.len().saturating_sub(visible_height);
            let clamped_offset = self.scroll_offset.min(self.content.len().saturating_sub(1));
            let pos = clamped_offset.min(total);
            let mut scrollbar_state = ScrollbarState::new(total).position(pos);
            scrollbar.render(scrollbar_area, buf, &mut scrollbar_state);
        }
    }
}
