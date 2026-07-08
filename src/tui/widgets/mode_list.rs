use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Text,
    widgets::{Block, Borders, List, ListItem, ListState, StatefulWidget, Widget},
};

pub struct ModeList<'a> {
    pub items: &'a [(&'a str, &'a str)],
    pub title: &'a str,
    pub selected: Option<usize>,
}

impl Widget for &mut ModeList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(self.title)
            .borders(Borders::ALL)
            .style(Style::default().fg(Color::Cyan));

        let items: Vec<ListItem> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, (name, desc))| {
                let is_selected = self.selected == Some(i);
                let style = if is_selected {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD | Modifier::REVERSED)
                } else {
                    Style::default().fg(Color::White)
                };
                ListItem::new(Text::from(format!("{} — {}", name, desc))).style(style)
            })
            .collect();

        let list = List::new(items).block(block).highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );

        let mut state = ListState::default().with_selected(self.selected);
        StatefulWidget::render(list, area, buf, &mut state);
    }
}
