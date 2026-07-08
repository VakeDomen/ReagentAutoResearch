use crate::config::AppConfig;
use crate::tui::widgets::input_field::InputField;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Widget},
};

pub struct ConfigScreen {
    pub config: AppConfig,
    pub fields: Vec<ConfigField>,
    pub selected_field: usize,
    pub editing: bool,
}

pub struct ConfigField {
    pub name: String,
    pub value: String,
    pub placeholder: String,
    pub cursor_position: usize,
}

impl ConfigScreen {
    pub fn new(config: AppConfig) -> Self {
        let fields = vec![
            ConfigField {
                name: "Provider".to_string(),
                value: config.llm.provider.clone(),
                placeholder: "openai | ollama".to_string(),
                cursor_position: config.llm.provider.len(),
            },
            ConfigField {
                name: "Base URL".to_string(),
                value: config.llm.base_url.clone(),
                placeholder: "https://api.openai.com/v1".to_string(),
                cursor_position: config.llm.base_url.len(),
            },
            ConfigField {
                name: "API Key".to_string(),
                value: config.llm.api_key.clone(),
                placeholder: "sk-...".to_string(),
                cursor_position: config.llm.api_key.len(),
            },
            ConfigField {
                name: "Model".to_string(),
                value: config.llm.model.clone(),
                placeholder: "gpt-4o".to_string(),
                cursor_position: config.llm.model.len(),
            },
            ConfigField {
                name: "Temperature".to_string(),
                value: config.llm.sampling.temperature.to_string(),
                placeholder: "0.7".to_string(),
                cursor_position: config.llm.sampling.temperature.to_string().len(),
            },
            ConfigField {
                name: "Max Tokens".to_string(),
                value: config.llm.sampling.max_tokens.to_string(),
                placeholder: "4096".to_string(),
                cursor_position: config.llm.sampling.max_tokens.to_string().len(),
            },
            ConfigField {
                name: "Top P".to_string(),
                value: config.llm.sampling.top_p.to_string(),
                placeholder: "0.9".to_string(),
                cursor_position: config.llm.sampling.top_p.to_string().len(),
            },
            ConfigField {
                name: "Num Ctx".to_string(),
                value: config.llm.sampling.num_ctx.to_string(),
                placeholder: "8192".to_string(),
                cursor_position: config.llm.sampling.num_ctx.to_string().len(),
            },
        ];
        Self {
            config,
            fields,
            selected_field: 0,
            editing: false,
        }
    }

    pub fn previous(&mut self) {
        self.selected_field = self.selected_field.saturating_sub(1);
    }

    pub fn next(&mut self) {
        if self.selected_field < self.fields.len().saturating_sub(1) {
            self.selected_field += 1;
        }
    }

    pub fn toggle_edit(&mut self) {
        self.editing = !self.editing;
    }

    pub fn insert_char(&mut self, c: char) {
        if self.editing {
            let field = &mut self.fields[self.selected_field];
            field.value.insert(field.cursor_position, c);
            field.cursor_position += c.len_utf8();
        }
    }

    pub fn delete_char(&mut self) {
        if self.editing {
            let field = &mut self.fields[self.selected_field];
            if field.cursor_position > 0 {
                if let Some(prev) = previous_char_boundary(&field.value, field.cursor_position) {
                    field.value.drain(prev..field.cursor_position);
                    field.cursor_position = prev;
                }
            }
        }
    }

    pub fn cursor_left(&mut self) {
        if self.editing {
            let field = &mut self.fields[self.selected_field];
            field.cursor_position =
                previous_char_boundary(&field.value, field.cursor_position).unwrap_or(0);
        }
    }

    pub fn cursor_right(&mut self) {
        if self.editing {
            let field = &mut self.fields[self.selected_field];
            if field.cursor_position < field.value.len() {
                field.cursor_position = next_char_boundary(&field.value, field.cursor_position);
            }
        }
    }

    pub fn apply_config(&mut self) {
        self.config.llm.provider = self.fields[0].value.clone();
        self.config.llm.base_url = self.fields[1].value.clone();
        self.config.llm.api_key = self.fields[2].value.clone();
        self.config.llm.model = self.fields[3].value.clone();
        if let Ok(temp) = self.fields[4].value.parse::<f64>() {
            self.config.llm.sampling.temperature = temp;
        }
        if let Ok(tokens) = self.fields[5].value.parse::<u32>() {
            self.config.llm.sampling.max_tokens = tokens;
        }
        if let Ok(top_p) = self.fields[6].value.parse::<f64>() {
            self.config.llm.sampling.top_p = top_p;
        }
        if let Ok(num_ctx) = self.fields[7].value.parse::<u32>() {
            self.config.llm.sampling.num_ctx = num_ctx;
        }
        let _ = self.config.save();
    }
}

fn previous_char_boundary(text: &str, cursor: usize) -> Option<usize> {
    text[..cursor].char_indices().last().map(|(idx, _)| idx)
}

fn next_char_boundary(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .chars()
        .next()
        .map(|c| cursor + c.len_utf8())
        .unwrap_or(cursor)
}

impl Widget for &ConfigScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(1),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new(Line::from(" LLM Configuration "))
            .style(
                Style::default()
                    .fg(Color::Yellow)
                    .bg(Color::Rgb(30, 30, 40)),
            )
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow)),
            );
        title.render(chunks[0], buf);

        let field_area = chunks[1];
        let field_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![Constraint::Length(3); self.fields.len()])
            .split(field_area);

        for (i, field) in self.fields.iter().enumerate() {
            if i < field_chunks.len() {
                let input = InputField {
                    value: &field.value,
                    placeholder: &field.placeholder,
                    cursor_position: field.cursor_position,
                    title: &field.name,
                    focused: self.editing && self.selected_field == i,
                };
                input.render(field_chunks[i], buf);
            }
        }

        let footer = Paragraph::new(Line::from(
            " ↑/↓ Navigate  |  ←/→ Move Cursor  |  Enter Toggle Edit  |  Esc Back  |  Ctrl+S Save",
        ))
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL));
        footer.render(chunks[2], buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_editor_cursor_handles_utf8() {
        let mut screen = ConfigScreen::new(AppConfig::default());
        screen.editing = true;

        screen.insert_char('é');
        screen.insert_char('x');
        screen.cursor_left();
        screen.delete_char();

        assert_eq!(screen.fields[0].value, "openaix");
        assert_eq!(screen.fields[0].cursor_position, "openai".len());
    }
}
