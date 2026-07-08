use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

pub fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            lines.push(Line::from(""));
            continue;
        }
        if trimmed.starts_with("### ") {
            let content = trimmed[4..].to_string();
            lines.push(Line::from(Span::styled(
                content,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with("## ") {
            let content = trimmed[3..].to_string();
            lines.push(Line::from(Span::styled(
                content,
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with("# ") {
            let content = trimmed[2..].to_string();
            lines.push(Line::from(Span::styled(
                content,
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let content = trimmed[2..].to_string();
            lines.push(Line::from(vec![
                Span::styled(" • ", Style::default().fg(Color::DarkGray)),
                Span::raw(content),
            ]));
        } else if trimmed.starts_with("**") && trimmed.ends_with("**") {
            let content = trimmed[2..trimmed.len() - 2].to_string();
            lines.push(Line::from(Span::styled(
                content,
                Style::default().add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with('`') && trimmed.ends_with('`') {
            let content = trimmed[1..trimmed.len() - 1].to_string();
            lines.push(Line::from(Span::styled(
                content,
                Style::default()
                    .fg(Color::Green)
                    .bg(Color::Rgb(30, 30, 30)),
            )));
        } else {
            let trimmed_spans = parse_inline_markdown(trimmed);
            let leading = &raw_line[..raw_line.len() - trimmed.len()];
            let mut spans = vec![Span::raw(leading.to_string())];
            spans.extend(trimmed_spans);
            lines.push(Line::from(spans));
        }
    }
    lines
}

fn parse_inline_markdown(text: &str) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut remaining = text;
    while !remaining.is_empty() {
        if let Some(pos) = remaining.find("**") {
            let before = remaining[..pos].to_string();
            if !before.is_empty() {
                spans.push(Span::raw(before));
            }
            let after = &remaining[pos + 2..];
            if let Some(end) = after.find("**") {
                let bold_text = after[..end].to_string();
                spans.push(Span::styled(
                    bold_text,
                    Style::default().add_modifier(Modifier::BOLD),
                ));
                remaining = &after[end + 2..];
            } else {
                spans.push(Span::raw("**"));
                remaining = after;
            }
        } else if let Some(pos) = remaining.find('`') {
            let before = remaining[..pos].to_string();
            if !before.is_empty() {
                spans.push(Span::raw(before));
            }
            let after = &remaining[pos + 1..];
            if let Some(end) = after.find('`') {
                let code_text = after[..end].to_string();
                spans.push(Span::styled(
                    code_text,
                    Style::default()
                        .fg(Color::Green)
                        .bg(Color::Rgb(30, 30, 30)),
                ));
                remaining = &after[end + 1..];
            } else {
                spans.push(Span::raw("`"));
                remaining = after;
            }
        } else {
            spans.push(Span::raw(remaining.to_string()));
            break;
        }
    }
    spans
}
