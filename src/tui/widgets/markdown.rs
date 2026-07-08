use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

pub fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut in_code_block = false;

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            let code_language = trimmed.trim_start_matches("```").trim();
            let label = if in_code_block {
                if code_language.is_empty() {
                    " code ".to_string()
                } else {
                    format!(" {} ", code_language)
                }
            } else {
                " end ".to_string()
            };
            lines.push(Line::from(Span::styled(
                format!("┄┄{}{}", label, "┄".repeat(32)),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::ITALIC),
            )));
            continue;
        }

        if in_code_block {
            lines.push(render_code_line(raw_line));
            continue;
        }

        if trimmed.is_empty() {
            lines.push(Line::from(""));
            continue;
        }

        if is_diff_header(trimmed) {
            lines.push(Line::from(Span::styled(
                trimmed.to_string(),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with("@@") {
            lines.push(Line::from(Span::styled(
                trimmed.to_string(),
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if trimmed.starts_with('+') && !trimmed.starts_with("+++") {
            lines.push(Line::from(vec![
                Span::styled(
                    "+",
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(trimmed[1..].to_string(), Style::default().fg(Color::Green)),
            ]));
        } else if trimmed.starts_with('-') && !trimmed.starts_with("---") {
            lines.push(Line::from(vec![
                Span::styled(
                    "-",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                ),
                Span::styled(trimmed[1..].to_string(), Style::default().fg(Color::Red)),
            ]));
        } else if trimmed.starts_with("### ") {
            let content = trimmed[4..].to_string();
            lines.push(section_heading(content, Color::Cyan, "  ▸ "));
        } else if trimmed.starts_with("## ") {
            let content = trimmed[3..].to_string();
            lines.push(section_heading(content, Color::Yellow, " ◆ "));
        } else if trimmed.starts_with("# ") {
            let content = trimmed[2..].to_string();
            lines.push(Line::from(""));
            lines.push(section_heading(content, Color::Magenta, "▣ "));
        } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let content = trimmed[2..].to_string();
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(Color::Cyan)),
                Span::raw(content),
            ]));
        } else if let Some((number, content)) = parse_numbered_item(trimmed) {
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {:>2}. ", number),
                    Style::default().fg(Color::Cyan),
                ),
                Span::raw(content.to_string()),
            ]));
        } else if trimmed.starts_with("> ") {
            lines.push(Line::from(vec![
                Span::styled("  │ ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    trimmed.trim_start_matches("> ").to_string(),
                    Style::default()
                        .fg(Color::Gray)
                        .add_modifier(Modifier::ITALIC),
                ),
            ]));
        } else if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.chars().all(|c| c == ' ' || c == '|' || c == '-' || c == ':') {
            lines.push(Line::from(Span::styled(
                trimmed.to_string(),
                Style::default().fg(Color::DarkGray),
            )));
        } else if trimmed.starts_with('|') && trimmed.ends_with('|') {
            lines.push(Line::from(Span::styled(
                trimmed.to_string(),
                Style::default().fg(Color::Blue).bg(Color::Rgb(20, 25, 35)),
            )));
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
                Style::default().fg(Color::Green).bg(Color::Rgb(30, 30, 30)),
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

fn section_heading(content: String, color: Color, prefix: &'static str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            prefix,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            content,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn render_code_line(raw_line: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled("  │ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            raw_line.to_string(),
            Style::default().fg(Color::Green).bg(Color::Rgb(18, 24, 22)),
        ),
    ])
}

fn is_diff_header(line: &str) -> bool {
    line.starts_with("--- ") || line.starts_with("+++ ") || line.starts_with("diff --git ")
}

fn parse_numbered_item(line: &str) -> Option<(&str, &str)> {
    let dot = line.find(". ")?;
    let number = &line[..dot];
    if number.chars().all(|c| c.is_ascii_digit()) {
        Some((number, &line[dot + 2..]))
    } else {
        None
    }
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
                    Style::default().fg(Color::Green).bg(Color::Rgb(30, 30, 30)),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn renders_diff_additions_and_deletions() {
        let lines = render_markdown("--- a/file\n+++ b/file\n@@ -1,1 +1,1 @@\n-old\n+new");
        let rendered = lines.iter().map(line_text).collect::<Vec<_>>();

        assert!(rendered.iter().any(|line| line == "-old"));
        assert!(rendered.iter().any(|line| line == "+new"));
    }

    #[test]
    fn renders_fenced_code_blocks() {
        let lines = render_markdown("```rust\nfn main() {}\n```");
        let rendered = lines.iter().map(line_text).collect::<Vec<_>>();

        assert!(rendered.iter().any(|line| line.contains("rust")));
        assert!(rendered.iter().any(|line| line.contains("fn main()")));
    }
}
