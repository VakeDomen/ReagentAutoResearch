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
    /// Pre-computed wrapped content height. If `None`, it will be computed from scratch.
    pub content_height: Option<usize>,
}

impl Widget for &OutputPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner_height = area.height.saturating_sub(2) as usize;

        // Pre-compute the inner width for both scrollbar and no-scrollbar cases.
        // Without scrollbar: block.inner() subtracts 2 (borders) → area.width - 2
        // With scrollbar: block_area.width = area.width - 1, then block.inner() → area.width - 3
        // We compute content height at the narrower width (with scrollbar) so that
        // the scrollbar position stays consistent regardless of whether the scrollbar
        // is shown (the wrap width can differ by 1 column, which is negligible).
        let inner_width = area.width.saturating_sub(3) as usize;
        let content_height = self.content_height.unwrap_or_else(|| {
            wrapped_content_height(self.content, inner_width)
        });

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

/// Count the number of wrapped rows a sequence of lines will occupy when rendered
/// with word wrapping at the given width.
///
/// This uses a simple greedy word-wrap algorithm that approximates ratatui's `WordWrapper`
/// behavior with `trim: false`. Each logical line is wrapped independently: characters are
/// accumulated until the line width is reached, then a break is made at the last whitespace
/// boundary (or at the width limit if no whitespace is found).
///
/// Empty lines always contribute 1 wrapped row.
pub fn wrapped_content_height(content: &[Line<'_>], width: usize) -> usize {
    if width == 0 {
        return content.len();
    }

    content
        .iter()
        .map(|line| {
            let text: String = line.spans.iter().map(|span| span.content.as_ref()).collect();
            count_wrapped_rows(&text, width)
        })
        .sum()
}

/// Count how many terminal rows a single line of text occupies when word-wrapped
/// to the given width. Uses a simple greedy word-wrap algorithm that breaks at
/// whitespace boundaries when possible, matching ratatui's `WordWrapper` with `trim: false`.
fn count_wrapped_rows(text: &str, width: usize) -> usize {
    if text.is_empty() || width == 0 {
        return 1;
    }

    let chars: Vec<char> = text.chars().collect();
    let char_widths: Vec<usize> = chars.iter().map(|c| c.cell_width() as usize).collect();
    let total_width: usize = char_widths.iter().sum();

    // Fast path: everything fits on one row
    if total_width <= width {
        return 1;
    }

    let mut rows = 0;
    let mut pos = 0;

    while pos < chars.len() {
        rows += 1;

        // Find how many characters fit starting from `pos`
        let mut col = 0usize;
        let mut end = pos;
        while end < chars.len() && col + char_widths[end] <= width {
            col += char_widths[end];
            end += 1;
        }

        if end >= chars.len() {
            // Reached end of text — this row consumes the rest
            break;
        }

        if end == pos {
            // Width is too small to fit even one character; advance by one
            pos = end + 1;
            continue;
        }

        // Try to break at a whitespace boundary going backwards from `end`
        let mut break_at = end;
        while break_at > pos {
            break_at -= 1;
            if chars[break_at].is_whitespace() {
                // Break after this whitespace
                break_at += 1;
                break;
            }
        }

        if break_at > pos {
            // Found a whitespace break point
            pos = break_at;
        } else {
            // No whitespace found; hard-break at the width limit
            pos = end;
        }
    }

    rows
}

/// Trait to get the terminal display width of a character.
/// ASCII and common characters have width 1; CJK and other wide characters have width 2.
trait CellWidth {
    fn cell_width(&self) -> u16;
}

impl CellWidth for char {
    fn cell_width(&self) -> u16 {
        // East Asian Width: characters in the Wide or Fullwidth categories take 2 columns.
        // This is a simplified check for common ranges.
        let c = *self as u32;
        if c < 0x1100 {
            1
        } else if c <= 0x115F {
            2 // Hangul Jamo
        } else if c == 0x2329 || c == 0x232A {
            2 // Angle brackets
        } else if (0x2E80..=0x303E).contains(&c) || (0x3040..=0x33BF).contains(&c) {
            2 // CJK Radicals, Kangxi, CJK Symbols, Hiragana, Katakana, Bopomofo, etc.
        } else if (0x3400..=0x4DBF).contains(&c) || (0x4E00..=0xA4CF).contains(&c) {
            2 // CJK Unified Ideographs Extension A, CJK Unified Ideographs, Yi
        } else if (0xA960..=0xA97F).contains(&c) || (0xAC00..=0xD7AF).contains(&c) {
            2 // Hangul Jamo Extended-A, Hangul Syllables
        } else if (0xD7B0..=0xD7FF).contains(&c) {
            2 // Hangul Jamo Extended-B
        } else if (0xF900..=0xFAFF).contains(&c) || (0xFE10..=0xFE19).contains(&c) {
            2 // CJK Compatibility Ideographs, Vertical forms
        } else if (0xFE30..=0xFE6F).contains(&c) || (0xFF01..=0xFF60).contains(&c) {
            2 // CJK Compatibility Forms, Small Form Variants, Fullwidth Forms
        } else if (0xFFE0..=0xFFE6).contains(&c) {
            2 // Fullwidth Signs
        } else if (0x1B000..=0x1B0FF).contains(&c) || (0x1B100..=0x1B12F).contains(&c) {
            2 // Kana Extended
        } else if (0x1F004..=0x1F9FF).contains(&c) {
            2 // Emoji (partial range, covers most)
        } else if (0x20000..=0x2FA1F).contains(&c) {
            2 // CJK Unified Ideographs Extension B and beyond
        } else if (0x30000..=0x3134F).contains(&c) {
            2 // CJK Unified Ideographs Extension G and H
        } else {
            1
        }
    }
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
            content_height: None,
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
