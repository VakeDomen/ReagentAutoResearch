use std::collections::BTreeMap;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Widget},
};

/// Color mapping for each message role in the context bar.
fn role_color(role: &str) -> Color {
    match role {
        "system" => Color::Rgb(180, 80, 200),     // Purple
        "developer" => Color::Rgb(140, 100, 220),  // Lavender
        "user" => Color::Rgb(80, 180, 255),        // Blue
        "assistant" => Color::Rgb(80, 220, 140),   // Green
        "tool" => Color::Rgb(255, 170, 60),        // Orange
        _ => Color::DarkGray,
    }
}

/// Human-readable label for each role.
fn role_label(role: &str) -> &str {
    match role {
        "system" => "sys",
        "developer" => "dev",
        "user" => "usr",
        "assistant" => "ast",
        "tool" => "tool",
        _ => role,
    }
}

/// Visualises the context structure of the research session.
///
/// Shows:
/// - A context-window usage bar coloured by message role type
/// - The conversation structure as a compact tree
/// - Tool call counts
pub struct ContextView<'a> {
    /// User prompts in order.
    pub prompt_history: &'a [String],
    /// Current approximate history tokens.
    pub history_tokens: usize,
    /// Maximum context window size.
    pub max_context: u32,
    /// Number of steps completed.
    pub steps_completed: usize,
    /// Whether the agent is running.
    pub is_running: bool,
    /// Token count per message role (e.g. "system", "user", "assistant", "tool").
    pub role_breakdown: &'a BTreeMap<String, usize>,
    /// Count of how many times each tool has been called.
    pub tool_call_counts: &'a BTreeMap<String, usize>,
}

impl Widget for &ContextView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width < 10 || area.height < 3 {
            return;
        }

        let block = Block::default()
            .title(" Context Structure ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(area);
        block.render(area, buf);

        let mut y = inner.y;
        let max_y = inner.y + inner.height;
        let width = inner.width;

        // --- Context usage bar (segmented by role) ---
        if y < max_y {
            let bar_text = if self.max_context > 0 {
                let pct = (self.history_tokens as f64 / self.max_context as f64 * 100.0) as u8;
                let bar_width = (width.saturating_sub(2).max(4)) as usize;
                let total_filled = ((pct as f64 / 100.0) * bar_width as f64) as usize;
                let total_filled = total_filled.min(bar_width);
                let empty = bar_width.saturating_sub(total_filled);

                // Compute segments from role_breakdown
                let total_breakdown_tokens: usize = self.role_breakdown.values().sum();
                let pct_str = format!("{:>3}%", pct);

                if total_breakdown_tokens > 0 && !self.role_breakdown.is_empty() {
                    // Build segments proportionally
                    let mut segments: Vec<(String, usize)> = Vec::new();
                    let mut allocated = 0usize;

                    // Sort roles for consistent display
                    let sorted_roles: Vec<&String> = self.role_breakdown.keys().collect();
                    for (i, role) in sorted_roles.iter().enumerate() {
                        let role_tokens = self.role_breakdown.get(*role).copied().unwrap_or(0);
                        let is_last = i == sorted_roles.len() - 1;

                        let seg_filled = if is_last {
                            total_filled.saturating_sub(allocated)
                        } else {
                            let seg = (role_tokens as f64 / total_breakdown_tokens as f64
                                * total_filled as f64)
                                as usize;
                            seg.min(total_filled.saturating_sub(allocated))
                        };
                        allocated = allocated.saturating_add(seg_filled);
                        segments.push(((*role).clone(), seg_filled));
                    }

                    // Build the bar spans
                    let mut spans: Vec<Span> = Vec::with_capacity(segments.len() + 2);
                    spans.push(Span::raw(" "));

                    for (role, seg_len) in &segments {
                        if *seg_len > 0 {
                            let bar_seg: String = "━".repeat(*seg_len);
                            spans.push(Span::styled(
                                bar_seg,
                                Style::default().fg(role_color(role)),
                            ));
                        }
                    }

                    let remaining: String = "━".repeat(empty);
                    spans.push(Span::styled(
                        remaining,
                        Style::default().fg(Color::DarkGray),
                    ));
                    spans.push(Span::raw(" "));

                    // Overall percentage (coloured by overall usage)
                    let overall_color = if pct > 90 {
                        Color::Red
                    } else if pct > 70 {
                        Color::Yellow
                    } else {
                        Color::Green
                    };
                    spans.push(Span::styled(
                        pct_str,
                        Style::default()
                            .fg(overall_color)
                            .add_modifier(Modifier::BOLD),
                    ));

                    Line::from(spans)
                } else {
                    // Fallback: solid bar with overall colour
                    let bar_color = if pct > 90 {
                        Color::Red
                    } else if pct > 70 {
                        Color::Yellow
                    } else {
                        Color::Green
                    };

                    let bar: String = "━".repeat(total_filled);
                    let remaining: String = "━".repeat(empty);

                    Line::from(vec![
                        Span::raw(" "),
                        Span::styled(bar, Style::default().fg(bar_color)),
                        Span::styled(remaining, Style::default().fg(Color::DarkGray)),
                        Span::raw(" "),
                        Span::styled(
                            pct_str,
                            Style::default()
                                .fg(bar_color)
                                .add_modifier(Modifier::BOLD),
                        ),
                    ])
                }
            } else if self.history_tokens > 0 {
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(
                        format!("{} tokens used", self.history_tokens),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            } else {
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled("waiting...", Style::default().fg(Color::DarkGray).italic()),
                ])
            };

            buf.set_line(inner.x, y, &bar_text, width);
            y += 1;
        }

        // --- Role legend row (compact) ---
        if y < max_y && !self.role_breakdown.is_empty() {
            let mut legend_spans: Vec<Span> = vec![Span::raw(" ")];
            let sorted_roles: Vec<&String> = self.role_breakdown.keys().collect();
            for (i, role) in sorted_roles.iter().enumerate() {
                if i > 0 {
                    legend_spans.push(Span::raw(" "));
                }
                let tokens = self.role_breakdown.get(*role).copied().unwrap_or(0);
                let label = role_label(role);
                legend_spans.push(Span::styled(
                    format!("{label}"),
                    Style::default()
                        .fg(role_color(role))
                        .add_modifier(Modifier::BOLD),
                ));
                legend_spans.push(Span::styled(
                    format!(":{}", tokens),
                    Style::default().fg(Color::DarkGray),
                ));
            }
            let legend_line = Line::from(legend_spans);
            buf.set_line(inner.x, y, &legend_line, width);
            y += 1;
        }

        // Spacer
        if y < max_y {
            y += 1;
        }

        // --- Conversation structure ---
        let prompt_count = self.prompt_history.len();

        if prompt_count == 0 {
            if y < max_y {
                let empty_line = Line::from(vec![
                    Span::raw(" "),
                    Span::styled(
                        "No prompts yet",
                        Style::default().fg(Color::DarkGray).italic(),
                    ),
                ]);
                buf.set_line(inner.x, y, &empty_line, width);
            }
        } else {
            // Show a compact tree of the conversation
            // Each prompt is a "branch" in the conversation
            for (i, prompt) in self.prompt_history.iter().enumerate() {
                if y >= max_y {
                    break;
                }

                let is_last = i == prompt_count - 1;
                let is_active = is_last && self.is_running;

                // Determine connector characters
                let (prefix, connector) = if prompt_count == 1 {
                    ("  ", "└─")
                } else if is_last {
                    ("  ", "└─")
                } else {
                    ("  ", "├─")
                };

                // Truncate prompt to fit
                let max_prompt_len = width.saturating_sub(6) as usize;
                let prompt_display: String = if prompt.chars().count() > max_prompt_len {
                    prompt.chars().take(max_prompt_len.saturating_sub(3)).collect::<String>() + "..."
                } else {
                    prompt.clone()
                };

                let prompt_line = Line::from(vec![
                    Span::styled(
                        prefix,
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(
                        connector,
                        Style::default().fg(if is_active { Color::Green } else { Color::Blue }),
                    ),
                    Span::raw(" "),
                    Span::styled(
                        format!("Q{}", i + 1),
                        Style::default()
                            .fg(if is_active { Color::Green } else { Color::Cyan })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" "),
                    Span::styled(
                        prompt_display,
                        Style::default().fg(if is_active { Color::White } else { Color::Rgb(180, 180, 200) }),
                    ),
                ]);
                buf.set_line(inner.x, y, &prompt_line, width);
                y += 1;

                // Show steps under the active prompt
                if is_last && self.steps_completed > 0 && y < max_y {
                    let steps_text = format!(
                        "  │   {} step{} completed",
                        self.steps_completed,
                        if self.steps_completed == 1 { "" } else { "s" }
                    );
                    let steps_line = Line::from(vec![
                        Span::styled(
                            steps_text,
                            Style::default().fg(Color::DarkGray),
                        ),
                    ]);
                    buf.set_line(inner.x, y, &steps_line, width);
                    y += 1;
                }

                // Add a blank line between prompts if there's space
                if !is_last && y < max_y {
                    y += 1;
                }
            }
        }

        // --- Tool call counts ---
        if !self.tool_call_counts.is_empty() && y + 1 < max_y {
            if y < max_y {
                // Spacer
                y += 1;
            }
            if y < max_y {
                let header = Line::from(vec![
                    Span::raw(" "),
                    Span::styled(
                        "Tool Calls",
                        Style::default()
                            .fg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]);
                buf.set_line(inner.x, y, &header, width);
                y += 1;
            }
            for (name, count) in self.tool_call_counts.iter() {
                if y >= max_y {
                    break;
                }
                let line = Line::from(vec![
                    Span::raw("  "),
                    Span::styled(
                        format!("{}", name),
                        Style::default().fg(Color::White),
                    ),
                    Span::raw(": "),
                    Span::styled(
                        format!("{}", count),
                        Style::default().fg(Color::Magenta),
                    ),
                ]);
                buf.set_line(inner.x, y, &line, width);
                y += 1;
            }
        }

        // If there's still space, show a legend at the bottom
        if y + 2 < max_y {
            y = max_y.saturating_sub(3);
            let legend = Line::from(vec![
                Span::styled(" ", Style::default().fg(Color::DarkGray)),
                Span::styled("Q", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(" = user query", Style::default().fg(Color::DarkGray)),
            ]);
            buf.set_line(inner.x, y, &legend, width);
        }
    }
}
