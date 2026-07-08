use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{
        Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
        StatefulWidget, Widget,
    },
};

pub struct OutputPane<'a> {
    pub content: &'a [Line<'a>],
    pub scroll_offset: usize,
    pub title: &'a str,
}

impl Widget for &OutputPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(self.title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));

        let inner = block.inner(area);

        let visible_height = inner.height as usize;
        let max_scroll = self.content.len().saturating_sub(visible_height);
        let scroll = self.scroll_offset.min(max_scroll);

        let visible_content: Vec<Line> = self
            .content
            .iter()
            .skip(scroll)
            .take(visible_height)
            .cloned()
            .collect();

        let paragraph = Paragraph::new(visible_content).block(block);
        paragraph.render(area, buf);

        if self.content.len() > visible_height && visible_height > 0 {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .style(Style::default().fg(Color::DarkGray))
                .thumb_style(Style::default().fg(Color::Cyan));

            let mut scrollbar_state = ScrollbarState::new(self.content.len().saturating_sub(1))
                .position(scroll);
            scrollbar.render(area, buf, &mut scrollbar_state);
        }
    }
}
